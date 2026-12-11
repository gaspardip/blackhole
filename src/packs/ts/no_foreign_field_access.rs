mod bindings;
mod classes;
mod frames;

use self::{
    bindings::instance_candidates,
    classes::{ClassAt, runtime_symbol},
    frames::Frames,
};
use super::{
    double_mutations::{Leaf, WriteTarget, for_each_assignment_leaf, write_target},
    values::{Imported, import_binding, inner, is_written, unwrap_chain},
};
use crate::{
    engine::{Family, Findings, Gate, RepoCtx, Rule, Run, TsCtx},
    packs::boundary::{Importer, TypeImport},
};
pub(crate) use classes::ClassSource;
use oxc::{
    ast::{
        AstKind,
        ast::{Expression, IdentifierName, MemberExpression, SimpleAssignmentTarget},
    },
    syntax::{node::NodeId, number::ToJsString, symbol::SymbolId},
};
use std::{
    borrow::Cow,
    cell::{OnceCell, RefCell},
    collections::HashMap,
    ops::ControlFlow,
    path::Path,
    rc::Rc,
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
    importer: Importer<'check, 'tree, 'source>,
    local: OnceCell<Arc<ClassSource>>,
    receivers: HashMap<SymbolId, Receiver>,
    import_declarations: RefCell<HashMap<NodeId, ImportedSource>>,
    import_targets: RefCell<HashMap<TypeImport<'ast>, ImportedSource>>,
    classes: RefCell<HashMap<SymbolId, Result<Option<ClassAt>, String>>>,
}

impl Check<'_, '_, '_, '_> {
    fn resolve(&self, binding: SymbolId) -> Result<Option<ClassAt>, String> {
        if let Some(class) = self.classes.borrow().get(&binding) {
            return class.clone();
        }
        let class = self.lookup(binding);
        self.classes.borrow_mut().insert(binding, class.clone());
        class
    }

    fn local_source(&self) -> &Arc<ClassSource> {
        self.local
            .get_or_init(|| Arc::new(ClassSource::new(self.ts, Arc::from(self.ts.path))))
    }

    fn lookup(&self, binding: SymbolId) -> Result<Option<ClassAt>, String> {
        let ts = self.ts;
        let source = self.local_source();
        if let Some(class) = source.declared(binding) {
            return Ok(Some(class));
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
        let mut declarations = self.import_declarations.borrow_mut();
        let imported = declarations.entry(import.node_id.get()).or_insert_with(|| {
            let reading = TypeImport::from_declaration(ts, import);
            let mut targets = self.import_targets.borrow_mut();
            Rc::clone(
                targets
                    .entry(reading)
                    .or_insert_with(|| Rc::new(self.load_import(reading))),
            )
        });
        Ok(imported
            .as_ref()
            .as_ref()
            .map_err(Clone::clone)?
            .as_ref()
            .and_then(|source| source.exported(export)))
    }

    fn load_import(&self, reading: TypeImport<'_>) -> Result<Option<Arc<ClassSource>>, String> {
        let path = self.importer.type_target(reading, self.charge)?;
        match path.as_deref() {
            Some(path) if path == self.ts.path => Ok(Some(Arc::clone(self.local_source()))),
            Some(path) => self.repo.class_source(self.ts, path),
            None => Ok(None),
        }
    }

    fn binding_receiver(&self, binding: SymbolId) -> Receiver {
        if !is_written(self.ts, binding)
            && let Some(class) = self.resolve(binding)?
        {
            return Ok(Some((class, true)));
        }
        for candidate in instance_candidates(self.ts, binding) {
            if let Some(class) = self.resolve(candidate)? {
                return Ok(Some((class, false)));
            }
        }
        Ok(None)
    }

    fn receiver(&mut self, member: &MemberExpression<'_>, frames: &Frames<'_>) -> Receiver {
        match inner(self.ts, member.object()) {
            Expression::Identifier(id) => {
                let Some(binding) = runtime_symbol(self.ts, id) else {
                    return Ok(None);
                };
                if let Some(receiver) = self.receivers.get(&binding) {
                    return receiver.clone();
                }
                let receiver = self.binding_receiver(binding);
                self.receivers.insert(binding, receiver.clone());
                receiver
            }
            Expression::ThisExpression(_) => frames.this_receiver(self),
            _ => Ok(None),
        }
    }

    fn foreign_owner(
        &mut self,
        member: &MemberExpression<'_>,
        name: &str,
        frames: &mut Frames<'_>,
    ) -> Result<Option<ClassAt>, String> {
        let Some((owner, is_static)) = self.receiver(member, frames)? else {
            return Ok(None);
        };
        if owner.summary().owns_field(name, is_static) && frames.is_foreign(self, &owner)? {
            Ok(Some(owner))
        } else {
            Ok(None)
        }
    }

    fn inspect(
        &mut self,
        member: &MemberExpression<'_>,
        frames: &mut Frames<'_>,
        findings: &mut Findings,
    ) {
        let property = match member {
            MemberExpression::StaticMemberExpression(m) => SlotKey::Identifier(&m.property),
            MemberExpression::ComputedMemberExpression(m) => {
                SlotKey::Expression(inner(self.ts, &m.expression))
            }
            MemberExpression::PrivateFieldExpression(_) => return,
        }
        .read();
        let Some((at, name)) = property else {
            return;
        };
        match self.foreign_owner(member, &name, frames) {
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

type ImportedSource = Rc<Result<Option<Arc<ClassSource>>, String>>;

type Receiver = Result<Option<(ClassAt, bool)>, String>;

enum SlotKey<'key, 'ast> {
    Identifier(&'key IdentifierName<'ast>),
    Expression(&'key Expression<'ast>),
}

impl<'key> SlotKey<'key, '_> {
    fn read(self) -> Option<(u32, Cow<'key, str>)> {
        match self {
            Self::Identifier(id) => Some((id.span.start, Cow::Borrowed(id.name.as_str()))),
            Self::Expression(Expression::StringLiteral(literal)) => literal
                .value
                .as_str()
                .map(|name| (literal.span.start, Cow::Borrowed(name))),
            Self::Expression(Expression::NumericLiteral(literal)) => {
                Some((literal.span.start, Cow::Owned(literal.value.to_js_string())))
            }
            Self::Expression(_) => None,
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
    let rooted = Path::new("/").join(ts.path);
    let charge = ts.work_budget();
    let visit_scope = || ts.record_work(1);
    let mut check = Check {
        ts,
        repo,
        charge: &charge,
        importer: repo.boundary.type_importer(&rooted, ts, &visit_scope),
        local: OnceCell::new(),
        receivers: HashMap::new(),
        classes: RefCell::default(),
        import_declarations: RefCell::default(),
        import_targets: RefCell::default(),
    };
    let mut frames = Frames::default();
    for node in ts.nodes() {
        let kind = node.kind();
        frames.advance(ts, node);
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
                            check.inspect(member, &mut frames, findings);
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
            check.inspect(member, &mut frames, findings);
        }
    }
}
