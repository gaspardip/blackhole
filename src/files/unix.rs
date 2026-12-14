use super::{Path, PathBuf, fs, io, not_regular, read_checked};
use rustix::{
    fd::{AsFd, BorrowedFd, OwnedFd},
    fs::{AtFlags, CWD, FileType, Mode, OFlags, Stat, fstat, openat, readlinkat, statat},
    io::Errno,
};
use std::{ffi::OsString, os::unix::ffi::OsStringExt};

pub(super) fn open(dir: impl AsFd, path: &Path) -> io::Result<fs::File> {
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    match openat(dir, path, flags, Mode::empty()) {
        Err(Errno::LOOP) => Err(not_regular(path)),
        result => Ok(result?.into()),
    }
}

fn same(a: &Stat, b: &Stat) -> bool {
    (a.st_dev, a.st_ino) == (b.st_dev, b.st_ino)
}

#[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
const SEARCH: Option<OFlags> = Some(OFlags::PATH);
#[cfg(any(
    target_vendor = "apple",
    target_os = "netbsd",
    target_os = "solaris",
    target_os = "illumos",
    target_os = "aix"
))]
const SEARCH: Option<OFlags> = Some(OFlags::from_bits_retain(libc::O_SEARCH.cast_unsigned()));
#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_os = "freebsd",
    target_vendor = "apple",
    target_os = "netbsd",
    target_os = "solaris",
    target_os = "illumos",
    target_os = "aix"
)))]
const SEARCH: Option<OFlags> = None;

fn unstable() -> io::Error {
    io::Error::other("use a regular file with a stable path")
}

fn after_inspection(error: io::Error) -> io::Error {
    match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory | io::ErrorKind::IsADirectory => {
            unstable()
        }
        _ => error,
    }
}

#[derive(Debug)]
pub(super) struct Target {
    dir: Option<OwnedFd>,
    path: PathBuf,
}

impl Target {
    fn capture(dir: impl AsFd, link: &Path, path: PathBuf) -> io::Result<Self> {
        if path.is_absolute() {
            return Ok(Self { dir: None, path });
        }
        let parent = link
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let Some(access) = SEARCH else {
            return Ok(Self {
                dir: None,
                path: parent.join(path),
            });
        };
        let flags = access | OFlags::DIRECTORY | OFlags::CLOEXEC;
        Ok(Self {
            dir: Some(openat(dir, parent, flags, Mode::empty())?),
            path,
        })
    }

    fn dir(&self) -> BorrowedFd<'_> {
        self.dir.as_ref().map_or(CWD, AsFd::as_fd)
    }

    fn inspect(&self, flags: AtFlags) -> io::Result<Stat> {
        Ok(statat(self.dir(), &self.path, flags)?)
    }

    fn locate(&self) -> io::Result<(Option<Self>, Stat)> {
        let mut next = None;
        for _ in 0..40 {
            let at = next.as_ref().unwrap_or(self);
            match readlinkat(at.dir(), &at.path, Vec::new()) {
                Ok(name) => {
                    let payload = PathBuf::from(OsString::from_vec(name.into_bytes()));
                    next = Some(Self::capture(at.dir(), &at.path, payload)?);
                }
                Err(Errno::INVAL) => {
                    let named = at.inspect(AtFlags::SYMLINK_NOFOLLOW)?;
                    return Ok((next, named));
                }
                Err(error) => return Err(error.into()),
            }
        }
        Err(Errno::LOOP.into())
    }

    fn resolve(self, classify: impl FnOnce(&Self) -> io::Result<Stat>) -> io::Result<(Self, Stat)> {
        let frozen = match self.locate() {
            Ok((None, named)) => return Ok((self, named)),
            Ok((Some(leaf), named)) => Some((leaf, named)),
            Err(e) if e.raw_os_error() == Some(Errno::LOOP.raw_os_error()) => return Err(e),
            Err(_) => None,
        };
        let expected = classify(&self).map_err(|e| match &frozen {
            Some((_, named)) if FileType::from_raw_mode(named.st_mode) == FileType::RegularFile => {
                after_inspection(e)
            }
            _ => e,
        })?;
        if FileType::from_raw_mode(expected.st_mode) != FileType::RegularFile {
            return Ok((self, expected));
        }
        let (leaf, named) = frozen.ok_or_else(unstable)?;
        if expected.st_nlink == 0 || !same(&expected, &named) {
            return Err(unstable());
        }
        Ok((leaf, named))
    }

    pub(super) fn read(&self, named: &Stat) -> io::Result<Vec<u8>> {
        let file = open(self.dir(), &self.path)?;
        read_checked(file, &self.path, |file, _| {
            let opened = fstat(file)?;
            Ok(opened.st_nlink > 0 && same(named, &opened))
        })
    }
}

pub(super) fn linked_source(path: &Path, target: PathBuf) -> io::Result<(Target, Stat)> {
    Target::capture(CWD, path, target)?.resolve(|route| route.inspect(AtFlags::empty()))
}

pub(super) fn read_link(path: &Path, target: PathBuf) -> io::Result<Option<Vec<u8>>> {
    let (at, named) = linked_source(path, target)?;
    match FileType::from_raw_mode(named.st_mode) {
        FileType::RegularFile => at.read(&named).map(Some).map_err(after_inspection),
        FileType::Directory => Ok(None),
        _ => Err(io::Error::other("expected a regular file")),
    }
}

#[cfg(test)]
mod checked_reads {
    use super::{AtFlags, CWD, Target, fs, linked_source};
    use std::os::unix::fs::symlink;

    #[test]
    fn classification_cannot_redirect_the_open_through_a_new_link_to_the_same_inode() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = root.join("file");
        fs::write(&file, "original").unwrap();
        symlink("file", root.join("relay")).unwrap();
        let route = Target::capture(CWD, &root.join("source"), "relay".into()).unwrap();
        let (leaf, named) = route
            .resolve(|route| {
                let observed = route.inspect(AtFlags::empty())?;
                fs::rename(&file, root.join("saved"))?;
                symlink("saved", &file)?;
                Ok(observed)
            })
            .unwrap();
        assert!(leaf.read(&named).is_err());
    }

    #[test]
    fn losing_a_regular_leaf_during_classification_blocks_instead_of_skipping() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = root.join("file");
        fs::write(&file, "original").unwrap();
        symlink("file", root.join("relay")).unwrap();
        let route = Target::capture(CWD, &root.join("source"), "relay".into()).unwrap();
        let error = route
            .resolve(|route| {
                fs::remove_file(&file)?;
                route.inspect(AtFlags::empty())
            })
            .unwrap_err();
        assert_eq!(error.to_string(), "use a regular file with a stable path");
    }

    #[test]
    fn a_captured_leaf_rejects_a_same_inode_symlink_and_a_different_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = root.join("file");
        fs::write(&file, "original").unwrap();
        let (leaf, named) = linked_source(&root.join("source"), "file".into()).unwrap();
        fs::rename(&file, root.join("saved")).unwrap();
        symlink("saved", &file).unwrap();
        assert!(leaf.read(&named).is_err());
        fs::write(root.join("other"), "other").unwrap();
        fs::rename(root.join("other"), &file).unwrap();
        assert!(leaf.read(&named).is_err());
    }
}
