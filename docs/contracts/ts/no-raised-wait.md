# ts/no-raised-wait

Only builds with the `development-rules` Cargo feature run this rule.
Blocking in `blackhole ci` under the `findings` gate. `blackhole check` sees
one commit, so it cannot run it.

## Catches

A change that makes an existing test wait longer before it checks something. The
finding stands at the raised number, with the old one beside it
(`100 -> 3000`). Every raised wait has its own finding (`every-wait-raised`).

The rule reports a wait only when all of these hold:

1. It is an `await` on `new Promise(resolve => setTimeout(resolve, 100))`
   (`promise-timeout`), on `delay(100)`, `sleep(100)`, `timeout(100)` or
   `wait(100)` with the number alone (`helper-wait`), or on
   `page.waitForTimeout(100)` of any object (`own-fixture`).
2. It stands directly in the callback of a test that has a title, and in no
   `while` or `do` loop there.
3. An assertion stands after it in that callback.
4. The same wait of the same test was there before the change, with a smaller
   number.

Two waits are the same when these texts are equal, without white space,
comments and numbers: the call of the test up to its title, those of the calls
around it, the statement of the wait, and the statements before and after it in
the same block. The rest of the file can change (`new-fixture-beside-it`), and
so can its name (`renamed-test-file`). Several equal waits of one test pair in
order (`first-of-two-equal-waits`).

## Fix

Await what the check needs: the promise that the code under test returns, an
event it emits, or a condition the runner polls (`vi.waitFor`, `expect.poll`).
If that code waits on a timer, move the runner's fake clock.

## Allowed

- A shorter wait (`lowered`), a new one (`another-tests-wait`), and one that a
  condition replaced (`wait-replaced-by-a-condition`).
- A wait after the last assertion (`last-wait`): it gives a late error more time
  to appear.
- The interval of a `while` or `do` loop that polls for a condition
  (`polling-interval`).
- A limit: the runner's, a request's (`request-timeout`), or one on a promise
  (`promise-limit`).

A test that needs more real time needs a person: an approval of the head
switches the rule off for that change. The finding can be neither recorded in
the ledger nor objected to.

## Known wrong reports

An approval is the way out.

- A wait before a check that something does not happen, when real time has to
  pass.
- An interval that the test measures.
- The interval of a `for` loop that polls for a condition.
- A test that a function of another name now registers, with the same title and
  statements.

The name of a helper decides, wherever it comes from, so a `wait` that counts
something else than time is reported too.

## Does not catch

Everything else is silent, for example:

- Another way to write the wait: a number behind a name or in an expression
  (`delay(PAUSE)`, `delay(3 * 1000)`), another helper or a method
  (`pause(100)`, `utils.delay(100)`, `cy.wait(500)`),
  `timers.setTimeout(100)` of `node:timers/promises`, a chained wait
  (`return delay(100).then(check)`), a promise that a name holds
  (`shared-by-tests`), a function that a name holds (`new Promise(tick)`), and a
  timer whose callback checks
  (`setTimeout(() => { expect(…); done(); }, 100)`).
- A number where there was none: `setTimeout(resolve)` before.
- Another place: a step (`in-a-step`), a subtest of `node:test`, the body of a
  suite (`in-a-suite`), a hook, a helper, a callback inside the test
  (`act(async () => { await delay(100); })`),
  a callback passed by name or as an option, a test without a title
  (`untitled-test`), and a test whose runner the rule cannot follow.
- A check that the rule cannot see: one in a function of the same file, or one
  of an unknown assertion library.
- A wait that no longer stands in the same place: a new title of the test or of
  a suite (`same-test-in-another-suite`, `same-test-in-another-table`), a
  rewritten statement beside it (`wait-for-another-check`), another helper,
  which can count in other units (`another-helper`), a reformatted statement of
  its own (a new semicolon), and a test that moved to another file.
- A raised wait beside an equal one that the change adds or removes
  (`second-equal-wait`), two tests with the same title (`same-title-twice`), and
  waits that trade places (`branches-swapped`).
- A file that the head excludes (`in-an-excluded-file`).
- A file that does not parse on one side of the change.

## Provenance

Diff framing from [deslop-please](https://github.com/deterministic-machines/deslop-please) (MIT);
it has no check of waits.
