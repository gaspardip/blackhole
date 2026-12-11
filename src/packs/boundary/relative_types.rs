use super::resolver::{TYPE_ALIASES, TYPE_EXTENSIONS};
use std::{collections::HashMap, path::Path};

#[derive(Clone, Copy)]
pub(crate) struct DirectoryId(usize);

#[derive(Default)]
struct Directory {
    parent: Option<(DirectoryId, String)>,
    children: HashMap<String, DirectoryId>,
    files: HashMap<String, String>,
}

pub(super) struct TypeFiles {
    directories: Vec<Directory>,
}

const ROOT: DirectoryId = DirectoryId(0);

impl TypeFiles {
    pub(super) fn new<'a>(files: impl Iterator<Item = &'a Path>) -> Self {
        let mut index = Self {
            directories: vec![Directory::default()],
        };
        for file in files {
            let Some(path) = file.strip_prefix("/").ok().and_then(Path::to_str) else {
                continue;
            };
            let (directory, name) = path.rsplit_once('/').unwrap_or(("", path));
            let directory = directory
                .split_terminator('/')
                .fold(ROOT, |parent, name| index.intern(parent, name));
            index.directories[directory.0]
                .files
                .insert(name.to_owned(), path.to_owned());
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

    pub(super) fn importer_directory(&self, importer: &str) -> Option<DirectoryId> {
        let directory = importer.rsplit_once('/').map_or("", |(dir, _)| dir);
        directory
            .split_terminator('/')
            .try_fold(ROOT, |parent, name| {
                self.directories[parent.0].children.get(name).copied()
            })
    }

    pub(super) fn target(
        &self,
        mut directory: DirectoryId,
        specifier: &str,
        record_work: impl Fn(usize),
    ) -> Option<String> {
        let mut components = specifier
            .split('/')
            .inspect(|_| record_work(1))
            .filter(|part| !matches!(*part, "" | "."))
            .peekable();
        while let Some(name) = components.next() {
            let current = &self.directories[directory.0];
            if name == ".." {
                directory = current.parent.as_ref()?.0;
            } else if components.peek().is_some() {
                directory = *current.children.get(name)?;
            } else {
                return self.probe_target(directory, name, record_work).cloned();
            }
        }
        let (parent, name) = self.directories[directory.0]
            .parent
            .as_ref()
            .map_or((ROOT, ""), |(parent, name)| (*parent, name.as_str()));
        self.probe_target(parent, name, record_work).cloned()
    }

    fn probe_target(
        &self,
        directory: DirectoryId,
        name: &str,
        record_work: impl Fn(usize),
    ) -> Option<&String> {
        let find = |directory: DirectoryId, name: &str| {
            record_work(1);
            self.directories[directory.0].files.get(name)
        };
        let probe = |directory, stem: &str, extensions: &[&str]| {
            extensions
                .iter()
                .find_map(|extension| find(directory, &format!("{stem}{extension}")))
        };
        if let Some((stem, aliases)) = TYPE_ALIASES
            .iter()
            .find_map(|(suffix, aliases)| Some((name.strip_suffix(suffix)?, aliases)))
        {
            return probe(directory, stem, aliases);
        }
        find(directory, name)
            .or_else(|| probe(directory, name, TYPE_EXTENSIONS))
            .or_else(|| {
                record_work(1);
                let child = if name.is_empty() {
                    directory
                } else {
                    *self.directories[directory.0].children.get(name)?
                };
                probe(child, "index", TYPE_EXTENSIONS)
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
                "/app/model.d.mts",
                "/app/model.mjs",
                "/app/module",
                "/app/module.ts",
                "/app/group/index.d.ts",
                "/app/group/index.js",
            ]
            .into_iter()
            .map(Path::new),
        );
        let directory = index.importer_directory("app/nested/use.ts").unwrap();
        for (specifier, expected) in [
            (".././model.mjs", Some("app/model.d.mts")),
            ("../module", Some("app/module")),
            ("../group", Some("app/group/index.d.ts")),
            ("../group/", Some("app/group/index.d.ts")),
            ("../group/./", Some("app/group/index.d.ts")),
            ("../group/../group", Some("app/group/index.d.ts")),
            ("../missing/../model.mjs", None),
            ("../../../app/model.mjs", None),
        ] {
            assert_eq!(
                index.target(directory, specifier, |_| {}).as_deref(),
                expected,
                "{specifier}",
            );
        }
    }
}
