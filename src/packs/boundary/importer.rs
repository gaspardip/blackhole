use super::{
    Import, Kind, NON_LITERAL, Resolution, TypeImport,
    resolver::{Charge, Conditions, NodeTarget, TypeImportTarget},
    specifier,
};
use oxc_resolver::PackageType;
use std::{borrow::Cow, cell::OnceCell, path::Path};

#[derive(Clone, Copy)]
pub(super) enum ReadingMode {
    Banned,
    Folder { type_only: bool },
}

#[derive(Clone)]
pub(super) struct Target {
    pub file: Option<String>,
    pub package: Option<String>,
}

pub(crate) struct Importer<'a, 'tree, 'source> {
    resolution: &'a Result<Resolution<'tree, 'source>, String>,
    path: Result<Cow<'a, Path>, String>,
    extension: Option<String>,
    module: OnceCell<Result<ModuleFormat, String>>,
    verbatim: OnceCell<Result<bool, String>>,
    has_module_syntax: bool,
    visit_scope: &'a dyn Fn(),
    pub javascript: bool,
}

impl<'a, 'tree, 'source> Importer<'a, 'tree, 'source> {
    pub(super) fn new(
        resolution: &'a Result<Resolution<'tree, 'source>, String>,
        rooted: &'a Path,
        has_module_syntax: bool,
        javascript: bool,
    ) -> Self {
        Self {
            resolution,
            path: resolution
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|resolution| resolution.tree.follow(rooted)),
            extension: rooted
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.rsplit_once('.'))
                .map(|(_, ext)| ext.to_ascii_lowercase()),
            module: OnceCell::new(),
            verbatim: OnceCell::new(),
            has_module_syntax,
            visit_scope: &|| {},
            javascript,
        }
    }

    pub(super) fn with_scope_visitor(mut self, visit_scope: &'a dyn Fn()) -> Self {
        self.visit_scope = visit_scope;
        self
    }

    pub(super) fn resolution(&self) -> Result<&Resolution<'tree, 'source>, String> {
        self.resolution.as_ref().map_err(Clone::clone)
    }

    pub(super) fn path(&self) -> Result<&Path, String> {
        self.path.as_deref().map_err(Clone::clone)
    }

    fn ts_extension(&self) -> bool {
        matches!(self.extension.as_deref(), Some("ts" | "tsx"))
    }

    fn module(&self, scope: impl FnOnce() -> bool) -> Result<ModuleFormat, &String> {
        self.module
            .get_or_init(|| {
                module_format(self.extension.as_deref(), self.has_module_syntax, || {
                    if scope() {
                        let path = self.path()?;
                        self.resolution()?
                            .tree
                            .package_scope(path, self.visit_scope)
                    } else {
                        Ok(None)
                    }
                })
            })
            .as_ref()
            .copied()
    }

    pub(super) fn prepare_banned(&self, imports: &[Import]) {
        let _ = self.module(|| {
            imports
                .iter()
                .any(|import| import.needs_format(self.ts_extension()))
        });
    }

    pub(super) fn verbatim(&self) -> Result<bool, String> {
        self.verbatim
            .get_or_init(|| {
                let path = self.path()?;
                let Resolution { tree, loaders } = self.resolution()?;
                let reader = tree.reader.expect("repository context has a reader");
                reader.verbatim_module_syntax(loaders, path)
            })
            .clone()
    }

    pub(super) fn readings(
        &self,
        import: &Import,
        rule: ReadingMode,
    ) -> Result<impl Iterator<Item = Result<(String, Conditions), String>>, String> {
        let name = import.name.as_deref().ok_or(NON_LITERAL)?;
        let ts_extension = self.ts_extension();
        let module = self.module(|| true);
        let needs_format = import.needs_format(ts_extension);
        let kind = match rule {
            ReadingMode::Banned => import.kind,
            ReadingMode::Folder { type_only } => import.kind.in_type_context(type_only),
        };
        if matches!(rule, ReadingMode::Folder { .. })
            && (needs_format || kind.implicit_mode() && specifier::bare(name))
        {
            module.map_err(Clone::clone)?;
        }
        if let Some(required) = import.filename_base
            && module.is_ok_and(|m| !m.has_filename_base(required, self.extension.as_deref()))
        {
            return Err(NON_LITERAL.into());
        }
        Ok(
            loader_readings(kind, ts_extension, module.ok(), name, rule).map(
                move |(name, mode)| {
                    let name = name?;
                    if needs_format {
                        module.map_err(Clone::clone)?;
                    }
                    Ok((name, mode))
                },
            ),
        )
    }

    /// The one repository file every runtime reading of `import` loads; none when readings disagree or one loads no file.
    pub(super) fn agreed_target(
        &self,
        import: &Import,
        charge: &Charge<'_>,
    ) -> Result<Option<String>, String> {
        let path = self.path()?;
        let Resolution { tree, loaders } = self.resolution()?;
        if import.verbatim_only && !self.verbatim()? {
            return Ok(None);
        }
        // The compiler can lower `import()` in a file it may emit as CommonJS to `require`.
        let lowered = (import.kind == Kind::Dynamic
            && matches!(self.extension.as_deref(), Some("ts" | "tsx" | "cts")))
        .then(|| import.as_require());
        self.agree_readings(
            std::iter::once(import).chain(&lowered),
            false,
            charge,
            |name, mode| {
                let run = match tree.node_target(loaders, path, name, mode, charge)? {
                    NodeTarget::Refused => return Ok(None),
                    NodeTarget::File(file) => file,
                };
                // Plain JavaScript `require` loads what Node finds, whatever a bundler would.
                let file = if self.javascript && mode == Conditions::Require {
                    run.clone()
                } else {
                    self.package_target(name, mode, charge, || {
                        tree.source_target(loaders, path, name, mode, self.javascript, charge)
                    })?
                    .file
                };
                // Run untranspiled, a file loads what Node finds; a compiler or bundler may still find a file Node misses.
                Ok(file.filter(|file| !file.contains('%') && run.is_none_or(|run| run == *file)))
            },
        )
    }

    pub(crate) fn type_target(
        &self,
        import: TypeImport<'_>,
        charge: &Charge<'_>,
    ) -> Result<Option<String>, String> {
        let Some(import) = import.repository_import() else {
            return Ok(None);
        };
        let path = self.path()?;
        let Resolution { tree, loaders } = self.resolution()?;
        self.agree_readings([&import], true, charge, |name, mode| {
            if specifier::outside_checkout(path, name) {
                return Ok(None);
            }
            let target = self.package_target(name, mode, charge, || {
                tree.source_target(loaders, path, name, mode, self.javascript, charge)
            })?;
            Ok(target.file)
        })
    }

    fn agree_readings<'i>(
        &self,
        imports: impl IntoIterator<Item = &'i Import>,
        type_only: bool,
        charge: &Charge<'_>,
        mut resolve: impl FnMut(&str, Conditions) -> Result<Option<String>, String>,
    ) -> Result<Option<String>, String> {
        let mut agreed = None;
        for import in imports {
            for reading in self.readings(import, ReadingMode::Folder { type_only })? {
                charge()?;
                let (name, mode) = reading?;
                let Some(file) = resolve(&name, mode)? else {
                    return Ok(None);
                };
                if agreed.as_ref().is_some_and(|previous| *previous != file) {
                    return Ok(None);
                }
                agreed = Some(file);
            }
        }
        Ok(agreed)
    }

    pub(super) fn package_target(
        &self,
        name: &str,
        mode: Conditions,
        charge: &Charge<'_>,
        source: impl FnOnce() -> Result<Option<String>, String>,
    ) -> Result<Target, String> {
        let mut package = None;
        if name.starts_with('#') {
            let path = self.path()?;
            let Resolution { tree, loaders } = self.resolution()?;
            let reader = tree.reader.expect("repository context has a reader");
            if let Some(loader) = loaders.types(mode)
                && let Some(target) =
                    reader.type_import_target(loader, tree, mode, path, name, charge)?
            {
                return Ok(match target {
                    TypeImportTarget::Blocked => Target {
                        file: None,
                        package: None,
                    },
                    TypeImportTarget::Local(file) => Target {
                        file: Some(file),
                        package: None,
                    },
                    TypeImportTarget::Package { name, file } => Target {
                        file: Some(file),
                        package: Some(name),
                    },
                });
            }
            package = reader.package_target(tree, mode, path, name, charge)?;
        }
        Ok(Target {
            file: source()?,
            package,
        })
    }
}

#[derive(Clone, Copy)]
struct ModuleFormat {
    kind: PackageType,
    declared: bool,
}

impl ModuleFormat {
    fn has_filename_base(self, required: PackageType, extension: Option<&str>) -> bool {
        // Without a declared format, TypeScript tooling can change which loader runs the file.
        self.kind == required
            && (self.declared
                || match required {
                    PackageType::CommonJs => extension == Some("js"),
                    PackageType::Module => !matches!(extension, Some("ts" | "tsx")),
                })
    }
}

fn module_format(
    extension: Option<&str>,
    has_module_syntax: bool,
    package_type: impl FnOnce() -> Result<Option<PackageType>, String>,
) -> Result<ModuleFormat, String> {
    let explicit = match extension {
        Some("cjs" | "cts") => Some(PackageType::CommonJs),
        Some("mjs" | "mts") => Some(PackageType::Module),
        _ => None,
    };
    let declared = if explicit.is_some() {
        explicit
    } else {
        package_type()?
    };
    let implicit = if has_module_syntax {
        PackageType::Module
    } else {
        PackageType::CommonJs
    };
    Ok(ModuleFormat {
        kind: declared.unwrap_or(implicit),
        declared: declared.is_some(),
    })
}

fn loader_readings(
    kind: Kind,
    ts_extension: bool,
    module: Option<ModuleFormat>,
    name: &str,
    rule: ReadingMode,
) -> impl Iterator<Item = (Result<String, &'static str>, Conditions)> {
    use Conditions::{Import, Require, TypeImport, TypeRequire};
    let commonjs = module.is_some_and(|m| m.declared && m.kind == PackageType::CommonJs);
    let conditions = match (kind, commonjs) {
        (Kind::StaticRequire | Kind::Require, _) | (Kind::Static, true) => Require,
        (Kind::TypeRequire, _) | (Kind::TypeDeclaration, true) => TypeRequire,
        (Kind::TypeImport | Kind::TypeDeclaration, _) => TypeImport,
        _ => Import,
    };
    let dual = kind.implicit_mode()
        && !module.is_some_and(|m| m.declared)
        && ts_extension
        && specifier::bare(name)
        && (kind == Kind::TypeDeclaration || name.starts_with('#') || !name.contains('?'));
    let mut readings = specifier::readings(name, kind);
    if matches!(rule, ReadingMode::Folder { .. })
        && conditions.is_type()
        && specifier::bare(name)
        && name.contains('?')
    {
        readings.truncate(1);
    }
    readings
        .into_iter()
        .enumerate()
        .flat_map(move |(index, text)| {
            let other = (dual && text.is_ok() && (kind == Kind::TypeDeclaration || index == 0))
                .then(|| {
                    (
                        text.clone(),
                        if kind == Kind::TypeDeclaration {
                            TypeRequire
                        } else {
                            Require
                        },
                    )
                });
            std::iter::once((text, conditions)).chain(other)
        })
}
