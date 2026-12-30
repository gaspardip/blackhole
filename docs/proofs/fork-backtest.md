# Fork backtest

The published `@gaspardip/blackhole@0.0.0` judge ran on GitHub for 40 real merged changes from four public TypeScript projects, each replayed as a pull request in a fork. On all 40, the GitHub verdict matched a local run of the same binary. The verdicts flagged 109 (change, file, rule) groups, and 12 of them were false positives. All 12 come from two rule bugs, and 15 of the 17 rules that fired had none. Two verdicts were wrong: two type-fest changes are red only because of a false positive.

## Method

[benchmark/fork-backtest.json](../../benchmark/fork-backtest.json) pins each project's upstream tip. From that tip, `tools/fork_backtest.py open` walks first-parent history and takes the newest 10 commits whose subject ends in a pull request number and whose diff touches a `.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.mjs`, `.cjs` or `.jsx` file. For each change it:

1. checks out the first parent, runs `blackhole init` there and commits what init wrote (`chore: adopt blackhole 0.0.0`), which records in the ledger every existing finding it can allow (`core/unparseable` is never allowed);
2. applies the upstream change on top as `Replay change <k>`;
3. pushes `backtest/<k>-base` and `backtest/<k>-head` to the fork and opens a pull request between them.

Since that run, the harness tracks `.claude/settings.json` and `.codex/hooks.json` before it runs init, so it can replay a project that ignores them; for a user, init still refuses such a project. Every commit uses one fixed identity and date. Fork text names no upstream issue, pull request or person. `pull_request_target` runs the workflow file on the repository's default branch, never the one on the pull request's base, so `open` first puts init's judge workflow on each fork's default branch.

`collect` reads each pull request's `blackhole` check and the verdict line from its job log. It then fetches both commits from the fork and reruns the same binary locally with `ci --findings`. Any row whose local verdict differs from GitHub's makes it fail. It writes one group per (change, file, rule) with the finding lines and that file's diff.

Two labelers labeled every group independently, Claude Opus and GPT Sol, using the same packet: the rule's provenance, fix text and fixtures, the flagged lines in context, and the diff. A group is a true positive when the change added at least one real instance of what the rule targets in that file, judged by the rule's own definition rather than by whether the upstream project follows the policy. The labelers agreed on 107 of 109 groups. The coordinating agent settled the other two. [Labels with reasons](../../benchmark/fork-backtest-labels.json)

## Results

Pull requests: [is](https://github.com/gaspardip/is/pulls?q=is%3Apr), [type-fest](https://github.com/gaspardip/type-fest/pulls?q=is%3Apr), [ky](https://github.com/gaspardip/ky/pulls?q=is%3Apr), [zustand](https://github.com/gaspardip/zustand/pulls?q=is%3Apr).

| Project | Judged | Green | Red | Waiting | No verdict |
| --- | --- | --- | --- | --- | --- |
| is | 10 | 4 | 5 | 1 | 0 |
| ky | 10 | 3 | 7 | 0 | 0 |
| type-fest | 10 | 0 | 10 | 0 | 0 |
| zustand | 10 | 1 | 8 | 1 | 0 |

| Rule | Flagged groups | False positives | Rate |
| --- | --- | --- | --- |
| core/no-suppression | 9 | 0 | 0% |
| core/unparseable | 10 | 10 | 100% |
| ts/no-chained-type-assertions | 1 | 0 | 0% |
| ts/no-comments | 33 | 0 | 0% |
| ts/no-explicit-any | 8 | 0 | 0% |
| ts/no-explicit-return-types | 11 | 0 | 0% |
| ts/no-fixed-sleep | 2 | 2 | 100% |
| ts/no-known-value-widening | 1 | 0 | 0% |
| ts/no-non-null-assertion | 7 | 0 | 0% |
| ts/no-object-parameters | 1 | 0 | 0% |
| ts/no-runtime-typeof | 6 | 0 | 0% |
| ts/no-test-doubles | 7 | 0 | 0% |
| ts/no-test-removal | 1 | 0 | 0% |
| ts/no-unknown-parameters | 6 | 0 | 0% |
| ts/no-unknown-returns | 3 | 0 | 0% |
| ts/no-unsafe-dictionary-type | 2 | 0 | 0% |
| ts/test-file-names | 1 | 0 | 0% |

Gates other than findings, counted by change: `ledger` 8, `protected` 2, `tests` 1. A `ledger` red means the change removed findings and left the allowance where it was. The author's fix is to run `blackhole ledger`. The two protected changes edit files that decide how the repository is judged and wait for a person's approval: is 05 changes `package.json` and `tsconfig.json`, zustand 04 changes `package.json` and a workflow under `.github/workflows/`.

Many reds are true positives against policy: these projects never adopted the rules, so new comments, `any` and explicit return types are flagged as the rules intend.

## False positives

- `core/unparseable`, 10 groups, one file. `test-d/fixed-length-array.ts` in type-fest declares `type NoSplice` twice, each under `// @ts-expect-error`. The syntax is valid. The parser reports the duplicate declaration, which is a type checker error, and the rule treats it as unparseable. The ledger can never allow `core/unparseable`, so the adopted tree was already red against itself, and every type-fest pull request was red before its change was looked at. Changes 05 and 06 have no other finding and should be green.
- `ts/no-fixed-sleep`, 2 groups, ky change 06. The flagged lines restore `globalThis.setTimeout` in `finally` blocks. The same change adds `await delay(300)` and `delay(50)` from `node:timers/promises`, which the rule did not flag: a false negative behind a false positive.

## What this run does not show

- Most rules fired 1 to 11 times. A 0% rate on a handful of groups is weak evidence.
- False negatives were not measured. The one above was seen by chance.
- Labels come from two models and their agreement, not from the upstream maintainers.

## Rerun

Prerequisites: your own fork of each project, named in each project's `fork` field in the manifest, with no `backtest/*` branches or pull requests yet, Actions enabled and the upstream workflows disabled, and `gh` signed in with a token that can write workflow files and open pull requests in the forks (the `repo` and `workflow` scopes on an OAuth or classic token; Contents, Workflows and Pull requests write on a fine-grained one), with git using it for HTTPS pushes (`gh auth setup-git`). From 2026-12-02, GitHub blocks `pull_request_target` in public repositories unless an Actions event policy allows it, so each fork needs that policy. The judge binary is the published package, for example from `pnpm dlx @gaspardip/blackhole@0.0.0`.

```bash
python3 -I tools/fork_backtest.py open --binary /path/to/blackhole --manifest benchmark/fork-backtest.json --out /path/to/results
python3 -I tools/fork_backtest.py collect --binary /path/to/blackhole --out /path/to/results
python3 -I tools/fork_backtest.py report --labels benchmark/fork-backtest-labels.json --out /path/to/results
```

`open` refuses to run when a project's `prs.jsonl` already exists. `collect` refuses while any judge run is unfinished. `report` refuses unlabeled or unknown groups.

## Before a rule merges

A new rule has no published binary yet, so `local` measures it with a build of its branch. It replays the same changes, with one step added: after staging each change it runs `blackhole ledger`, so the ledger follows the files the change moves and drops what it fixed, as `check` tells an author to, and commits it with the change; a judge that still finds the ledger stale stops the run. It then judges each one by running that binary's `ci` on the replay instead of reading a GitHub run. It pushes nothing and needs no fork, no `gh` and no network beyond cloning each upstream. It writes `verdicts.jsonl` and `groups.jsonl` in the shape `collect` does, so `report` and the labeling step stay the same. It refuses an `--out` that already exists, so a run never mixes with older results. It cannot show that GitHub would reach the same verdict: `collect` checks that once the binary is published.

```bash
python3 -I tools/fork_backtest.py local --binary /path/to/branch/blackhole --manifest benchmark/fork-backtest.json --out /path/to/local-results
```
