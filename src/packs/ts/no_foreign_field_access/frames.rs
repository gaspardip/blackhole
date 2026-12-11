use super::{
    Check, Receiver,
    bindings::annotation_symbol,
    classes::{ClassAt, ClassKey, unwritten_identifier},
};
use crate::engine::TsCtx;
use oxc::{
    ast::{
        AstKind,
        ast::{Expression, TSTypeAnnotation},
    },
    semantic::AstNode,
    span::GetSpan,
};
use std::{
    cell::OnceCell,
    collections::{HashMap, HashSet},
    sync::Arc,
};

enum Heritage<'ast> {
    None,
    Pending(&'ast Expression<'ast>),
    Base { key: ClassKey, has_extends: bool },
    Unknown,
    Error(Arc<str>),
}

struct ClassFrame<'ast> {
    end: u32,
    own: u32,
    heritage: Heritage<'ast>,
}

enum Scope<'ast> {
    Decorator,
    Function {
        annotation: Option<&'ast TSTypeAnnotation<'ast>>,
        receiver: OnceCell<Receiver>,
    },
    Class(ClassFrame<'ast>),
    OutsideClass {
        class: ClassFrame<'ast>,
        enclosing_scope: Option<usize>,
    },
}

struct Frame<'ast> {
    end: u32,
    scope: Scope<'ast>,
}

#[derive(Default)]
pub(super) struct Frames<'ast> {
    stack: Vec<Frame<'ast>>,
    own: HashSet<u32>,
    pending: Vec<usize>,
    bases: HashMap<ClassKey, usize>,
    unknown: usize,
    errors: Vec<Arc<str>>,
    decorators: usize,
}

impl<'ast> Frames<'ast> {
    pub(super) fn advance(&mut self, ts: &TsCtx<'ast>, node: &AstNode<'ast>) {
        let kind = node.kind();
        let span = kind.span();
        while self
            .stack
            .last()
            .is_some_and(|frame| frame.end <= span.start)
        {
            match self.stack.pop().unwrap().scope {
                Scope::Decorator => self.decorators -= 1,
                Scope::Class(class) => self.leave_class(&class),
                Scope::OutsideClass { class, .. } => self.push_class(class),
                Scope::Function { .. } => {}
            }
        }
        let parent = ts.semantic.nodes().parent_kind(node.id());
        if outside_class_member(node, parent) {
            let Scope::Class(class) = self.stack.pop().unwrap().scope else {
                unreachable!();
            };
            self.leave_class(&class);
            self.stack.push(Frame {
                end: span.end,
                scope: Scope::OutsideClass {
                    class,
                    enclosing_scope: self.enclosing_scope(),
                },
            });
        }
        let scope = match kind {
            AstKind::Decorator(_) => {
                self.decorators += 1;
                Scope::Decorator
            }
            AstKind::ClassBody(_) => {
                let AstKind::Class(class) = parent else {
                    unreachable!();
                };
                self.push_class(ClassFrame {
                    end: span.end,
                    own: class.span.start,
                    heritage: class
                        .heritage_expression()
                        .map_or(Heritage::None, Heritage::Pending),
                });
                return;
            }
            AstKind::Function(function) => Scope::Function {
                annotation: function
                    .this_param
                    .as_ref()
                    .and_then(|param| param.type_annotation.as_deref()),
                receiver: OnceCell::new(),
            },
            _ => return,
        };
        self.stack.push(Frame {
            end: span.end,
            scope,
        });
    }

    fn push_class(&mut self, class: ClassFrame<'ast>) {
        self.own.insert(class.own);
        self.enter_heritage(&class.heritage);
        self.stack.push(Frame {
            end: class.end,
            scope: Scope::Class(class),
        });
    }

    fn enter_heritage(&mut self, heritage: &Heritage<'ast>) {
        match heritage {
            Heritage::None => {}
            Heritage::Pending(_) => self.pending.push(self.stack.len()),
            Heritage::Base { key, has_extends } => {
                *self.bases.entry(key.clone()).or_default() += 1;
                self.unknown += usize::from(*has_extends);
            }
            Heritage::Unknown => self.unknown += 1,
            Heritage::Error(note) => self.errors.push(Arc::clone(note)),
        }
    }

    fn leave_class(&mut self, class: &ClassFrame<'ast>) {
        self.own.remove(&class.own);
        match &class.heritage {
            Heritage::None => {}
            Heritage::Pending(_) => {
                self.pending.pop();
            }
            Heritage::Base { key, has_extends } => {
                let count = self.bases.get_mut(key).unwrap();
                *count -= 1;
                if *count == 0 {
                    self.bases.remove(key);
                }
                self.unknown -= usize::from(*has_extends);
            }
            Heritage::Unknown => self.unknown -= 1,
            Heritage::Error(_) => {
                self.errors.pop();
            }
        }
    }

    fn enclosing_scope(&self) -> Option<usize> {
        let index = self.stack.len().checked_sub(1)?;
        match &self.stack[index].scope {
            Scope::OutsideClass {
                enclosing_scope, ..
            } => *enclosing_scope,
            _ => Some(index),
        }
    }

    pub(super) fn this_receiver(&self, check: &Check<'_, '_, '_, '_>) -> Receiver {
        if self.decorators != 0 {
            return Ok(None);
        }
        let Some(Scope::Function {
            annotation,
            receiver,
        }) = self.enclosing_scope().map(|index| &self.stack[index].scope)
        else {
            return Ok(None);
        };
        receiver
            .get_or_init(|| {
                let Some(binding) = annotation.and_then(|ty| annotation_symbol(check.ts, ty))
                else {
                    return Ok(None);
                };
                Ok(check.resolve(binding)?.map(|class| (class, false)))
            })
            .clone()
    }

    pub(super) fn is_foreign(
        &mut self,
        check: &Check<'_, '_, '_, '_>,
        owner: &ClassAt,
    ) -> Result<bool, Arc<str>> {
        if owner
            .local_offset(check.local_source())
            .is_some_and(|offset| self.own.contains(&offset))
        {
            return Ok(false);
        }
        let mut pending = std::mem::take(&mut self.pending);
        for index in pending.drain(..) {
            let Scope::Class(ClassFrame {
                heritage: Heritage::Pending(expr),
                ..
            }) = self.stack[index].scope
            else {
                unreachable!();
            };
            let heritage = resolve_heritage(check, expr);
            self.enter_heritage(&heritage);
            let Scope::Class(class) = &mut self.stack[index].scope else {
                unreachable!();
            };
            class.heritage = heritage;
        }
        self.pending = pending;
        if self.bases.contains_key(&owner.key) {
            return Ok(false);
        }
        if let Some(note) = self.errors.last() {
            return Err(Arc::clone(note));
        }
        Ok(self.unknown == 0)
    }
}

fn outside_class_member(node: &AstNode<'_>, parent: AstKind<'_>) -> bool {
    let (key, computed) = match parent {
        AstKind::MethodDefinition(method) => (&method.key, method.computed),
        AstKind::PropertyDefinition(field) => (&field.key, field.computed),
        AstKind::AccessorProperty(accessor) => (&accessor.key, accessor.computed),
        _ => return false,
    };
    matches!(node.kind(), AstKind::Decorator(_)) || (computed && key.node_id() == node.id())
}

fn resolve_heritage<'ast>(
    check: &Check<'_, '_, '_, '_>,
    expr: &'ast Expression<'ast>,
) -> Heritage<'ast> {
    check.ts.record_work(1);
    match unwritten_identifier(check.ts, expr).map_or(Ok(None), |binding| check.resolve(binding)) {
        Ok(Some(base)) if !base.summary().decorated => Heritage::Base {
            has_extends: base.summary().has_extends(),
            key: base.key,
        },
        Ok(_) => Heritage::Unknown,
        Err(note) => Heritage::Error(note),
    }
}
