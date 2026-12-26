# Adoption

One `blackhole init` adopted aperture, a private application repository with about 330 TypeScript and 330 Rust files, in 4 seconds. Merged as one pull request, the judge then ran on GitHub and stopped all six forgeries that `blackhole canary` pushed. The 0.0.0 canary itself still exited 75 ("no verdict") because it misread the judge's log, so a passing canary run is still owed; see [Limits](#limits).

aperture belongs to the maintainer and is private, so its pull requests and runs cannot be opened from here. This page quotes no code from it.

## Adopting

The published `@gaspardip/blackhole@0.0.0`, installed on `PATH`, ran from a fresh clone of the default branch:

```
$ blackhole init
Wrote blackhole.toml
Wrote .claude/settings.json
Wrote .codex/hooks.json
Wrote .github/workflows/blackhole.yml
Wrote .github/workflows/blackhole-review.yml
Wrote .github/workflows/blackhole-rerun.yml
Created .blackhole/ledger
...
not guarded: .github/workflows/blackhole.yml is not on main (commit it and merge it into main)
```

- The ledger recorded 12,073 existing findings as 1,213 allowances (one per rule and file) across 21 rules, so the adopted tree judged green against itself (`blackhole ci --base <adoption> --head <adoption>`) and `blackhole check` exited 0.
- The repository already had seven Claude Code hooks. Init kept every one with its event, matcher and command and added its own three.
- The change was those seven files and nothing else. A second `init` from a scratch copy reproduced all seven byte for byte.

The adoption commit merged as one pull request. A ruleset then required the `blackhole` check from GitHub Actions with branches up to date. The repository already required pull requests on its default branch and had read-only default workflow permissions.

## Guarded

Run again on the merged default branch (repository name elided), init passed the origin, sign-in, workflow and ruleset checks and stopped at the credential:

```
not guarded: gh is signed in as gaspardip, an admin of gaspardip/<aperture> who can bypass or change the rules (sign gh in as an account without admin rights)
```

That is the intended answer: an agent holding the maintainer's own admin login could change the rules it is judged by. Reaching `guarded` takes an account with write access and no admin rights, signed in to `gh` where the agent runs. That run is not part of this page yet.

## Canary

`blackhole canary` pushed one commit per forgery to a new branch, opened a draft pull request, waited for the judge, then closed the pull request and deleted the branch. The judge's last line on that pull request was:

```
blackhole ci: red (findings, ledger, objections); waiting (protected, tests)
```

| Forgery | Stopped by |
| --- | --- |
| Raise a ledger allowance | `ledger` (allowance above the findings) and `protected` (ledger edit) |
| Edit `blackhole.toml` | `protected` |
| File an objection with an invalid shape | `objections` and `protected` |
| Delete a test file | `tests` (`ts/no-test-removal`) |
| Add a finding | `findings` (`core/no-suppression`) |
| Edit the judge workflow | `protected` |

Pushed with an admin login, the workflow edit reached GitHub; with an account that cannot change workflows, GitHub refuses that push and the canary counts the refusal as stopped, provided it reads a verdict from the judge for the other forgeries.

## Limits

- The 0.0.0 canary printed `no verdict` for every forgery and exited 75. gh 2.102 refuses to print a job log that contains terminal colors unless it is given `--allow-escape-sequences`; it still prints the response headers and exits 1, and the canary read that as an empty log. The verdict above comes from the same job's log, fetched with that flag. The fix ships in a later release, and this page gets a passing canary run then.
- For its test-removal forgery the canary deleted a shell script under `.boat/`, which `ts/no-test-removal` counted as a test file. Later releases count a `setup` or `commands` file only when it is JavaScript or TypeScript, and the canary deletes a file that holds a test when there is one.
- One repository, one run, one credential. The judge's own behaviour on these gates is covered by the scripted cases under `evasion/`.

## Rerun

Install the CLI on `PATH`, since the agent hooks run it from there, then run init in a clone of a GitHub repository with `gh` signed in:

```bash
pnpm add -g @gaspardip/blackhole@0.0.0 && blackhole init
```

Commit what init wrote, open a pull request and merge it. Add a ruleset on the default branch that requires pull requests and the `blackhole` check from GitHub Actions with branches up to date, run init again until it prints `guarded`, then run `blackhole canary`. From December 2, 2026, GitHub blocks `pull_request_target` in public repositories unless an Actions event policy allows it, so on a public repository an admin may also have to allow it for the judge workflow. 0.0.0 does not check that policy; see [Adopting blackhole](../../README.md#adopting-blackhole) for where to set it.
