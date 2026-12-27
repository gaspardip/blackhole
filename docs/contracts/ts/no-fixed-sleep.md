# ts/no-fixed-sleep

Blocking. Fixture names below are files under `rules/ts/no-fixed-sleep`,
without `.ts`, `.js`, `.test` or `.spec`.

## Catches

### A sleep the test waits for

An `await` written directly in the callback of a test or hook, whose value
is one of these sleeps, for any duration including `0`:

1. `new Promise(resolve => setTimeout(resolve, ms))`, where the executor
   only starts the timer and the timer only calls `resolve`
   (`rejects-a-fixed-sleep-in-a-test-or-hook-body-01` through `-04`,
   `review-promise-callback`, `wrapped-timeout`). The timer is the global
   one, reached by name, through a global object or a `const` alias, or
   `setTimeout` from `node:timers` (`self-timeout`,
   `nested-global-object-timers`, `timeout-global-alias`,
   `timeout-global-destructure`, `timeout-restored-inner`,
   `timeout-node-timers`).
2. `setTimeout` imported from `node:timers/promises`, under any name
   (`rejects-a-fixed-sleep-in-a-test-or-hook-body-05`, `-06`,
   `timers-promises-delay`, `wrapped-import`). A default import of either
   module is read the same way (`timers-default-import`).
3. The global `scheduler.wait(ms)` or `Bun.sleep(ms)`
   (`rejects-a-fixed-sleep-in-a-test-or-hook-body-07`, `-08`,
   `rejects-sleeps-beyond-a-file-s-allowlisted-count-01`,
   `upstream-accept-accepts-a-file-exactly-at-its-allowlisted-count-01`).

Parentheses, optional calls and type assertions are transparent
(`review-await-parenthesized`, `review-optional`,
`review-wrapped-test-callback`). The callback may belong to a modified or
parameterized test, a global hook such as `before` or Mocha's `setup`, a hook or
suite reached
through `test`, a Playwright `test.step`, or an AVA hook or macro
(`rejects-a-fixed-sleep-in-a-test-or-hook-body-09` through `-11`,
`global-before-sleep`, `global-setup-sleep`, `node-test-sleep`, `suite-body-sleep`,
`playwright-sleep`, `ava-hook-and-macro-sleep`). The name of a runner or of a
sleep is also followed through the project's own files, as item 1 of
[`ts/no-test-removal`](no-test-removal.md) says
(`names-from-the-projects-own-file`).

The finding says how to move the runner's own fake clock when the test is
imported from Vitest, Jest, `node:test`, Playwright or AVA
(`nested-global-object-timers`, `jest-sleep`, `node-test-sleep`,
`playwright-sleep`, `ava-hook-and-macro-sleep`). These accept fixtures
follow that advice: `vitest-fake-clock`, `jest-fake-clock`,
`node-test-fake-clock`, `playwright-fake-clock`, `ava-fake-clock`. A sleep
in a hook, in a suite's body, or in a test that uses unimported globals, Mocha
or `bun:test` gets only the general advice (`node-test-sleep`,
`suite-body-sleep`, `rejects-a-fixed-sleep-in-a-test-or-hook-body-01`,
`imported-from-other-runners`).

The advice has two limits. These clocks do not move a wait made through a
named or namespace import of `node:timers/promises`: await that code
instead. And a clock moves only timers that already exist, so when the code
under test does real I/O first, await that I/O before moving the clock.

### A raced sleep whose winning the test accepts

The same sleeps as an arm of an awaited `Promise.race([...])` or
`Promise.any([...])`, when the test provably carries on after the sleep
wins:

- the test drops the race's result, and the arm is the bare sleep or
  `sleep.then(callback)` (`raced-bare-sleep`, `raced-sleep-in-ava-hook`,
  `raced-sleep-returns-a-fresh-symbol`,
  `raced-sleep-returns-an-aliased-symbol`,
  `upstream-accept-allows-signals-fake-timers-and-simulated-latency-06`);
- or the test asserts the result equal to what the callback returns
  (`raced-sleep-that-passes`, `raced-sleep-expected-to-win`,
  `raced-sleep-expected-through-const`,
  `raced-sleep-expected-shared-symbol`, `raced-sleep-strict-assert`,
  `any-sleep-with-a-value`).

The callback returns a primitive literal or a fresh `Symbol()`, directly or
through `const` names declared before the read. A sleep shared by several
races is reported once (`raced-sleep-shared-by-two-races`), and an array
raced several times is judged on all of its races together
(`raced-array-asserted-then-dropped`).

### A timer the rule cannot follow

In a test file, unless it is a type test (`add.test-d.ts`, `add.spec-d.ts`), uses that
would hide a later sleep:

- a timer passed or stored instead of called (`timeout-stored-elsewhere`);
- an unreadable key on a global object, `scheduler` or `Bun`
  (`unreadable-global-timer-key`, `unreadable-timer-owner-key`,
  `aliased-global-timer-receivers`);
- a global timer redefined with `Object.defineProperty`,
  `Object.defineProperties` or `Reflect.defineProperty`
  (`defines-global-timers`, `defines-unreadable-timer-key`);
- a saved timer written anywhere but back where it was read, or where the
  file may have changed what that place is. The write goes to another
  global or key (`restore-into-other-global`,
  `restore-through-alias-of-other-global`, `restore-computed-key`,
  `restore-computed-receiver`), is compound or used as a value
  (`restore-compound-assignment`, `restore-result-returned`), saves a value
  that may differ (`restore-destructured-default`,
  `restore-destructured-into-var`), goes through a receiver that may have
  changed (`restore-through-reassigned-alias`, `restore-through-var-alias`,
  `restore-across-loop-instances`, `restore-across-loop-var-alias`,
  `restore-across-rebound-global-path`) or sits in a `with` body
  (`restore-inside-with`, `restore-destructured-inside-with`). Or the file
  may rebind the global object itself (`rebound-global-before-restore`,
  `rebound-global-by-define`, `rebound-global-by-unreadable-assign`,
  `rebound-global-in-for-of`, `rebound-global-through-cast`,
  `rebound-global-through-define-getter`, `rebound-global-through-helper`,
  `rebound-global-through-member`, `rebound-global-through-reassigned-key`,
  `rebound-global-through-value-of`, `restore-after-alias-passed-on`,
  `restore-after-alias-rebinds-global`, `restore-after-unused-var-alias`,
  `restore-beside-destructured-global-name`).

## Does not catch

Waits that are fine:

- Awaiting the code under test, a promise it settles or an event, and
  fake timers (`allows-signals-fake-timers-and-simulated-latency-01`
  through `-03`, `-07` through `-09`, `bracket-fake-timers`,
  `upstream-reject-asks-to-lower-an-allowlist-entry-once-its-file-has-fewer-sleeps-01`).
- A sleep that simulates latency in a handler, or a timer the test does not
  await (`allows-signals-fake-timers-and-simulated-latency-04`, `-10`).
- A local function that shares a timer's name (`shadowed-timeout`,
  `review-shadowed`, `global-object-name-under-other-global`).
- Putting a saved timer back where it was read (`restores-global-timeout`,
  `restores-global-timeout-hook`, `restores-global-timeout-parenthesized`,
  `restore-module-var`, `restore-through-local-var`,
  `restore-destructured-save`, `restore-through-global-alias`,
  `restore-mixing-alias-and-name`,
  `restore-beside-other-global-writes`,
  `restore-through-alias-beside-private-field`). Only for a global timer:
  putting back one of `node:timers/promises` is reported.
- A value defined through itself, which fails before any timer runs
  (`cyclic-define-target`, `restore-self-referential-alias`).
- Replacing a global timer by plain assignment (`writes-global-timers`),
  and writes to other global properties (`unrelated-global-properties`).
- A watchdog, whose winning the race fails the test: it throws, rejects or
  fails an assertion (`raced-watchdog-throws`, `raced-watchdog-rejects`,
  `raced-watchdog-returns-rejection`, `raced-watchdog-fails-the-test`,
  `raced-watchdog-fails-before-its-value`,
  `raced-sleep-callback-with-throwing-default`,
  `raced-sleep-callback-with-throwing-rest`,
  `raced-sleep-returns-a-late-symbol-alias`,
  `raced-sleep-returns-a-rewritten-symbol-field`), or the test expects
  another value (`watchdog-race`, `raced-watchdog-assert`,
  `raced-watchdog-expect`, `raced-watchdog-checked-otherwise`).

Fixed sleeps the rule misses:

- Playwright's `page.waitForTimeout(ms)`.
- A sleep inside a helper the test calls
  (`allows-signals-fake-timers-and-simulated-latency-05`), another callback
  nested in the test, a `node:test` subtest (`t.test`), the body of a bare
  `describe` or `suite`, or the module's top level.
- A sleep that is returned instead of awaited, chained (`sleep.then(...)`)
  outside a race, or awaited through `Promise.all`, `Promise.allSettled` or
  `for await`.
- A promise built another way: an executor with a second statement,
  `setInterval`, `Promise.withResolvers`.
- `scheduler` imported from `node:timers/promises`, `promises` of
  `node:timers`, `sleep` imported from `bun`, and packages such as `delay`.
- Tests registered through a module that
  [`ts/no-test-removal`](no-test-removal.md) does not list, such as `uvu`, or
  through a file of the project in a way item 1 there does not follow.
- A raced sleep the rule cannot prove the test accepts: its callback
  returns an imported, later declared or unreadable value, a generator or
  nothing (`raced-sleep-returns-an-imported-value`,
  `raced-sleep-returns-a-const-declared-later`,
  `raced-sleep-callback-through-cyclic-const`,
  `raced-sleep-generator-callback`, `raced-sleep-block-without-return`), or
  the expected value is rewritten, an object, or checked in a nested
  callback (`raced-expected-rewritten-let`,
  `raced-expected-read-from-changed-field`,
  `raced-expected-separate-regexes`,
  `raced-result-asserted-inside-callback`). Also a race whose result is a
  `let`, is checked with `.resolves`, or whose sleep carries its value as
  `delay(ms, value)`.
- A timer reached through a conditional member path, such as
  `(flag ? window : globalThis).scheduler.wait(ms)`.
- A restore after the global object is rebound through a name the rule does
  not know (`top`, `frames`, `Function('return this')()`), or after another
  global on the path is replaced (`globalThis.scheduler = other`).
