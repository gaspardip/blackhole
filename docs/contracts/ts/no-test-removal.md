# ts/no-test-removal

Blocking in `blackhole ci` under the `tests` gate.

## Catches

The judge starts with files that the base commit judges. A file qualifies
when a dot-delimited segment of its name is `test`, `spec`, `fixture`, `mock`,
or `test-d` or `spec-d` as in Vitest's type tests
(`evasion/type-test-assertion-removed`, `evasion/type-test-removed`), when one is
`setup` or `commands` in a JavaScript or TypeScript file (`test-setup-deleted`,
`test-commands-deleted`, `python-setup-deleted`), or when a directory segment is
`__tests__`, `test`, `tests`, `testing` or `test-utils`.

The gate reports a qualifying file that disappears, including a rename
into a base-excluded path. For a file that remains, it compares test cases,
[tests outside a skip](#tests-outside-a-skip),
[tests outside a plain or changed skip](#tests-outside-a-plain-or-changed-skip),
assertions, [assertions that always run](#assertions-that-always-run) and
[assertions per call of their helper](#assertions-per-call-of-their-helper)
separately. It follows renames reported by Git and uses the old path's script
syntax if the destination has no recognized script extension. Source that
cannot be parsed contributes zero to every count. It also reports
[a rename that takes a file from its runner](#renames-that-leave-a-runner).

A changed or renamed test file also reports each non-test file that its base version
loaded at runtime through a relative specifier and its head version no
longer loads, while that file, or the path Git renamed it to, still exists
in the head. A test pointed at a copy of the code it covered leaves the
original untested (`retargeted-subject`). A type-only import of the
original does not count as loading it (`subject-kept-as-type`), and an
unchanged test moved beside a copy is held too (`moved-beside-a-copy`). A
specifier resolves the way TypeScript reads it: from a TypeScript test,
`.js`, `.jsx`, `.mjs` and `.cjs` are first read as their TypeScript
counterparts, while a JavaScript test loads the file it names
(`javascript-subject-beside-typescript`). Then a script extension is
added, then the specifier is read as a directory's `index`
(`subject-respelled`, `subject-renamed`); a JavaScript test's `import`
tries them in Vite's order, `.mjs`, `.js`, `.mts`, `.ts`, `.jsx`, `.tsx`,
`.json` (`javascript-test-of-a-typescript-subject`,
`json-beside-a-typescript-subject`), and its `require` in Node's order,
`.js`, `.json`, `.node` (`commonjs-subject-beside-typescript`,
`commonjs-subject-beside-esm`).
A malformed script renamed to a path without a recognized script extension
still produces a parse finding when both paths are judged.

The count covers these forms in parsed JavaScript and TypeScript. An
invocation site can be a call, an optional call, a `new` expression or a
tagged template.

1. Test cases are invocation sites that register a test: the resolved runner
   path starts with `it`, `test` or `specify`, and every later name keeps it a
   test. Those are the same three, `only`, `skip`, `fixme`, `fail`, `fails`,
   `failing`, `expectFailure`, `concurrent`, `sequential`, `serial`, and the
   factories `each`, `for`, `extend`, `override`, `scoped`, `if` and any name
   ending in `If`, such as `runIf`. Hooks and every other member, such as
   `test.setTimeout`, `test.use`, `test.step` and `test.describe`, are not
   cases (`setting-in-place-of-a-case`). A factory registers nothing until its
   result is called, so the call that makes the table or the extended test is
   excluded (`factory-in-place-of-a-case`, `condition-in-place-of-a-case`,
   `overridden-case-removed`), and so is an AVA `test.macro` declaration. A
   recognized `todo` modifier and a truthy `todo` runner option, or in `node:test`
   any `todo` but `false` and `undefined`, exclude the
   site. The runner recognizes globals and supported exports from `vitest`,
   `@jest/globals`, `node:test`, `mocha`, `bun:test`, `@playwright/test` and
   `ava`, including aliases the resolver can follow
   (`evasion/mocha-import-test-removed`). `playwright/test` and Playwright's
   component packages, such as `@playwright/experimental-ct-react`, are read like
   `@playwright/test`. A default import of `@jest/globals`, `mocha` or `bun:test`
   is read as the whole module (`evasion/bun-default-import-double`). AVA's `test`
   is read from `import test from 'ava'`, `require('ava')` and
   `require('ava').default` (`evasion/ava-required-test-removed`).
   A parameterized test registration, including one that uses an AVA macro,
   counts once at its invocation site. So does a test whose runner a condition
   picks, as in `(slow ? it.skip : it)('adds', () => { ... })`.

   A name may also reach the test file through other files of the project, as in
   `import {test, expect} from './cart.fixture'`
   (`evasion/own-fixtures-test-removed`, `evasion/own-fixtures-behind-a-barrel`).
   The judge finds such a file the way it finds a test's subject, above, and reads
   where the exported name comes from: an import, another file that hands it on, also
   by `export * from`, a variable with one value, and what
   `test.extend(...)`, `expect.extend(...)`, `expect.configure(...)`,
   `mergeTests(...)` or `mergeExpects(...)` makes of it. This holds for every name
   that a rule knows by its module, `expect`, `vi` and `node:timers/promises`
   included. The judge does not follow:

   - a name that a function of the project returns or a condition picks, as in
     `export const test = slow ? base.extend(a) : base`;
   - a file reached through the name of a workspace package, a path alias or
     `package.json` imports, in this gate through a linked directory, and next to the
     target of a link that is itself such a file;
   - what CommonJS exports: `module.exports = {test}`;
   - `cart.test(...)` and `cart.expect(...)` on a namespace of a project's file, from
     `import * as cart from './cart.fixture'` or `export * as cart from ...`. Only the
     skips on it, as in `cart.test.skip(...)`, are read;
   - a name an export takes out of an object, `export const {describe} = test`;
   - a name that can come from two packages, each through its own `export * from`, and
     files that only take the name from each other.

   A registration without a body is not a case, because Vitest, Mocha and
   `node:test` pass it without running anything (`test-emptied-to-its-title`).
   `ts/no-assertionless-tests` reports it unless `ts/no-skipped-tests` does.
   The title and an argument the runner never calls, such as a fourth one, are
   no body. Only `node:test` also takes the body first or as `fn` in its
   options, and there `fn` replaces a function passed beside it. There an
   unreadable member called `name` in the first place is a title, as in
   `test(checks.name)` with an imported `checks`. Any other value the resolver
   cannot read, such as an imported name, a call, `new Proxy(...)` or
   any other `new`, or an unreadable spread, counts as a body
   (`unreadable-options-removed`). What a list or an object gets after its literal
   is not seen, so `options.fn = () => { ... }; test('adds', options)` reads as no
   body. AVA refuses a test without a body, so the judge does not look for one
   there. A Playwright skip inside a body, such as
   `test.skip(slow, 'why')`, is no case either (`playwright-skip-removed`).
2. Assertions are invocation sites whose resolved runner starts with a name
   beginning with `expect` or `assert`, including Node's `assert` and strict
   assert modules and what `chai`, `@esm-bundle/chai` and `@open-wc/testing`
   export. What `tspl(t, { plan: 2 })` of `@matteo.collina/tspl` returns is Node's
   `assert` as well (`evasion/tspl-assertion-removed`), but its `end`, `completed`
   and `then` check nothing (`evasion/tspl-assertion-to-a-wait`). The `assert` of
   `sinon`, or of a sandbox that `sinon.createSandbox()` returns, counts too
   (`evasion/sinon-assertion-removed`). `assert.pass` and `assert.expose` never
   count, whatever `assert` comes from. When the resolver finds no runner, a site
   also counts if its callee is a bare identifier with either prefix, except for
   the exact names `expect` and `assert`, or a member with a name such as
   `assertTotal` or `expect_total`, where something other than a small letter
   follows the prefix: `cart.assertTotal(3)`, but neither `cart.assert(3)` nor
   `expect.assertions(1)`. Each call in a chain counts
   (`evasion/check-in-a-chain-removed`). A global counts as a runner here only
   when it names a test or a suite, or starts with `expect` or `assert`. So a check
   of Cypress's `cy` counts (`evasion/check-of-a-global-removed`), and so does a
   call of `const assertDone = jest.fn()` with the global `jest`, but not with an
   imported one.
   Playwright's `test.expect(...)` is read as `expect(...)`.
   The assertions a runner hands to the test itself count too:
   - Vitest's `expect` and the `assert` of `node:test`, read as the imported
     ones: `context.expect(...)`, `({expect}) => ...`, `t.assert.equal(...)`,
     `const {assert} = t` (`evasion/vitest-context-expect-removed`,
     `evasion/node-context-assert-removed`). They come with the first parameter
     of the callback of a test or a hook, under `test.for` with the second and
     under `test.each` with none. In `node:test` they also come with the first
     parameter of a function given to `t.test(...)` or to a hook of the context,
     such as `t.beforeEach(...)`. The global `test` and `it` are read as
     Vitest's.
   - An AVA assertion method on the first parameter of a test callback, but
     not on a name destructured in the parameter list.

   None of these parameters counts when the parameter itself has a default, as in
   `(t = wrap) => ...`, when the file assigns to it, or when the callback is in a
   wrapper, as in `test(title, wrap(({expect}) => ...))`. What such a parameter
   hands on, as in `t.test('title', a => a.assert.equal(...))`, does not count
   either. A default inside the pattern, `({expect = wrap}) => ...`, changes
   nothing.

   Except for AVA's `pass`, they also count in a function of the same file
   that the judge can resolve and that is handed the context, or a parameter
   that holds its `expect` or `assert`, as a plain argument
   (`ava-helper-assertion-removed`). So the count drops when such a helper
   moves to another file, when it is handed `{t, value}` in place of
   `t, value`, `t.assert` in place of `t` or a constant such as
   `const {assert} = t`, and when `check.bind(null, t)` is
   passed on to another function. The AVA methods are `pass`, `fail`,
   `assert`, `truthy`, `falsy`, `true`, `false`, `is`, `not`, `deepEqual`,
   `notDeepEqual`, `like`, `throws`, `throwsAsync`, `notThrows`,
   `notThrowsAsync`, `regex`, `notRegex` and `snapshot`, called directly:
   `t.is.skip(...)` does not count.

   On `expect(a)` and `expect.soft(a)`, Vitest's included, a property that
   checks as soon as it is read counts without a call: `expect(a).to.be.true`
   (`evasion/chai-assertion-removed`). These are chai's `Arguments`, `NaN`,
   `arguments`, `callable`, `empty`, `exist`, `exists`, `extensible`, `false`,
   `finite`, `frozen`, `iterable`, `null`, `numeric`, `ok`, `sealed`, `true` and
   `undefined`, sinon-chai's `called`, `calledOnce`, `calledThrice`,
   `calledTwice`, `calledWithNew` and `notCalled`, and chai-as-promised's
   `fulfilled` and `rejected`. Between it and `expect(a)` there may only be
   chai's connecting words (`to`, `be`, `been`, `is`, `that`, `which`, `and`,
   `has`, `have`, `with`, `at`, `of`, `same`, `but`, `does`, `still`, `also`),
   `not`, `eventually` and `always`. Unless this file takes `expect` from chai or Vitest by
   `import` or `require`, or from Vitest's test context, at least one word other
   than `not` must stand there:
   Jest's `expect` has none of them, so `expect(a).to.be.true` fails there, but
   `expect(a).toBe.true` or `expect(a).not.null` checks nothing and goes on
   (`evasion/jest-matcher-left-uncalled`). A method that is not called checks
   nothing and does not count: `expect(a).to.equal`. Nor does a property after
   `?.`, after `expect.poll(...)`, which Vitest reads on `null`, or after
   `.resolves` or `.rejects`, which Vitest 4 reads on the promise.

   Chai's `should` style counts too (`evasion/should-assertion-removed`): a call
   such as `a.should.equal(1)`, and `should.exist(a)` or `should.not.exist(a)` on
   what `chai.should()` returns. Between `should` and the method there may only be
   the words above, `a`, `an`, `all`, `any`, `contain`, `contains`, `deep`,
   `include`, `includes`, `itself`, `length`, `lengthOf`, `nested`, `ordered` and
   `own`. Without chai a value has no `should`, so the test fails there. A property
   from the list above, as in `a.should.be.true`, counts only in a file that loads
   chai or Vitest by `import` or `require`, also as `chai/register-should`, and does
   not load `should`: should.js has the same names as methods, and reading one there
   checks nothing. An `import type` loads nothing. Nothing after `should?.` counts.

   Every `.expect(...)` on a supertest request counts, so a chain of two counts
   twice (`evasion/supertest-expect-removed`). The request must come from this
   file's own `import` or `require` of `supertest`, directly as in
   `request(app).get('/').expect(200)`, through `request.agent(app)`, through a
   variable or an object field the judge can resolve, or through a function of
   this file that ends by returning it, such as
   `const get = path => request(app).get(path)`. A request that comes from another
   file or sits on `this` does not count, nor does one from `new Test(...)`. One
   in a parameter or a variable does not count when the judge cannot tell which
   value that holds.

   The judge counts each source position once across the file, including
   top-level assertions and assertions in helpers.
3. What only prepares a check is excluded: the builders `expect(...)`,
   `expect.soft(...)`, `expect.poll(...)`, `expect.element(...)` and Jasmine's
   `withContext(...)`, wherever it ends the chain; the calls that set `expect` up or
   ask about it, `expect.assertions`, `expect.hasAssertions`, `expect.extend`,
   `expect.configure`, `expect.getState`, `expect.setState`,
   `expect.addEqualityTesters` and `expect.addSnapshotSerializer`; and the calls
   that describe a value, `expect.any`, `expect.anything`, `expect.arrayContaining`,
   `expect.arrayOf`, `expect.objectContaining`, `expect.schemaMatching`,
   `expect.stringContaining`, `expect.stringMatching` and `expect.closeTo`, also
   after `expect.not`. A standalone bare `expect` on a recognized literal counts.

   So is a method that every object has, called on an `expect`, an `assert` or a
   `should` or on what is read from one, as in `expect(a).toString()`
   (`evasion/assertion-turned-into-a-string`): `hasOwnProperty`, `isPrototypeOf`,
   `propertyIsEnumerable`, `toLocaleString`, `toString` and `valueOf`. A `bind` is
   excluded where it is a statement of its own, `assert.equal.bind(null, a, 1);`, and
   counts elsewhere, as in `const same = assert.equal.bind(assert)`.
4. Code that is never reached holds no test case and no assertion
   (`assertion-after-a-return`, `test-returns-before-its-assertion`,
   `suite-returns-before-its-tests`, `test-under-a-false-condition`), and a call
   there hands no context to a helper (`context-helper-called-after-a-return`).
   So it can go without an approval (`dead-assertion-removed`). It is what
   stands, nested functions included:
   - After a statement that ends the list it is in, which is a file, a function
     body, a block or a `case`. Such a statement is a `return`, `throw`, `break`
     or `continue`, a block that holds one of them, or an `if` whose taken
     branch, or both branches, end that way. A function declared further down
     still counts, because the code before the end can call it.
   - In the branch that an `if` never takes because its condition is constant: a
     literal, such as `false` or `0`, `undefined`, `NaN`, a list, an object, a
     regular expression, a function, a class or a `new` value, or a `const` whose
     own initializer is one of these.

## Tests outside a skip

`ts/no-skipped-tests` reports a skipped suite once, and a hook that skips
once, however many tests they stop. The ledger row that allows one still fits
after a running test moves into that suite (`test-moved-into-a-skipped-suite`),
the skip moves to the suite around it (`suite-skip-moved-outward`) or the hook
moves to the file (`skipping-hook-moved-to-the-file`). So the gate also counts
the test cases that run when these skips stop theirs, and notes the fall as
`tests outside a skip 9 -> 3`.

It notes only a fall greater than what other findings show already: one test
for each test case the file lost, and one for each finding of
`ts/no-skipped-tests` it gained. A new test in a skipped suite takes nothing
away (`test-added-to-a-skipped-suite`), nor does a skip that moves from one
test to another (`skip-moved-between-tests`).

1. A skip stops what `ts/no-skipped-tests` reports it for. A skipped test or
   suite stops itself and what its body registers, whether a modifier, a name
   such as `xdescribe`, an option, an alias or a condition such as
   `slow ? describe : describe.skip` skips it
   (`test-moved-under-a-conditional-skip`). A skip that a body calls, such as
   `t.skip()`, `getTestContext().skip()`, `this.skip()`, `this.currentTest.skip()`,
   `pending()` or Playwright's `test.skip()` and
   `test.info().skip()`, stops the test or suite around it. In a hook it stops
   the suite the hook stands in, or the whole file (`skip-moved-into-a-hook`,
   `info-skip-moved-to-the-file`, `pending-hook-moved-to-the-file`). A skipped
   hook, step or `node:test` subtest stops no test case. An argument the judge
   cannot read counts as options that skip only when a body it can read follows
   the title and that argument. Otherwise it may be the title or the body
   itself, as in `it('adds', fakeAsync(() => { ... }))`, and stops nothing
   (`wrapped-test-moved-into-a-skipped-suite`).
2. A test case runs when the file reaches it without entering a skipped
   registration. A body that two suites share runs while one of them does
   (`running-suite-of-a-shared-body-dropped`). A function whose calls the
   judge cannot see, such as `cases` in `[1].forEach(cases)`, runs where its
   name is used, or the name of the variable, object or class that holds it.
   One whose name nothing uses runs where it is written. A call or a use in
   code that is never reached, item 4 of the list above, runs nothing.

## Tests outside a plain or changed skip

`describe.skipIf(onWindows)` is one finding of `ts/no-skipped-tests`, and stays
one as `describe.skip` (`skip-condition-dropped`) or as
`describe.skipIf(onWindows || process.env.CI)` (`skip-condition-widened`), which
stop its tests where they ran. The judge cannot tell a wider condition from a
narrower one, nor one that always holds from one that sometimes does. So it also
counts the test cases that run when only some skips stop theirs: the plain ones,
and those under a condition that no skip in the base version of the file has. It
notes a fall as `tests outside a plain or changed skip 3 -> 1`.

It notes only a fall greater than what the counts above show already: the test
cases the file lost and the findings it gained, or the fall in tests outside a
skip.

1. The condition of a skip is what `skipIf`, `runIf` or Bun's `if`, `todoIf` or
   `failingIf` is given, the value of an option such as `skip`, the first argument
   of a skip in a body, what picks the runner in `slow ? it.skip : it`, and the
   condition of each `if`, `? :`, `&&`, `||` and `??` that a skip in a body or a
   hook stands in. `?.` is none: a statement `t.skip?.()` is plain.
2. Two conditions are the same when their syntax is, apart from layout,
   parentheses, comments, a double `!` and the reason in `slow && 'too slow'`.
   `skipIf(!up)`, `runIf(up)`, `{skip: !up}` and `if (!up) t.skip()` have one
   condition (`skip-condition-respelled`).
3. A name in a condition stands for its declarations in this file and all that is
   assigned to it, each with the conditions around it. So a variable or a function
   can get another name, but not another value
   (`skip-condition-widened-in-a-constant`). An import, a `require`, a parameter
   and the variable of a loop stand for their name only, so that name must stay.
4. A skip in a `catch`, a `case` or a `while`, or after an early `return`, is under
   a condition as well. Only its kind counts, so such a skip cannot become plain
   (`skip-moved-out-of-a-catch`), but the condition itself can change.
5. A skip is plain when it has no condition (`test-moved-to-an-inner-skip`) or one
   that is a constant and skips, as in `skipIf(true)` or `{skip: 'flaky'}`. `.only`,
   `.fails` and an option such as `{only: true}` are plain too.

## Assertions that always run

One line under a condition, such as `if (!process.env.PRICES) return;`, switches
a test off and leaves its assertion in the file
(`test-returns-under-a-condition`). The judge cannot tell a condition that never
holds from one that always does, so it counts the assertions that no condition
can keep from running, and notes a fall as `assertions that always run 2 -> 1`.
A fall in assertions explains as much of it, so a deleted assertion gives one
note.

An assertion always runs when:

1. Control can reach it, as item 4 of the first list says.
2. Neither it nor a function around it stands in a branch of an `if` or a
   `? :`, on the right of `&&`, `||` or `??`, in a `case` or in the body of a
   `while` (`assertion-moved-under-a-condition`, `test-moved-under-a-condition`),
   nor anywhere in a chain with `?.`, as in `expect(sum).toBeOne?.()`, which does
   nothing when the runner has no such matcher (`assertion-on-an-optional-matcher`),
   or `server?.check(() => { expect(...); })`.
   A function used there by name, as in `cases.forEach(up ? check : log)`, stands
   there too. An `if` on a constant, as in item 4, and a `while (true)` are no
   condition.
3. Neither stands in a `try` that can hide that the assertion failed, with a
   `catch` (`assertion-failure-caught`) or with a `finally` that may leave early,
   as in item 4 below, nor in that `catch`.
4. Nothing before it in the same function may leave early without a failure: a
   `return`, or a `break` or `continue` that leaves the loop, `switch` or block
   it stands in. A `throw` fails the test, so
   `if (sum === undefined) throw new Error('no sum')` changes nothing
   (`assertion-after-a-throwing-guard`).
5. The function it stands in runs, as item 2 of the list above says for a test,
   from a place where 1 to 4 hold as well.

A skip by itself changes nothing here: `ts/no-skipped-tests` and the tests
outside a skip show it.

## Assertions per call of their helper

A helper that asserts is written once, however many tests call it. A test can
stop calling it, keep another assertion, and no count above falls
(`helper-no-longer-called`). So the judge counts each assertion that always runs
once per run of the function it stands in, as though the helper were written out
at every call, and notes a fall as `assertions per call of their helper 4 -> 3`.
What the count above lost explains as much of it.

A function runs as often as these add up to:

1. Once per call of it, and per place that gives it to a test, a suite, a hook
   or a step (`shared-hook-dropped`), for each run of the code around that place.
2. As often as the code around the place runs, where another call takes it or an
   object or a list that holds it, written there or by name, as in
   `rows.forEach(check)`, `waitFor(() => { ... })` or `app.route({handler: check})`.
   Several such places count as the one that runs most, because
   `process.off('exit', check)` beside `process.on('exit', check)` is no second
   check. For a function that the file also calls, only its own name counts here,
   not an object that holds it.
3. Once where the file does not show its calls and no call takes it, however often
   the code around it runs: a function that another one returns, a method, or one
   that is assigned, as in `socket.onmessage = check`. A second `setup()` is not a
   second check of what it returns.
4. Never where the file neither uses nor exports its name. So the last call of a
   helper counts too (`last-call-of-a-helper-dropped`), and so does an assertion
   that moves into such a function.

Functions that call each other run as often as other code enters them. A call of
a function of the file whose name starts with `expect` or `assert` is one of the
assertions of the counts above. Here it counts only when that function holds no
assertion that always runs (`helper-written-out`). The call of a method of a
class, or of an object that a function returns, does not lead to that method, so
`new Cart().assertTotal(3)` counts beside the assertions inside `assertTotal`.

A skip by itself changes nothing here either. A body that a running and a skipped
suite share runs twice, so dropping the running one shows in this count and in the
tests outside a skip.

## Renames that leave a runner

A renamed file is reported when a runner that takes the old path by its default
patterns does not take the new one. Each row answers for itself, from the path alone:

| Runner | Files that ask it | Takes |
| --- | --- | --- |
| Vitest and Playwright | all | `<subject>.test.<ext>` and `<subject>.spec.<ext>` |
| Jest | all | the first row, `test.<ext>`, `spec.<ext>` and everything below `__tests__` |
| a test folder | all | the first row and everything below `__tests__`, `test` or `tests` |
| Mocha's patterns | all | the third row, but no path with a file or folder that starts with a dot |
| `node --test` | those that load `node:test` | everything below `test`, and the names `test`, `test-*`, `*.test`, `*-test` and `*_test`, but no `.jsx` or `.tsx` |
| AVA | those that load `ava` | the third row, `test-*`, and `test.<ext>` at the root, in `src` or in `source`, but no name that starts with `_` and nothing in a folder `helper`, `helpers`, `fixture` or `fixtures` below `test` or `tests` |

`<ext>` is `js`, `jsx`, `ts`, `tsx`, `mjs`, `cjs`, `mts` or `cts` in lower case. No runner
takes a path through `node_modules`, and `node --test` and AVA take none with a file or
folder that starts with a dot either. AVA answers twice, the second time for `js`,
`mjs` and `cjs` only, which is all it reads until a project configures more. What a
file loads is read from its base version.

A file named like the first row is a test. Any other file, such as `test/total.js`, can
be a helper and is only reported when its base version holds a test case
(`accept/renamed-for-the-same-runner`). See `renamed-past-every-runner`,
`renamed-past-node-test`, `renamed-past-ava`, `rename-without-extension` and
`evasion/test-renamed-to-a-source-file`.

## Approval

The same approval clears the `tests` gate as for a protected change.
Someone with write access who authored none of the change must approve
the exact head commit in the supplied `--approvals` file. Their latest
non-comment review must be that approval. Findings such as parse errors
are judged separately.

## Does not catch

- An emptied test callback when the recognized call stays and the file's
  assertion count stays the same.
- A call of what a registration returns, such as
  `test('first', check)?.('second', check)`, which counts and registers nothing.
- A test whose body is a value the resolver cannot read and that is no
  function, such as `test.concurrent('title', Math.PI)` or a variable that is
  never assigned, and a table without rows, `test.each([])`.
- A Mocha test whose function is its third argument. Mocha never runs it,
  Vitest does, and global names do not tell the two apart.
- An assertion weakened or replaced with another counted assertion.
- What only the compiler checks in a type test: a type annotation, as in
  `const sum: number = add(1, 2)`, `satisfies` or `@ts-expect-error`.
- One reported call changed to another, such as `describe.only`, `it.only`,
  `it.fails` or Playwright's `test.fail()` changed to a plain skip: each counts
  as skipped before and after.
- A condition that another skip of the base file has, put on a skipped test in
  place of its own or beside it, and `{only: slow}` changed to `{skip: slow}`.
- `{todo: slow}`, `{expectFailure: slow}`, `if (slow) t.todo()` or Playwright's
  `test.fail(slow)` changed to a skip under the same condition.
- A condition that changes where this file does not show it or the judge does not
  look: in the file an import or a `require` comes from or through
  `import {always as onWindows}`, in the value a parameter, a table row or a loop
  brings, also under the name an import had, in a change to an object or a list,
  such as `env.slow = true`, `process.env.SLOW = '1'` or `slow.push('adds')`, in the
  `try` above a skip in a `catch`, or in the `if` of an early `return`. The same
  goes for a condition at the call of a helper that skips, or that sets a variable
  a condition reads, as in `if (onWindows) skipAll(t)` changed to `skipAll(t)`.
- A skip that may not run for a reason
  [the list of conditions](#tests-outside-a-plain-or-changed-skip) does not give,
  which counts as plain: one in a `for` loop that may run zero times, in a
  callback, as in `start().catch(() => t.skip())`, or in a logical assignment.
- A test that is registered under a condition, as in `if (!onWindows) it(...)`,
  whose condition changes. No skip is written there.
- An imported suite body, `describe('a', cases)`, that gains `.skip`: this file
  shows none of its tests.
- A test that stops because another one gains `.only`, or that moves out of a
  suite marked `.only`.
- A test in a function nothing calls, or in one assigned to a property or a
  variable, as in `suites.a = () => { ... }`, which counts as running. So does one
  in a function that lost its last call, or the last use that hands it on, while the
  file still uses its name, as in `void cases` or `export {cases}`, or a name
  declared together with it.
- A new test that can end without an assertion, as in
  `if (!server) return; expect(...)`: no count falls.
- An assertion that stops running for a reason neither list gives: a `for` that
  runs zero times, such as one over a filtered list, a logical assignment, a
  default value (`const { sum = expect(...) } = totals`), a function that a condition
  replaces (`let run = check; if (up) run = log; run();`), a promise whose
  `.catch(() => {})` hides the failure, a call that does not come back, such as
  `process.exit(0)`, a function another one returns, called under a condition
  (`const check = checker(); if (up) check();`), or a function that is handed the
  assertion and has the condition or the `try` itself, as in
  `const when = (on, check) => { if (on) check(); }`.
- An assertion that no longer always runs while another one of the file starts
  to, as in `expect(server).toBeDefined(); if (!server) return;`. When the file
  loses an assertion that a condition already held, the note names that loss
  only.
- An assertion that already stood in a chain with `?.`, as in
  `rows?.forEach((row) => { expect(row.ok).toBe(true); })`, and that a condition or an
  early `return` switches off or a `try` hides. That includes what the chain starts
  with, which does run: `run(() => { expect(...); })?.stop()`.
- An assertion that goes away in code that counts as never reached although
  something reads it: a type check under `if (0)`, or a `vi.mock` factory or a
  `vi.hoisted` callback, which Vitest moves to the top of the file.
- A helper that asserts and that a test no longer calls, where the judge does not
  see the call: a method of a class, a helper that another function wraps
  (`const check = retry((x) => ...)`) or that has overload signatures, one in a list
  (`checks[0](1)`), in an object of an object (`is.money.ok(1)`) or in
  `Object.freeze({...})`, one taken out of an object or out of what a function
  returned (`const {check} = setup()`), an imported one, or the last call of an
  exported one, of one in an object (`is.ok(1)`) or of one that a `let` gets later.
- The last call of a helper whose name stays, as in `void check` or
  `const c = check`.
- A helper that a test no longer hands on by its name, as in `load().then(check)` or
  `rows.forEach(check)`, while another place still does or an argument of a call
  still reads its name, as in `describe(check.name, ...)`, or no longer hands on in
  an object or a list that has a name, as in `app.use(is)`.
- One of several calls of a helper whose assertions stand in a function that it
  returns, assigns to a property or a variable, or keeps in an object that no call
  takes, as in `socket.onmessage = (event) => { expect(...); }`, also when a runner
  gets what it returns: `it('adds', adds(1))` beside `it('subtracts', adds(2))`.
- One of several calls between helpers that call each other, while other code still
  enters them as often.
- A call or an assertion that moves into a function that nothing runs and that has
  no name of its own, as in `() => { check(1); }` or a method of an unused class, or
  whose name is only read, as in `void later`.
- A call of a helper that goes while the file gains another one, or while the
  helper gains an assertion, which counts once for every call that is left.
- A test that moves under a skip `ts/no-skipped-tests` does not report as one, or
  such a skip whose condition changes: one in a fixture or another file, a runner
  that a function returns, as in `itIf(up)('adds', ...)`, an option set after its
  object, as in `options.skip = true`, or one that a function of the file adds:
  `const maybe = (title, body) => describe.skip(title, body)` stops its own
  registration, but the tests in `body` count as running.
- A test that moves into a suite where the judge cannot tell the options from the
  title or the body: `describe(options, body)` in `node:test` with an imported
  `options`, `describe('sums', options, withApp(() => { ... }))` with the same, and
  `describe('sums', withApp(() => { ... }), {skip: true})`, which Vitest 3 takes.
- A test skipped by a value that stands where its title or its body may stand, as in
  `test(flaky(), body)` in `node:test` or `it('adds', off(() => { ... }))` with an
  imported function. `ts/no-skipped-tests` reports these only in a file that itself
  writes such an option in an object, as in
  `const flaky = () => ({name: 'adds', skip: true})`, and in the title's place also
  an imported name, as in `test(flaky, body)`. An option that comes from a loop over
  an import, `Object.freeze(flaky)`, `slow ? flaky : 'adds'`, a function that
  returns `{...flaky}`, `Object.defineProperty`, `Object.fromEntries`, `JSON.parse`
  or a class is not seen there, nor is a member read by its place or called `name`,
  as in `test(flaky[0], body)`, `test(flaky.name, body)` or, with the body kept
  there, `test(checks.name, flaky)`, an import given to a function of the file, as in
  `const add = (options) => test(options, body); add(flaky);`, or an option assigned
  in a function that is handed the object (`off(options)`) or before a condition
  picks it (`options.skip = true; test(slow ? options : 'adds', body)`). A class in
  the body's place hides the import before it as well:
  `test('adds', flaky, class { constructor() { ... } })`.
- A test whose body a function of the file wraps or an index picks without running
  it, as in `it('adds', later(() => { ... }))` with
  `const later = (body) => () => {}` or `it('adds', [() => {}, body][0])`, which
  counts as running.
- A test stopped by a skipping hook that is registered in a function the judge does
  not follow, such as a class method.
- A variable that a skip reads and that is declared inside the condition, as in
  `if (onWindows) { var off = true; }` when the skip reads nothing else, or that is
  set in a callback, a loop, a `catch`, a `case` or a chain with `?.`, or after an
  early `return`, as in `let off = false; try { start(); } catch { off = true; }`.
  What that code depends on, here `start()`, can change unnoticed.
- A test with `{todo: off}` where `off` has no value until a condition sets it to a
  constant that is true, such as `true` or a text. It counts as a plain `todo`,
  whatever happens to that condition.
- A test that stops in a file where the body of an imported wrapper skips, as in
  `authTest('a', () => { test.skip(); })`: that skip counts for the whole file.
- A test that moves under a skip while another test of the file starts to run,
  and one more row in the table of a skipped test.
- An AVA test whose title is replaced by an imported macro that ignores the
  function after it: `test(quiet, t => { ... })` reads as a test with an
  unreadable title and keeps both counts.
- A test or assertion replaced, moved, or offset by another counted site
  while both counts stay level in each judged file. Moving a test between
  judged files still requires approval if the source file loses a count.
- A rename that only a runner's configuration, or a pattern outside
  [the table](#renames-that-leave-a-runner), makes a removal: Mocha reads the top of `test`
  and not its folders, and no `.ts` or `.jsx`, Jest 29 leaves out `.test.mjs`, AVA 8
  `.cjs`, AVA also `__helpers__` and `__fixtures__` below `__tests__` and folders such as
  `coverage`, Vitest 3 and older `dist`, `cypress` and `.cache`, and Bun takes
  `add_test.js` and `add_spec.js`.
- A rename of a file that gets `node:test` or `ava` through another file and that the
  first four rows still take.
- A rename of a type test, unless it holds a test case and leaves its test folder:
  `src/add.test-d.ts` to `lib/add-types.ts`. And of a file such as `src/add-test.js`,
  which only `node --test` takes.
- Test execution, runtime case totals, and custom runners or assertions
  outside the recognized forms above.
- A file of the project whose own `test` starts to run nothing, as in
  `export const test = (() => {}) as typeof base`, when no test file changes with it.
- A subject reached through a package name, a `tsconfig` path alias or
  `package.json` imports, and a test that still loads its subject but
  asserts on something else, including one that keeps a side-effect
  import of the subject and takes what it asserts on from a copy.

## Reports without a cause

These ask for an approval although no test stops:

- A skip whose condition changes to one that skips less, or that says the same in
  other words: `onWindows || slow` to `onWindows`, `a || b` to `b || a`, an
  expression to a function that returns it, `(slow ? it.skip : it)` to
  `it.skipIf(slow)`. `skipIf(slow)` changed to `skipIf(false)` or to `.only` is
  another, but a skip can be removed.
- A condition that is only spelled another way: `{slow: slow}` as `{slow}`,
  `{'slow': on}` as `{slow: on}`, `env.CI` as `env['CI']`, `env?.CI` or `env!.CI`,
  `0xAB` as `0xab`, a function it calls as an arrow function, a type added to a
  variable a longer condition reads, or another name for a parameter of a function
  it calls.
- A change to something a condition reads that leaves its value alone: another key
  of the object in `env.slow`, another line of a function it calls, the port in
  `const db = await start({port: 1}); if (!db.ok) t.skip()`, an option beside
  `...slow`, or one more name in `const {platform} = process`.
- Another reason where the old or the new one is no plain text, as in
  `t.skip('no ' + name)`, or where a longer condition holds it, itself or in a
  variable, as in `{skip: slow ? 'too slow' : false}`, or a variable gets it under
  a condition, as in `let off; if (onWindows) off = 'no shell';`.
- A plain skip that becomes `it.skip`, or gets another reason, when a spread or a
  property brings it, as in `{...flaky}` or `{skip: flags.slow}`, and something in
  that object is set under a condition.
- Two skipped tests that change places, or the first of them removed, when the
  condition of each calls a function that calls the other's.
- A test with a skip under a condition in its body, when the `if` around the test
  goes away, and a skip under `if (false)` that gets braces.
- A test whose runner a condition picks, when it becomes a table, as in
  `maybe.each(rows)('adds', ...)`: the judge finds no test case there.
- A test file that changes together with the file its `test` or `expect` comes from,
  when item 1 of the first list no longer finds that name there.
- A rename to a name that the project's runner takes and
  [one of the others](#renames-that-leave-a-runner) does not: `add.test.js` to
  `add-test.js` under `node --test`, `test/add.test.js` to `test/add.js` under it, Mocha or
  AVA, `__tests__/add.test.ts` to `__tests__/add.ts` under Jest, `add.test.js` to
  `add.test.ts` where AVA is configured for TypeScript, or a file rewritten for another
  runner and renamed in one change.
- A type test that leaves its test folder, `test/add.test-d.ts` to `src/add.test-d.ts`,
  and a file whose tests other files run, `test/suite.ts` to `src/suite.ts` where it
  exports a function that calls `it`.
- An assertion split over the branches of an `if`, as in
  `if (windows) { expect(a) } else { expect(b) }`, although one of the two always
  runs. `if (!server) { expect(server).toBeFalsy(); return; }` looks the same and
  switches the test off. A branch that throws in place of an assertion is no
  better, but a guard before the assertion is, as above. So does
  `check(windows ? a : b)` split the same way, for a `check` that asserts.
- An assertion after a labelled block or loop that a jump to that label ends, as
  in `find: for (...) { if (up) break find; }`, which counts as a `return`.
- An assertion that moves under a condition in a test that fails without it,
  because of `t.plan(2)` or `expect.assertions(2)`, and one in a `try` whose
  `catch` throws again.
- A `t.skip()` after which the test returns, both under a condition, which gets a
  finding of `ts/no-skipped-tests` as well.
- An assertion in an exported function, or in one handed on by name as in
  `cases.forEach(check)`, when the file gains a call of it under a condition.
- A test that moves into a suite marked `.only`, which starts it.
- A test that moves under a skip that comes too late to stop it, as in an
  `after` hook.
- A suite with a skipping hook whose registration moves into a wrapper, as in
  `suite('a', () => { beforeEach((c) => c.skip()) })`, and a wrapper that skips
  replaced by `describe.skip`.
- A test under a skip that starts to read what a call returned, when the call's
  callback registers tests and nothing else reads the result, as in
  `const seen = names.map((name) => { it(name, ...); return name; })`.
- An exported function of tests that nothing in the file uses, when the file
  gains a call of it that is never reached.
- Calls of a helper that asserts, folded into a loop, a table or a `beforeEach`, as
  in `[a, b].forEach((x) => check(x))`, as for assertions, or two of its calls that
  become `load().then(check)`, or one where another place already hands it on.
- A helper that only hands another one on, written out where it was called, as in
  `all(rows)` turned into `rows.forEach(check)` in each of two tests.
- A helper that the file calls, when an argument of a call stops reading its name
  without handing it on, as in `describe(check.name, ...)` turned into
  `describe('check', ...)` or `up(check.call(null, 1))` into `up(check(1))`.
- A helper in an object that a call takes, as in `app.use(is)`, when the file gains
  a call of it, as in `is.ok(1)`.
- The skipped one of two suites that share a body, when it goes, and a helper that
  nothing in the file uses, when it loses its `export`.
- Two calls of a helper joined into one, when it returns an object that holds
  checks and that a call took, as in `return Object.freeze({total() { ... }})`.
- An object of callbacks that assert, when a helper that hands it to a call assigns
  it to a variable first or gives it a second name.
- A helper that asserts, when it becomes a method of a class, gets overload
  signatures, is wrapped by another function or starts to call back into a helper
  that calls it, and one that moves to another file while new assertions make up
  for those it held.
- A call of an `expectAll` of the file that asserts through another helper only,
  when that helper is called in its place, or when `xs.forEach(expectOne)` in it
  becomes a loop that calls `expectOne`.
- The last call of a function in a type test, whose assertions only the compiler
  reads.
- A function used under a skip that starts to be used in a way the judge cannot
  see as well, and two exported functions that call only each other.
- A changed import of a folder, `'..'` to `'../lib/main.js'`, whose `package.json`
  names that file as `main`. The judge takes the folder for its `index`, if it has one.
