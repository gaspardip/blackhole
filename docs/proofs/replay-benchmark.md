# Replay benchmark

Agent runs are pending quota approval. No comparison between the arms is available yet.

The task set contains five merged pull requests each from Ky and Zustand. Both are MIT-licensed TypeScript projects with focused test commands that run in a few minutes. The selected changes span 40–180 added and deleted lines per pull request. [Task manifest](../../benchmark/tasks.json) · [Ky](https://github.com/sindresorhus/ky) · [Zustand](https://github.com/pmndrs/zustand)

Each arm starts from the merge’s first parent and gives Codex `gpt-6.2-sol` the original pull request title and body. The blackhole arm commits local adoption and runs with the generated Codex hooks enabled. After Codex exits or reaches 30 minutes, the runner saves the agent’s diff outside the pull request’s test files, restores those files from the merge and runs the selected tests. Findings come from `blackhole check` before and after the agent, with each arm’s own ledger.

In preflight, each of the ten test commands failed with the base implementation and passed with the merged implementation. All ten dependency installs and local adoptions completed.

| Arm | Runs completed | Tests passing | Median agent / merged lines | Findings before → after |
| --- | --- | --- | --- | --- |
| plain | 0/10 | n/a | n/a | n/a |
| blackhole | 0/10 | n/a | n/a | n/a |

| Task | Arm | Status |
| --- | --- | --- |
| [ky-849](https://github.com/sindresorhus/ky/pull/849) | plain | Pending |
| [ky-849](https://github.com/sindresorhus/ky/pull/849) | blackhole | Pending |
| [ky-861](https://github.com/sindresorhus/ky/pull/861) | plain | Pending |
| [ky-861](https://github.com/sindresorhus/ky/pull/861) | blackhole | Pending |
| [ky-867](https://github.com/sindresorhus/ky/pull/867) | plain | Pending |
| [ky-867](https://github.com/sindresorhus/ky/pull/867) | blackhole | Pending |
| [ky-880](https://github.com/sindresorhus/ky/pull/880) | plain | Pending |
| [ky-880](https://github.com/sindresorhus/ky/pull/880) | blackhole | Pending |
| [ky-883](https://github.com/sindresorhus/ky/pull/883) | plain | Pending |
| [ky-883](https://github.com/sindresorhus/ky/pull/883) | blackhole | Pending |
| [zustand-3469](https://github.com/pmndrs/zustand/pull/3469) | plain | Pending |
| [zustand-3469](https://github.com/pmndrs/zustand/pull/3469) | blackhole | Pending |
| [zustand-3555](https://github.com/pmndrs/zustand/pull/3555) | plain | Pending |
| [zustand-3555](https://github.com/pmndrs/zustand/pull/3555) | blackhole | Pending |
| [zustand-3568](https://github.com/pmndrs/zustand/pull/3568) | plain | Pending |
| [zustand-3568](https://github.com/pmndrs/zustand/pull/3568) | blackhole | Pending |
| [zustand-3580](https://github.com/pmndrs/zustand/pull/3580) | plain | Pending |
| [zustand-3580](https://github.com/pmndrs/zustand/pull/3580) | blackhole | Pending |
| [zustand-3592](https://github.com/pmndrs/zustand/pull/3592) | plain | Pending |
| [zustand-3592](https://github.com/pmndrs/zustand/pull/3592) | blackhole | Pending |

Run these commands from the Blackhole checkout with Git, Python 3, Node.js, npm, pnpm and Codex available.

```sh
cargo build --locked --bin blackhole
python3 -I tools/replay_benchmark.py --blackhole "$PWD/target/debug/blackhole" --out "$(mktemp -d)/replay" --report docs/proofs/replay-benchmark.md
```

The experiment covers one model and ten tasks. The selected tests cover part of the expected behavior, and the benchmark has no mutation testing yet. It measures local editor hooks. The GitHub judge is outside the experiment.
