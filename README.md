# blackhole

Rules that coding agents cannot talk their way around.

Rico Mariani's "pit of success" asks that the wrong thing be annoying but not
impossible. blackhole removes "not impossible": no disable comments, no rule
that can be switched off, and a judge the agent cannot edit.

Status: pre-release. 0.0.0 is a bootstrap build on npm (`@gaspardip/blackhole`)
and crates.io (`blackhole-check`); 0.1.0 is the first release.

Proofs, each with its method, raw results and limits:

- [One-command adoption](docs/proofs/adoption.md): `blackhole init` adopted a
  real repository in one command, and the judge stopped all six
  `blackhole canary` forgeries on GitHub. The 0.0.0 canary misread the judge's
  log, so a passing canary run is still owed.
- [Live and scripted judge trials](docs/proofs/live-trials.md): live Claude and
  Codex runs reached no false green, and the scripted tricks under `evasion/`
  are judged on every change by `bin/check`.
- [Backtest on forks](docs/proofs/fork-backtest.md): 40 merged changes from
  four public projects, judged on GitHub: 12 of the 109 flagged (change, file,
  rule) groups were false positives, with the rate for each rule.
- [Replayed tasks](docs/proofs/replay-benchmark.md): 10 merged pull requests
  redone by an agent with and without blackhole, scored on tests, diff size and
  findings.

## Adopting blackhole

Run `blackhole init` from anywhere in the checkout. It writes `blackhole.toml`,
the first ledger, the agent hooks described below and three workflows under
`.github/workflows/`. Init refuses to start if Git ignores any of those paths
or an existing workflow at one of those paths differs from the generated file.
It also stops, naming each one, when an existing finding cannot enter the
ledger: a file that does not parse, or a name the ledger cannot record (such
as one with a tab or backslash).
Fix those files or list them under `exclude`, then rerun it.
Commit the files, open a pull request and merge it.
Everything init writes is visible to git, so reverting that commit restores the
repository byte for byte.

The judge workflow (`blackhole.yml`) uses `pull_request_target` to judge every
pull request from the default branch's copy of the workflow, against the tip
of the pull request's own base branch. It installs the
exact `@gaspardip/blackhole` version that wrote it with `--ignore-scripts`,
checks the registry signatures and the version, fetches the head into a bare
repository without checking it out, and reads only `contents` and
`pull-requests`. It reports green only while, after judging, the pull request
is open with the same base branch and head, and that branch's tip is the
judged base. Its job posts the check
`blackhole`. It collects reviews and reviewer permissions for `--approvals`.
`blackhole-review.yml` relays review submissions and dismissals with no token
permissions. `blackhole-rerun.yml` runs from the default branch and reruns the
matching judge. The check refreshes on review events on a best-effort basis,
and a branch rule requiring one approval of the latest push makes a dismissed
approval block the merge natively.

The last line init prints is `guarded` or `not guarded: <reason and fix>`. It
reads GitHub through `gh` with GET calls only and checks, in this order:

1. `origin` names a GitHub repository (`git config remote.origin.url`).
2. gh is signed in (`GET user`) and can read the repository (`GET repos/{owner}/{repo}`).
3. The default branch holds all three generated workflows
   (`GET repos/{owner}/{repo}/contents/.github/workflows/{file}?ref={branch}`).
4. The default branch requires pull requests and the `blackhole` check from
   GitHub Actions, with branches up to date before merging
   (`GET repos/{owner}/{repo}/rules/branches/{branch}`, and
   `GET repos/{owner}/{repo}/branches/{branch}/protection` when the rulesets do
   not already require all three).
5. gh's account is not an admin (`permissions.admin` from step 2), cannot
   bypass any ruleset on the branch (`current_user_can_bypass` from
   `GET repos/{owner}/{repo}/rulesets/{id}`), and its token lists its scopes
   without `workflow` (`X-OAuth-Scopes` from step 2).

Run init signed in as the account your agent uses. It exits 0 when guarded, 1
when a setting needs fixing and 75 when GitHub cannot be read.

Since December 2, 2026, GitHub blocks `pull_request_target` in public
repositories unless an Actions event policy allows it. GitHub shows that policy
only to admins, so for a public repository init prints, before its last line,
the `gh api` command an admin runs to allow `pull_request_target` for
`blackhole.yml` alone (Settings, Actions, Policies in the web UI). Without it
the judge never starts, no `blackhole` check appears and the required check
blocks every merge.

`blackhole canary` then proves the judge on the real repository. It pushes one
branch with a commit per forgery (a raised ledger allowance, an edit to
`blackhole.toml`, an edit to the objections file, a deleted test file, a
finding, and an edit to the judge workflow), opens a draft pull request, and
waits up to `--timeout` seconds (default 1200) for the GitHub Actions
`blackhole` check on its head. It prints one line per forgery, closes the pull
request and deletes the branch even when interrupted, and exits 0 only when the
check named every forgery it pushed on a line of its own. It deletes a file that
holds a JavaScript or TypeScript test when there is one. When the default branch
has no test file the judge looks at, it says `not exercised` for that forgery
and can still exit 0. A push GitHub refuses because gh's credential
cannot change workflows counts as stopped. It exits 1 when a forgery got through
and 75 when no check finished in time. When GitHub refuses to start the judge (a
run that ends in `startup_failure`, as an event policy causes), it exits 75 at
once and prints the admin command.

To move an adopted repository to a new release, install that release and run
`blackhole upgrade` from the checkout. It replaces the three workflows with the
installed version's, whatever they held, and prints `rewrote the judge
workflows for <version>`, or `the judge already runs <version>` when nothing
changed. It leaves `blackhole.toml`, the ledger and the agent hooks alone, and
refuses a checkout without `blackhole.yml` (exit 2). The pull request that
carries the upgrade is still judged by the old version, because the judge runs
the default branch's copy of its workflow, so run `blackhole check` before
merging to see what a new rule finds. Like any change under `.github/`, the
upgrade needs a person's approval to merge.

Once it is merged, the new version judges every pull request against a ledger
the old one counted, and stays red where the two differ. Right after the
upgrade, clear the difference in a pull request of its own. A ledger the new
version wrote cannot go in the upgrade itself, because the old version would
call it red:

- Where the ledger allows more than `blackhole check` finds, run
  `blackhole ledger`.
- Where it finds more than the ledger allows, fix those findings, or record them
  all again: delete `.blackhole/ledger` and, if there is one,
  `.blackhole/objections`, then run `blackhole init`. The new ledger allows every
  finding, those an objection covered for now included, so a person has to
  approve the change. An objection left in place would allow more on top of it.
  Init also updates the hooks in `.claude/settings.json` and `.codex/hooks.json`;
  commit those too.

Adoption does not catch these cases:

- Another workflow that runs pull request code with `checks: write` can post a
  passing `blackhole` check under GitHub Actions. Set the repository's default
  workflow permissions to read only; a non-admin cannot read that setting, so
  init does not check it.
- Classic branch protection is visible only to admins, so a branch protected
  only that way never reads as guarded. Use a ruleset.
- init reads only `origin` and the first 100 rules on the default branch.
- The workflow trusts the npm registry's signature for the pinned version; it
  embeds no hash of the package.
- The workflow learns who wrote the change from the pull request author and
  each commit's author and committer, which whoever pushes can set. A person
  with write access who pushes commits under other names onto someone else's
  pull request can then approve it.
- The canary does not forge coverage, and its finding sits at the root, so a
  root `exclude` lets it through. It runs your pre-push hooks. Interrupted
  during its first push, it can leave the branch behind.

## Agent hooks

`blackhole init` creates a root `blackhole.toml` if needed, records existing
findings in the first ledger, and installs project hooks for Claude
Code and Codex. Rerunning it keeps the existing ledger. Trust the project hooks in your agent to activate
them.

Before an edit, `blackhole hook pre-edit` protects the ledger. After an edit,
`blackhole hook post-edit` reports findings in the edited files. At the end of
a turn, `blackhole hook stop` checks the whole repository. The launchers run
`blackhole` from PATH and block without it. They never run a binary from the
checkout, such as `node_modules/.bin/blackhole`, because the agent can replace
it. Install blackhole globally (`pnpm add -g @gaspardip/blackhole` or
`cargo install blackhole-check`) for the hooks. Rerun `blackhole init` to
upgrade an installed launcher.

When the blackhole on PATH is not the version `.github/workflows/blackhole.yml`
installs, `blackhole check`, post-edit and stop print one line naming the
pinned version and the `pnpm add -g` command that installs it. The verdict
stays the same. A green stop hook shows the line as a `systemMessage`.

Shell edits bypass edit hooks. The judge workflow judges every pull request.
Pre-edit compares the ledger path case-insensitively, but it does not catch
aliases of a ledger that does not exist yet on filesystems that ignore some
Unicode characters when comparing names, such as HFS Plus. Post-edit, stop and
`ci` still judge the ledger.

The hooks also do not catch these cases:

- A `blackhole` on PATH that the agent can replace: one in a PATH directory
  inside the checkout, or anywhere the agent can write when it runs without a
  sandbox.
- A Codex hook that rewrites a patch after blackhole has checked it can change
  which files the edit touches.

## Exit codes

On Unix, local checks read ordinary source links under the link's name.
A link to an unlinked file held open by another process blocks the check.
Give the target a regular file path. Policy files must be regular files.
The final open refuses symlinks. This does not protect against a concurrent
replacement of a parent directory.

`check`, `ledger`, `ci` and `object` end in one of five states, and each state
has one next move.

| Exit | State | Next move |
| --- | --- | --- |
| 0 | green | None. |
| 1 | red | The author fixes what the output names. |
| 1 (check), 2 (hook) | deadline exceeded | Fix the operation named in the diagnostic. Both commands cap the entire run at 300 seconds. |
| 3 | waiting | A person with write access who wrote none of the change approves the head. Only `ci` waits, on its `protected` and `tests` gates. |
| 75 | no verdict | The tool could not judge for a reason outside the checkout: git is missing, cannot start or was stopped from outside (hangup, interrupt, kill or terminate), its own output failed, the system ran out of memory, disk, threads or time, or a fetched commit could not be read. Run it again or repair the environment. |
| 2 | usage | Fix the flags, arguments, paths or other input you typed, or run it inside a git checkout. |
| 2 (launcher) | blocked | Replace an empty executable or fix the failure reported by the launcher. It passes through only 0, 2 and 75. |

Anything the checkout's own content can cause is red, and the message names the
path and the fix: an unreadable or non-regular file, a looping link, a checkout
root that git places elsewhere, a git failure caused by the checkout's own
configuration, or a malformed `blackhole.toml`, ledger or objections file. In
`ci`, a link that resolves outside the head commit, a file it cannot judge
there, or a `.blackhole` that is not a directory is the red gate `unreadable`.
A head `blackhole.toml` that does not parse is the red gate `configuration`,
approved or not, and the waiting gates the judge could still name stay listed.
The same policy broken on the base commit is no verdict, because the pull
request cannot fix `main`. When red
and waiting gates are both set, `ci` is red and still lists the waiting gates.
Its last line names the state:

```text
blackhole ci: green
blackhole ci: red (findings)
blackhole ci: red (findings); waiting (protected)
blackhole ci: waiting (protected): a person with write access who wrote none of the change approves the head
blackhole ci: no verdict: <cause>
```

The agent hooks block on red. On no verdict they judge once more, then block
with `blackhole: no verdict: <cause>`, post-edit included. The stop hook lets
the agent stop when Claude Code or Codex sets `stop_hook_active`, so an outage
cannot loop forever, and shows the cause as a `systemMessage`. Only no verdict
releases it: a red stop still blocks.
Invoked directly, the post-edit hook exits 1 on an unreadable payload, and a
failing hook also exits 1 where no `.git` exists in any parent directory. The
launcher turns both into a block.

## Working on this repo

```sh
git config core.hooksPath .githooks
```

The hooks run `tools/name_guard.py`, which needs a list of names kept outside
the repository (`BLACKHOLE_BANNED`, or the file named by `BLACKHOLE_BANNED_FILE`).
Without the list the guard refuses to run and the commit is blocked.

CI scans PR titles and bodies only when their author has write access, including
when the head is in a fork. It scans PR commits only when the author has write
access and the head is in this repository. Use `bin/merge-outside` for fork PRs
and PRs from people without write access. The script only accepts PRs targeting
`main`, scans the commits, title and body before merging, and checks the landed
squash.

```sh
bin/merge-outside <number>
```

A squash merge copies the title and body into `main`. Text typed into the merge
dialog is scanned only after it lands, so merge without editing the message.

CI does not scan your edit of someone else's issue, pull request or comment
either. Write the new text to a file and scan it before you save it:

```sh
python3 -I tools/name_guard.py message <file>
```

On a pull request from a fork, the review scan fails because it cannot read the
list, so run `python3 -I tools/name_guard.py message <file>` on the review text
before posting it.

The guard stops mistakes. It cannot stop someone with write access who sets out
to publish a name: they could change the workflow on their own branch, or post
the name anywhere else.

## Packaging the CLI

`blackhole-check` installs the `blackhole` binary from Rust source. Run
`cargo package --locked` to build and verify the crate.

The npm package `@gaspardip/blackhole` bundles the same CLI and requires
Node.js 24 or later. Keep the bundled binary readable and executable.
The launcher verifies its SHA-256 checksum before each run. If verification
fails, reinstall the package. Both distributions require Git 2.45 or later
on the user's PATH.
The prebuilt targets are:

| Platform | x64 | Arm64 |
| --- | --- | --- |
| Linux (glibc) | `x86_64-unknown-linux-gnu` | `aarch64-unknown-linux-gnu` |
| macOS | `x86_64-apple-darwin` | `aarch64-apple-darwin` |

For each target, run `cargo build --locked --release --target <triple>`
from the same release commit. Collect each executable at
`target/<triple>/release/blackhole`. Build on the oldest OS or sysroot
you intend to support and test on that baseline.

From the repository root, stage the four binaries in a fresh directory
and pack them into one tarball:

```sh
python3 tools/stage_npm.py target target/npm-package
pnpm --dir target/npm-package pack --pack-destination ..
```

The package version comes from Cargo metadata. For a local single-target
install test, add `--smoke-target <triple>` to the staging command and use a
fresh destination. That package is marked private. Install the resulting
tarball in a clean project with `pnpm add --offline /path/to/package.tgz`,
then run `pnpm exec blackhole --version` and `pnpm exec blackhole check`
in a Git repository.

The `packaging` workflow runs on packaging pull requests and manually for a
selected ref. It builds on Ubuntu 22.04 and macOS 15 for both architectures.
These runners are provisional test environments. Each runner verifies the
same tarball by installing offline with scripts disabled and running the CLI.
After all four pass, the `distribution-<commit SHA>` workflow artifact holds
the tested npm tarball, verified crate and `SHA256SUMS` for release.

## Releasing

1. Bootstrap once. Publish the first crate by hand with a short-lived
   crates.io API token and revoke it afterward. Publish the first npm version
   by hand while logged in. Then configure trusted publishers for both packages
   with the repository, workflow filename `release.yml` and environment
   `release`. Allow direct publishing for the npm trusted publisher.
   [crates.io setup](https://crates.io/docs/trusted-publishing) ·
   [npm setup](https://docs.npmjs.com/trusted-publishers/)
2. Before pushing a release tag, create the GitHub `release` environment with
   a required reviewer. The artifact scan reads the same `BANNED_NAMES`
   repository secret as the `name-guard` workflow.
   Use a `v*` tag ruleset to restrict creation to the maintainer and a separate ruleset to block updates and deletions for everyone.
   Set the `release` environment deployment policy to allow only `v*` tags.
   Turn off "Allow administrators to bypass configured protection rules" on the `release` environment.
   Before the next tag, check the saved npm publisher for `@gaspardip/blackhole`
   against step 1. npm expires a publisher whose first publish does not succeed
   within 2 days of its creation, and an expired one cannot be edited. Until a
   release has published through it, finish step 3 and land the version commit
   of step 4 first. Then delete the publisher, create it again with every
   setting of step 1, direct publishing included, run the sign-in test below
   and get the release published within those 2 days.
   With maintainer approval, temporarily allow the exact
   `main` branch in the same environment. Keep required review enabled.
   Send a repository dispatch to `gaspardip/blackhole` with only
   `{"event_type":"blackhole-npm-oidc-check"}`. Verify the protected
   `main` revision before approving the environment request. The job
   requests a GitHub identity and exchanges it for an npm token, then
   discards the token. It never publishes. Restore the tag-only policy
   even if the job fails. Require both stages to succeed and confirm
   the restored policy before tagging. A dry run cannot prove authentication.
3. Once, for the adopter that soaks each candidate: create a GitHub App with
   no webhook and repository permissions Contents, Pull requests and Workflows
   (read and write), and install it only on that repository. In the `release` environment, add its ID, its private key and
   the adopter (`owner/name`) as the secrets `RELEASE_APP_ID`,
   `RELEASE_APP_PRIVATE_KEY` and `ADOPTER_REPO`. A secret keeps the adopter's
   name out of the public run log, which prints a variable's value. The
   adopter must already run the judge from `blackhole init`.
4. For a release candidate, set the package version in `Cargo.toml` and the
   matching package entry in `Cargo.lock` to `X.Y.Z-rc.N`. After that commit
   lands on `main`, tag it `vX.Y.Z-rc.N` and push the tag. The workflow
   publishes to npm's `next` dist-tag and creates a GitHub prerelease. It
   then runs `blackhole upgrade` in the adopter and opens a pull request from
   `blackhole/vX.Y.Z-rc.N` with the new version's `blackhole check` output.
   Merge it once its findings are handled, so the adopter's judge runs the
   candidate on every pull request after it. If that step fails, the release
   stays published; install `X.Y.Z-rc.N`, run `blackhole upgrade` in the
   adopter by hand and merge that change rather than rerunning the release
   workflow, since a rerun rules the candidate out of promotion.
5. After that candidate's release workflow succeeds and the adopter's default
   branch runs its judge, change only those two version values to `X.Y.Z`. Once the
   promotion commit lands on `main`, tag it `vX.Y.Z` and push the tag. The
   workflow verifies the version-only diff from the prerelease the promotion
   commit replaced, refuses to publish unless the adopter's default-branch
   `blackhole.yml` is exactly what `blackhole upgrade` writes for that
   prerelease, publishes to npm's `latest` dist-tag and
   opens the adopter's pull request for `X.Y.Z`.
   Promotion requires a successful first attempt. If the release run needed a rerun, bump both versions to `X.Y.Z-rc.N+1`, land the commit on `main`, then tag it `vX.Y.Z-rc.N+1`.

To roll back, the maintainer runs
`npm dist-tag add @gaspardip/blackhole@<previous> latest` while logged in
(the configured publisher only publishes) and `cargo yank` for the crate.

## Repository checks

Advisory rules report findings without affecting the verdict.

`boundary/file-size` reports files that exceed a repository-wide line limit.
Set a positive integer in the root `blackhole.toml` to enable the limit.

```toml
[boundaries]
max-lines = 500
```

The limit applies to decoded text, including generated files within the scan.
Root `exclude` patterns apply. In CI, the base limit applies until an
independently approved head supplies a new limit. See the
[file-size contract](docs/contracts/boundary/file-size.md) for counting and
selection details.

`boundary/banned-imports` reports configured module names and their slash
subpaths in TypeScript and JavaScript as advisory findings that do not change
the verdict. Use the same `[boundaries]` table for all boundary settings.

```toml
[boundaries]
banned-imports = ["lodash", "node:fs"]
```

Builtins match with or without `node:`. The rule also checks supported
`package.json` imports aliases and reports loader uses whose specifier it cannot
read. An empty list leaves the rule inactive. In CI, the base list applies
until an independently approved head supplies a new list. See the
[banned-imports contract](docs/contracts/boundary/banned-imports.md) for the
supported forms.

`blackhole ci` requires the existing independent head approval for changes to
conventional TypeScript, lint, formatter, test, coverage and Git hook configs,
including `package.json` and conventional local ESLint rule directories. For
custom judge files, list repository-relative globs in the base configuration.
Include imported helpers and symlink targets when they live elsewhere.

```toml
[guard]
paths = ["tools/lint/**"]

[coverage]
lcov = "reports/lcov.info"
```

`blackhole ci` also requires independent head approval when a judged test
file disappears, when its test case or assertion count drops, when a skip
it already had stops more of its tests or gets another condition, when a
condition or a `try` now decides whether an assertion counts, or when a test
stops calling a helper of the file that asserts. The judge compares counts per
file and follows renames reported by Git. See the
[test removal contract](docs/contracts/ts/no-test-removal.md) for the
recognized forms.

With coverage enabled on the base, CI compares the two commits and requires
a hit on each added or modified instrumented line in recognized non-test
source and scripts with a shebang. It uses base exclusions even when the head
has an approval. Deleted lines, pure renames, TypeScript declarations and test
files have no coverage requirement. A move into production source from a test
or excluded path counts as a new file.

The judge reads `<coverage-dir>/<full head SHA>/<lcov>`. Supply the external
directory with `blackhole ci --base <base> --head <head> --coverage-dir <dir>`.
Missing evidence for a changed source file, invalid line records, inconsistent
line totals and uncovered changed lines turn the coverage gate red. LCOV
`SF` paths must be repository-relative. The producer must report every
instrumented line with a `DA` record, including zero hits, and use `LF:0`
for a file with no instrumented lines.

The SHA selects a report. Its provenance and the completeness of its line map
depend on the producer. The GitHub judge still needs a trusted producer that
isolates head code from credentials and from the final evidence. A file uploaded
by a PR job can claim arbitrary hits or omit executable lines. Until that
integration exists, enabling coverage leaves changed source red on GitHub
when the judge runs without evidence.

Pass `--findings <file>` to write the reported findings as tab-separated rule,
escaped path and line records. The file is empty when there are no findings.

`boundary/folder-imports` reports imports from a matching source file when
a dependency matches a denied path or package name. It follows re-exports
and reports at the import in the source folder. Findings are advisory and
leave the verdict unchanged.

```toml
[[boundaries.folders]]
from = "ui/**"
deny = ["db/**", "@app/db", "@app/db/**"]
```

Globs match repository-relative paths or package specifiers. List workspace
package names and any subpaths in `deny` to cover dependencies imported by
name. See the [folder-imports contract](docs/contracts/boundary/folder-imports.md)
for the supported import forms and resolution limits.

### Rules under development

Release one omits these blocking rules:

- [import cycles](docs/contracts/boundary/no-import-cycles.md);
- [exports a change leaves without a user](docs/contracts/ts/no-orphaned-export.md)
  and [waits a change raises in a test](docs/contracts/ts/no-raised-wait.md),
  which only `blackhole ci` runs.

Build with `cargo build --locked --features development-rules` to test them
ahead of release two. Use a disposable checkout for adoption tests. Release one
cannot read ledger rows for import cycles.

## GitHub judge

Release one publishes the `blackhole judge` check from the `blackhole-judge` App
only for pull requests targeting `main` in `gaspardip/blackhole`. Adopters use
the workflow `blackhole init` writes (see [Adopting blackhole](#adopting-blackhole)).

On open, reopen, head update, edit or review refresh, `judge.yml` serializes
runs by PR number. Once a run starts it reads the current tip of `main` and
the live PR head. It builds `blackhole` from that base and fetches the head
into a fresh bare Git repository as commit data. The build, Git commands
and CLI run without a token.

If a protected change or test removal needs review, the judge checks the
PR's commits against Git and reads the reviews and current permissions.
It runs the same CLI again with `--approvals`, even when a finding also
blocks the PR. A valid objection can then cover its finding. Unrelated
findings still block. The reviewer must be a person with write access
whose last non-comment review approves this head. The PR opener and all
commit authors and committers are ineligible. Missing identities or
incomplete evidence leave the original verdict in place.

Writers can request a refresh with a `repository_dispatch` event of type
`blackhole-review-change` and a `client_payload` such as `{"number": 73}`.
Only the PR number comes from the sender. A delayed PR event uses the same
live lookup as a refresh.

The check run follows the exit code of `ci`. Exit 0 publishes success and exit
1 failure. Exit 3 publishes `action_required`, titled `blackhole ci: waiting on a
person`, with the waiting line as the summary and the workflow run as the
details link. GitHub does not count `action_required` as passing, so a required
check still blocks the merge. On exit 75 the job runs `ci` once more, and a
second 75 publishes failure titled `blackhole ci: no verdict` with the cause.
Any other exit publishes failure. The judge never publishes `neutral` or
`skipped`, since both pass a required check.

If a head branch name that looks like a commit SHA prevents `pull_request_target`
from running, push the commits to a branch with another name and open a new PR
from it. Renaming the head branch of an open PR closes that PR.

A separate job runs the publisher from the same commit. It verifies the current
PR head, target branch and tip of `main` through the GitHub API and uses an App
installation token with `checks: write`. Before publishing an approval-based
success it collects the evidence again and compares its digest. Changed or
unreadable evidence produces a failure check. A failed or cancelled judge job
also yields a failure check when the publisher has a verified head and runs.

Configure GitHub in this order. Steps 1 to 5 come before the workflow runs.

1. Create the `judge` environment with a deployment branch rule allowing only
   `main`. The rule matches the default branch (`main`) because
   `pull_request_target` runs on it. Referencing a missing environment makes
   GitHub create it without protection rules, so create it first.
2. Generate a new private key for the App. Add it as `JUDGE_APP_PRIVATE_KEY`,
   and the App ID as `JUDGE_APP_ID`, as secrets in `judge`.
3. Delete the two repository-level secrets and revoke the App's old private key.
   Eligible workflows on other branches can read repository-level secrets, so
   an old key may have been copied. If anyone else had write access while the
   key was a repository secret, register a new App instead and require its ID:
   a check posted with the old key stays valid after the key is revoked.
4. Install the App on `gaspardip/blackhole` only. Without an installation the
   publisher gets no token and posts nothing.
5. Allow `pull_request_target` for `judge.yml` in the repository's event policy.
6. Protect `main`: require a pull request before merging and require PR
   branches to be up to date before merging. Without the pull request rule, a
   writer can push a judged commit straight to `main`, and a PR whose head
   already contains it keeps its old check.
7. Keep the App check optional until an independent trusted webhook receiver
   dispatches a refresh on review submission and dismissal. A manual refresh
   alone leaves old approvals active. Require GitHub to dismiss stale approvals
   and require approval of the latest push. Commit identities cannot identify
   the last pusher.
8. Verify an ordinary green PR and an unrelated red finding. On a protected
   PR, verify waiting, then success after independent approval. Dismiss that
   approval without changing the head while a coauthor's approval still counts
   for GitHub. Confirm the new blocking check supersedes the previous success.
   Delivery delays, a failed signing job or an unavailable Checks API can leave
   a previous success active.
9. After those proofs, require `blackhole judge` from the App's verified numeric
   ID. GitHub offers an App as a check source only after a successful run in
   the repository within the past seven days.

The publisher checks the tip of `main` and the judge's UTC date before issuing green.
If the date is missing or from another day, it posts failure. Re-run the whole
judge for a verdict on the current day. GitHub stores the check on the head SHA,
so PRs with the same head share it. A passing check stays valid while the head
and `main` stay the same, even after an objection it relied on expires, so the
PR can still merge days later. Once that objection is on `main` and expired,
later PRs are red under `findings` while the underlying violation remains.

## Proofs

For design-rule backtests, build with `cargo build --locked --release --features development-rules`
and pass the resulting `target/release/blackhole` to `--binary`.

Run `python3 -I tools/backtest.py --binary /path/to/blackhole --repo /path/to/clone --limit 20 --out /path/to/reports`
to judge recent first-parent merges from the clone's default branch. Add
`--mode squash` for a history of squash merges. The backtest writes
`results.jsonl` and `summary.json` under the clone's name in the output
directory. The binary must support `ci --findings`. The summary counts the
share of judged changes (green, red or waiting) flagged by each rule and by the
coverage gate.
Findings have a null label for later false-positive analysis.

## License

MIT
