mod bindings;
mod classes;

use self::{
    bindings::{instance_candidates, typed_this},
    classes::{ClassAt, class_declaration, runtime_symbol, unwritten_identifier},
};
use super::{
    double_mutations::{Leaf, WriteTarget, for_each_assignment_leaf, write_target},
    values::{Imported, import_binding, inner, is_written, unwrap_chain},
};
use crate::{
    engine::{Family, Findings, Gate, ModuleSource, RepoCtx, Rule, Run, TsCtx},
    packs::boundary::Import,
};
pub(crate) use classes::ClassSource;
use oxc::{
    ast::{
        AstKind,
        ast::{Expression, MemberExpression, SimpleAssignmentTarget},
    },
    syntax::{node::NodeId, number::ToJsString, symbol::SymbolId},
};
use std::{
    borrow::Cow,
    cell::{OnceCell, RefCell},
    collections::HashMap,
    ops::ControlFlow,
    sync::Arc,
};

pub(crate) const RULE: Rule = Rule {
    id: "ts/no-foreign-field-access",
    family: Family::Types,
    gate: Gate::Blocking,
    provenance: "Information hiding in A Philosophy of Software Design and deslop-please (MIT).",
    fix: "Ask the class to change its own field through a method.",
    run: Run::Repo(check),
};

struct Check<'check, 'ast, 'tree, 'source> {
    ts: &'check TsCtx<'ast>,
    repo: &'check RepoCtx<'tree, 'source>,
    charge: &'check dyn Fn() -> Result<(), String>,
    walk: &'check dyn Fn() -> bool,
    module: ModuleSource,
    local: OnceCell<Arc<ClassSource>>,
    annotations: RefCell<HashMap<NodeId, Option<SymbolId>>>,
    declarations: RefCell<HashMap<SymbolId, Option<u32>>>,
}

impl Check<'_, '_, '_, '_> {
    fn resolve(&self, binding: SymbolId) -> Result<Option<ClassAt>, String> {
        let ts = self.ts;
        let declared = *self
            .declarations
            .borrow_mut()
            .entry(binding)
            .or_insert_with(|| class_declaration(ts, binding));
        if let Some(offset) = declared {
            let source = self
                .local
                .get_or_init(|| Arc::new(ClassSource::new(ts, Arc::clone(&self.module.path))));
            return Ok(Some(ClassAt {
                source: Arc::clone(source),
                offset,
            }));
        }
        let decl = ts.semantic.symbol_declaration(binding);
        let Some((import, kind)) = import_binding(ts, decl) else {
            return Ok(None);
        };
        let export = match kind {
            Imported::Named(name) => name,
            Imported::Default => "default",
            Imported::Namespace => return Ok(None),
        };
        let import = Import::type_declaration(ts, import);
        let Ok(Some(path)) = self
            .repo
            .boundary
            .type_target(&self.module, &import, self.charge)
        else {
            return Ok(None);
        };
        self.repo.imported_class(ts, &path, export)
    }

    fn receiver(&self, member: &MemberExpression<'_>) -> Result<Option<(ClassAt, bool)>, String> {
        let ts = self.ts;
        match inner(ts, member.object()) {
            Expression::Identifier(id) => {
                let Some(binding) = runtime_symbol(ts, id) else {
                    return Ok(None);
                };
                if !is_written(ts, binding)
                    && let Some(class) = self.resolve(binding)?
                {
                    return Ok(Some((class, true)));
                }
                for candidate in instance_candidates(self, binding) {
                    if let Some(class) = self.resolve(candidate)? {
                        return Ok(Some((class, false)));
                    }
                }
                Ok(None)
            }
            Expression::ThisExpression(this) => {
                let Some(binding) = typed_this(self, this.node_id.get()) else {
                    return Ok(None);
                };
                Ok(self.resolve(binding)?.map(|class| (class, false)))
            }
            _ => Ok(None),
        }
    }

    fn judged(&self, member: &MemberExpression<'_>, owner: &ClassAt) -> Result<bool, String> {
        let ts = self.ts;
        let nodes = ts.semantic.nodes();
        let mut bases = Vec::new();
        for node in nodes.ancestors(member.node_id()) {
            if !(self.walk)() {
                return Ok(false);
            }
            let AstKind::ClassBody(_) = node.kind() else {
                continue;
            };
            let AstKind::Class(class) = nodes.parent_kind(node.id()) else {
                continue;
            };
            if owner.is(ts.path, class.span.start) {
                return Ok(false);
            }
            bases.extend(class.heritage_expression());
        }
        let mut error = None;
        let mut unknown = false;
        for base in bases {
            let resolved =
                unwritten_identifier(ts, base).map_or(Ok(None), |binding| self.resolve(binding));
            match resolved {
                Ok(Some(base)) if base.same_declaration(owner) => return Ok(false),
                Ok(Some(base)) if !base.summary().has_extends => {}
                Ok(_) => unknown = true,
                Err(note) => {
                    error.get_or_insert(note);
                }
            }
        }
        error.map_or(Ok(!unknown), Err)
    }

    fn foreign_owner(
        &self,
        member: &MemberExpression<'_>,
        name: &str,
    ) -> Result<Option<ClassAt>, String> {
        let Some((owner, is_static)) = self.receiver(member)? else {
            return Ok(None);
        };
        if owner.summary().owns_field(name, is_static) && self.judged(member, &owner)? {
            Ok(Some(owner))
        } else {
            Ok(None)
        }
    }

    fn inspect(&self, member: &MemberExpression<'_>, findings: &mut Findings) {
        let property = match member {
            MemberExpression::StaticMemberExpression(m) => Some((
                m.property.span.start,
                Cow::Borrowed(m.property.name.as_str()),
            )),
            MemberExpression::ComputedMemberExpression(m) => match inner(self.ts, &m.expression) {
                Expression::StringLiteral(literal) => literal
                    .value
                    .as_str()
                    .map(|name| (literal.span.start, Cow::Borrowed(name))),
                Expression::NumericLiteral(literal) => {
                    Some((literal.span.start, Cow::Owned(literal.value.to_js_string())))
                }
                _ => None,
            },
            MemberExpression::PrivateFieldExpression(_) => None,
        };
        let Some((at, name)) = property else {
            return;
        };
        match self.foreign_owner(member, &name) {
            Ok(Some(owner)) => {
                let class = &owner.summary().name;
                findings.report(
                    at as usize,
                    Some(&format!(
                        "writes {class}.{name} from outside {class}; ask {class} to change it"
                    )),
                );
            }
            Ok(None) => {}
            Err(note) => findings.report(at as usize, Some(&note)),
        }
    }
}

fn expression_member<'a>(
    ts: &TsCtx<'_>,
    expression: &'a Expression<'a>,
) -> Option<&'a MemberExpression<'a>> {
    match unwrap_chain(ts, expression).ok()? {
        Expression::ChainExpression(chain) => chain.expression.as_member_expression(),
        expr => expr.as_member_expression(),
    }
}

fn assignment_member<'a>(
    ts: &TsCtx<'_>,
    target: &'a SimpleAssignmentTarget<'a>,
) -> Option<&'a MemberExpression<'a>> {
    target.as_member_expression().or_else(|| {
        target
            .get_expression()
            .and_then(|expr| expression_member(ts, expr))
    })
}

fn check(ts: &TsCtx<'_>, repo: &RepoCtx<'_, '_>, findings: &mut Findings) {
    if ts.program.source_type.is_typescript_definition() {
        return;
    }
    let charge = ts.work_budget();
    let ancestry = ts.work_budget();
    let walk = || ancestry().is_ok();
    let check = Check {
        ts,
        repo,
        charge: &charge,
        walk: &walk,
        module: ModuleSource::new(Arc::from(ts.path), ts),
        local: OnceCell::new(),
        annotations: RefCell::default(),
        declarations: RefCell::default(),
    };
    for node in ts.nodes() {
        let kind = node.kind();
        let write = match kind {
            AstKind::ForInStatement(statement) => statement
                .left
                .as_assignment_target()
                .map(WriteTarget::Assignment),
            AstKind::ForOfStatement(statement) => statement
                .left
                .as_assignment_target()
                .map(WriteTarget::Assignment),
            _ => write_target(kind),
        };
        let member = match write {
            Some(WriteTarget::Assignment(target)) => {
                let _ = for_each_assignment_leaf(target, |leaf| {
                    if let Leaf::Target(target) = leaf {
                        ts.record_work(1);
                        if let Some(member) = target
                            .as_simple_assignment_target()
                            .and_then(|target| assignment_member(ts, target))
                        {
                            check.inspect(member, findings);
                        }
                    }
                    ControlFlow::Continue(())
                });
                None
            }
            Some(WriteTarget::Update(target)) => assignment_member(ts, target),
            Some(WriteTarget::Delete(expression)) => expression_member(ts, expression),
            None => None,
        };
        if let Some(member) = member {
            check.inspect(member, findings);
        }
    }
}
