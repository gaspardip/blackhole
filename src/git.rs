use crate::verdict::{Change, Kind};
use std::{
    collections::BTreeMap,
    env,
    ffi::{OsStr, OsString},
    io::{self, BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, ChildStdout, Command, ExitStatus, Stdio},
};

// The caller's git variables must not point at another repository or index, and a replace ref must not swap an object.
pub(crate) fn command() -> Command {
    let mut command = Command::new("git");
    for (name, _) in env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"GIT_") {
            command.env_remove(name);
        }
    }
    command.args([
        "--no-replace-objects",
        // The checkout's configuration names a program for each of these, and a call this crate makes would run it.
        "--no-lazy-fetch",
        "-c",
        "core.fsmonitor=false",
    ]);
    command
}
pub(crate) fn failure(status: ExitStatus, stderr: &[u8]) -> io::Error {
    // Only a signal sent from outside (HUP, INT, KILL, TERM) means git never judged; a crash could come from what it read.
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return if matches!(signal, 1 | 2 | 9 | 15) {
            crate::no_verdict(format!("git did not finish: {status}"))
        } else {
            crate::red(format!("git crashed: {status}"))
        };
    }
    io::Error::other(
        String::from_utf8_lossy(stderr)
            .lines()
            .next()
            .map_or_else(|| format!("git failed: {status}"), str::to_owned),
    )
}
// Git missing or unable to start is the machine's problem, never the checkout's.
fn start(error: &io::Error) -> io::Error {
    crate::no_verdict(format!("cannot run git: {error}"))
}
pub(crate) fn output(command: &mut Command) -> io::Result<Vec<u8>> {
    let out = crate::deadline::output(command).map_err(|e| start(&e))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(failure(out.status, &out.stderr))
    }
}
fn run(args: &[&str]) -> io::Result<String> {
    String::from_utf8(output(command().args(args))?).map_err(io::Error::other)
}
pub(crate) fn repository_root() -> io::Result<std::path::PathBuf> {
    if run(&["rev-parse", "--is-bare-repository"])? == "true\n" {
        let git_dir = run(&["rev-parse", "--absolute-git-dir"])?;
        std::fs::canonicalize(git_dir.strip_suffix('\n').unwrap_or(&git_dir))
    } else {
        crate::files::root()
    }
}

pub(crate) fn commit(rev: &str) -> io::Result<String> {
    let name = run(&[
        "rev-parse",
        "--verify",
        "--end-of-options",
        &format!("{rev}^{{commit}}"),
    ])?;
    Ok(name.trim_end().into())
}
pub(crate) fn ancestor(base: &str, head: &str) -> io::Result<bool> {
    let out = command()
        .args(["merge-base", "--is-ancestor", base, head])
        .output()
        .map_err(|e| start(&e))?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(failure(out.status, &out.stderr)),
    }
}

/// The commit HEAD named when it was resolved, read from the checkout root whatever directory the process is in.
pub(crate) struct Head<'a> {
    root: &'a Path,
    commit: String,
}
impl<'a> Head<'a> {
    /// None before the first commit.
    pub(crate) fn resolve(root: &'a Path) -> io::Result<Option<Self>> {
        let git = |args: &[&OsStr]| -> io::Result<(i32, Vec<u8>)> {
            let out = crate::deadline::output(command().current_dir(root).args(args))
                .map_err(|e| start(&e))?;
            let Some(code) = out.status.code() else {
                return Err(failure(out.status, &out.stderr));
            };
            let mut text = out.stdout;
            // A ref name may end in any byte git allows, so only git's own line end comes off.
            if text.last() == Some(&b'\n') {
                text.pop();
            }
            Ok((code, text))
        };
        let arg = OsStr::new;
        // Only exact lookups touch a ref name: rev-parse would search other spellings of it, so it sees only an id.
        let name = match git(&[arg("symbolic-ref"), arg("--quiet"), arg("HEAD")])? {
            (0, branch) => ref_name(branch)?,
            (1, _) => OsString::from("HEAD"),
            _ => {
                // The chain broke somewhere, so name its first hop for the fix.
                let first = match git(&[
                    arg("symbolic-ref"),
                    arg("--quiet"),
                    arg("--no-recurse"),
                    arg("HEAD"),
                ])? {
                    (0, first) => ref_name(first)?,
                    _ => OsString::from("HEAD"),
                };
                return Err(unreadable(&first));
            }
        };
        match git(&[arg("show-ref"), arg("--exists"), &name])?.0 {
            0 => {}
            2 => return Ok(None),
            _ => return Err(unreadable(&name)),
        }
        // Git's own message names the id it could not read.
        let id = output(command().current_dir(root).args([
            arg("show-ref"),
            arg("--verify"),
            arg("--hash"),
            &name,
        ]))?;
        let id = String::from_utf8(id).map_err(io::Error::other)?;
        let id = id.trim_end();
        let peeled = format!("{id}^{{commit}}");
        match git(&[
            arg("rev-parse"),
            arg("--verify"),
            arg("--quiet"),
            arg("--end-of-options"),
            arg(&peeled),
        ])? {
            (0, commit) => Ok(Some(Self {
                root,
                commit: String::from_utf8(commit).map_err(io::Error::other)?,
            })),
            _ => Err(io::Error::other(format!(
                "{} names {id}, which is not a commit git can read",
                name.to_string_lossy()
            ))),
        }
    }
    fn git(&self, args: &[&str]) -> io::Result<Vec<u8>> {
        output(command().current_dir(self.root).args(args))
    }
    /// The file this commit holds at `path`, reading only that path and the directories above it.
    pub(crate) fn policy(&self, path: &str) -> io::Result<Option<Vec<u8>>> {
        let listing = self.git(&[
            "ls-tree",
            "--full-tree",
            "-r",
            "-t",
            "-z",
            &self.commit,
            "--",
            path,
        ])?;
        let tree = Tree::parse(listing, &self.commit)?;
        tree.policy_blob(path)?
            .map(|id| self.git(&["cat-file", "blob", id]))
            .transpose()
    }
    /// The renames staged in the index since this commit.
    // The index holds the staged blobs, so no clean filter the checkout names runs on the working tree.
    pub(crate) fn staged_renames(&self) -> io::Result<Vec<Change>> {
        let raw = self.git(&[
            "diff",
            "--cached",
            "--no-relative",
            "--no-ext-diff",
            "--no-textconv",
            "--name-status",
            "-M",
            // Only renames move an allowance, and a conflict's unmerged status has no rename to give.
            "--diff-filter=R",
            "-z",
            &self.commit,
            "--",
        ])?;
        let mut fields = raw.split(|&b| b == 0).filter(|field| !field.is_empty());
        let mut changes = Vec::new();
        while let Some(status) = fields.next() {
            let (Some(from), Some(to)) = (fields.next(), fields.next()) else {
                return Err(io::Error::other("incomplete git diff"));
            };
            if status.first() != Some(&b'R') {
                return Err(io::Error::other("unexpected git diff status"));
            }
            // A path that is not UTF-8 is no ledger key, so its rename has no row to move.
            if let (Ok(from), Ok(to)) = (std::str::from_utf8(from), std::str::from_utf8(to)) {
                changes.push(Change {
                    kind: Kind::Moved(from.to_owned()),
                    path: to.to_owned(),
                });
            }
        }
        Ok(changes)
    }
}

fn unreadable(name: &OsStr) -> io::Error {
    io::Error::other(format!(
        "git cannot read {}, the ref HEAD names",
        name.to_string_lossy()
    ))
}

// Unix lets a ref name hold any byte git allows; elsewhere the OS needs it to be text.
fn ref_name(bytes: Vec<u8>) -> io::Result<OsString> {
    #[cfg(unix)]
    let name = Ok(std::os::unix::ffi::OsStringExt::from_vec(bytes));
    #[cfg(not(unix))]
    let name = String::from_utf8(bytes)
        .map(OsString::from)
        .map_err(io::Error::other);
    name
}

enum Entry {
    File(String),
    Link(String),
    Directory,
    Gitlink,
    Other,
}
enum Blob<'a> {
    File(&'a str),
    Absent,
    UnresolvedLink,
    Gitlink,
    // A link that ends at a directory or another kind of entry.
    NotFile,
}

pub(crate) struct Tree(BTreeMap<String, Entry>);
impl Tree {
    pub(crate) fn load(sha: &str) -> io::Result<Self> {
        Self::parse(
            output(command().args(["ls-tree", "--full-tree", "-r", "-t", "-z", sha]))?,
            sha,
        )
    }
    fn parse(listing: Vec<u8>, sha: &str) -> io::Result<Self> {
        let mut entries = BTreeMap::new();
        let listing = String::from_utf8(listing)
            .map_err(|_| crate::red(format!("commit {sha} has a path that is not valid UTF-8")))?;
        for line in listing.split_terminator('\0') {
            let (header, path) = line
                .split_once('\t')
                .ok_or_else(|| io::Error::other("invalid git tree"))?;
            let parts: Vec<_> = header.split(' ').collect();
            let &[mode, kind, id] = parts.as_slice() else {
                return Err(io::Error::other("invalid tree entry"));
            };
            let entry = match (kind, mode) {
                ("blob", "100644" | "100755") => Entry::File(id.into()),
                ("blob", "120000") => Entry::Link(id.into()),
                ("tree", _) => Entry::Directory,
                ("commit", "160000") => Entry::Gitlink,
                _ => Entry::Other,
            };
            entries.insert(path.into(), entry);
        }
        Ok(Self(entries))
    }
    // Local check refuses a `.blackhole` that is not a directory, so a commit cannot hide its policy files behind one.
    pub(crate) fn policy(&self, path: &str, batch: &mut Batch) -> io::Result<Option<Vec<u8>>> {
        self.policy_blob(path)?.map(|id| batch.read(id)).transpose()
    }
    fn policy_blob(&self, path: &str) -> io::Result<Option<&str>> {
        if path.starts_with(".blackhole/")
            && self
                .0
                .get(".blackhole")
                .is_some_and(|entry| !matches!(entry, Entry::Directory))
        {
            return Err(crate::red(
                ".blackhole must be a directory; make it a directory or remove it",
            ));
        }
        match self.0.get(path) {
            None => Ok(None),
            Some(Entry::File(id)) => Ok(Some(id)),
            Some(_) => Err(crate::red(format!(
                "{} must be a regular blob",
                crate::diagnostic_text(path)
            ))),
        }
    }
    pub(crate) fn paths(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
    /// The regular files with their blob ids; a link is none.
    #[cfg(feature = "development-rules")]
    pub(crate) fn files(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().filter_map(|(path, entry)| match entry {
            Entry::File(id) => Some((path.as_str(), id.as_str())),
            _ => None,
        })
    }
    pub(crate) fn repository_paths(
        &self,
        batch: &mut Batch,
    ) -> io::Result<crate::packs::boundary::RepositoryPaths> {
        let mut paths = crate::packs::boundary::RepositoryPaths::default();
        for (name, entry) in &self.0 {
            let path = std::path::Path::new("/").join(name);
            match entry {
                Entry::File(_) => {
                    paths.files.insert(path);
                }
                Entry::Link(id) => {
                    let target = String::from_utf8(batch.read(id)?).map_err(|_| {
                        crate::red(format!(
                            "{}: link target is not valid UTF-8",
                            crate::diagnostic_text(name)
                        ))
                    })?;
                    paths.links.insert(path, target.into());
                }
                Entry::Directory | Entry::Gitlink | Entry::Other => (),
            }
        }
        Ok(paths)
    }

    pub(crate) fn blob(&self, path: &str, batch: &mut Batch) -> io::Result<Option<&str>> {
        match self.resolve_blob(path, batch)? {
            Blob::File(id) => Ok(Some(id)),
            // A source name must hold source, or a link to a directory would leave it unjudged.
            Blob::NotFile if crate::coverage::source_name(path) => Err(crate::red(format!(
                "{}: link does not point at a file; point the link at a file in the commit or remove it",
                crate::diagnostic_text(path)
            ))),
            Blob::Gitlink if crate::coverage::source_name(path) => Err(crate::red(format!(
                "{}: gitlink at a source path; replace it with a regular file or move the submodule",
                crate::diagnostic_text(path)
            ))),
            Blob::Absent | Blob::Gitlink | Blob::NotFile => Ok(None),
            Blob::UnresolvedLink => Err(crate::red(format!(
                "{}: link target is not in the commit; point the link at a file in the commit or remove it",
                crate::diagnostic_text(path)
            ))),
        }
    }

    // A base link without a target has no inventory to compare.
    pub(crate) fn historical_blob(
        &self,
        path: &str,
        batch: &mut Batch,
    ) -> io::Result<Option<&str>> {
        match self.resolve_blob(path, batch)? {
            Blob::File(id) => Ok(Some(id)),
            Blob::Absent | Blob::UnresolvedLink | Blob::Gitlink | Blob::NotFile => Ok(None),
        }
    }

    fn resolve_blob(&self, path: &str, batch: &mut Batch) -> io::Result<Blob<'_>> {
        match self.0.get(path) {
            Some(Entry::File(id)) => Ok(Blob::File(id)),
            Some(Entry::Link(_)) => self.follow(path, batch),
            Some(Entry::Gitlink) => Ok(Blob::Gitlink),
            _ => Ok(Blob::Absent),
        }
    }

    fn follow(&self, link: &str, batch: &mut Batch) -> io::Result<Blob<'_>> {
        let mut pending: Vec<String> = link.rsplit('/').map(str::to_owned).collect();
        let mut done: Vec<String> = Vec::new();
        let mut hops = 0;
        while let Some(part) = pending.pop() {
            match part.as_str() {
                "" | "." => continue,
                ".." => {
                    if done.pop().is_none() {
                        return Ok(Blob::UnresolvedLink);
                    }
                    continue;
                }
                _ => done.push(part),
            }
            match (self.0.get(&done.join("/")), pending.is_empty()) {
                (Some(Entry::Link(id)), _) => {
                    hops += 1;
                    let Ok(target) = String::from_utf8(batch.read(id)?) else {
                        return Ok(Blob::UnresolvedLink);
                    };
                    // Linux gives up after forty links too.
                    if hops > 40 || target.starts_with('/') {
                        return Ok(Blob::UnresolvedLink);
                    }
                    done.pop();
                    pending.extend(target.rsplit('/').map(str::to_owned));
                }
                (Some(Entry::File(id)), true) => return Ok(Blob::File(id)),
                (Some(Entry::Directory | Entry::Gitlink | Entry::Other), true) => {
                    return Ok(Blob::NotFile);
                }
                (Some(Entry::Directory | Entry::Gitlink | Entry::Other), false) => {}
                _ => return Ok(Blob::UnresolvedLink),
            }
        }
        Ok(Blob::NotFile)
    }
}

pub(crate) fn changes(base: &str, head: &str) -> io::Result<Vec<Change>> {
    parse_changes(&run(&[
        // A rename is scored by the attributes of its files, and the working tree's are not part of either commit.
        &format!("--attr-source={base}"),
        "diff",
        "--no-relative",
        "--no-ext-diff",
        "--no-textconv",
        "--name-status",
        "-M",
        "-z",
        base,
        head,
        "--",
    ])?)
}

fn parse_changes(raw: &str) -> io::Result<Vec<Change>> {
    let mut fields = raw.split_terminator('\0');
    let mut changes = Vec::new();
    while let Some(status) = fields.next() {
        let mut path = || {
            fields
                .next()
                .map(str::to_owned)
                .ok_or_else(|| io::Error::other("incomplete git diff"))
        };
        let kind = match status.as_bytes().first() {
            Some(b'A') => Kind::Added,
            Some(b'D') => Kind::Deleted,
            Some(b'M' | b'T') => Kind::Edited,
            Some(b'R') => Kind::Moved(path()?),
            _ => return Err(io::Error::other("unexpected git diff status")),
        };
        changes.push(Change {
            kind,
            path: path()?,
        });
    }
    Ok(changes)
}

pub(crate) struct Batch {
    child: Child,
    reader: BufReader<ChildStdout>,
    terminal: Option<io::Error>,
}
impl Batch {
    pub(crate) fn start() -> io::Result<Self> {
        let mut child = command()
            .args(["cat-file", "--batch-command"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| start(&e))?;
        let reader = BufReader::new(
            child
                .stdout
                .take()
                .ok_or_else(|| io::Error::other("missing git stdout"))?,
        );
        Ok(Self {
            child,
            reader,
            terminal: None,
        })
    }
    pub(crate) fn read(&mut self, id: &str) -> io::Result<Vec<u8>> {
        self.query("contents", id, |reader, size| {
            let mut bytes = vec![0; size];
            reader.read_exact(&mut bytes)?;
            let mut nl = [0];
            reader.read_exact(&mut nl)?;
            if nl != *b"\n" {
                return Err(io::Error::other("invalid git blob terminator"));
            }
            Ok(bytes)
        })
    }

    pub(crate) fn size(&mut self, id: &str) -> io::Result<usize> {
        self.query("info", id, |_, size| Ok(size))
    }

    fn query<T>(
        &mut self,
        action: &str,
        id: &str,
        receive: impl FnOnce(&mut BufReader<ChildStdout>, usize) -> io::Result<T>,
    ) -> io::Result<T> {
        if let Some(error) = &self.terminal {
            return Err(repeat(error));
        }
        let result = self
            .header(action, id)
            .and_then(|size| receive(&mut self.reader, size));
        match result {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe
                ) =>
            {
                let status = self.child.wait()?;
                let error = if status.success() {
                    e
                } else {
                    failure(status, b"git cat-file failed")
                };
                self.terminal = Some(repeat(&error));
                Err(error)
            }
            result => result,
        }
    }

    fn header(&mut self, action: &str, id: &str) -> io::Result<usize> {
        let input = self
            .child
            .stdin
            .as_mut()
            .ok_or_else(|| io::Error::other("missing git stdin"))?;
        writeln!(input, "{action} {id}")?;
        let mut line = String::new();
        self.reader.read_line(&mut line)?;
        if !line.ends_with('\n') {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "incomplete git blob header",
            ));
        }
        let header: Vec<_> = line.split_ascii_whitespace().collect();
        let &[oid, "blob", size] = header.as_slice() else {
            return Err(io::Error::other("missing or invalid git blob"));
        };
        if oid != id {
            return Err(io::Error::other("unexpected git blob"));
        }
        size.parse().map_err(io::Error::other)
    }
    pub(crate) fn finish(mut self) -> io::Result<()> {
        // A read already reported this failure, so waiting again would discard the gates found.
        if self.terminal.is_some() {
            return Ok(());
        }
        let status = self.child.wait()?;
        if status.success() {
            Ok(())
        } else {
            Err(failure(status, b"git cat-file failed"))
        }
    }
}
// A large extensionless blob only needs its first two bytes to decide if coverage applies.
pub(crate) fn shebang(id: &str) -> io::Result<bool> {
    let mut child = command()
        .args(["cat-file", "blob", id])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| start(&e))?;
    let mut prefix = [0; 2];
    let read = child.stdout.take().unwrap().read_exact(&mut prefix);
    if read.is_ok() {
        let _ = child.kill();
        child.wait()?;
        return Ok(prefix == *b"#!");
    }
    let status = child.wait()?;
    if status.success() {
        read.map(|()| false)
    } else {
        Err(failure(status, b"git cat-file failed"))
    }
}

fn repeat(error: &io::Error) -> io::Error {
    match crate::mark(error) {
        Some(fault) => crate::classified(fault, error),
        None => io::Error::new(error.kind(), error.to_string()),
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
