use super::{Path, PathBuf, fs, io, not_regular, read_checked};
use rustix::{
    fd::{AsFd, BorrowedFd, OwnedFd},
    fs::{AtFlags, CWD, FileType, Mode, OFlags, Stat, fstat, openat, readlinkat, stat, statat},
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

    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn directory_only(&self) -> io::Result<Option<Stat>> {
        let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC;
        match openat(self.dir(), &self.path, flags, Mode::empty()) {
            Ok(folder) => Ok(Some(fstat(folder)?)),
            Err(Errno::NOTDIR) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn locate(
        &self,
        inspect: &impl Fn(&Self, AtFlags) -> io::Result<Stat>,
    ) -> io::Result<(Option<Self>, Stat)> {
        let mut next = None;
        for _ in 0..40 {
            let at = next.as_ref().unwrap_or(self);
            match readlinkat(at.dir(), &at.path, Vec::new()) {
                Ok(name) => {
                    #[cfg(any(target_os = "linux", target_os = "android"))]
                    if next.is_none()
                        && let Some(folder) = self.directory_only()?
                    {
                        return Ok((None, folder));
                    }
                    let payload = PathBuf::from(OsString::from_vec(name.into_bytes()));
                    next = Some(Self::capture(at.dir(), &at.path, payload)?);
                }
                Err(Errno::INVAL) => {
                    let named = inspect(at, AtFlags::SYMLINK_NOFOLLOW)?;
                    return Ok((next, named));
                }
                Err(error) => return Err(error.into()),
            }
        }
        Err(Errno::LOOP.into())
    }

    fn resolve(
        self,
        inspect: impl Fn(&Self, AtFlags) -> io::Result<Stat>,
    ) -> io::Result<(Self, Stat)> {
        let frozen = match self.locate(&inspect) {
            Ok((_, named)) if FileType::from_raw_mode(named.st_mode) == FileType::Symlink => {
                return Err(unstable());
            }
            Ok((None, named)) => return Ok((self, named)),
            Ok((Some(leaf), named)) => Some((leaf, named)),
            Err(_) => None,
        };
        let regular = frozen.as_ref().is_some_and(|(_, named)| {
            FileType::from_raw_mode(named.st_mode) == FileType::RegularFile
        });
        let expected = inspect(&self, AtFlags::empty())
            .map_err(|e| if regular { after_inspection(e) } else { e })?;
        let kind = FileType::from_raw_mode(expected.st_mode);
        if kind == FileType::Directory
            && (regular || cfg!(any(target_os = "linux", target_os = "android")))
        {
            return Err(unstable());
        }
        if kind != FileType::RegularFile {
            return Ok((self, expected));
        }
        let (leaf, named) = frozen.ok_or_else(unstable)?;
        if !regular || expected.st_nlink == 0 || !same(&expected, &named) {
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
    Target::capture(CWD, path, target)?.resolve(Target::inspect)
}

pub(super) fn read_link(path: &Path, target: PathBuf) -> io::Result<Option<Vec<u8>>> {
    let captured = linked_source(path, target);
    let full_route = match stat(path) {
        Ok(named) => named,
        Err(Errno::NOENT | Errno::NOTDIR) => return Err(captured.err().unwrap_or_else(unstable)),
        Err(error) => return Err(error.into()),
    };
    let (at, named) = captured.map_err(after_inspection)?;
    if !same(&named, &full_route) {
        return Err(unstable());
    }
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
            .resolve(|route, flags| {
                if !flags.is_empty() {
                    return route.inspect(flags);
                }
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
            .resolve(|route, flags| {
                if !flags.is_empty() {
                    return route.inspect(flags);
                }
                fs::remove_file(&file)?;
                route.inspect(AtFlags::empty())
            })
            .unwrap_err();
        assert_eq!(error.to_string(), "use a regular file with a stable path");
    }

    #[test]
    fn a_replacement_link_observed_during_inspection_cannot_hide_a_source() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = root.join("file");
        symlink("file", root.join("relay")).unwrap();
        for target in [".", "missing"] {
            fs::write(&file, "original").unwrap();
            let route = Target::capture(CWD, &root.join("source"), "relay".into()).unwrap();
            let error = route
                .resolve(|entry, flags| {
                    if flags == AtFlags::SYMLINK_NOFOLLOW {
                        fs::remove_file(&file)?;
                        symlink(target, &file)?;
                    }
                    entry.inspect(flags)
                })
                .unwrap_err();
            assert_eq!(error.to_string(), "use a regular file with a stable path");
            fs::remove_file(&file).unwrap();
        }
    }

    #[test]
    fn a_frozen_regular_leaf_replaced_by_a_link_to_a_directory_blocks() {
        directory_swap("file");
    }

    #[test]
    fn retargeting_a_relay_to_a_directory_cannot_hide_the_frozen_file() {
        directory_swap("relay");
    }

    fn directory_swap(name: &str) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = root.join("file");
        fs::write(&file, "original").unwrap();
        symlink("file", root.join("relay")).unwrap();
        let route = Target::capture(CWD, &root.join("source"), "relay".into()).unwrap();
        let error = route
            .resolve(|entry, flags| {
                if flags.is_empty() {
                    fs::rename(root.join(name), root.join("saved"))?;
                    symlink(".", root.join(name))?;
                }
                entry.inspect(flags)
            })
            .unwrap_err();
        assert_eq!(error.to_string(), "use a regular file with a stable path");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn replacing_display_text_cannot_change_a_directory_descriptor() {
        directory_descriptor(false);
        directory_descriptor(true);
    }

    #[cfg(target_os = "linux")]
    fn directory_descriptor(at_limit: bool) {
        use std::os::fd::AsRawFd;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("gone")).unwrap();
        let folder = fs::File::open(root.join("gone")).unwrap();
        fs::remove_dir(root.join("gone")).unwrap();
        let display = root.join("gone (deleted)");
        fs::write(&display, "decoy").unwrap();
        let mut payload = format!("/proc/self/fd/{}", folder.as_raw_fd());
        if at_limit {
            payload.insert_str(0, &"/".repeat(4095 - payload.len()));
        }
        let actual = rustix::fs::fstat(&folder).unwrap();
        assert!(super::same(&rustix::fs::stat(&payload).unwrap(), &actual));
        let route = Target::capture(CWD, &root.join("source"), payload.into()).unwrap();
        let (_, named) = route
            .resolve(|entry, flags| {
                if flags == AtFlags::SYMLINK_NOFOLLOW && entry.path == display {
                    fs::remove_file(&display)?;
                    symlink("missing", &display)?;
                }
                entry.inspect(flags)
            })
            .unwrap();
        assert!(super::same(&named, &actual));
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
