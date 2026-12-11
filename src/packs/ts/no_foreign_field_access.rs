mod bindings;
mod classes;
mod frames;

use self::{
    bindings::instance_candidates,
    classes::{Base, ClassAt, ClassFile, ClassKey, runtime_symbol},
    frames::Frames,
};
use super::{
    double_mutations::{Leaf, WriteTarget, for_each_assignment_leaf, write_target},
    values::{Imported, import_binding, inner, is_written, unwrap_chain},
};
use crate::engine::{Family, Findings, Gate, RepoCtx, Rule, Run, TsCtx};
use crate::packs::boundary::{DirectoryId, TypeFileId};
pub(crate) use classes::ClassSource;
use oxc::{
    ast::{
        AstKind,
        ast::{
            Expression, IdentifierName, ImportDeclaration, MemberExpression, SimpleAssignmentTarget,
        },
    },
    syntax::{node::NodeId, number::ToJsString, symbol::SymbolId},
};
use std::{
    borrow::Cow,
    cell::{OnceCell, RefCell},
    collections::HashMap,
    ops::ControlFlow,
    sync::{Arc, Mutex},
};

pub(crate) const RULE: Rule = Rule {
    id: "ts/no-foreign-field-access",
    family: Family::Types,
    gate: Gate::Blocking,
    provenance: "Information hiding in A Philosophy of Software Design and deslop-please (MIT).",
    fix: "Ask the class to change its own field through a method.",
    run: Run::Repo(check),
};

pub(crate) type InstanceVerdicts = Mutex<HashMap<ClassKey, Result<bool, String>>>;

struct Check<'check, 'ast, 'tree, 'source> {
    ts: &'check TsCtx<'ast>,
    repo: &'check RepoCtx<'tree, 'source>,
    local: OnceCell<Arc<ClassSource>>,
    receivers: HashMap<SymbolId, Receiver>,
    imports: RefCell<HashMap<ClassFile, Imports>>,
    local_file: OnceCell<Option<TypeFileId>>,
    import_targets: RefCell<HashMap<TypeFileId, ImportedSource>>,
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
        let Some((import, export)) = class_import(ts, binding) else {
            return Ok(None);
        };
        self.imported(&source.file(), import.node_id.get(), export, || {
            import.source.value.as_str()
        })
    }

    fn imported_base(
        &self,
        file: &ClassFile,
        binding: SymbolId,
    ) -> Result<Option<ClassAt>, String> {
        let cached = self
            .imports
            .borrow()
            .get(file)
            .and_then(|imports| imports.bases.get(&binding).cloned());
        if let Some(base) = cached {
            return base;
        }
        let (declaration, export) = file.base_import(binding);
        let base = self.imported(file, declaration, export, || {
            Some(file.base_specifier(declaration))
        });
        self.imports
            .borrow_mut()
            .entry(file.clone())
            .or_default()
            .bases
            .insert(binding, base.clone());
        base
    }

    fn imported<'specifier>(
        &self,
        file: &ClassFile,
        declaration: NodeId,
        export: &str,
        specifier: impl FnOnce() -> Option<&'specifier str>,
    ) -> Result<Option<ClassAt>, String> {
        let mut files = self.imports.borrow_mut();
        let imports = files.entry(file.clone()).or_default();
        let imported = imports.declarations.entry(declaration).or_insert_with(|| {
            let Some(specifier) = specifier() else {
                return Ok(None);
            };
            self.load_import(file.path(), specifier, &imports.directory)
        });
        Ok(imported
            .as_ref()
            .map_err(Clone::clone)?
            .as_ref()
            .and_then(|source| source.exported(export)))
    }

    fn load_import(
        &self,
        importer: &str,
        specifier: &str,
        directory: &OnceCell<Option<DirectoryId>>,
    ) -> ImportedSource {
        let repo = self.repo;
        let Some(target) =
            repo.boundary
                .relative_type_target(importer, specifier, directory, |steps| {
                    self.ts.record_work(steps);
                })?
        else {
            return Ok(None);
        };
        let local_file = self
            .local_file
            .get_or_init(|| repo.boundary.type_file(self.ts.path));
        if *local_file == Some(target) {
            return Ok(Some(Arc::clone(self.local_source())));
        }
        self.import_targets
            .borrow_mut()
            .entry(target)
            .or_insert_with(|| repo.class_source(self.ts, target))
            .clone()
    }

    fn usable_instance(&self, mut class: ClassAt) -> Result<bool, String> {
        let mut cached = self
            .repo
            .instance_verdicts
            .lock()
            .map_err(|_| "instance verdict cache lock poisoned")?;
        let mut ancestry = Vec::new();
        let result = loop {
            if let Some(result) = cached.get(&class.key) {
                break result.clone();
            }
            self.ts.record_work(1);
            ancestry.push(class.key.clone());
            cached.insert(class.key.clone(), Ok(false));
            let summary = class.summary();
            if !summary.preserves_instance() {
                break Ok(false);
            }
            let file = class.file();
            let base = match class.base() {
                Base::Root => break Ok(true),
                Base::Unknown => break Ok(false),
                Base::Local(binding) => Ok(file.declared(*binding)),
                Base::Imported(binding) => self.imported_base(file, *binding),
            };
            match base {
                Ok(Some(base)) if !base.summary().ambient => class = base,
                Ok(_) => break Ok(false),
                Err(error) => break Err(error),
            }
        };
        for key in ancestry {
            cached.insert(key, result.clone());
        }
        result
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
        if owner.summary().owns_field(name, is_static)
            && frames.is_foreign(self, &owner)?
            && (is_static
                || !owner.summary().has_extends()
                || self.usable_instance(owner.clone())?)
        {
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

#[derive(Default)]
struct Imports {
    directory: OnceCell<Option<DirectoryId>>,
    declarations: HashMap<NodeId, ImportedSource>,
    bases: HashMap<SymbolId, Result<Option<ClassAt>, String>>,
}

fn class_import<'a>(
    ts: &TsCtx<'a>,
    binding: SymbolId,
) -> Option<(&'a ImportDeclaration<'a>, &'a str)> {
    let (import, kind) = import_binding(ts, ts.semantic.symbol_declaration(binding))?;
    let export = match kind {
        Imported::Named(name) => name,
        Imported::Default => "default",
        Imported::Namespace => return None,
    };
    Some((import, export))
}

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
        receivers: HashMap::new(),
        classes: RefCell::default(),
        imports: RefCell::default(),
        import_targets: RefCell::default(),
        local_file: OnceCell::new(),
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
    fn relative_import_target_path_work_is_charged_once_per_scan() {
        let imports = 64;
        let model = b"export declare class Model { value: number }";
        let mut source = String::new();
        for index in 0..imports {
            writeln!(
                source,
                "import type {{ Model as M{index} }} from './model{}'; function f{index}(item: M{index}) {{ item.value = 1 }}",
                index % 2
            )
            .unwrap();
        }
        let config = Config::default();
        let measure = |depth| {
            let directory = "nested/".repeat(depth);
            let apps = [
                format!("{directory}first.ts"),
                format!("{directory}second.ts"),
            ];
            let paths = RepositoryPaths {
                files: apps
                    .iter()
                    .map(|app| Path::new("/").join(app))
                    .chain([Path::new("/").join(format!("{directory}model0.d.ts"))])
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
                    let work: u64 = apps
                        .iter()
                        .map(|app| {
                            scanner
                                .file(app, source.as_bytes(), &BTreeSet::new(), &mut hits)
                                .unwrap()
                        })
                        .sum();
                    (hits.len(), work)
                },
            )
        };
        let (shallow_hits, shallow_work) = measure(1);
        let (deep_hits, deep_work) = measure(256);
        assert_eq!((shallow_hits, deep_hits), (imports, imports));
        eprintln!("depth 1: {shallow_work} work, depth 256: {deep_work} work");
        assert_eq!(deep_work - shallow_work, 255 * "nested/".len() as u64);
    }

    #[test]
    fn import_specifier_work_is_charged_once_per_declaration() {
        let measure = |aliases, specifier_len| {
            let mut source = String::from("import {");
            for index in 0..aliases {
                write!(source, "Model as M{index},").unwrap();
            }
            writeln!(source, "}} from '{}';", "#".repeat(specifier_len)).unwrap();
            for index in 0..aliases {
                writeln!(
                    source,
                    "function f{index}(item: M{index}) {{ item.value = 1 }}"
                )
                .unwrap();
            }
            let (hits, work) = crate::engine::run_with_work(
                &[RULE],
                &Config::default(),
                [("app.ts", source.as_bytes())],
            );
            assert!(hits.is_empty());
            work
        };
        let long = 1 << 20;
        let small_short = measure(256, 1);
        let large_short = measure(4096, 1);
        let small_long = measure(256, long);
        let large_long = measure(4096, long);
        eprintln!(
            "work (256 short, 4096 short, 256 long, 4096 long): {small_short}, {large_short}, {small_long}, {large_long}"
        );
        assert_eq!(
            (small_long - small_short, large_long - large_short),
            (long as u64 - 1, long as u64 - 1),
        );
        assert!(large_long - long as u64 <= 16 * (small_long - long as u64));
    }
}
