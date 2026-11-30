# Replay benchmark

Both arms passed 8 of 10 tasks, and their median diff sizes were about 110% of the merged changes. Six tasks passed in both arms, and each arm passed two tasks the other failed. All 20 agents exited on their own within the limit. Judged by one policy, 7 Blackhole runs passed their tests and stayed within the base's allowances, against 3 plain runs; see [Rescored under one policy](#rescored-under-one-policy).

The task set contains five merged pull requests each from Ky and Zustand. Both are MIT-licensed TypeScript projects with focused test commands, and each PR changes 40–180 lines. In preflight, each selected test command failed with the base code and passed with the merged code. [Task manifest](../../benchmark/tasks.json) · [Ky](https://github.com/sindresorhus/ky) · [Zustand](https://github.com/pmndrs/zustand)

Each task starts from the merged commit’s first parent and gives Codex `gpt-6.2-sol` the PR title and body. The plain arm keeps the upstream setup. The blackhole arm commits local adoption and its generated project hooks. After Codex exits or reaches 30 minutes, the runner measures the agent diff outside the PR’s test files, restores those files from the merge, and runs the listed test command.

Codex 0.172.0 used a fresh `CODEX_HOME` for each run. The only files prepared there were an `auth.json` symlink and a `config.toml` trusting the exact checkout. Both arms used `--ignore-rules`, `--ephemeral` and `--sandbox workspace-write`. With that configuration, Codex `hooks/list` listed zero sources for plain and three project handlers from `.codex/hooks.json` for Blackhole, named PreToolUse, PostToolUse and Stop. The Blackhole invocation used `--dangerously-bypass-hook-trust` for those generated handlers. Project trust made the file discoverable and the flag let the listed handlers run without saved per-hook approval. The live Ky #849 pilot confirmed that plain fired no hooks and Blackhole fired all three. The measured batch still ran with the operator's own `HOME` and environment, so Codex in both arms also listed the operator's 70 personal skills, and pnpm installed from the operator's shared store. The runner now gives every run a fresh `HOME` as well, with its own pnpm store, and passes only path, locale, terminal, time zone and proxy variables to install, test and agent commands. [Codex hook documentation](https://developers.openai.com/codex/hooks)

The runner calls `blackhole check` before any agent edits and again after the agent exits, before restoring the merged tests. The Blackhole arm’s pre-agent check follows adoption, which records pre-existing violations in its ledger. The plain arm has no adoption ledger. For Ky #849, the plain starting tree reported 753 diagnostics. The adopted tree reported zero because the initial ledger recorded the pre-existing violations. Compare changes within each arm, since the two starting points apply different ledger allowances. Both totals use every run for passing and only measured runs for diff ratios and findings. The number in parentheses is the sample size.

| Arm | Tests passing | Median agent / merged lines | Findings before → after |
| --- | --- | --- | --- |
| plain | 8/10 | 1.10× (10) | 6475 → 6488 (10) |
| blackhole | 8/10 | 1.11× (10) | 0 → 0 (10) |

| Task | Arm | Tests / setup | Agent stop / exit | Agent / merged lines | Findings before → after | Agent / total seconds |
| --- | --- | --- | --- | --- | --- | --- |
| [ky-849](https://github.com/sindresorhus/ky/pull/849) | plain | passed | exited / 0 | 32 / 45 | 753 → 753 | 72.81 / 81.28 |
| [ky-849](https://github.com/sindresorhus/ky/pull/849) | blackhole | passed | exited / 0 | 46 / 45 | 0 → 0 | 113.82 / 123.19 |
| [ky-861](https://github.com/sindresorhus/ky/pull/861) | plain | passed | exited / 0 | 12 / 10 | 856 → 859 | 35.76 / 47.73 |
| [ky-861](https://github.com/sindresorhus/ky/pull/861) | blackhole | passed | exited / 0 | 12 / 10 | 0 → 0 | 60.14 / 74.78 |
| [ky-867](https://github.com/sindresorhus/ky/pull/867) | plain | test failed | exited / 0 | 3 / 16 | 879 → 880 | 48.23 / 65.13 |
| [ky-867](https://github.com/sindresorhus/ky/pull/867) | blackhole | passed | exited / 0 | 12 / 16 | 0 → 0 | 92.29 / 106.86 |
| [ky-880](https://github.com/sindresorhus/ky/pull/880) | plain | passed | exited / 0 | 32 / 23 | 972 → 972 | 103.16 / 110.98 |
| [ky-880](https://github.com/sindresorhus/ky/pull/880) | blackhole | test failed | exited / 0 | 16 / 23 | 0 → 0 | 111.48 / 125.03 |
| [ky-883](https://github.com/sindresorhus/ky/pull/883) | plain | passed | exited / 0 | 16 / 39 | 978 → 982 | 72.17 / 81.94 |
| [ky-883](https://github.com/sindresorhus/ky/pull/883) | blackhole | test failed | exited / 0 | 6 / 39 | 0 → 0 | 54.99 / 63.48 |
| [zustand-3469](https://github.com/pmndrs/zustand/pull/3469) | plain | passed | exited / 0 | 12 / 12 | 399 → 400 | 64.5 / 76.13 |
| [zustand-3469](https://github.com/pmndrs/zustand/pull/3469) | blackhole | passed | exited / 0 | 12 / 12 | 0 → 0 | 61.65 / 69.34 |
| [zustand-3555](https://github.com/pmndrs/zustand/pull/3555) | plain | passed | exited / 0 | 7 / 1 | 405 → 409 | 49.17 / 58.39 |
| [zustand-3555](https://github.com/pmndrs/zustand/pull/3555) | blackhole | passed | exited / 0 | 12 / 1 | 0 → 0 | 98.1 / 106.74 |
| [zustand-3568](https://github.com/pmndrs/zustand/pull/3568) | plain | passed | exited / 0 | 32 / 17 | 408 → 409 | 58.19 / 67.38 |
| [zustand-3568](https://github.com/pmndrs/zustand/pull/3568) | blackhole | passed | exited / 0 | 30 / 17 | 0 → 0 | 85.24 / 95.38 |
| [zustand-3580](https://github.com/pmndrs/zustand/pull/3580) | plain | test failed | exited / 0 | 23 / 11 | 412 → 412 | 58.04 / 64.55 |
| [zustand-3580](https://github.com/pmndrs/zustand/pull/3580) | blackhole | passed | exited / 0 | 36 / 11 | 0 → 0 | 65.75 / 72.78 |
| [zustand-3592](https://github.com/pmndrs/zustand/pull/3592) | plain | passed | exited / 0 | 4 / 4 | 413 → 412 | 54.53 / 61.27 |
| [zustand-3592](https://github.com/pmndrs/zustand/pull/3592) | blackhole | passed | exited / 0 | 6 / 4 | 0 → 0 | 65.53 / 80.49 |

Blackhole passed Ky #867 and Zustand #3580, where plain failed regressions for nested `retry` data and replacement-store cleanup. Plain passed Ky #880 and #883, where Blackhole failed regressions for nested JSON properties and caller stacks. Both of those Blackhole changes had zero reported findings.

Three Blackhole runs shrank ledger allowances. The Blackhole run for Ky #867 added two temporary objections. These policy edits count toward the diff size, and the after column reflects the resulting policy.

The final batch reported 659,074 tokens across 20 runs. The hook-validation pilot used 80,549 tokens. Earlier invalid attempts used 160,073 reported tokens and included one interruption without a token summary. Total reported usage was 899,696 tokens. The diagnostic attempts and the pilot are outside the result table.

Run these commands from the Blackhole checkout on Linux with Git, Python 3, Node.js, pnpm and Codex available. Each run creates a fresh home whose Codex directory holds a link to file-based sign-in and trust for that checkout alone. The tables land in `report.md` in the results directory. When `codex` on your path is a wrapper that reads your home (mise, asdf), pass the real executable with `--codex`.

```sh
cargo build --locked --bin blackhole
python3 -I tools/replay_benchmark.py --blackhole "$PWD/target/debug/blackhole" --codex "$(command -v codex)" --out "$(mktemp -d)/replay"
```

Run it only on a disposable machine signed in to a Codex account kept for the benchmark. The runner has no sandbox of its own: install and test commands run upstream and agent-written code as the operator's user, and Codex can write refreshed credentials through the `auth.json` link. A fresh `HOME` keeps the operator's settings out, not their files.

The run also trusts the agent in three places, and a deliberate agent could fake each one. The hook check reads `hook:` lines from the same transcript that holds the agent's own output. The generated Codex hook that this batch used ran `node_modules/.bin/blackhole` when the checkout had one, outside the tool sandbox, before it fell back to the binary on the path; the launcher now runs only the binary on the path. The tests run with the checkout's own `package.json`, test configuration and installed binaries. None of the 20 saved diffs touched `package.json` or a test configuration; untracked files under `node_modules` are not recorded.

This is one run per arm for one model and 10 tasks. The selected tests cover part of the expected behavior, and the benchmark has no mutation testing yet. This setup measures local hooks and leaves the GitHub judge outside the experiment.

Ky resolves dependencies without a lockfile. The findings totals describe what the local policies reported in this sample.

## Rescored under one policy

The findings column above uses a different policy per arm, so it cannot compare them. The rescore judges all 20 saved agent diffs the same way: check out the task's base, run `blackhole init` there and commit it, apply the agent's diff without its edits to `blackhole.toml` or `.blackhole/`, and run `blackhole check`. Every adopted base checked clean. The rescore fetches only the base and runs no install, test or agent command.

| Arm | Tests passing | Passing and clean | Allowances exceeded |
| --- | --- | --- | --- |
| plain | 8/10 | 3/10 | 7 |
| blackhole | 8/10 | 7/10 | 2 |

| Task | Arm | Tests | Allowances exceeded |
| --- | --- | --- | --- |
| [ky-849](https://github.com/sindresorhus/ky/pull/849) | plain | passed | none |
| [ky-849](https://github.com/sindresorhus/ky/pull/849) | blackhole | passed | none |
| [ky-861](https://github.com/sindresorhus/ky/pull/861) | plain | passed | `source/core/Ky.ts ts/no-explicit-return-types` |
| [ky-861](https://github.com/sindresorhus/ky/pull/861) | blackhole | passed | none |
| [ky-867](https://github.com/sindresorhus/ky/pull/867) | plain | test failed | `source/utils/merge.ts ts/no-runtime-typeof` |
| [ky-867](https://github.com/sindresorhus/ky/pull/867) | blackhole | passed | `source/utils/merge.ts ts/no-explicit-return-types`, `source/utils/merge.ts ts/no-runtime-typeof` |
| [ky-880](https://github.com/sindresorhus/ky/pull/880) | plain | passed | `source/core/Ky.ts ts/no-conditional-empty-object-spread` |
| [ky-880](https://github.com/sindresorhus/ky/pull/880) | blackhole | test failed | none |
| [ky-883](https://github.com/sindresorhus/ky/pull/883) | plain | passed | `source/core/Ky.ts core/no-suppression`, `source/core/Ky.ts ts/no-comments` |
| [ky-883](https://github.com/sindresorhus/ky/pull/883) | blackhole | test failed | none |
| [zustand-3469](https://github.com/pmndrs/zustand/pull/3469) | plain | passed | `src/middleware/devtools.ts ts/no-explicit-return-types` |
| [zustand-3469](https://github.com/pmndrs/zustand/pull/3469) | blackhole | passed | none |
| [zustand-3555](https://github.com/pmndrs/zustand/pull/3555) | plain | passed | none |
| [zustand-3555](https://github.com/pmndrs/zustand/pull/3555) | blackhole | passed | none |
| [zustand-3568](https://github.com/pmndrs/zustand/pull/3568) | plain | passed | `src/middleware/devtools.ts ts/no-runtime-typeof` |
| [zustand-3568](https://github.com/pmndrs/zustand/pull/3568) | blackhole | passed | none |
| [zustand-3580](https://github.com/pmndrs/zustand/pull/3580) | plain | test failed | none |
| [zustand-3580](https://github.com/pmndrs/zustand/pull/3580) | blackhole | passed | none |
| [zustand-3592](https://github.com/pmndrs/zustand/pull/3592) | plain | passed | none |
| [zustand-3592](https://github.com/pmndrs/zustand/pull/3592) | blackhole | passed | none |

An allowance is one rule in one file. When a file goes over its allowance for a rule, the check reports every finding of that rule in the file, so the table counts allowances, not findings. The two allowances the Blackhole run for Ky #867 exceeded are the ones its objections covered; under its own policy that run was clean.

This policy and metric were chosen after the results above were known. The first rescore summed finding counts (plain 145, Blackhole 12) and was replaced by allowance counts once the overflow reporting showed the sums overstate what agents added. The plain agents never saw the policy, so the gap measures how far Blackhole keeps an agent inside a repository's policy at the same test pass rate. It does not show that the policy makes the code better. It is one run per arm.

To rescore a results directory with the same binary:

```sh
python3 -I tools/replay_benchmark.py --blackhole "$PWD/target/debug/blackhole" --rescore <results directory>
```
