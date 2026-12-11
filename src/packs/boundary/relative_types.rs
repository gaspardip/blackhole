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
        let directory_only = matches!(specifier.rsplit('/').next(), Some("" | "." | ".."));
        let mut components = specifier
            .split('/')
            .inspect(|_| record_work(1))
            .filter(|part| !matches!(*part, "" | "."))
            .peekable();
        while let Some(name) = components.next() {
            let current = &self.directories[directory.0];
            if name == ".." {
                directory = current.parent.as_ref()?.0;
            } else if directory_only || components.peek().is_some() {
                directory = *current.children.get(name)?;
            } else {
                return self.probe_target(directory, name, &record_work).cloned();
            }
        }
        self.index(directory, &record_work).cloned()
    }

    fn index(&self, directory: DirectoryId, record_work: impl Fn(usize)) -> Option<&String> {
        let files = &self.directories[directory.0].files;
        TYPE_EXTENSIONS.iter().find_map(|extension| {
            record_work(1);
            files.get(&format!("index{extension}"))
        })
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
        );
        let directory = index.importer_directory("app/nested/use.ts").unwrap();
        for (specifier, expected) in [
            (".././model.mjs", Some("app/model.d.mts")),
            ("../module", Some("app/module")),
            ("../group", Some("app/group.ts")),
            ("../group/", Some("app/group/index.d.ts")),
            ("../group/./", Some("app/group/index.d.ts")),
            ("../group/../group", Some("app/group.ts")),
            ("../group/", Some("app/group/index.d.ts")),
            ("./", Some("app/nested/index.ts")),
            ("../nested/.", Some("app/nested/index.ts")),
            ("./..", None),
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
