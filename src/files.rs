use std::{
    collections::{BTreeSet, HashMap, HashSet},
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

fn git(dir: &Path, args: &[&str]) -> io::Result<Vec<u8>> {
    crate::git::output(crate::git::command().args(args).current_dir(dir))
}

// Cache one parent so a batch stays bounded even under a long directory path.
pub(crate) type Seen = Option<(PathBuf, PathBuf)>;

// Links in the directories are followed as the filesystem follows them. The last name stays as written so a link can be selected.
// Directories that are gone stay as written too, so the ledger rows under them can still be selected.
pub(crate) fn resolve(path: &Path, seen: &mut Seen) -> io::Result<PathBuf> {
    let absent = |e: &io::Error| {
        matches!(
            e.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        )
    };
    let mut gone = Vec::new();
    let mut at = path;
    let mut found = loop {
        let Some((parent, name)) = at.parent().zip(at.file_name()) else {
            break fs::canonicalize(at)?;
        };
        gone.push(name);
        if let Some((dir, real)) = seen
            && dir == parent
        {
            break real.clone();
        }
        match fs::canonicalize(parent) {
            // A link that points nowhere is an entry, and a name that cannot be looked at is an error: neither is a directory that is gone.
            Err(e) if absent(&e) && fs::symlink_metadata(parent).is_err_and(|e| absent(&e)) => {
                at = parent;
            }
            dir => {
                let real = dir?;
                *seen = Some((parent.to_owned(), real.clone()));
                break real;
            }
        }
    };
    found.extend(gone.into_iter().rev());
    Ok(found)
}

// Found once per run: a repository that appears under the tree later must not move the ledger.
pub(crate) fn root() -> io::Result<PathBuf> {
    let cwd = env::current_dir()?;
    let dir = nearest_checkout(&cwd)?.ok_or_else(|| crate::usage("not inside a git checkout"))?;
    let output = git(&cwd, &["rev-parse", "--show-toplevel"])?;
    let top = std::str::from_utf8(output.strip_suffix(b"\n").unwrap_or(&output))
        .map_err(io::Error::other)?;
    let top = fs::canonicalize(top)?;
    // `core.worktree` can send git anywhere, so its answer must be where the nearest `.git` sits.
    if fs::canonicalize(dir)? == top {
        return Ok(top);
    }
    Err(crate::red(format!(
        "checkout root mismatch: git reports {}, but the nearest .git is in {}; make core.worktree name this checkout or remove the stray .git",
        crate::diagnostic_text(&top.to_string_lossy()),
        crate::diagnostic_text(&dir.to_string_lossy()),
    )))
}

// Only a search that finds no `.git` at all establishes that; a failed search or a broken marker may still be a checkout.
pub(crate) fn outside_checkout() -> bool {
    env::current_dir().is_ok_and(|cwd| nearest_checkout(&cwd).is_ok_and(|dir| dir.is_none()))
}

fn nearest_checkout(cwd: &Path) -> io::Result<Option<&Path>> {
    for dir in cwd.ancestors() {
        match dir.join(".git").symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
            Ok(_) => return Ok(Some(dir)),
        }
    }
    Ok(None)
}

// Held while the ledger is read and replaced, so two runs cannot interleave.
// The lock is on the root itself: a lock file would have to live in the tree or in a git directory that can be anywhere.
pub(crate) fn lock(root: &Path) -> io::Result<fs::File> {
    // shortcut: Windows cannot open a directory this way, lock a file under the root when Windows is supported
    let dir = fs::File::open(root)?;
    dir.lock()?;
    Ok(dir)
}

// A manifest can go away or turn into a directory between the listing and the check.
pub(crate) fn is_file(path: &Path) -> io::Result<bool> {
    match fs::metadata(path) {
        Ok(meta) => Ok(meta.is_file()),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound
                    | io::ErrorKind::NotADirectory
                    | io::ErrorKind::IsADirectory
            ) =>
        {
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

#[cfg(unix)]
fn link_path(path: &Path, target: &Path) -> io::Result<PathBuf> {
    use std::os::unix::ffi::OsStrExt;

    let mut captured = path.with_file_name(target);
    if captured.as_os_str().len() >= libc::PATH_MAX as usize && target.is_relative() {
        let mut dir = path.parent().expect("source has a name").to_owned();
        let mut rest = target.components();
        while dir.as_os_str().len() + rest.as_path().as_os_str().len() + 1
            >= libc::PATH_MAX as usize
        {
            let Some(part) = rest.next() else {
                break;
            };
            dir = fs::canonicalize(dir.join(part))?;
        }
        captured = dir.join(rest.as_path());
        let bytes = target.as_os_str().as_bytes();
        if bytes.ends_with(b"/") || bytes.ends_with(b"/.") {
            captured.push("");
        }
    }
    Ok(captured)
}

#[cfg(unix)]
fn linked_source(path: &Path, target: &Path) -> io::Result<(PathBuf, fs::Metadata)> {
    let first = link_path(path, target)?;
    let mut at = first.clone();
    for _ in 0..40 {
        match fs::read_link(&at) {
            Ok(next) => at = link_path(&at, &next)?,
            Err(error) if error.kind() == io::ErrorKind::InvalidInput => {
                if at == first {
                    let named = fs::symlink_metadata(&at)?;
                    return Ok((at, named));
                }
                let expected = fs::metadata(&first)?;
                let named = fs::symlink_metadata(&at)?;
                if named.is_dir() && expected.is_file() {
                    return Err(io::ErrorKind::IsADirectory.into());
                }
                if !same(&expected, &named) {
                    return Err(io::Error::other("use a regular file with a stable path"));
                }
                return Ok((at, named));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if at != first && fs::metadata(&first)?.is_file() {
                    return Err(io::Error::other("use a regular file with a stable path"));
                }
                return Err(error);
            }
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::from_raw_os_error(libc::ELOOP))
}

#[cfg(unix)]
fn source(path: PathBuf) -> io::Result<(PathBuf, fs::Metadata, bool)> {
    match fs::read_link(&path) {
        Ok(target) => {
            let (at, meta) = linked_source(&path, &target)?;
            Ok((at, meta, true))
        }
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => {
            let meta = fs::symlink_metadata(&path)?;
            Ok((path, meta, false))
        }
        Err(error) => Err(error),
    }
}

#[cfg(not(unix))]
fn source(path: PathBuf) -> io::Result<(PathBuf, fs::Metadata, bool)> {
    let meta = fs::symlink_metadata(&path)?;
    let link = meta.is_symlink();
    let meta = if link { fs::metadata(&path)? } else { meta };
    Ok((path, meta, link))
}

// A link to a file is read under the link's name, or a link could hide what kind of file it is.
pub(crate) fn read(root: &Path, name: &str) -> io::Result<Option<Vec<u8>>> {
    let path = root.join(name);
    crate::deadline::activity(|| format!("reading {}", crate::diagnostic_text(name)));
    let found = source(path).and_then(|(path, meta, link)| {
        if meta.is_file() {
            #[cfg(unix)]
            {
                read_regular(&path, &meta).map(Some)
            }
            #[cfg(not(unix))]
            {
                fs::read(&path).map(Some)
            }
        } else if meta.is_dir() && (link || !tracked_file(root, name)?) {
            Ok(None)
        } else {
            Err(io::Error::other("expected a regular file"))
        }
    });
    match found {
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(None)
        }
        Err(e) if e.kind() == io::ErrorKind::IsADirectory && !tracked_file(root, name)? => Ok(None),
        other => other,
    }
}

fn tracked_file(root: &Path, name: &str) -> io::Result<bool> {
    let entries = git(
        root,
        &[
            "--literal-pathspecs",
            "ls-files",
            "--stage",
            "-z",
            "--",
            name,
        ],
    )?;
    Ok(entries.split(|&b| b == 0).any(|entry| {
        let mut fields = entry.splitn(2, |&b| b == b'\t');
        fields
            .next()
            .is_some_and(|mode| !mode.starts_with(b"160000 "))
            && fields.next() == Some(name.as_bytes())
    }))
}

// What two names of one file share, wherever a link or a second name leads to it.
#[cfg(unix)]
pub(crate) fn identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(path)
        .ok()
        .filter(fs::Metadata::is_file)
        .map(|m| (m.dev(), m.ino()))
}

// shortcut: std gives no file identity elsewhere, so there a second hard link is a different file; compare volume and file index when Windows is supported
#[cfg(not(unix))]
pub(crate) fn identity(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path)
        .ok()
        .filter(|target| target.is_file())
}

#[cfg(unix)]
pub(crate) fn same(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    (a.dev(), a.ino()) == (b.dev(), b.ino())
}

// shortcut: std gives no file identity elsewhere, so there a link swapped in after the look is followed; compare volume and file index when Windows is supported
#[cfg(not(unix))]
fn same(_: &fs::Metadata, _: &fs::Metadata) -> bool {
    true
}

pub(crate) const LEDGER_PATH: &str = ".blackhole/ledger";
pub(crate) const OBJECTIONS_PATH: &str = ".blackhole/objections";

// A policy file is read only as a regular file: a link would point it outside the repository.
pub(crate) fn policy(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let Some(named) = regular(path)? else {
        return Ok(None);
    };
    match read_regular(path, &named) {
        Err(error) if error.kind() == io::ErrorKind::IsADirectory => Err(not_regular(path)),
        result => result.map(Some),
    }
}

fn read_regular(path: &Path, named: &fs::Metadata) -> io::Result<Vec<u8>> {
    let mut options = fs::File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let mut file = match options.open(path) {
        #[cfg(unix)]
        Err(error) if error.raw_os_error() == Some(libc::ELOOP) => return Err(not_regular(path)),
        result => result?,
    };
    let opened = file.metadata()?;
    if opened.is_dir() {
        return Err(io::ErrorKind::IsADirectory.into());
    }
    if !opened.is_file() || !same(named, &opened) {
        return Err(not_regular(path));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn not_regular(path: &Path) -> io::Error {
    crate::red(format!("{} must be a regular file", path.display()))
}

#[cfg(all(test, unix))]
mod checked_reads {
    use super::{fs, io, linked_source, read_regular};
    use std::os::unix::fs::symlink;

    #[test]
    fn the_captured_target_survives_replacement_of_the_source_link() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("alias");
        let original = dir.path().join("original");
        fs::write(&original, "initial").unwrap();
        symlink("original", &path).unwrap();
        let captured = fs::read_link(&path).unwrap();
        symlink("other", dir.path().join("new")).unwrap();
        fs::rename(dir.path().join("new"), &path).unwrap();
        let (resolved, named) = linked_source(&path, &captured).unwrap();
        assert_eq!(
            fs::canonicalize(&resolved).unwrap(),
            fs::canonicalize(&original).unwrap()
        );
        assert_eq!(read_regular(&resolved, &named).unwrap(), b"initial");
        fs::remove_file(&original).unwrap();
        assert_eq!(
            read_regular(&resolved, &named).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        assert_eq!(
            linked_source(&path, &captured).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_long_relative_payload_does_not_need_to_fit_an_absolute_path() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("file"), "initial").unwrap();
        let target = format!("{}file", "./".repeat(2040));
        symlink(target, root.join("alias")).unwrap();
        assert_eq!(super::read(root, "alias").unwrap().unwrap(), b"initial");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_trailing_directory_requirement_survives_a_long_relative_link() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("file"), "initial").unwrap();
        for (name, suffix) in [("slash", "/"), ("dot", "/.")] {
            symlink(
                format!("{}file{suffix}", "./".repeat(2040)),
                root.join(name),
            )
            .unwrap();
            assert_eq!(super::read(root, name).unwrap(), None);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_display_name_of_a_deleted_file_cannot_substitute_for_its_descriptor() {
        use std::os::fd::AsRawFd;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = fs::File::create(root.join("gone")).unwrap();
        fs::remove_file(root.join("gone")).unwrap();
        fs::write(root.join("gone (deleted)"), "other").unwrap();
        symlink(
            format!("/proc/self/fd/{}", file.as_raw_fd()),
            root.join("alias"),
        )
        .unwrap();
        let error = super::read(root, "alias").unwrap_err();
        assert_eq!(error.to_string(), "use a regular file with a stable path");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_short_link_can_reach_beyond_the_absolute_path_limit() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let component = "a".repeat(250);
        let mut parent = root.to_owned();
        for _ in 0..15 {
            parent.push(&component);
            fs::create_dir(&parent).unwrap();
        }
        symlink(parent, root.join("jump")).unwrap();
        let tail = format!("jump/{component}/{component}/file");
        let file = root.join(&tail);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "deep").unwrap();
        symlink(tail, root.join("alias")).unwrap();
        assert_eq!(super::read(root, "alias").unwrap().unwrap(), b"deep");
    }

    #[test]
    fn reject_a_final_link_even_when_it_points_to_the_inspected_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source.ts");
        fs::write(&path, "original").unwrap();
        let named = fs::symlink_metadata(&path).unwrap();
        fs::rename(&path, dir.path().join("original")).unwrap();
        symlink("original", &path).unwrap();
        assert!(read_regular(&path, &named).is_err());
    }

    #[test]
    fn detect_replacement_before_reading_and_preserve_directory_errors() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        fs::write(&file, "initial").unwrap();
        let named = fs::symlink_metadata(&file).unwrap();
        let other = dir.path().join("other");
        fs::write(&other, "changed").unwrap();
        assert!(read_regular(&other, &named).is_err());
        assert_eq!(
            read_regular(dir.path(), &named).unwrap_err().kind(),
            io::ErrorKind::IsADirectory
        );
    }

    #[test]
    fn a_fifo_replacement_cannot_wait_for_a_writer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        fs::write(&path, "initial").unwrap();
        let named = fs::symlink_metadata(&path).unwrap();
        fs::rename(&path, dir.path().join("original")).unwrap();
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(read_regular(&path, &named)).unwrap());
        assert!(
            rx.recv_timeout(std::time::Duration::from_secs(5))
                .unwrap()
                .is_err()
        );
    }
}

pub(crate) fn regular(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(Some(meta)),
        Ok(_) => Err(not_regular(path)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[derive(Default)]
pub(crate) struct Listing<'a> {
    pub names: Vec<String>,
    pub rows: Option<HashSet<&'a str>>,
    pub unmatched: Option<PathBuf>,
}

pub(crate) fn list<'a>(
    root: &Path,
    cwd: &Path,
    paths: &[PathBuf],
    rows: impl Iterator<Item = &'a str>,
) -> io::Result<Listing<'a>> {
    if paths.is_empty() {
        return Ok(Listing {
            names: listed(root, [Path::new(".")])?,
            ..Listing::default()
        });
    }
    let mut queries = BTreeSet::new();
    let mut wanted = HashMap::new();
    let mut unmatched = None;
    let mut seen = None;
    for path in paths {
        let named = cwd.join(path);
        let real = resolve(&named, &mut seen).map_err(|e| {
            crate::unresolvable(&crate::diagnostic_text(&named.to_string_lossy()), &e)
        })?;
        let literal = named.strip_prefix(root).ok().filter(|p| {
            !p.components()
                .any(|part| part == std::path::Component::ParentDir)
        });
        if literal.is_some() || real.starts_with(root) {
            queries.extend(literal.map(|p| p.components().collect::<PathBuf>()));
            queries.extend(real.strip_prefix(root).ok().map(Path::to_owned));
            wanted.insert(real, false);
        } else {
            unmatched.get_or_insert(real);
        }
    }
    let mut select = |name: &str| {
        let named = root.join(name);
        let real = resolve(&named, &mut seen).ok();
        let mut hit = false;
        for path in named
            .ancestors()
            .chain(real.iter().flat_map(|p| p.ancestors()))
        {
            if let Some(matched) = wanted.get_mut(path) {
                *matched = true;
                hit = true;
            }
        }
        hit
    };
    let rows: HashSet<_> = rows.filter(|name| select(name)).collect();
    queries.extend(rows.iter().map(PathBuf::from));
    let names = listed(root, queries.iter().map(PathBuf::as_path))?;
    for name in &names {
        select(name);
    }
    let unmatched = unmatched.or_else(|| {
        wanted
            .into_iter()
            .filter_map(|(path, hit)| (!hit).then_some(path))
            .min()
    });
    Ok(Listing {
        names,
        rows: Some(rows),
        unmatched,
    })
}

fn listed<'a>(root: &Path, paths: impl IntoIterator<Item = &'a Path>) -> io::Result<Vec<String>> {
    listed_matching(root, paths, |_| true)
}

pub(crate) fn listed_matching<'a>(
    root: &Path,
    paths: impl IntoIterator<Item = &'a Path>,
    mut matches: impl FnMut(&Path) -> bool,
) -> io::Result<Vec<String>> {
    let paths: Vec<_> = paths
        .into_iter()
        .map(|path| {
            if path == Path::new("") {
                Path::new(".")
            } else {
                path
            }
        })
        .collect();
    // Use one argument budget for both short names and paths near the filesystem limit.
    let longest = paths.iter().map(|p| p.as_os_str().len()).max().unwrap_or(0);
    let batch = (64 * 1024 / (longest + 16)).max(1);
    let mut selected = Vec::new();
    for paths in paths.chunks(batch) {
        let names = crate::git::output(
            crate::git::command()
                .current_dir(root)
                .arg("--literal-pathspecs")
                .args(["ls-files", "-co", "--exclude-standard", "-z", "--"])
                .args(paths),
        )?;
        for name in names.split(|&b| b == 0).filter(|name| !name.is_empty()) {
            #[cfg(unix)]
            {
                use std::os::unix::ffi::OsStrExt;
                if !matches(Path::new(std::ffi::OsStr::from_bytes(name))) {
                    continue;
                }
            }
            let name = std::str::from_utf8(name).map_err(|_| {
                crate::red(format!("path is not valid UTF-8: {}", name.escape_ascii()))
            })?;
            #[cfg(not(unix))]
            if !matches(Path::new(name)) {
                continue;
            }
            selected.push(name.to_owned());
        }
    }
    selected.sort_unstable();
    selected.dedup();
    Ok(selected)
}

pub(crate) fn repository_paths<'a>(
    root: &Path,
    names: impl Iterator<Item = &'a str>,
) -> io::Result<crate::packs::boundary::RepositoryPaths> {
    let mut paths = crate::packs::boundary::RepositoryPaths::default();
    for name in names {
        let real = root.join(name);
        let virtual_path = Path::new("/").join(name);
        match fs::symlink_metadata(&real) {
            Ok(meta) if meta.is_symlink() => {
                let target = fs::read_link(&real).map_err(|e| crate::unreadable(name, &e))?;
                let target = match target.strip_prefix(root) {
                    Ok(local) => {
                        let up: PathBuf =
                            Path::new(name).components().skip(1).map(|_| "..").collect();
                        up.join(local)
                    }
                    Err(_) => target,
                };
                paths.links.insert(virtual_path, target);
            }
            Ok(meta) if meta.is_file() => {
                paths.files.insert(virtual_path);
            }
            Ok(_) => (),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) => {}
            Err(e) => return Err(crate::unreadable(name, &e)),
        }
    }
    Ok(paths)
}
