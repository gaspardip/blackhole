use super::resolver::{TYPE_ALIASES, TYPE_EXTENSIONS};
use crate::engine::source_type;
use std::{cell::OnceCell, collections::HashMap, path::Path, sync::Arc};

#[derive(Clone, Copy)]
pub(crate) struct DirectoryId(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TypeFileId(usize);

pub(crate) struct RelativeImporter<'a> {
    pub(super) path: &'a str,
    depth: OnceCell<usize>,
    pub(super) directory: OnceCell<Option<DirectoryId>>,
}

impl<'a> RelativeImporter<'a> {
    pub(crate) fn new(path: &'a str) -> Self {
        Self {
            path,
            depth: OnceCell::new(),
            directory: OnceCell::new(),
        }
    }

    pub(crate) fn path(&self) -> &'a str {
        self.path
    }

    pub(crate) fn directory(&self) -> Option<DirectoryId> {
        self.directory.get().copied().flatten()
    }

    pub(super) fn climbs_above_root(&self, specifier: &str, record_work: impl Fn(usize)) -> bool {
        let mut depth = *self.depth.get_or_init(|| {
            record_work(self.path.len());
            self.path.matches('/').count()
        });
        for name in specifier.split('/') {
            match name {
                "" | "." => {}
                ".." => match depth.checked_sub(1) {
                    Some(parent) => depth = parent,
                    None => return true,
                },
                _ => depth += 1,
            }
        }
        false
    }
}

#[derive(Default)]
struct Directory {
    parent: Option<(DirectoryId, String)>,
    children: HashMap<String, DirectoryId>,
    entries: HashMap<Arc<str>, Entry>,
}

enum Entry {
    File(TypeFileId),
    Link,
}

impl Entry {
    fn file(&self) -> Option<TypeFileId> {
        match self {
            Self::File(id) => Some(*id),
            Self::Link => None,
        }
    }
}

pub(super) struct TypeFiles {
    directories: Vec<Directory>,
    files: Vec<(DirectoryId, Arc<str>)>,
}

const ROOT: DirectoryId = DirectoryId(0);

impl TypeFiles {
    pub(super) fn new<'a>(
        files: impl Iterator<Item = &'a Path>,
        links: impl Iterator<Item = &'a Path>,
    ) -> Self {
        let mut index = Self {
            directories: vec![Directory::default()],
            files: Vec::new(),
        };
        for (file, is_link) in files
            .map(|file| (file, false))
            .chain(links.map(|link| (link, true)))
        {
            let Some(path) = file.strip_prefix("/").ok().and_then(Path::to_str) else {
                continue;
            };
            let (directory, name) = path.rsplit_once('/').unwrap_or(("", path));
            let directory = directory
                .split_terminator('/')
                .fold(ROOT, |parent, name| index.intern(parent, name));
            let name: Arc<str> = Arc::from(name);
            let entry = if is_link {
                Entry::Link
            } else {
                let id = TypeFileId(index.files.len());
                index.files.push((directory, Arc::clone(&name)));
                Entry::File(id)
            };
            index.directories[directory.0].entries.insert(name, entry);
        }
        index
    }

    fn intern(&mut self, parent: DirectoryId, name: &str) -> DirectoryId {
        let children = &mut self.directories[parent.0].children;
        if let Some(&directory) = children.get(name) {
            return directory;
        }
        let directory = DirectoryId(self.directories.len());
        self.directories[parent.0]
            .children
            .insert(name.to_owned(), directory);
        self.directories.push(Directory {
            parent: Some((parent, name.to_owned())),
            ..Directory::default()
        });
        directory
    }

    pub(super) fn importer_directory(
        &self,
        importer: &str,
        record_work: impl Fn(usize),
    ) -> Option<DirectoryId> {
        let directory = importer.rsplit_once('/').map_or("", |(dir, _)| dir);
        directory
            .split_terminator('/')
            .inspect(|_| record_work(1))
            .try_fold(ROOT, |parent, name| {
                self.directories[parent.0].children.get(name).copied()
            })
    }

    pub(super) fn file(&self, directory: DirectoryId, path: &str) -> Option<TypeFileId> {
        let name = path.rsplit('/').next()?;
        self.directories[directory.0].entries.get(name)?.file()
    }

    pub(super) fn path(&self, id: TypeFileId) -> String {
        let (mut directory, ref name) = self.files[id.0];
        let mut components = vec![name.as_ref()];
        while let Some((parent, name)) = &self.directories[directory.0].parent {
            components.push(name);
            directory = *parent;
        }
        components.reverse();
        components.join("/")
    }

    pub(super) fn target(
        &self,
        mut directory: DirectoryId,
        specifier: &str,
        record_work: impl Fn(usize),
    ) -> Option<TypeFileId> {
        let directory_only = matches!(specifier.rsplit('/').next(), Some("" | "." | ".."));
        let mut components = Vec::new();
        for name in specifier.split('/') {
            record_work(1);
            match name {
                "" | "." => {}
                ".." => {
                    if components.pop().is_none() {
                        directory = self.directories[directory.0].parent.as_ref()?.0;
                    }
                }
                _ => components.push(name),
            }
        }
        let file = if directory_only {
            None
        } else {
            components.pop()
        };
        for name in components {
            record_work(1);
            let current = &self.directories[directory.0];
            if matches!(current.entries.get(name), Some(Entry::Link)) {
                return None;
            }
            directory = *current.children.get(name)?;
        }
        match file {
            Some(name) => self.probe_target(directory, name, &record_work)?.file(),
            None => self.index(directory, &record_work)?.file(),
        }
    }

    fn index(&self, directory: DirectoryId, record_work: impl Fn(usize)) -> Option<&Entry> {
        let entries = &self.directories[directory.0].entries;
        record_work(1);
        if entries.contains_key("package.json") {
            return None;
        }
        TYPE_EXTENSIONS.iter().find_map(|extension| {
            record_work(1);
            entries.get(format!("index{extension}").as_str())
        })
    }

    fn probe_target(
        &self,
        directory: DirectoryId,
        name: &str,
        record_work: impl Fn(usize),
    ) -> Option<&Entry> {
        let find = |directory: DirectoryId, name: &str| {
            record_work(1);
            self.directories[directory.0].entries.get(name)
        };
        let probe = |directory, stem: &str, extensions: &[&str]| {
            extensions
                .iter()
                .find_map(|extension| find(directory, &format!("{stem}{extension}")))
        };
        let literal = find(directory, name);
        if matches!(literal, Some(Entry::Link)) {
            return literal;
        }
        if let Some((stem, aliases)) = TYPE_ALIASES
            .iter()
            .find_map(|(suffix, aliases)| Some((name.strip_suffix(suffix)?, aliases)))
        {
            return probe(directory, stem, aliases);
        }
        literal
            .filter(|_| source_type(name).is_some())
            .or_else(|| probe(directory, name, TYPE_EXTENSIONS))
            .or_else(|| {
                record_work(1);
                self.index(
                    *self.directories[directory.0].children.get(name)?,
                    &record_work,
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{Path, TypeFiles};

    #[test]
    fn relative_type_targets_walk_directories_and_keep_probe_order() {
        let index = TypeFiles::new(
            [
                "/app/nested/use.ts",
                "/app/nested/sub/model.mjs",
                "/app/nested/model.mjs",
                "/app/model.d.mts",
                "/app/model.mjs",
                "/app/module",
                "/app/module.ts",
                "/app/group/index.d.ts",
                "/app/group/index.js",
                "/app/group.ts",
                "/app/nested.ts",
                "/app/nested/index.ts",
            ]
            .into_iter()
            .map(Path::new),
            std::iter::empty(),
        );
        let directory = index
            .importer_directory("app/nested/use.ts", |_| {})
            .unwrap();
        for (specifier, expected) in [
            (".././model.mjs", Some("app/model.d.mts")),
            ("../module", Some("app/module.ts")),
            ("../group", Some("app/group.ts")),
            ("../group/", Some("app/group/index.d.ts")),
            ("../group/./", Some("app/group/index.d.ts")),
            ("../group/../group", Some("app/group.ts")),
            ("../group/sub/..", Some("app/group/index.d.ts")),
            ("./", Some("app/nested/index.ts")),
            ("../nested/.", Some("app/nested/index.ts")),
            ("./..", None),
            ("../missing/../model.mjs", Some("app/model.d.mts")),
            ("../missing/../../app/model.mjs", Some("app/model.d.mts")),
            ("../../../app/model.mjs", None),
        ] {
            assert_eq!(
                index
                    .target(directory, specifier, |_| {})
                    .map(|id| index.path(id))
                    .as_deref(),
                expected,
                "{specifier}",
            );
        }
    }

    #[test]
    fn no_foreign_field_access_ignores_listed_links_before_file_hits() {
        use super::super::{Reader, RepositoryPaths, resolver::Tree};

        let reader = Reader::new(|_| Ok(None));
        let tree = Tree::from_paths(
            RepositoryPaths {
                files: [
                    "/app/model.d.mts",
                    "/app/real.mjs",
                    "/app/other.d.mts",
                    "/app/module.js",
                    "/app/group/index.js",
                    "/app/safe.ts",
                    "/app/package/index.ts",
                    "/app/package.ts",
                ]
                .map(Into::into)
                .into(),
                links: [
                    ("/app/model.mjs", "real.mjs"),
                    ("/app/other.mts", "real.mjs"),
                    ("/app/module.ts", "real.mjs"),
                    ("/app/group/index.ts", "../real.mjs"),
                    ("/app/safe.js", "real.mjs"),
                    ("/app/folder", "group"),
                    ("/app/package/package.json", "../manifest.json"),
                ]
                .map(|(path, target)| (path.into(), target.into()))
                .into(),
            },
            &reader,
        );
        let index = tree.type_files();
        let directory = index.importer_directory("app/use.ts", |_| {}).unwrap();
        assert_eq!(
            [
                "./model.mjs",
                "./other.mjs",
                "./module",
                "./group",
                "./folder/index.js",
                "./package/",
                "./package/."
            ]
            .map(|specifier| index.target(directory, specifier, |_| {})),
            [None; 7],
        );
        for (specifier, expected) in [
            ("./safe", "app/safe.ts"),
            ("./folder/../safe", "app/safe.ts"),
            ("./package", "app/package.ts"),
        ] {
            assert_eq!(
                index
                    .target(directory, specifier, |_| {})
                    .map(|id| index.path(id))
                    .as_deref(),
                Some(expected),
            );
        }
    }
}
