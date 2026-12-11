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
};

enum Heritage {
    None,
    Pending,
    Base { key: ClassKey, has_extends: bool },
    Unknown,
    Error,
}

enum Scope<'ast> {
    Decorator,
    Function {
        annotation: Option<&'ast TSTypeAnnotation<'ast>>,
        receiver: OnceCell<Receiver>,
    },
    Class {
        own: u32,
        heritage: Heritage,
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
    pending: Vec<(usize, &'ast Expression<'ast>)>,
    bases: HashMap<ClassKey, usize>,
    unknown: usize,
    errors: Vec<String>,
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
            let frame = self.stack.pop().unwrap();
            if matches!(frame.scope, Scope::Decorator) {
                self.decorators -= 1;
            }
            if let Scope::Class { own, heritage } = frame.scope {
                self.own.remove(&own);
                match heritage {
                    Heritage::None => {}
                    Heritage::Pending => {
                        self.pending.pop();
                    }
                    Heritage::Base { key, has_extends } => {
                        let count = self.bases.get_mut(&key).unwrap();
                        *count -= 1;
                        if *count == 0 {
                            self.bases.remove(&key);
                        }
                        self.unknown -= usize::from(has_extends);
                    }
                    Heritage::Unknown => self.unknown -= 1,
                    Heritage::Error => {
                        self.errors.pop();
                    }
                }
            }
        }
        let scope = match kind {
            AstKind::Decorator(_) => {
                self.decorators += 1;
                Scope::Decorator
            }
            AstKind::ClassBody(_) => {
                let AstKind::Class(class) = ts.semantic.nodes().parent_kind(node.id()) else {
                    unreachable!();
                };
                let own = class.span.start;
                self.own.insert(own);
                let heritage = class.heritage_expression().map_or(Heritage::None, |expr| {
                    self.pending.push((self.stack.len(), expr));
                    Heritage::Pending
                });
                Scope::Class { own, heritage }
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

    pub(super) fn this_receiver(&self, check: &Check<'_, '_, '_, '_>) -> Receiver {
        if self.decorators != 0 {
            return Ok(None);
        }
        let Some(Frame {
            scope:
                Scope::Function {
                    annotation,
                    receiver,
                },
            ..
        }) = self.stack.last()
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
    ) -> Result<bool, String> {
        if owner
            .local_offset(check.local_source())
            .is_some_and(|offset| self.own.contains(&offset))
        {
            return Ok(false);
        }
        for (index, expr) in self.pending.drain(..) {
            let Scope::Class { heritage, .. } = &mut self.stack[index].scope else {
                unreachable!();
            };
            check.ts.record_work(1);
            *heritage = match unwritten_identifier(check.ts, expr)
                .map_or(Ok(None), |binding| check.resolve(binding))
            {
                Ok(Some(base)) if !base.summary().decorated => {
                    let has_extends = base.summary().has_extends();
                    let key = base.key;
                    *self.bases.entry(key.clone()).or_default() += 1;
                    self.unknown += usize::from(has_extends);
                    Heritage::Base { key, has_extends }
                }
                Ok(_) => {
                    self.unknown += 1;
                    Heritage::Unknown
                }
                Err(note) => {
                    self.errors.push(note);
                    Heritage::Error
                }
            };
        }
        if self.bases.contains_key(&owner.key) {
            return Ok(false);
        }
        if let Some(note) = self.errors.last() {
            return Err(note.clone());
        }
        Ok(self.unknown == 0)
    }
}
