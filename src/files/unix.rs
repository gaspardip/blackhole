use super::{Path, PathBuf, fs, io, not_regular, read_checked};
use rustix::{
    fd::{AsFd, OwnedFd},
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

#[derive(Debug)]
pub(super) struct Target {
    dir: OwnedFd,
    path: PathBuf,
}

impl Target {
    fn capture(dir: impl AsFd, link: &Path, path: PathBuf) -> io::Result<Self> {
        #[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
        let access = OFlags::PATH;
        #[cfg(target_vendor = "apple")]
        let access = {
            const DARWIN_O_SEARCH: OFlags = OFlags::from_bits_retain(0x4000_0000);
            DARWIN_O_SEARCH
        };
        #[cfg(not(any(
            target_os = "linux",
            target_os = "android",
            target_os = "freebsd",
            target_vendor = "apple"
        )))]
        let access = OFlags::RDONLY;
        let parent = if path.is_absolute() {
            Path::new("/")
        } else {
            link.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
        };
        let flags = access | OFlags::DIRECTORY | OFlags::CLOEXEC;
        Ok(Self {
            dir: openat(dir, parent, flags, Mode::empty())?,
            path,
        })
    }

    fn inspect(&self, flags: AtFlags) -> io::Result<Stat> {
        Ok(statat(&self.dir, &self.path, flags)?)
    }

    pub(super) fn read(&self, named: &Stat) -> io::Result<Vec<u8>> {
        let file = open(&self.dir, &self.path)?;
        read_checked(file, &self.path, |file, _| Ok(same(named, &fstat(file)?)))
    }
}

pub(super) fn linked_source(path: &Path, target: PathBuf) -> io::Result<(Target, Stat)> {
    let first = Target::capture(CWD, path, target)?;
    let mut next = None;
    let unstable = || io::Error::other("use a regular file with a stable path");
    for _ in 0..40 {
        let at = next.as_ref().unwrap_or(&first);
        match readlinkat(&at.dir, &at.path, Vec::new()) {
            Ok(name) => {
                let payload = PathBuf::from(OsString::from_vec(name.into_bytes()));
                next = Some(Target::capture(&at.dir, &at.path, payload)?);
            }
            Err(Errno::INVAL) => {
                let named = at.inspect(AtFlags::SYMLINK_NOFOLLOW)?;
                if next.is_some() {
                    let expected = first.inspect(AtFlags::empty())?;
                    if FileType::from_raw_mode(named.st_mode) == FileType::Directory
                        && FileType::from_raw_mode(expected.st_mode) == FileType::RegularFile
                    {
                        return Err(io::ErrorKind::IsADirectory.into());
                    }
                    if !same(&expected, &named) {
                        return Err(unstable());
                    }
                }
                return Ok((next.unwrap_or(first), named));
            }
            Err(Errno::NOENT | Errno::NOTDIR) if next.is_some() => {
                let expected = first.inspect(AtFlags::empty())?;
                if FileType::from_raw_mode(expected.st_mode) == FileType::RegularFile {
                    return Err(unstable());
                }
                return Err(io::ErrorKind::NotFound.into());
            }
            Err(error) => return Err(error.into()),
        }
    }
    Err(Errno::LOOP.into())
}

pub(super) fn read_link(path: &Path, target: PathBuf) -> io::Result<Option<Vec<u8>>> {
    let (at, named) = linked_source(path, target)?;
    match FileType::from_raw_mode(named.st_mode) {
        FileType::RegularFile => at.read(&named).map(Some),
        FileType::Directory => Ok(None),
        _ => Err(io::Error::other("expected a regular file")),
    }
}
