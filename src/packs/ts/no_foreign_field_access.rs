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
use crate::engine::{Family, Findings, Gate, RepoCtx, Rule, Run, TsCtx};
use crate::packs::boundary::DirectoryId;
pub(crate) use classes::ClassSource;
use oxc::{
    ast::{
        AstKind,
        ast::{Expression, IdentifierName, MemberExpression, SimpleAssignmentTarget},
    },
    syntax::{number::ToJsString, symbol::SymbolId},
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
    local: OnceCell<Arc<ClassSource>>,
    importer_directory: OnceCell<Option<DirectoryId>>,
    receivers: HashMap<SymbolId, Receiver>,
    import_targets: RefCell<HashMap<&'ast str, ImportedSource>>,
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
        let Some(specifier) = import.source.value.as_str() else {
            return Ok(None);
        };
        let mut targets = self.import_targets.borrow_mut();
        let imported = targets
            .entry(specifier)
            .or_insert_with(|| self.load_import(specifier));
        Ok(imported
            .as_ref()
            .map_err(Clone::clone)?
            .as_ref()
            .and_then(|source| source.exported(export)))
    }

    fn load_import(&self, specifier: &str) -> ImportedSource {
        let path = self.repo.boundary.relative_type_target(
            self.ts.path,
            specifier,
            &self.importer_directory,
            |steps| self.ts.record_work(steps),
        )?;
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

type ImportedSource = Result<Option<Arc<ClassSource>>, String>;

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
    let mut check = Check {
        ts,
        repo,
        local: OnceCell::new(),
        importer_directory: OnceCell::new(),
        receivers: HashMap::new(),
        classes: RefCell::default(),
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

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, fmt::Write as _, path::Path};

    use super::RULE;
    use crate::{
        config::Config,
        engine::scan,
        packs::boundary::{Reader, RepositoryPaths},
    };

    #[test]
    fn erased_fields_do_not_supply_own_fields() {
        let source = br"
            class Model { declare value: number }
            abstract class Template { abstract value: number }
            const model = new Model();
            model.value = 1;
            function update(template: Template) { template.value = 2; }
        ";
        let (hits, _) = crate::engine::run_with_work(
            &[RULE],
            &Config::default(),
            [("app.ts", source.as_slice())],
        );
        assert!(
            hits.is_empty(),
            "{:?}",
            hits.iter().map(|hit| &hit.note).collect::<Vec<_>>()
        );
    }

    #[test]
    fn relative_import_work_is_independent_of_directory_depth() {
        let imports = 64;
        let model = b"export declare class Model { value: number }";
        let mut source = String::new();
        for index in 0..imports {
            writeln!(
                source,
                "import type {{ Model as M{index} }} from './model{index}'; function f{index}(item: M{index}) {{ item.value = 1 }}"
            )
            .unwrap();
        }
        let config = Config::default();
        let measure = |depth| {
            let directory = "nested/".repeat(depth);
            let app = format!("{directory}app.ts");
            let paths = RepositoryPaths {
                files: (0..imports / 2)
                    .map(|index| Path::new("/").join(format!("{directory}model{index}.d.ts")))
                    .chain([Path::new("/").join(&app)])
                    .collect(),
                links: [("/unrelated".into(), "nested".into())].into(),
            };
            scan(
                &[RULE],
                config.engine_settings(),
                config.import_policy(),
                |_| {
                    (
                        Some(Ok(paths)),
                        Reader::new(|_| Ok(Some(model.to_vec()))),
                        (),
                    )
                },
                |scanner, _, ()| {
                    let mut hits = Vec::new();
                    let work = scanner
                        .file(&app, source.as_bytes(), &BTreeSet::new(), &mut hits)
                        .unwrap();
                    (hits.len(), work)
                },
            )
        };
        let (shallow_hits, shallow_work) = measure(1);
        let (deep_hits, deep_work) = measure(256);
        assert_eq!((shallow_hits, deep_hits), (imports / 2, imports / 2));
        assert_eq!(deep_work, shallow_work);
    }
}
