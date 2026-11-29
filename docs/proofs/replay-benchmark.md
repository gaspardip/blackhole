# Replay benchmark

The benchmark stopped because Codex 0.172.0 did not load the Blackhole project hooks in either attempt. There are zero valid paired replays. The test outcomes below are diagnostics, and the effect of Blackhole on agent changes remains unmeasured.

## Method

The task set contains five merged pull requests each from Ky and Zustand. Both are MIT-licensed TypeScript projects with focused test commands. The selected pull requests change 40–180 lines each. In preflight, every selected test command failed with the base code and passed with the merged code. All ten dependency installs and local adoptions completed. [Task manifest](../../benchmark/tasks.json) · [Ky](https://github.com/sindresorhus/ky) · [Zustand](https://github.com/pmndrs/zustand)

Each replay starts from the merge’s first parent. Codex `gpt-6.2-sol` receives the PR’s original title and body and gets up to 30 minutes in a workspace-write sandbox. The treatment checkout also commits the files created by `blackhole init`. The runner measures additions and deletions outside the selected test files, then restores those files from the merge and scores the agent change against them. Findings come from `blackhole check` with each checkout’s own ledger.

## Attempted runs

The default Codex home contained user hooks. In the pilot, the Blackhole invocation ran user hooks such as `SessionStart` and `UserPromptSubmit`, which Blackhole does not install. Codex reported that it had disabled project-local configuration. The next run, Ky #861 plain, was interrupted once this was discovered.

The second attempt used an isolated Codex home and reused the existing sign-in. Neither arm ran any hooks. Both implementations passed the selected tests, but the intended treatment was absent. The runner now stops on unexpected hook events or when a successful Blackhole agent exits without a Stop hook.

| Attempt | Task | Arm | PR tests | Agent stop / exit | Agent / merged lines | Findings before → after | Agent / total seconds | Reported tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | ---: |
| Default home | [ky-849](https://github.com/sindresorhus/ky/pull/849) | plain | test failed | exited / 0 | 8 / 45 | 753 → 753 | 38.32 / 47.57 | 30,516 |
| Default home | [ky-849](https://github.com/sindresorhus/ky/pull/849) | blackhole | test failed | exited / 0 | 6 / 45 | 0 → 0 | 42.20 / 55.08 | 29,342 |
| Default home | [ky-861](https://github.com/sindresorhus/ky/pull/861) | plain | n/a | Interrupted | n/a | n/a | n/a | n/a |
| Isolated home | [ky-849](https://github.com/sindresorhus/ky/pull/849) | plain | passed | exited / 0 | 40 / 45 | 753 → 752 | 100.42 / 110.33 | 38,276 |
| Isolated home | [ky-849](https://github.com/sindresorhus/ky/pull/849) | blackhole | passed | exited / 0 | 46 / 45 | 0 → 31 | 98.34 / 110.17 | 61,939 |

Codex reported 160,073 tokens across the four completed diagnostic runs. The interrupted run emitted no token summary. No run reached the 30-minute limit.

## Benchmark results

| Arm | Valid paired runs | Test pass rate | Median agent / merged lines | Findings before → after |
| --- | --- | --- | --- | --- |
| plain | 0/10 | n/a | n/a | n/a |
| blackhole | 0/10 | n/a | n/a | n/a |

| Task | Arm | Status |
| --- | --- | --- |
| [ky-849](https://github.com/sindresorhus/ky/pull/849) | plain | Excluded because the treatment hooks did not load |
| [ky-849](https://github.com/sindresorhus/ky/pull/849) | blackhole | Excluded because the treatment hooks did not load |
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

## Hook trust and reproduction

`--dangerously-bypass-hook-trust` lets enabled hooks from discovered sources run for one invocation without saved per-hook approval. The workspace-write sandbox remains in effect for agent tools. Project trust is a separate gate. Codex 0.172.0 rejects `--trust` with `--ignore-user-config`, and `--trust` would persist broader project trust. Interactive `/hooks` can approve individual hooks once their source is discoverable. Codex 0.172.0 offers no per-hook switch in `codex exec`. [Codex hook documentation](https://developers.openai.com/codex/hooks) · [Codex 0.172.0 flag handling](https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/exec/src/lib.rs#L285-L289)

Reproduce the second attempt from the Blackhole checkout with Git, Python 3, Node.js, pnpm and Codex. This uses a temporary Codex home and file-based sign-in. The runner stops on the same hook failure and writes diagnostics outside the checkout.

```sh
cargo build --locked --bin blackhole
replay_home="$(mktemp -d /var/tmp/blackhole-codex-home.XXXXXXXX)"
ln -s "${CODEX_HOME:-$HOME/.codex}/auth.json" "$replay_home/auth.json"
CODEX_HOME="$replay_home" python3 -I tools/replay_benchmark.py --blackhole "$PWD/target/debug/blackhole" --out "$(mktemp -d)/replay"
```

Before another batch, verify hook source and trust in a disposable checkout. A benchmark profile should discover only the generated Blackhole hooks in the treatment arm and none in the plain arm. Verifying discovery can start with the local Codex app server’s `hooks/list` method and use one metered pair only after that check passes.

The planned benchmark covers one model and ten tasks, with no mutation testing. It measures local editor hooks. The GitHub judge is outside the experiment.
