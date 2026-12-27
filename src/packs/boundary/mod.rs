use crate::engine::{Family, Findings, Gate, Rule, Run};
use crate::files::{LEDGER_PATH, OBJECTIONS_PATH};
use oxc::syntax::line_terminator::LineTerminatorSplitter;

pub const SIZE: Rule = Rule {
    id: "boundary/file-size",
    family: Family::Boundary,
    gate: Gate::Blocking,
    provenance: "Growing unrelated responsibilities in one file obscures their boundaries.",
    fix: "Split the file along its responsibilities.",
    run: Run::Lines(check),
};

fn check(path: &str, text: &str, limit: usize, findings: &mut Findings) {
    if matches!(path, LEDGER_PATH | OBJECTIONS_PATH) {
        return;
    }
    let mut lines = LineTerminatorSplitter::new(text);
    if let Some(first_excess) = lines.nth(limit) {
        let offset = first_excess.as_ptr().addr() - text.as_ptr().addr();
        let total = limit + 1 + lines.count();
        findings.report(offset, Some(&format!("{total} lines, limit {limit}")));
    }
}

mod bases;
#[cfg(feature = "development-rules")]
mod cycles;
mod folder;
mod importer;
mod imports;
mod links;
mod module_object;
#[cfg(feature = "development-rules")]
mod relative_types;
mod resolver;
mod specifier;
mod values;

use crate::{
    config::ImportPolicy,
    engine::{RepoCtx, TsCtx},
};
#[cfg(feature = "development-rules")]
pub use cycles::CYCLES;
pub(crate) use folder::ExportSource;
pub use folder::FOLDER;
use importer::{Importer, ReadingMode};
pub(crate) use imports::{Import, runtime_specifiers};
use imports::{Kind, collect as collect_imports};
#[cfg(feature = "development-rules")]
pub(crate) use relative_types::{DirectoryId, RelativeImporter, TypeFileId};
use resolver::{Charge, Loaders, Tree};
pub(crate) use resolver::{Reader, TS_ALIASES, TS_EXTENSIONS};
pub(crate) use specifier::{relative, unresolved};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub const BANNED: Rule = Rule {
    id: "boundary/banned-imports",
    family: Family::Boundary,
    gate: Gate::Advisory,
    provenance: "A disallowed dependency can enter through any import form.",
    fix: "Remove the dependency and implement the operation with an allowed module.",
    run: Run::Repo(banned),
};

const NON_LITERAL: &str = "specifier is not a literal";

#[derive(Default)]
pub(crate) struct RepositoryPaths {
    pub files: BTreeSet<PathBuf>,
    pub links: BTreeMap<PathBuf, PathBuf>,
}

struct Resolution<'a, 'source> {
    tree: Tree<'a, 'source>,
    loaders: Loaders<'a, 'source>,
}

pub(crate) struct Boundary<'a, 'source> {
    resolution: Result<Resolution<'a, 'source>, String>,
    #[cfg(feature = "development-rules")]
    /// The class of the inventory error, so a rule that stops the scan on it keeps that class.
    inventory_fault: crate::Fault,
    policy: ImportPolicy<'a>,
    #[cfg(feature = "development-rules")]
    graph: std::sync::Mutex<cycles::Graph>,
}

impl<'a, 'source> Boundary<'a, 'source> {
    pub(crate) fn new(
        paths: std::io::Result<RepositoryPaths>,
        reader: &'a Reader<'source>,
        policy: ImportPolicy<'a>,
    ) -> Self {
        #[cfg(feature = "development-rules")]
        let inventory_fault = paths.as_ref().err().map_or(crate::Fault::Red, crate::fault);
        let resolution = paths.map_err(|error| error.to_string()).map(|paths| {
            let tree = Tree::from_paths(paths, reader);
            let loaders = tree.loaders();
            Resolution { tree, loaders }
        });
        Self {
            resolution,
            #[cfg(feature = "development-rules")]
            inventory_fault,
            policy,
            #[cfg(feature = "development-rules")]
            graph: std::sync::Mutex::default(),
        }
    }

    #[cfg(feature = "development-rules")]
    pub(crate) fn relative_type_target(
        &self,
        importer: &RelativeImporter<'_>,
        specifier: &str,
        record_work: impl Fn(usize),
    ) -> Result<Option<TypeFileId>, String> {
        record_work(specifier.len().max(1));
        if !(specifier.starts_with("./") || specifier.starts_with("../"))
            || specifier.contains("//")
            || specifier.contains(|ch: char| {
                matches!(ch, '%' | '?' | '#' | '\\') || ch.is_control() || ch.is_whitespace()
            })
            || importer.climbs_above_root(specifier, &record_work)
        {
            return Ok(None);
        }
        let index = self
            .resolution
            .as_ref()
            .map_err(Clone::clone)?
            .tree
            .type_files();
        let directory = importer
            .directory
            .get_or_init(|| index.importer_directory(importer.path, &record_work));
        Ok(directory.and_then(|dir| index.target(dir, specifier, record_work)))
    }

    #[cfg(feature = "development-rules")]
    pub(crate) fn type_file(&self, directory: DirectoryId, path: &str) -> Option<TypeFileId> {
        self.resolution
            .as_ref()
            .ok()?
            .tree
            .type_files()
            .file(directory, path)
    }

    #[cfg(feature = "development-rules")]
    pub(crate) fn type_file_path(&self, id: TypeFileId) -> Result<String, String> {
        Ok(self
            .resolution
            .as_ref()
            .map_err(Clone::clone)?
            .tree
            .type_files()
            .path(id))
    }

    /// The bytes of a file of the repository, also through a link. `None` when it holds no such file.
    pub(crate) fn read_listed(&self, path: &str) -> std::io::Result<Option<Vec<u8>>> {
        let tree = match &self.resolution {
            Ok(resolution) => &resolution.tree,
            Err(error) => return Err(std::io::Error::other(error.clone())),
        };
        let rooted = Path::new("/").join(path);
        let real = tree.follow(&rooted).ok();
        let Some(name) = real
            .as_deref()
            .filter(|real| tree.files.contains(*real))
            .and_then(|real| real.strip_prefix("/").ok()?.to_str())
        else {
            return Ok(None);
        };
        tree.reader
            .expect("repository context has a reader")
            .read(name)
    }

    pub(crate) fn read_dependency(&self, path: &str) -> Result<Vec<u8>, String> {
        let resolution = self.resolution.as_ref().map_err(Clone::clone)?;
        resolution
            .tree
            .reader
            .expect("repository context has a reader")
            .read(path)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("{path:?}: listed dependency is unavailable"))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BuiltinSource {
    Module,
    Process,
}

impl BuiltinSource {
    fn source(name: Option<&str>) -> Option<Self> {
        match strip_node_scheme(name?) {
            "module" => Some(Self::Module),
            "process" => Some(Self::Process),
            _ => None,
        }
    }
}

fn strip_node_scheme(s: &str) -> &str {
    s.strip_prefix("node:").unwrap_or(s)
}

fn denied(name: &str, bans: &[String]) -> bool {
    bans.iter().any(|ban| {
        strip_node_scheme(name)
            .strip_prefix(strip_node_scheme(ban))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

fn banned_note(
    site: &Importer<'_, '_, '_>,
    import: &Import,
    bans: &[String],
    charge: &Charge<'_>,
) -> Result<Option<String>, String> {
    for reading in site.readings(import, ReadingMode::Banned)? {
        let (name, mode) = reading?;
        let target = site.package_target(&name, mode, charge, || Ok(None))?;
        if denied(&name, bans) {
            return Ok(Some(name));
        }
        if target
            .package
            .as_deref()
            .is_some_and(|name| denied(name, bans))
        {
            return Ok(target.package);
        }
    }
    Ok(None)
}

fn banned(ts: &TsCtx<'_>, repo: &RepoCtx<'_, '_>, findings: &mut Findings) {
    if repo.boundary.policy.bans.is_empty() {
        return;
    }
    let imports = ts.imports.get_or_init(|| collect_imports(ts));
    if imports.is_empty() {
        return;
    }
    let rooted = Path::new("/").join(ts.path);
    let site = Importer::new(
        &repo.boundary.resolution,
        &rooted,
        ts.has_module_syntax,
        ts.program.source_type.is_javascript(),
    );
    site.prepare_banned(imports);
    let charge = ts.work_budget();
    let mut last = None;
    for import in imports {
        ts.take_work(1);
        if last == Some(import.offset) {
            continue;
        }
        let Some(mut note) =
            banned_note(&site, import, repo.boundary.policy.bans, &charge).unwrap_or_else(Some)
        else {
            continue;
        };
        if import.verbatim_only {
            match site.verbatim() {
                Ok(true) => {}
                Ok(false) => continue,
                Err(error) => note = error,
            }
        }
        findings.report(import.offset as usize, Some(&note));
        last = Some(import.offset);
    }
}

#[cfg(all(test, feature = "development-rules"))]
mod tests {
    use super::{Boundary, Path, Reader, RelativeImporter, RepositoryPaths, TypeFileId};
    use crate::config::Config;

    fn relative_type_targets<const N: usize>(specifiers: [&str; N]) -> [Option<TypeFileId>; N] {
        let reader = Reader::new(|_| Ok(None));
        let config = Config::default();
        let boundary = Boundary::new(
            Ok(RepositoryPaths {
                files: specifiers
                    .iter()
                    .map(|specifier| Path::new("/").join(&specifier[2..]))
                    .collect(),
                ..RepositoryPaths::default()
            }),
            &reader,
            config.import_policy(),
        );
        let importer = RelativeImporter::new("app.ts");
        specifiers.map(|specifier| {
            boundary
                .relative_type_target(&importer, specifier, |_| {})
                .unwrap()
        })
    }

    #[test]
    fn no_foreign_field_access_ignores_url_special_specifiers() {
        assert_eq!(
            relative_type_targets(["./%6Dodel.mjs", "./mo?del.mjs", "./mo#del.mjs"]),
            [None, None, None],
        );
    }

    #[test]
    fn no_foreign_field_access_rejects_unknown_specifiers_before_a_failed_inventory() {
        let reader = Reader::new(|_| Ok(None));
        let config = Config::default();
        let boundary = Boundary::new(
            Err(std::io::ErrorKind::PermissionDenied.into()),
            &reader,
            config.import_policy(),
        );
        let target = |importer, specifier| {
            boundary.relative_type_target(&RelativeImporter::new(importer), specifier, |_| {})
        };
        assert_eq!(target("app.ts", "./dir//model.ts"), Ok(None));
        assert_eq!(target("app.ts", "../model.ts"), Ok(None));
        assert_eq!(target("app/use.ts", "./../../model.ts"), Ok(None));
        assert_eq!(target("app/use.ts", "./sub/../../../model.ts"), Ok(None));
        assert_eq!(
            target("app/use.ts", "../model.ts"),
            Err("permission denied".to_owned())
        );
    }

    #[test]
    fn no_foreign_field_access_ignores_node_rewritten_specifiers() {
        assert_eq!(
            relative_type_targets([
                "./dir\\model.mjs",
                "./dir//model.mjs",
                "./mo\u{1}del.mjs",
                "./mo del.mjs",
                "./mo\u{3000}del.mjs",
                "./mo\tdel.mjs",
                "./mo\ndel.mjs",
            ]),
            [None; 7],
        );
    }
}
