use crate::{
    config::{Config, ImportPolicy},
    git::{Batch, Tree},
    packs::{
        boundary::{Boundary, ExportSource, Import, Reader, RepositoryPaths},
        ts::handed_on::{Modules, Project},
    },
    verdict::Change,
};
use globset::GlobSet;
use oxc::{
    allocator::Allocator,
    ast::ast::{Comment, Program},
    diagnostics::{LabeledSpan, OxcDiagnostic},
    parser::{ParseOptions, Parser},
    semantic::{AstNode, Semantic, SemanticBuilder},
    span::SourceType,
    syntax::{line_terminator::is_line_terminator, node::NodeId, symbol::SymbolFlags},
};
use std::{
    cell::{Cell, OnceCell},
    collections::{BTreeMap, BTreeSet},
    io,
    num::NonZeroUsize,
    path::Path,
    sync::{Arc, Mutex, OnceLock},
};

pub enum Family {
    Judge,
    Tests,
    Types,
    Narration,
    Slop,
    Structure,
    Boundary,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Gate {
    Blocking,
    Advisory,
}

pub struct Rule {
    pub id: &'static str,
    pub family: Family,
    pub gate: Gate,
    pub provenance: &'static str,
    pub fix: &'static str,
    pub run: Run,
}

pub enum Run {
    File(fn(&FileCtx<'_>, &mut Findings)),
    Ts(fn(&TsCtx<'_>, &mut Findings)),
    TsConservative(fn(&TsCtx<'_>, &mut Findings)),
    Repo(fn(&TsCtx<'_>, &RepoCtx<'_, '_>, &mut Findings)),
    Structure(fn(&StructureCtx<'_>, &mut Vec<String>)),
    Diff(fn(&mut DiffCtx<'_>, &mut DiffFindings) -> io::Result<()>),
    Lines(fn(&str, &str, usize, &mut Findings)),
    ParseError,
}

impl Run {
    pub(crate) const fn can_allow(&self) -> bool {
        !matches!(self, Self::ParseError | Self::Diff(_))
    }
}

pub struct DiffCtx<'a> {
    pub(crate) base: &'a Tree,
    pub(crate) head: &'a Tree,
    pub(crate) changes: &'a [Change],
    pub(crate) renames: &'a BTreeMap<&'a str, &'a str>,
    pub(crate) base_excludes: &'a GlobSet,
    pub(crate) head_excludes: &'a GlobSet,
    pub(crate) approved: bool,
    pub(crate) batch: &'a mut Batch,
}

#[derive(Default)]
pub struct DiffFindings {
    pub(crate) removals: Vec<Finding>,
    pub(crate) diagnostics: Vec<Finding>,
}

#[derive(Clone, Copy, Default)]
pub struct Settings {
    pub(crate) max_lines: Option<NonZeroUsize>,
}

pub struct FileCtx<'a> {
    pub path: &'a str,
    pub text: &'a str,
    pub comments: Option<&'a [Comment]>,
}

pub struct StructureCtx<'a> {
    pub(crate) path: &'a str,
    pub(crate) bytes: &'a [u8],
    packages: &'a BTreeSet<&'a Path>,
    work: Cell<u64>,
}

impl StructureCtx<'_> {
    pub(crate) fn record_work(&self, steps: usize) {
        self.work.set(self.work.get().saturating_add(steps as u64));
    }

    pub(crate) fn is_package(&self, dir: &Path) -> bool {
        self.packages.contains(dir)
    }
}

pub(crate) fn package_dir(path: &str) -> Option<&Path> {
    let path = Path::new(path);
    path.parent()
        .filter(|_| path.file_name().is_some_and(|name| name == "package.json"))
}

#[cfg(feature = "development-rules")]
use crate::packs::{boundary::TypeFileId, ts::no_foreign_field_access::ClassSource};

#[cfg(feature = "development-rules")]
type TypeDependencies = Mutex<std::collections::HashMap<TypeFileId, Option<Arc<Dependency>>>>;

pub struct RepoCtx<'a, 'source> {
    pub(crate) boundary: Boundary<'a, 'source>,
    modules: Modules,
    dependencies: Mutex<BTreeMap<Arc<str>, Arc<Dependency>>>,
    #[cfg(feature = "development-rules")]
    type_dependencies: TypeDependencies,
}

impl<'a, 'source> RepoCtx<'a, 'source> {
    pub(crate) fn new(
        paths: io::Result<RepositoryPaths>,
        reader: &'a Reader<'source>,
        policy: ImportPolicy<'a>,
    ) -> Self {
        Self {
            boundary: Boundary::new(paths, reader, policy),
            modules: Modules::default(),
            dependencies: Mutex::default(),
            #[cfg(feature = "development-rules")]
            type_dependencies: Mutex::default(),
        }
    }

    #[cfg(feature = "development-rules")]
    pub(crate) fn type_dependency(
        &self,
        id: TypeFileId,
        ts: &TsCtx<'_>,
    ) -> Result<Option<Arc<Dependency>>, String> {
        let mut cached = self
            .type_dependencies
            .lock()
            .map_err(|_| "type dependency cache lock poisoned")?;
        if let Some(dependency) = cached.get(&id) {
            return Ok(dependency.clone());
        }
        let path = self.boundary.type_file_path(id)?;
        ts.record_string_work(path.len());
        let dependency = self.dependency(&path)?;
        cached.insert(id, dependency.clone());
        Ok(dependency)
    }

    pub(crate) fn dependency(&self, path: &str) -> Result<Option<Arc<Dependency>>, String> {
        let Some(kind) = source_type(path) else {
            return Ok(None);
        };
        let mut cached = self
            .dependencies
            .lock()
            .map_err(|_| "re-export cache lock poisoned")?;
        if let Some(source) = cached.get(path) {
            return Ok(Some(Arc::clone(source)));
        }
        let path: Arc<str> = Arc::from(path);
        let source = Arc::new(Dependency {
            path: Arc::clone(&path),
            kind,
            summary: OnceLock::new(),
        });
        cached.insert(path, Arc::clone(&source));
        Ok(Some(source))
    }
}

pub(crate) struct ModuleSource {
    pub path: Arc<str>,
    pub has_module_syntax: bool,
    pub javascript: bool,
}

impl ModuleSource {
    pub(crate) fn new(path: Arc<str>, ts: &TsCtx<'_>) -> Self {
        Self {
            path,
            has_module_syntax: ts.has_module_syntax,
            javascript: ts.program.source_type.is_javascript(),
        }
    }
}

pub(crate) struct Dependency {
    path: Arc<str>,
    kind: SourceType,
    summary: OnceLock<Result<DependencySummary, Arc<str>>>,
}

struct DependencySummary {
    exports: ExportSource,
    #[cfg(feature = "development-rules")]
    classes: Arc<ClassSource>,
}

impl Dependency {
    pub(crate) fn exports(
        &self,
        repo: &RepoCtx<'_, '_>,
        parent: &TsCtx<'_>,
    ) -> Result<&ExportSource, Arc<str>> {
        Ok(&self.summary(repo, parent)?.exports)
    }

    #[cfg(feature = "development-rules")]
    pub(crate) fn classes(
        &self,
        repo: &RepoCtx<'_, '_>,
        parent: &TsCtx<'_>,
    ) -> Result<&Arc<ClassSource>, Arc<str>> {
        Ok(&self.summary(repo, parent)?.classes)
    }

    fn summary(
        &self,
        repo: &RepoCtx<'_, '_>,
        parent: &TsCtx<'_>,
    ) -> Result<&DependencySummary, Arc<str>> {
        self.summary
            .get_or_init(|| {
                let bytes = repo.boundary.read_dependency(&self.path)?;
                parse_dependency(parent, &self.path, &bytes, self.kind, |ts| {
                    let module = Arc::new(ModuleSource::new(Arc::clone(&self.path), ts));
                    DependencySummary {
                        exports: ExportSource::new(ts, module),
                        #[cfg(feature = "development-rules")]
                        classes: Arc::new(ClassSource::new(ts, Arc::clone(&self.path))),
                    }
                })
                .map_err(Arc::from)
            })
            .as_ref()
            .map_err(Clone::clone)
    }
}

pub struct TsCtx<'a> {
    work: Cell<u64>,
    pub(crate) imports: OnceCell<Vec<Import>>,
    pub(crate) arena: &'a Allocator,
    pub(crate) resolution: crate::packs::ts::values::Resolution<'a>,
    pub(crate) project: Option<Project<'a>>,
    pub path: &'a str,
    pub text: &'a str,
    pub(crate) has_module_syntax: bool,
    pub program: &'a Program<'a>,
    pub semantic: Semantic<'a>,
    pub comments: &'a [Comment],
}

impl<'a> TsCtx<'a> {
    pub(crate) fn record_work(&self, steps: usize) {
        self.work.set(self.work.get().saturating_add(steps as u64));
    }

    pub(crate) fn work_budget(&self) -> impl Fn() -> Result<(), String> + '_ {
        let remaining = Cell::new(
            self.semantic
                .nodes()
                .len()
                .saturating_mul(40)
                .saturating_add(1024),
        );
        move || {
            let next = remaining
                .get()
                .checked_sub(1)
                .ok_or_else(|| "package manifest resolution exceeded the work budget".to_owned())?;
            remaining.set(next);
            self.record_work(1);
            Ok(())
        }
    }

    pub(crate) fn record_string_work(&self, bytes: usize) {
        self.record_work(bytes.max(1));
    }

    pub(crate) fn take_work(&self, steps: usize) -> bool {
        self.record_work(steps);
        self.resolution.take_work(steps)
    }

    pub(crate) fn take_string_work(&self, bytes: usize) -> bool {
        self.record_string_work(bytes);
        self.resolution.take_work(bytes.max(1))
    }

    pub(crate) fn counted<I: Iterator>(
        &self,
        items: I,
    ) -> std::iter::Inspect<I, impl FnMut(&I::Item)> {
        items.inspect(|_| self.record_work(1))
    }

    pub(crate) fn nodes(&self) -> impl Iterator<Item = &AstNode<'a>> {
        self.counted(self.semantic.nodes().iter())
    }

    pub(crate) fn nodes_with_ids(&self) -> impl Iterator<Item = (NodeId, &AstNode<'a>)> {
        self.nodes().map(|node| (node.id(), node))
    }

    pub(crate) fn ancestors(&self, id: NodeId) -> impl Iterator<Item = &AstNode<'a>> {
        self.counted(self.semantic.nodes().ancestors(id))
    }

    pub(crate) fn bounded_ancestors(&self, id: NodeId) -> impl Iterator<Item = &AstNode<'a>> {
        self.ancestors(id)
            .take_while(|_| self.resolution.take_work(1))
    }

    pub(crate) fn bounded_nodes(&self) -> impl Iterator<Item = &AstNode<'a>> {
        self.semantic
            .nodes()
            .iter()
            .take_while(|_| self.take_work(1))
    }
}

#[derive(Default)]
pub struct Findings {
    hits: Vec<(usize, Option<String>, Option<Elsewhere>)>,
    #[cfg(feature = "development-rules")]
    failure: Option<io::Error>,
}

impl Findings {
    pub fn report(&mut self, offset: usize, note: Option<&str>) {
        self.hits.push((offset, note.map(str::to_owned), None));
    }

    pub(crate) fn count(&self) -> usize {
        self.hits.len()
    }

    #[cfg(feature = "development-rules")]
    /// A repository rule's finding at `offset` of another file's parsed text.
    pub(crate) fn report_in(
        &mut self,
        path: String,
        bytes: Vec<u8>,
        offset: usize,
        note: Option<&str>,
    ) {
        self.hits.push((
            offset,
            note.map(str::to_owned),
            Some(Elsewhere { path, bytes }),
        ));
    }

    #[cfg(feature = "development-rules")]
    /// The rule could not judge this file; the scan stops with this error.
    pub(crate) fn fail(&mut self, error: io::Error) {
        self.failure.get_or_insert(error);
    }
}

#[cfg(not(feature = "development-rules"))]
type Elsewhere = std::convert::Infallible;

#[cfg(feature = "development-rules")]
struct Elsewhere {
    path: String,
    bytes: Vec<u8>,
}

pub struct Finding {
    pub rule: &'static str,
    pub gate: Gate,
    pub path: String,
    pub line: usize,
    pub col: usize,
    pub note: Option<String>,
}

impl Finding {
    pub(crate) fn sort_key(&self) -> (&str, usize, usize, &str) {
        (&self.path, self.line, self.col, self.rule)
    }
}

pub(crate) const UNPARSEABLE: Rule = Rule {
    id: "core/unparseable",
    family: Family::Judge,
    gate: Gate::Blocking,
    provenance: "A syntax error would hide the file from parsed rules.",
    fix: "Make the file parse. The judge must be able to read it.",
    run: Run::ParseError,
};

#[must_use]
pub fn registry() -> &'static [Rule] {
    &[
        crate::packs::boundary::BANNED,
        crate::packs::boundary::SIZE,
        crate::packs::boundary::FOLDER,
        #[cfg(feature = "development-rules")]
        crate::packs::boundary::CYCLES,
        crate::packs::core::no_suppression::RULE,
        UNPARSEABLE,
        #[cfg(test)]
        crate::advisory_tests::RULE,
        crate::packs::ts::no_assertionless_tests::RULE,
        crate::packs::ts::no_chained_type_assertions::RULE,
        crate::packs::ts::no_comments::RULE,
        crate::packs::ts::no_conditional_empty_object_spread::RULE,
        crate::packs::ts::no_explicit_any::RULE,
        crate::packs::ts::no_explicit_return_types::RULE,
        crate::packs::ts::no_fixed_sleep::RULE,
        crate::packs::ts::no_flake_masking::RULE,
        #[cfg(feature = "development-rules")]
        crate::packs::ts::no_foreign_field_access::RULE,
        crate::packs::ts::no_known_value_widening::RULE,
        crate::packs::ts::no_non_null_assertion::RULE,
        crate::packs::ts::no_object_parameters::RULE,
        crate::packs::ts::no_reduce_accumulator_copy::RULE,
        crate::packs::ts::no_reflect_apply::RULE,
        crate::packs::ts::no_reflect_get::RULE,
        crate::packs::ts::no_runtime_typeof::RULE,
        crate::packs::ts::no_shape_in_symbol_names::RULE,
        crate::packs::ts::no_skipped_tests::RULE,
        crate::packs::ts::no_test_aware_code::RULE,
        crate::packs::ts::no_test_doubles::RULE,
        crate::packs::ts::no_test_removal::RULE,
        crate::packs::ts::no_unknown_parameters::RULE,
        crate::packs::ts::no_unknown_returns::RULE,
        crate::packs::ts::no_unknown_type_aliases::RULE,
        crate::packs::ts::no_unsafe_dictionary_type::RULE,
        crate::packs::ts::no_unsignaled_poll::RULE,
        crate::packs::ts::no_widen_then_assert::RULE,
        crate::packs::ts::package_exports::RULE,
        crate::packs::ts::strict_msw::RULE,
        crate::packs::ts::test_file_names::RULE,
    ]
}

// Bytes left over after the last whole unit are one more malformed unit.
fn decode_units(units: impl Iterator<Item = Option<char>>, tail: &[u8]) -> (String, Option<usize>) {
    let mut text = String::new();
    let mut malformed = None;
    for unit in units.chain((!tail.is_empty()).then_some(None)) {
        let ch = unit.unwrap_or_else(|| {
            malformed.get_or_insert(text.len());
            char::REPLACEMENT_CHARACTER
        });
        text.push(ch);
    }
    (text, malformed)
}

// A UTF-32LE mark starts with the UTF-16LE mark.
fn decode(bytes: &[u8]) -> (String, Option<usize>) {
    let wide = |unit: fn([u8; 2]) -> u16| {
        let (pairs, tail) = bytes[2..].as_chunks();
        let chars = char::decode_utf16(pairs.iter().copied().map(unit)).map(Result::ok);
        decode_units(chars, tail)
    };
    let utf32 = |unit: fn([u8; 4]) -> u32| {
        let (units, tail) = bytes[4..].as_chunks();
        decode_units(units.iter().copied().map(unit).map(char::from_u32), tail)
    };
    match bytes {
        [0xff, 0xfe, 0, 0, ..] => utf32(u32::from_le_bytes),
        [0, 0, 0xfe, 0xff, ..] => utf32(u32::from_be_bytes),
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => (text.to_owned(), None),
            Err(e) => (
                String::from_utf8_lossy(bytes).into_owned(),
                Some(e.valid_up_to()),
            ),
        },
    }
}

pub(crate) fn can_allow(rules: &[Rule], id: &str) -> bool {
    rules.iter().any(|r| r.id == id && r.run.can_allow())
}

fn diagnostic(error: &OxcDiagnostic) -> (usize, String) {
    // Without a primary span, the later token triggers the error and earlier tokens supply context.
    let at = error
        .labels
        .iter()
        .find(|label| label.primary())
        .or_else(|| error.labels.iter().max_by_key(|label| label.offset()))
        .map_or(0, LabeledSpan::offset);
    (at as usize, error.message.to_string())
}

// A type alias declared twice is a type checker error (TS2300): the file parses and its JavaScript runs.
fn semantic_error<'e>(
    semantic: &Semantic<'_>,
    errors: &'e [OxcDiagnostic],
) -> Option<&'e OxcDiagnostic> {
    if errors.is_empty() {
        return None;
    }
    let scoping = semantic.scoping();
    // Each later alias declaration, keyed by where it starts, to where the first one starts.
    let mut redeclared = BTreeMap::new();
    for id in scoping.symbol_ids() {
        let declarations = scoping.symbol_redeclarations(id);
        if declarations
            .iter()
            .all(|d| d.flags.difference(SymbolFlags::Ambient) == SymbolFlags::TypeAlias)
        {
            let first = scoping.symbol_span(id).start;
            redeclared.extend(declarations.iter().map(|d| (d.span.start, first)));
        }
    }
    // Oxc's redeclaration diagnostic labels the first declaration, then the later one.
    errors.iter().find(|error| {
        !matches!(error.labels.as_slice(), [first, later]
            if later.offset() != first.offset()
                && redeclared.get(&later.offset()) == Some(&first.offset()))
    })
}

fn parse<'a>(
    arena: &'a Allocator,
    path: &'a str,
    text: &'a str,
    kind: SourceType,
) -> Result<TsCtx<'a>, (usize, String)> {
    let parsed = Parser::new(arena, text, kind)
        .with_options(ParseOptions {
            parse_regular_expression: true,
            ..ParseOptions::default()
        })
        .parse();
    if let Some(error) = parsed.diagnostics.first() {
        // TS1490 means the lexer encountered a standalone replacement character, but carries no span.
        if error.labels.is_empty()
            && error.code.scope.as_deref() == Some("TS")
            && error.code.number.as_deref() == Some("1490")
            && let Some(at) = text.find(char::REPLACEMENT_CHARACTER)
            && text.rfind(char::REPLACEMENT_CHARACTER) == Some(at)
        {
            return Err((at, error.message.to_string()));
        }
        return Err(diagnostic(error));
    }
    if parsed.fatal_error {
        return Err((0, "Parser failed".to_owned()));
    }
    let program: &Program = arena.alloc(parsed.program);
    let built = SemanticBuilder::new()
        .with_build_nodes(true)
        .with_check_syntax_error(true)
        .build(program);
    if let Some(error) = semantic_error(&built.semantic, &built.diagnostics) {
        return Err(diagnostic(error));
    }
    Ok(TsCtx {
        work: Cell::new(0),
        imports: OnceCell::new(),
        arena,
        resolution: crate::packs::ts::values::Resolution::default(),
        project: None,
        has_module_syntax: parsed.module_record.has_module_syntax,
        path,
        text,
        program,
        semantic: built.semantic,
        comments: &program.comments,
    })
}

pub(crate) fn parse_dependency<T>(
    parent: &TsCtx<'_>,
    path: &str,
    bytes: &[u8],
    kind: SourceType,
    inspect: impl FnOnce(&TsCtx<'_>) -> T,
) -> Result<T, String> {
    parent.record_work(bytes.len());
    let (result, work) = parse_module(path, bytes, kind, inspect)?;
    parent.take_work(work);
    Ok(result)
}

/// Returns what `inspect` reads from a file and the work that took.
pub(crate) fn parse_module<T>(
    path: &str,
    bytes: &[u8],
    kind: SourceType,
    inspect: impl FnOnce(&TsCtx<'_>) -> T,
) -> Result<(T, usize), String> {
    let source = Source::new(bytes);
    let arena = Allocator::default();
    let ts = source
        .encoding()
        .and_then(|()| parse(&arena, path, source.text(), kind))
        .map_err(|(_, note)| format!("{path}: {note}"))?;
    let result = inspect(&ts);
    Ok((result, usize::try_from(ts.work.get()).unwrap_or(usize::MAX)))
}

pub(crate) fn source_type(path: &str) -> Option<SourceType> {
    let name = path.rsplit('/').next()?.to_ascii_lowercase();
    let kind = SourceType::from_path(&name)
        .ok()
        .or_else(|| SourceType::from_extension(name.strip_prefix('.')?).ok())?;
    // The TypeScript compiler reads JSX in every JavaScript file, whatever its extension.
    Some(kind.with_jsx(kind.is_jsx() || kind.is_javascript()))
}

type Hit<'a> = (usize, &'a Rule, Option<String>, Option<Elsewhere>);

fn collect<'r>(
    rules: &'r [Rule],
    path: &str,
    source: &Source,
    settings: Settings,
    repository: Option<&RepoCtx<'_, '_>>,
    parsed: Result<Option<&mut TsCtx<'_>>, &(usize, String)>,
) -> io::Result<Vec<Hit<'r>>> {
    let error = parsed.as_ref().err().copied();
    let mut ts = parsed.ok().flatten();
    let ctx = FileCtx {
        path,
        text: source.text(),
        comments: ts.as_deref().map(|ts| ts.comments),
    };
    rules.iter().try_fold(Vec::new(), |mut hits, rule| {
        let mut findings = Findings::default();
        match rule.run {
            Run::File(check) => check(&ctx, &mut findings),
            Run::Ts(check) => {
                if let Some(ts) = ts.as_deref() {
                    check(ts, &mut findings);
                }
            }
            Run::TsConservative(check) => {
                if let Some(ts) = ts.as_deref_mut() {
                    let resolution = std::mem::replace(
                        &mut ts.resolution,
                        crate::packs::ts::values::Resolution::conservative(),
                    );
                    check(ts, &mut findings);
                    ts.resolution = resolution;
                }
            }
            Run::Lines(check) => {
                if let Some(limit) = settings.max_lines {
                    check(path, &source.decoded, limit.get(), &mut findings);
                }
            }
            Run::ParseError => {
                if let Some((at, message)) = error {
                    findings.report(*at, Some(message));
                }
            }
            Run::Repo(check) => {
                if let (Some(ts), Some(repository)) = (ts.as_deref(), repository) {
                    check(ts, repository, &mut findings);
                }
            }
            Run::Diff(_) | Run::Structure(_) => (),
        }
        #[cfg(feature = "development-rules")]
        if let Some(error) = findings.failure {
            return Err(error);
        }
        hits.extend(
            findings
                .hits
                .into_iter()
                .map(|(at, note, elsewhere)| (at, rule, note, elsewhere)),
        );
        Ok(hits)
    })
}

pub(crate) fn parser_thread<T: Send>(
    f: impl FnOnce() -> T + Send,
) -> std::io::Result<std::thread::Result<T>> {
    // shortcut: a file nested deeper than this stack aborts the run (red, never green); judge files in a child process when a real repository hits it.
    const STACK_BYTES: usize = 768 * 1024 * 1024;
    std::thread::scope(|scope| {
        Ok(std::thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn_scoped(scope, f)
            .map_err(|e| crate::no_verdict(format!("cannot start parser thread: {e}")))?
            .join())
    })
}

struct Source {
    decoded: String,
    malformed: Option<usize>,
    nul: Option<usize>,
    stripped: Option<String>,
}

impl Source {
    fn new(bytes: &[u8]) -> Self {
        let (decoded, malformed) = decode(bytes);
        let nul = decoded.find('\0');
        let stripped = nul.map(|_| decoded.replace('\0', ""));
        Self {
            decoded,
            malformed,
            nul,
            stripped,
        }
    }

    fn text(&self) -> &str {
        self.stripped.as_deref().unwrap_or(&self.decoded)
    }

    fn encoding(&self) -> Result<(), (usize, String)> {
        if let Some(at) = self.malformed {
            return Err((at, "Malformed source encoding".to_owned()));
        }
        if let Some(at) = self.nul {
            return Err((at, "NUL in source text".to_owned()));
        }
        Ok(())
    }

    fn locate(&self, path: &str, mut hits: Vec<Hit<'_>>, result: &mut Vec<Finding>) {
        #[cfg(feature = "development-rules")]
        hits.retain_mut(|(offset, rule, note, elsewhere)| {
            let Some(Elsewhere { path, bytes }) = elsewhere.take() else {
                return true;
            };
            Source::new(&bytes).locate(&path, vec![(*offset, *rule, note.take(), None)], result);
            false
        });
        hits.sort_by_key(|(offset, _, _, _)| *offset);
        if self.nul.is_some() {
            // Text rules see stripped offsets. Line rules and encoding errors use decoded offsets.
            let mut nuls = self.decoded.match_indices('\0').peekable();
            let mut skipped = 0;
            for (offset, rule, _, _) in &mut hits {
                if !matches!(rule.run, Run::Lines(_) | Run::ParseError) {
                    while nuls.peek().is_some_and(|(at, _)| *at <= *offset + skipped) {
                        nuls.next();
                        skipped += 1;
                    }
                    *offset += skipped;
                }
            }
            hits.sort_by_key(|(offset, _, _, _)| *offset);
        }
        let mut chars = self.decoded.chars().peekable();
        let (mut matched, mut line, mut col) = (0, 1, 1);
        for (offset, rule, note, _) in hits {
            while matched < offset {
                let ch = chars.next().expect("finding offset exceeds decoded text");
                matched += ch.len_utf8();
                if is_line_terminator(ch) && !(ch == '\r' && chars.peek() == Some(&'\n')) {
                    line += 1;
                    col = 1;
                } else {
                    col += 1;
                }
            }
            result.push(Finding {
                rule: rule.id,
                gate: rule.gate,
                path: path.to_owned(),
                line,
                col,
                note,
            });
        }
    }
}

pub(crate) fn test_counts<T: Default>(
    path: &str,
    bytes: &[u8],
    kind: SourceType,
    project: Option<Project<'_>>,
    count: impl FnOnce(&TsCtx<'_>) -> T,
) -> (T, Vec<Finding>) {
    let source = Source::new(bytes);
    let arena = Allocator::default();
    match source
        .encoding()
        .and_then(|()| parse(&arena, path, source.text(), kind))
    {
        Ok(mut ts) => {
            ts.project = project;
            (count(&ts), Vec::new())
        }
        Err((at, note)) => {
            let mut diagnostics = Vec::new();
            source.locate(
                path,
                vec![(at, &UNPARSEABLE, Some(note), None)],
                &mut diagnostics,
            );
            (T::default(), diagnostics)
        }
    }
}

// The outer error is the machine's; this one is the file's and becomes a finding.
type Parsed<'r> = Result<(Vec<Hit<'r>>, u64), (usize, String)>;

fn parsed_hits<'r>(
    rules: &'r [Rule],
    path: &str,
    source: &Source,
    kind: SourceType,
    settings: Settings,
    repository: Option<&RepoCtx<'_, '_>>,
) -> std::io::Result<Parsed<'r>> {
    if let Err(error) = source.encoding() {
        return Ok(Err(error));
    }
    let read = |name: &str| repository.map_or(Ok(None), |repo| repo.boundary.read_listed(name));
    let parsed = parser_thread(|| {
        let arena = Allocator::default();
        let mut ts = parse(&arena, path, source.text(), kind)?;
        ts.project = repository.map(|repo| Project {
            modules: &repo.modules,
            read: &read,
        });
        let hits = collect(rules, path, source, settings, repository, Ok(Some(&mut ts)));
        let hits = hits.and_then(|hits| {
            repository.map_or(Ok(()), |repo| repo.modules.failure())?;
            Ok(hits)
        });
        Ok(hits.map(|hits| (hits, ts.work.get())))
    })?;
    match parsed.unwrap_or_else(|_| Err((0, "Parser panicked".to_owned()))) {
        Ok(hits) => hits.map(Ok),
        Err(error) => Ok(Err(error)),
    }
}

pub(crate) fn sort_findings(result: &mut [Finding]) {
    result.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
}

pub(crate) struct Scanner<'a, 'source> {
    rules: &'a [Rule],
    settings: Settings,
    repository: Option<RepoCtx<'a, 'source>>,
}

impl Scanner<'_, '_> {
    pub(crate) fn file(
        &self,
        path: &str,
        bytes: &[u8],
        packages: &BTreeSet<&Path>,
        result: &mut Vec<Finding>,
    ) -> std::io::Result<u64> {
        let ctx = StructureCtx {
            path,
            bytes,
            packages,
            work: Cell::new(0),
        };
        for rule in self.rules {
            if let Run::Structure(check) = rule.run {
                let mut notes = Vec::new();
                ctx.record_work(1);
                check(&ctx, &mut notes);
                result.extend(notes.into_iter().map(|note| Finding {
                    rule: rule.id,
                    gate: rule.gate,
                    path: path.to_owned(),
                    line: 1,
                    col: 1,
                    note: Some(note),
                }));
            }
        }
        let parsed_work = run_file(
            self.rules,
            path,
            bytes,
            self.settings,
            self.repository.as_ref(),
            result,
        )?;
        Ok(parsed_work.saturating_add(ctx.work.get()))
    }

    fn unparseable(&self, path: &str, bytes: &[u8], message: String, result: &mut Vec<Finding>) {
        let source = Source::new(bytes);
        let error = (0, message);
        let hits = collect(
            self.rules,
            path,
            &source,
            self.settings,
            self.repository.as_ref(),
            Err(&error),
        )
        .expect("repository rules need a parsed file");
        source.locate(path, hits, result);
    }
}

pub(crate) fn scan<'source, S, T>(
    rules: &[Rule],
    settings: Settings,
    policy: ImportPolicy<'_>,
    prepare: impl FnOnce(bool) -> (Option<io::Result<RepositoryPaths>>, Reader<'source>, S),
    check: impl FnOnce(Scanner<'_, 'source>, &Reader<'source>, S) -> T,
) -> T {
    let enabled = rules
        .iter()
        .any(|rule| matches!(rule.run, Run::Repo(_) | Run::Ts(_) | Run::TsConservative(_)));
    let (paths, reader, state) = prepare(enabled);
    let repository = paths.map(|paths| RepoCtx::new(paths, &reader, policy));
    check(
        Scanner {
            rules,
            settings,
            repository,
        },
        &reader,
        state,
    )
}

/// # Panics
/// Panics if a rule reports an offset past the end of its input.
pub fn run<'a>(
    rules: &[Rule],
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Vec<Finding> {
    run_with_work(rules, &Config::default(), files).0
}

/// Applies configured rules to files already selected by the caller.
///
/// # Panics
/// Panics if a rule reports an offset past the end of its input.
pub fn run_configured<'a>(
    rules: &[Rule],
    settings: Settings,
    bans: &[String],
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Vec<Finding> {
    run_with_work(rules, &Config::for_banned_imports(settings, bans), files).0
}

/// Runs configured rules and returns findings and counted work across the supplied files.
///
/// # Panics
/// Panics if a rule reports an offset past the end of its input.
#[must_use]
pub fn run_with_work<'a>(
    rules: &[Rule],
    config: &Config,
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> (Vec<Finding>, u64) {
    let mut findings = Vec::new();
    let structural = rules
        .iter()
        .any(|rule| matches!(rule.run, Run::Structure(_)));
    scan(
        rules,
        config.engine_settings(),
        config.import_policy(),
        |enabled| {
            let mut pending = files.into_iter();
            let mut inventory = Vec::new();
            if enabled || structural {
                inventory.extend(pending.by_ref());
            }
            let (paths, by_name) = if enabled {
                let by_name: BTreeMap<_, _> = inventory.iter().copied().collect();
                let paths = RepositoryPaths {
                    files: by_name
                        .keys()
                        .map(|name| Path::new("/").join(name))
                        .collect(),
                    ..RepositoryPaths::default()
                };
                (Some(Ok(paths)), by_name)
            } else {
                (None, BTreeMap::new())
            };
            (
                paths,
                Reader::new(move |name| Ok(by_name.get(name).map(|bytes| bytes.to_vec()))),
                (inventory, pending),
            )
        },
        |scanner, _, (inventory, pending)| {
            let mut work = 0u64;
            let mut packages = BTreeSet::new();
            if structural {
                for (path, _) in &inventory {
                    work = work.saturating_add(1);
                    packages.extend(package_dir(path));
                }
            }
            for (path, bytes) in inventory.into_iter().chain(pending) {
                // A library caller has no verdict to withhold, so a file the machine cannot parse is a finding.
                let counted = scanner
                    .file(path, bytes, &packages, &mut findings)
                    .unwrap_or_else(|error| {
                        scanner.unparseable(path, bytes, error.to_string(), &mut findings);
                        0
                    });
                work = work.saturating_add(counted);
            }
            sort_findings(&mut findings);
            (findings, work)
        },
    )
}

fn run_file(
    rules: &[Rule],
    path: &str,
    bytes: &[u8],
    settings: Settings,
    repository: Option<&RepoCtx<'_, '_>>,
    result: &mut Vec<Finding>,
) -> std::io::Result<u64> {
    let source = Source::new(bytes);
    let (hits, work) = match source_type(path) {
        Some(kind) => match parsed_hits(rules, path, &source, kind, settings, repository)? {
            Ok(parsed) => parsed,
            Err(error) => (
                collect(rules, path, &source, settings, repository, Err(&error))?,
                0,
            ),
        },
        None => (
            collect(rules, path, &source, settings, repository, Ok(None))?,
            0,
        ),
    };
    source.locate(path, hits, result);
    Ok(work)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "development-rules")]
    #[test]
    fn dependency_errors_share_their_message_across_importers() {
        let reader = Reader::new(|_| Ok(Some(b"export class {".to_vec())));
        let config = Config::default();
        let repo = RepoCtx::new(
            Ok(RepositoryPaths {
                files: [Path::new("/broken.ts").to_owned()].into(),
                ..RepositoryPaths::default()
            }),
            &reader,
            config.import_policy(),
        );
        let arena = Allocator::default();
        let kind = SourceType::ts();
        let first = parse(&arena, "first.ts", "", kind).unwrap();
        let second = parse(&arena, "second.ts", "", kind).unwrap();
        let dependency = repo.dependency("broken.ts").unwrap().unwrap();
        let first_error = dependency.classes(&repo, &first).err().unwrap();
        let second_error = dependency.classes(&repo, &second).err().unwrap();
        assert!(first_error.starts_with("broken.ts:"));
        assert_eq!(first_error.as_ptr(), second_error.as_ptr());
    }

    #[test]
    fn an_unlocated_diagnostic_starts_at_zero() {
        assert_eq!(
            diagnostic(&OxcDiagnostic::error("failure")),
            (0, "failure".to_owned())
        );
    }

    #[cfg(feature = "development-rules")]
    #[test]
    fn a_cycle_member_edited_during_the_scan_stops_the_scan() {
        let files: [(&str, &[u8]); 3] = [
            ("a.ts", b"import './c';\nimport './b';\n"),
            ("b.ts", b"import './a';\n"),
            ("c.ts", b""),
        ];
        let mut reads = 0;
        let config = Config::default();
        let result = scan(
            registry(),
            config.engine_settings(),
            config.import_policy(),
            |_| {
                let paths = RepositoryPaths {
                    files: files
                        .iter()
                        .map(|(name, _)| Path::new("/").join(name))
                        .collect(),
                    ..RepositoryPaths::default()
                };
                // The second read of a.ts sees it truncated by a concurrent edit.
                let reader = Reader::new(move |name| {
                    let bytes = files.iter().find(|(n, _)| *n == name).map(|(_, b)| *b);
                    if name == "a.ts" {
                        reads += 1;
                        if reads > 1 {
                            return Ok(Some(Vec::new()));
                        }
                    }
                    Ok(bytes.map(<[u8]>::to_vec))
                });
                (Some(Ok(paths)), reader, ())
            },
            |scanner, _, ()| {
                let mut findings = Vec::new();
                scanner.file("b.ts", files[1].1, &BTreeSet::new(), &mut findings)
            },
        );
        assert!(result.is_err());
    }

    #[cfg(feature = "development-rules")]
    #[test]
    fn the_scanned_file_edited_after_it_was_read_stops_the_scan() {
        let files: [(&str, &[u8]); 2] =
            [("a.ts", b"import './b';\n"), ("b.ts", b"import './a';\n")];
        let config = Config::default();
        let result = scan(
            registry(),
            config.engine_settings(),
            config.import_policy(),
            |_| {
                let paths = RepositoryPaths {
                    files: files
                        .iter()
                        .map(|(name, _)| Path::new("/").join(name))
                        .collect(),
                    ..RepositoryPaths::default()
                };
                // On disk b.ts was emptied after the scanner read the bytes it judges.
                let reader = Reader::new(move |name| {
                    Ok(files
                        .iter()
                        .find(|(n, _)| *n == name)
                        .map(|(n, b)| if *n == "b.ts" { Vec::new() } else { b.to_vec() }))
                });
                (Some(Ok(paths)), reader, ())
            },
            |scanner, _, ()| {
                let mut findings = Vec::new();
                scanner.file("b.ts", files[1].1, &BTreeSet::new(), &mut findings)
            },
        );
        assert!(result.is_err());
    }

    #[cfg(feature = "development-rules")]
    #[test]
    fn a_cycle_member_edited_before_its_own_scan_stops_the_scan() {
        let files: [(&str, &[u8]); 3] = [
            ("0.ts", b"import './a';\n"),
            ("a.ts", b"import './c';\nimport './b';\n"),
            ("b.ts", b"import './a';\n"),
        ];
        let config = Config::default();
        let result = scan(
            registry(),
            config.engine_settings(),
            config.import_policy(),
            |_| {
                let paths = RepositoryPaths {
                    files: files
                        .iter()
                        .map(|(name, _)| Path::new("/").join(name))
                        .collect(),
                    ..RepositoryPaths::default()
                };
                let reader = Reader::new(move |name| {
                    Ok(files
                        .iter()
                        .find(|(n, _)| *n == name)
                        .map(|(_, b)| b.to_vec()))
                });
                (Some(Ok(paths)), reader, ())
            },
            |scanner, _, ()| {
                let mut findings = Vec::new();
                scanner.file("0.ts", files[0].1, &BTreeSet::new(), &mut findings)?;
                // a.ts was truncated after 0.ts's scan read it into the graph.
                scanner.file("a.ts", b"", &BTreeSet::new(), &mut findings)
            },
        );
        assert!(result.is_err());
    }

    #[cfg(feature = "development-rules")]
    #[test]
    fn a_cycle_member_other_than_the_first_edited_before_its_own_scan_stops_the_scan() {
        let files: [(&str, &[u8]); 3] = [
            ("0.ts", b"import './a';\n"),
            ("a.ts", b"import './b';\n"),
            ("b.ts", b"import './a';\n"),
        ];
        let config = Config::default();
        let result = scan(
            registry(),
            config.engine_settings(),
            config.import_policy(),
            |_| {
                let paths = RepositoryPaths {
                    files: files
                        .iter()
                        .map(|(name, _)| Path::new("/").join(name))
                        .collect(),
                    ..RepositoryPaths::default()
                };
                let reader = Reader::new(move |name| {
                    Ok(files
                        .iter()
                        .find(|(n, _)| *n == name)
                        .map(|(_, b)| b.to_vec()))
                });
                (Some(Ok(paths)), reader, ())
            },
            |scanner, _, ()| {
                let mut findings = Vec::new();
                scanner.file("0.ts", files[0].1, &BTreeSet::new(), &mut findings)?;
                // b.ts was emptied after 0.ts's scan read it into the graph.
                scanner.file("b.ts", b"", &BTreeSet::new(), &mut findings)
            },
        );
        assert!(result.is_err());
    }

    #[test]
    fn a_failed_read_of_the_file_a_test_comes_from_stops_the_scan() {
        let config = Config::default();
        let result = scan(
            &[crate::packs::ts::no_skipped_tests::RULE],
            config.engine_settings(),
            config.import_policy(),
            |_| {
                let paths = RepositoryPaths {
                    files: ["/cart.fixture.ts", "/cart.spec.ts"].map(Into::into).into(),
                    ..RepositoryPaths::default()
                };
                let reader = Reader::new(|_| Err(crate::no_verdict("read interrupted")));
                (Some(Ok(paths)), reader, ())
            },
            |scanner, _, ()| {
                let text = b"import {test} from './cart.fixture';\ntest.skip('adds', check);\n";
                scanner.file("cart.spec.ts", text, &BTreeSet::new(), &mut Vec::new())
            },
        );
        let Err(error) = result else {
            panic!("the scan stops");
        };
        assert!(
            matches!(crate::fault(&error), crate::Fault::NoVerdict),
            "{error}"
        );
    }

    #[cfg(feature = "development-rules")]
    #[test]
    fn a_failed_read_of_a_cycle_member_keeps_its_class() {
        let files: [(&str, &[u8]); 2] =
            [("a.ts", b"import './b';\n"), ("b.ts", b"import './a';\n")];
        let mut reads = 0;
        let config = Config::default();
        let result = scan(
            registry(),
            config.engine_settings(),
            config.import_policy(),
            |_| {
                let paths = RepositoryPaths {
                    files: files
                        .iter()
                        .map(|(name, _)| Path::new("/").join(name))
                        .collect(),
                    ..RepositoryPaths::default()
                };
                let reader = Reader::new(move |name| {
                    if name == "a.ts" {
                        reads += 1;
                        if reads > 1 {
                            return Err(crate::no_verdict("read interrupted"));
                        }
                    }
                    Ok(files
                        .iter()
                        .find(|(n, _)| *n == name)
                        .map(|(_, b)| b.to_vec()))
                });
                (Some(Ok(paths)), reader, ())
            },
            |scanner, _, ()| {
                let mut findings = Vec::new();
                scanner.file("b.ts", files[1].1, &BTreeSet::new(), &mut findings)
            },
        );
        let Err(error) = result else {
            panic!("the scan stops");
        };
        assert!(
            matches!(crate::fault(&error), crate::Fault::NoVerdict),
            "{error}"
        );
    }
}
