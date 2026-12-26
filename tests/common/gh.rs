use std::{
    ffi::OsString,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

/// What init and canary print for owner/repo on github.com when GitHub needs an event policy to start the judge.
pub const ALLOW_STEP: &str = r#"In a public repository GitHub starts the judge only when an Actions event policy allows pull_request_target for .github/workflows/blackhole.yml; unless one already does, an admin runs: echo '{"name":"blackhole judge","enforcement":"active","conditions":{"workflow_path":{"include":[".github/workflows/blackhole.yml"],"exclude":[]}},"rules":[{"type":"restrict_action_events","parameters":{"allowed_events":["pull_request_target"]}}]}' | gh api --hostname github.com --method POST repos/owner/repo/actions/policies --input -"#;

/// A `gh` on PATH that records every call and answers from canned responses keyed by method and endpoint.
/// An endpoint registered with `SHA` or `blackhole-canary-N` answers for any commit SHA or canary branch.
pub struct FakeGh {
    dir: TempDir,
}

const SCRIPT: &str = r#"#!/bin/sh
dir=@DIR@
printf '%s\n' "$*" >> "$dir/calls"
last= method=GET query= prev=
for arg; do
  case $prev in
    --method) method=$arg; prev=; continue ;;
    --jq) query=$arg; prev=; continue ;;
  esac
  case $arg in
    --method|--jq) prev=$arg ;;
    repos/*|user) last=$arg ;;
  esac
done
key() { printf '%s %s' "$method" "$1" | LC_ALL=C tr -c 'A-Za-z0-9._-' '_'; }
file="$dir/responses/$(key "$last")"
# A commit SHA or a canary branch name in the endpoint can be answered by one response for all of them.
[ -f "$file" ] || file="$dir/responses/$(key "$(printf '%s' "$last" | sed -E 's/[0-9a-f]{40}/SHA/g; s/blackhole-canary-[0-9]+(-[0-9]+)?/blackhole-canary-N/g')")"
if [ ! -f "$file" ]; then
  echo "fake gh: no response for $method $last" >&2
  exit 1
fi
[ ! -f "$file.err" ] || cat "$file.err" >&2
status=$(cat "$file.exit")
# gh 2.97 and newer refuse to print a body with terminal escape sequences unless asked to.
if [ -n "$FAKE_GH_BEFORE_2_97" ]; then
  case " $* " in
    *" --allow-escape-sequences "*)
      printf 'unknown flag: --allow-escape-sequences\n\nUsage:  gh api <endpoint> [flags]\n' >&2
      exit 1
      ;;
  esac
elif [ "$status" = 0 ] && sed '1,/^[[:space:]]*$/d' "$file" | grep -q "$(printf '\033')"; then
  case " $* " in
    *" --allow-escape-sequences "*) ;;
    *)
      case " $* " in *" -i "*) sed '/^[[:space:]]*$/q' "$file" ;; esac
      echo "the response contains terminal escape sequences; pass --allow-escape-sequences to output it anyway" >&2
      exit 1
      ;;
  esac
fi
if [ -n "$query" ] && [ "$status" = 0 ]; then
  sed '1,/^[[:space:]]*$/d' "$file" | jq -r "$query" || exit 1
else
  case " $* " in
    *" -i "*) cat "$file" ;;
    *) sed '1,/^[[:space:]]*$/d' "$file" ;;
  esac
fi
exit "$status"
"#;

fn key(method: &str, endpoint: &str) -> String {
    format!("{method} {endpoint}")
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"._-".contains(&b) {
                char::from(b)
            } else {
                '_'
            }
        })
        .collect()
}

fn sidecar(file: &Path, extension: &str) -> PathBuf {
    PathBuf::from(format!("{}.{extension}", file.display()))
}

impl FakeGh {
    /// # Panics
    /// Panics when the fake cannot be written.
    #[must_use]
    pub fn new() -> Self {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("bin")).unwrap();
        fs::create_dir_all(dir.path().join("responses")).unwrap();
        fs::write(dir.path().join("calls"), "").unwrap();
        let quoted = format!("'{}'", dir.path().display());
        let gh = dir.path().join("bin/gh");
        fs::write(&gh, SCRIPT.replace("@DIR@", &quoted)).unwrap();
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        Self { dir }
    }

    /// PATH with the fake first.
    ///
    /// # Panics
    /// Panics when PATH is unset.
    #[must_use]
    pub fn path(&self) -> OsString {
        let mut paths = vec![self.dir.path().join("bin")];
        paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
        std::env::join_paths(paths).unwrap()
    }

    fn file(&self, method: &str, endpoint: &str) -> PathBuf {
        self.dir
            .path()
            .join("responses")
            .join(key(method, endpoint))
    }

    /// Answers like `gh api -i`: status line, headers, a blank line and the body, exiting 1 on an error status as gh does.
    ///
    /// # Panics
    /// Panics when the response cannot be written.
    pub fn respond(
        &self,
        method: &str,
        endpoint: &str,
        status: u16,
        headers: &[(&str, &str)],
        body: &[u8],
    ) {
        let mut raw = format!("HTTP/2.0 {status} Canned\r\n").into_bytes();
        for (name, value) in headers {
            raw.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
        }
        raw.extend_from_slice(b"Content-Type: application/json\r\n\r\n");
        raw.extend_from_slice(body);
        let file = self.file(method, endpoint);
        fs::write(&file, raw).unwrap();
        let exit = if (200..300).contains(&status) {
            "0"
        } else {
            "1"
        };
        fs::write(sidecar(&file, "exit"), exit).unwrap();
        let _ = fs::remove_file(sidecar(&file, "err"));
    }

    /// Fails without a response, as gh does when it cannot reach GitHub or has no sign-in.
    ///
    /// # Panics
    /// Panics when the response cannot be written.
    pub fn fail(&self, method: &str, endpoint: &str, exit: i32, stderr: &str) {
        let file = self.file(method, endpoint);
        fs::write(&file, "").unwrap();
        fs::write(sidecar(&file, "exit"), exit.to_string()).unwrap();
        fs::write(sidecar(&file, "err"), stderr).unwrap();
    }

    /// # Panics
    /// Panics when the log cannot be read.
    #[must_use]
    pub fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.path().join("calls"))
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

impl Default for FakeGh {
    fn default() -> Self {
        Self::new()
    }
}
