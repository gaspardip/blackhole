use super::values::{
    Imported, Origin, Path, call_expr, declaration, import_of, is_written, known_names,
    origin_path, receiver, resolve,
};
use crate::engine::{TsCtx, parse_module, source_type};
use crate::packs::boundary::{TS_ALIASES, TS_EXTENSIONS, relative, unresolved};
use oxc::ast::{
    AstKind,
    ast::{Declaration, Expression, ModuleExportName, Statement, VariableDeclarator},
};
use oxc::span::GetSpan;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    io,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

type Read<'a> = dyn Fn(&str) -> io::Result<Option<Vec<u8>>> + Sync + 'a;
type File = (Arc<str>, Arc<Exports>);
type Question = (Arc<str>, String);
type Answer = Option<(Arc<str>, Named)>;

#[derive(Clone)]
struct Named {
    origin: Origin,
    parts: Vec<String>,
}

impl Named {
    fn new(origin: Origin, parts: &[&str]) -> Self {
        let parts = parts.iter().map(|&part| part.to_owned()).collect();
        Self { origin, parts }
    }

    fn import(source: &str, name: &str) -> Self {
        Self::new(Origin::Module, &[source, name])
    }
}

// An export whose value the file does not show is `None`, which ends the search for its name.
#[derive(Default)]
struct Exports {
    names: HashMap<String, Option<Named>>,
    stars: Vec<String>,
}

/// What the files of one tree export, each read once.
#[derive(Default)]
pub(crate) struct Modules {
    files: Mutex<HashMap<String, Option<File>>>,
    answers: Mutex<HashMap<Question, Answer>>,
    failure: Mutex<Option<io::Error>>,
}

impl Modules {
    /// The first file that could not be read, once.
    pub(crate) fn failure(&self) -> io::Result<()> {
        locked(&self.failure).take().map_or(Ok(()), Err)
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Copy)]
pub(crate) struct Project<'a> {
    pub(crate) modules: &'a Modules,
    pub(crate) read: &'a Read<'a>,
}

impl Project<'_> {
    /// Where a name comes from that `ctx` takes from another file of the project.
    pub(super) fn origin<'a>(&self, ctx: &TsCtx<'a>, path: &Path<'_>) -> Option<Path<'a>> {
        relative(path.1.first()?).then_some(())?;
        let mut named = Named::new(path.0, &path.1);
        let mut from = Arc::from(ctx.path);
        let mut asked = HashSet::new();
        while relative(named.parts.first()?) {
            let [source, name, members @ ..] = named.parts.as_slice() else {
                return None;
            };
            let file = self.find(ctx, &from, source, named.origin == Origin::Required)?;
            // Files that only take the name from each other form a circle.
            let question = (Arc::clone(&file.0), name.clone());
            asked.insert(question.clone()).then_some(())?;
            let (at, mut answer) = self.handed(ctx, file, question)?;
            answer.parts.extend_from_slice(members);
            (from, named) = (at, answer);
        }
        let parts = named.parts.iter().map(|part| ctx.arena.alloc_str(part));
        Some(known_names(named.origin, parts.collect()))
    }

    /// What `file` exports under a name, and the file that says so: itself or one its stars reach.
    fn handed(&self, ctx: &TsCtx<'_>, file: File, question: Question) -> Answer {
        if let Some(known) = locked(&self.modules.answers).get(&question) {
            return known.clone();
        }
        let name = &question.1;
        let mut pending = vec![file];
        let mut seen = HashSet::new();
        let mut packages = BTreeSet::new();
        let mut answer = None;
        while let Some((path, exports)) = pending.pop() {
            ctx.record_work(1);
            if !seen.insert(Arc::clone(&path)) {
                continue;
            }
            if let Some(value) = exports.names.get(name) {
                answer = Some((path, value.clone()));
                break;
            }
            for star in exports.stars.iter().filter(|_| name != "default") {
                if relative(star) {
                    pending.extend(self.find(ctx, &path, star, false));
                } else {
                    packages.insert(star.clone());
                }
            }
        }
        let answer = match (answer, packages.pop_first()) {
            (Some((path, value)), _) => value.map(|value| (path, value)),
            (None, Some(package)) if packages.is_empty() => {
                Some((Arc::clone(&question.0), Named::import(&package, name)))
            }
            _ => None,
        };
        locked(&self.modules.answers).insert(question, answer.clone());
        answer
    }

    fn find(&self, ctx: &TsCtx<'_>, from: &str, specifier: &str, required: bool) -> Option<File> {
        let typescript = source_type(from)?.is_typescript();
        candidates(from, typescript, specifier, required).find_map(|path| self.file(ctx, path))
    }

    fn file(&self, ctx: &TsCtx<'_>, path: String) -> Option<File> {
        ctx.record_string_work(path.len());
        if let Some(known) = locked(&self.modules.files).get(&path) {
            return known.clone();
        }
        let bytes = (self.read)(&path).unwrap_or_else(|error| {
            locked(&self.modules.failure).get_or_insert(error);
            None
        });
        let file = bytes.map(|bytes| {
            // A file that does not parse has its own finding.
            let read =
                source_type(&path).and_then(|kind| parse_module(&path, &bytes, kind, exports).ok());
            let (exports, work) = read.unwrap_or_default();
            ctx.record_work(bytes.len());
            ctx.record_work(work);
            (Arc::from(path.as_str()), Arc::new(exports))
        });
        locked(&self.modules.files).insert(path, file.clone());
        file
    }
}

/// Vite's default `resolve.extensions`, which Vitest applies to JavaScript tests.
const VITE_EXTENSIONS: &[&str] = &[".mjs", ".js", ".mts", ".ts", ".jsx", ".tsx", ".json"];
/// The extensions Node's `require` tries in a JavaScript test, in its order.
const NODE_EXTENSIONS: &[&str] = &[".js", ".json", ".node"];

/// The files that a relative specifier in the file at `path` can name, first choice first.
pub(super) fn candidates(
    path: &str,
    typescript: bool,
    specifier: &str,
    required: bool,
) -> impl Iterator<Item = String> {
    // Only TypeScript reads `./x.js` as `./x.ts`; a JavaScript test resolves the way Vite or Node does.
    let (extensions, alias_table) = match (typescript, required) {
        (true, _) => (TS_EXTENSIONS, TS_ALIASES),
        (false, true) => (NODE_EXTENSIONS, &[][..]),
        (false, false) => (VITE_EXTENSIONS, &[][..]),
    };
    let target = unresolved(path, specifier).to_string();
    // Bundlers add the extension or `/index`.
    let aliased = alias_table.iter().find_map(|(ext, readings)| {
        let stem = target.strip_suffix(ext)?;
        Some(
            readings
                .iter()
                .map(|r| format!("{stem}{r}"))
                .collect::<Vec<_>>(),
        )
    });
    // The folder may be the root of the repository.
    let index = if target.is_empty() { "index" } else { "/index" };
    let extended = ["", index].into_iter().flat_map(move |index| {
        let target = target.clone();
        let bare = index.is_empty().then(|| target.clone());
        let extended = extensions
            .iter()
            .map(move |e| format!("{target}{index}{e}"));
        bare.into_iter().chain(extended)
    });
    aliased.into_iter().flatten().chain(extended)
}

fn exports(ctx: &TsCtx<'_>) -> Exports {
    let mut found = Exports::default();
    let mut add = |name: &str, value| found.names.insert(name.to_owned(), value);
    for statement in &ctx.program.body {
        match statement {
            Statement::ExportAllDeclaration(all) if !all.export_kind.is_type() => {
                let source = all.source.value.as_str().unwrap_or_default();
                if let Some(name) = &all.exported {
                    add(&name.name(), Some(Named::new(Origin::Module, &[source])));
                } else {
                    found.stars.push(source.to_owned());
                }
            }
            Statement::ExportFromDeclaration(from) => {
                let source = from.source.value.as_str().unwrap_or_default();
                for name in &from.specifiers {
                    let value = Named::import(source, &name.local.name());
                    add(&name.exported.name(), Some(value));
                }
            }
            Statement::ExportNamedDeclaration(list) => {
                for name in &list.specifiers {
                    add(&name.exported.name(), binding(ctx, &name.local));
                }
            }
            Statement::ExportDefaultDeclaration(default) => {
                let value = default.declaration.as_expression();
                add("default", value.and_then(|value| made_from(ctx, value)));
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(list) => {
                    for variable in &list.declarations {
                        for id in variable.id.get_binding_identifiers() {
                            add(&id.name, initial(ctx, variable));
                        }
                    }
                }
                other => {
                    if let Some(id) = other.id() {
                        add(&id.name, None);
                    }
                }
            },
            _ => {}
        }
    }
    found
}

fn binding<'a>(ctx: &TsCtx<'a>, local: &'a ModuleExportName<'a>) -> Option<Named> {
    let ModuleExportName::IdentifierReference(id) = local else {
        return None;
    };
    if let Some((source, imported)) = import_of(ctx, id) {
        return Some(match imported {
            Imported::Named(name) => Named::import(source, name),
            Imported::Default => Named::import(source, "default"),
            Imported::Namespace => Named::new(Origin::Module, &[source]),
        });
    }
    match declaration(ctx, id)? {
        AstKind::VariableDeclarator(variable) => initial(ctx, variable),
        _ => None,
    }
}

fn initial<'a>(ctx: &TsCtx<'a>, variable: &'a VariableDeclarator<'a>) -> Option<Named> {
    let symbol = variable.id.get_binding_identifier()?.symbol_id.get()?;
    let value = variable
        .init
        .as_ref()
        .filter(|_| !is_written(ctx, symbol))?;
    made_from(ctx, value)
}

// `base.extend({...})` and `expect.configure({...})` are what they extend, with more in them.
fn made_from<'a>(ctx: &TsCtx<'a>, mut expr: &'a Expression<'a>) -> Option<Named> {
    let mut members = Vec::new();
    let mut seen = HashSet::new();
    loop {
        expr = resolve(ctx, expr);
        if !seen.insert(expr.span()) {
            return None;
        }
        let made = call_expr(expr).and_then(|call| receiver(ctx, &call.callee));
        if let Some((base, "extend" | "configure")) = made {
            expr = base;
        } else if let Some((object, key)) = receiver(ctx, expr) {
            members.push(key);
            expr = object;
        } else {
            break;
        }
    }
    let (origin, mut parts) = origin_path(ctx, expr)?;
    parts.extend(members.into_iter().rev());
    Some(Named::new(origin, &parts))
}
