# ts/no-assertionless-tests

Blocking. A name such as `reject/empty` is a fixture under
`rules/ts/no-assertionless-tests`, without `.ts`, `.js`, `.test` or `.spec`.

The rule reads JavaScript and TypeScript files, whatever their names, except
Vitest's type tests: `add.test-d.ts`, `add.spec-d.ts`. Vitest never runs those,
the compiler fails them (`accept/type-test`). It judges what is written, not what
runs, and leaves out only code that is plainly never reached. Which calls are
tests, which are assertions and which code is never reached is defined once, in the
numbered list of [`ts/no-test-removal`](no-test-removal.md). Names, aliases and
object fields are followed inside one file where the rule can resolve them, and a
name of a runner or an assertion library also through the project's own files, as
item 1 of that list says (`reject/test-from-the-projects-own-file`). The lists at
the end name common cases where it cannot.

## Catches

This list is complete: the rule reports these three things and nothing else.

### 1. A test that asserts nothing

A test (item 1 of that list) whose callback holds no assertion (items 2 and
3), reported at the test (`reject/empty`). The body of an AVA `test.macro` is
judged too, once, where the macro is declared
(`reject/ava-macro-assertionless`). A callback the rule cannot resolve, such as
an imported function or a parameter (`test(title, run)`), is not judged
(`accept/reference`, `accept/ava-unknown-implementation`). A test that starts a
`node:test` subtest with such a callback, `t.test('adds', adds)`, is taken to hold
an assertion, for this rule and not for `ts/no-test-removal`
(`accept/subtest-body-from-elsewhere`).

A callback holds an assertion that is written in its body, nested functions
included (`accept/nested-helper`), or in the body of a function of this file
that is called there, handed to a call by its name as in `load().then(check)`, or
started there as a `node:test` subtest, and that the rule can resolve, and so on
from that function (`accept/ava-context-in-a-helper`, `accept/body-in-an-object`,
`accept/function-passed-by-name`, `reject/function-passed-by-name`,
`accept/subtest-body-in-the-same-file`, `reject/subtest-body-in-the-same-file`).
Code that is never reached, item 4 of that list, holds none, and a test that
stands in such code is reported whatever its callback holds
(`reject/after-a-return`, `accept/after-a-return`), unless the rule cannot
resolve that callback or it is an AVA macro, which is judged where it is declared.

`test(name, t => { ... })` may pass AVA a macro instead of a title. When the
rule cannot read the first argument, the function after it counts as the test,
and the finding says so. A member called `name` is read as a title. If the first
argument is a macro, put a title before it (`reject/ava-title-it-cannot-read`,
`accept/ava-title-it-cannot-read`).

In an AVA test, `run(t)` counts as an assertion too, for this rule and not for
`ts/no-test-removal`, when `run` can only come from another file, as in
`export const pageTest = (title, run) => test(title, t => run(t))`. That takes
all of these (`accept/ava-context-in-a-parameter`,
`accept/ava-context-in-an-anonymous-default`):

- `t` is an argument of the call, also through a spread the rule can resolve;
- `run` is a plain parameter without a default, and nothing assigns to it;
- its function is exported with `export` at the top level of the file, by its
  name or as an anonymous default, but not with `export =` nor as a function
  expression with a name of its own (`export const p = function again(run)`);
- the file uses that name only to export it, in types, and in calls that pass,
  in the place of `run`, a parameter for which the last three points hold too.

`reject/ava-context-in-a-parameter` and
`reject/ava-context-in-a-wrapped-default` hold functions that miss one of them.
Their tests are reported even if each callback in the file asserts.

### 2. A test without a body

Vitest, Mocha and `node:test` pass a test that has nothing to run
(`reject/vitest-without-a-body`, `reject/mocha-without-a-body`,
`reject/node-without-a-body`, `reject/review-function-title`). Item 1 of the
linked list says what is no body. One that `ts/no-skipped-tests` reports, such
as `test.skip('x')` or `test.only('x')`, is left to that rule. AVA refuses such
a test itself, so none is reported there.

### 3. An assertion that cannot fail

Reported at the assertion, also beside others that can fail:

| Form | Reported when | Fixture |
| --- | --- | --- |
| `expect(a).matcher(...)` or `expect.soft(a).matcher(...)`, also through members such as `.not` | the rule knows the matcher, and `a` and all its arguments, if any, are literals or its first argument is the same as `a` | `reject/constant`, `reject/same-id` |
| `expect(a)` alone | `a` is a literal | `reject/review-assertion-bare-literal` |
| `expect(a).to.be.true` or another property that checks when it is read (item 2 of that list) | `a` is a literal | `reject/chai` |
| `a.should.matcher(...)` or `a.should.be.true`, chai's `should` style | as for `expect(a)` in the first and the third row | `reject/should` |
| `assert(a)`, unless it is the `strict` or `ok` export of Node's `assert` | `a` is a literal | `reject/constant-assert` |
| `assert.method(a, b)`, or `should.method(a, b)` on what `chai.should()` returns; of sinon's only `match(a, b)` | `b` is the same as `a` | `reject/same-literal`, `reject/same-assert`, `reject/sinon`, `accept/sinon` |
| `t.true`, `t.false`, `t.truthy`, `t.falsy` or `t.assert` of `(a)` | `a` is a literal | `reject/ava-tautology` |
| `t.is`, `t.not`, `t.deepEqual`, `t.notDeepEqual` or `t.like` of `(a, b)` | `b` is the same as `a` | `reject/ava-tautology` |
| `t.pass()` in the test itself | the test never calls `t.plan(...)` on its own `t` | `reject/ava-tautology`, `accept/ava-counted-pass` |

The rule knows the matchers in `reject/value-matchers`. They ship with Vitest,
Jest, Jasmine, Bun, chai, jest-extended or Testing Library, and can pass on a
constant, or on `a` compared with itself, whatever the code under test did. Any
other may be reading what that code did, so it is not judged
(`accept/own-matchers`): one of your own, as in
`expect('unknown option').toHaveBeenWarned()`, or one that needs a spy, as in
`expect(spy).toHaveBeenCalledWith(spy)`.

`expect` and `assert` include the ones Vitest and `node:test` hand to the test
(`reject/vitest-context-expect`, `reject/node-context-assert`).
An assertion on what the runner hands to the test, AVA's `t` included, is judged
only when that parameter has no default and nothing in the file assigns to it
(`reject/ava-replaced-context`).

A literal is a string, number without a sign, bigint, boolean, `null`, regular
expression or template without substitutions, written in that place. With
`expect` it may also be a variable the rule can resolve to one, such as
`const one = 1`, and in `expect(a)` alone also a field. The same means the
same literal, or the same variable, also under another name the rule can
resolve (`const b = a`). A variable that the file assigns after its declaration
is resolved to nothing, because the assignment may not have run: `let called`,
set to `true` in a callback, may still be `undefined`. A copy of such a
variable, or of an import, is not the same as the original, which may have
changed since (`accept/variable-set-later`, `reject/variable-with-one-value`).

The assertion must be held, as in 1, by the callback of a call on `test`, `it`
or `specify` that is neither a hook nor a `todo`. That includes `test.step`
(`reject/playwright-constant-in-a-named-step`) and a hook inside
`test.describe` (`reject/playwright-constant-in-a-suite-hook`), but not a hook
inside a plain `describe` or at the top level of the file.

## Does not catch

Anything outside the list above. For example:

- A test whose `test` comes from a module the linked list does not name, such
  as `uvu`, or from a file of yours in a way item 1 of that list does not follow.
- A test in a file named like a type test that something else runs, such as
  `node --test`, which runs every file under `test/`.
- A type test that gives the compiler nothing to check, such as
  `test('adds', () => {})`, or that no longer does, as in
  `const sum: number = add(1, 2)` changed to `add(1, 2)`. `ts/no-test-removal` does
  not see that change either: there it counts tests and calls such as
  `expectTypeOf(...)` and `assertType(...)`.
- An assertion behind a condition the rule cannot read, such as
  `if (!server) return;` before it, in a callback nobody calls, written in place
  or named as in `ignore(check)`, or whose failure a `try` swallows. When a change
  brings one of these to an assertion that had none, `ts/no-test-removal` asks for
  an approval, except for the callback.
- An assertion that says little, such as `toBeDefined()`, a function or a method
  named `assertX` or `expectX` that asserts nothing, such as
  `channel.assertQueue('orders')` of amqplib, a `should` of your own that a value
  gets in another file, by an assignment or from a getter, an `expect` of your own
  that `test.extend` puts in the test context, and a function given to supertest
  that asserts nothing: `request(app).get('/').expect(() => {})`.
- Other code that only looks like a check: a method of something the check has,
  `expect(a).toBe.name.trim()`, an error that nothing throws,
  `new assert.AssertionError({message})`, a bound assertion that nothing calls,
  `const check = assert.equal.bind(null, a, 1);`, a method that every object has,
  reached through `call` or a variable, `expect(a).toString.call(a)`, a chai property
  that is deleted or set, `delete expect(a).to.be.true`, a matcher that only describes
  a value, `expect.toBeOneOf([a])`, or `expect.soft(a)` without a matcher on the
  `expect` that Playwright's `base.extend({})` returns.
- A constant, or a value compared with itself, given to a matcher the rule does
  not know, such as one of your own that always passes or
  `expect(spy).not.toHaveBeenCalledTimes(spy)`.
- A supertest request that is never sent: `request(app).get('/').expect(200)`
  without `await`, `return`, `.end(...)` or a callback.
- `parse('1').should.be.true` in a file that loads chai or Vitest while should.js
  comes from another file or under a path (`should/should.js`). `true` is a method
  there, and reading it checks nothing. The same goes for a property that a plugin
  makes a method, when its `()` is left out: `expect(a).to.be.true` with `dirty-chai`,
  `expect(spy).to.have.been.called` with `chai-spies`.
- A check on a promise that nothing waits for: `expect(saved).to.be.rejected`
  without `await` or `return`.
- Other constants: `assert.ok(true)`, `t.true(yes)` with `const yes = true`,
  `assert.equal(one, 1)` with `const one = 1`, `expect(one).toBe(1)` after
  `let one; one = 1;`, `expect(1 + 1).toBe(2)`, two calls of the same function,
  and a field compared with itself, which the code under test may have changed.
- A test that calls a helper with something other than what the runner handed
  it, when another test gives the same helper the real thing:
  `check(expect, total)` in one and `check(fake, total)` in the other. In
  Vitest and `node:test` a hook that does so has the same effect.
- An empty callback that another file passes to `pageTest` above, and one
  written over a field before an exported function passes it on:
  `const o = {run}; o.run = ...; pageTest(title, o.run)`.

## Reports although the test checks something

When the linked list does not count the check, or the check is in a function
the rule does not follow from the test. For example:

- A helper from another file under a name that starts with neither `expect` nor
  `assert`: `opened(page)`, `cart.verifyTotal(3)`. A method needs more after that
  word, and no small letter next: `cart.assert(3)` and `cart.assertsTotal(3)` do
  not count.
- `expect` or `assert` imported from a module the linked list does not name, or
  from a file of yours in a way item 1 of that list does not follow, such as
  `export const expect = wrap(base.expect)` or `export const {expect} = base`, also
  when `test` from the same file is followed.
- Playwright's `expect` taken out of a `test` made in the same file:
  `const {expect} = test.extend({})`. `const expect = test.extend({}).expect` counts.
- A property that a chai plugin checks when it is read, unless the linked list
  names it, such as `expect(transaction).to.be.reverted`.
- A `should` check whose method follows a word that chai itself does not have:
  `total.should.be.bignumber.equal(1)` of a plugin, or should.js's
  `json.should.have.only.keys('a')`.
- A chai property that follows a global `expect(a)` without a connecting word, such
  as `expect(a).exist` or `expect(a).not.ok`.
- Chai's `expect` or `should` taken from a call, from another name of the module or
  by a pattern without a declaration: `chai.use(plugin).expect`,
  `chai.use(plugin).should()`, `import {chai} from '@open-wc/testing'`,
  `({expect} = await import('chai'))`.
- The `expect` or `assert` of a test context inside a nested pattern,
  `({assert: {equal}}) => ...`, or handed to a helper as a member or a constant:
  `check(context.expect, value)`, `const {assert} = t; check(assert, value)`.
  A parameter is followed: `({expect}) => check(expect, value)`.
- An assertion of `tspl(...)` in a function that is handed what it returned:
  `const p = tspl(t, {plan: 1}); check(p, value)`.
- Sinon's `mock.verify()` and `sandbox.verifyAndRestore()`, and `assert` of a
  sandbox kept on `this`, `this.sandbox.assert.called(spy)`, in a variable that is
  set more than once, as with `sandbox = null` in `afterEach`, or handed to or
  returned by a function of the file, and of a global `sinon`. After
  `sinon.assert.expose(chai.assert, {prefix: ''})` its assertions count, but one
  whose first two arguments are the same is reported:
  `chai.assert.callOrder(a, a, b)`.
- supertest's `.expect(200)` on a request the linked list does not trace to
  `supertest`, such as `api.get('/').expect(200)` with `api` from another file
  or `this.agent.get('/').expect(200)`. The others count
  (`accept/supertest`, `reject/supertest`).
- A check that is a method of something else: Cypress's `.should('exist')`,
  AVA's `t.try(...)`, Nightwatch's `await expect.element('body').to.be.visible`.
- `a.should.be.true` in a file that loads neither chai nor Vitest, because
  another file calls `chai.should()` (`reject/should-without-chai`), or that
  loads should.js as well. `a.should.equal(true)` counts there.
- A global `should`, as in `should.exist(a)` after `mocha --require
  chai/register-should` (`reject/should-without-chai`).
- An assertion in a hook, in a class method, in an overloaded function, in a
  function passed on inside an object or a list (`run({done: check})`) or in one
  taken out of an object (`const {check} = checks`).
- An assertion on the parameter that a function of this file gives a callback,
  as in `each(t, c => c.is(...))` (`reject/ava-context-in-a-parameter`) or
  `each(context, ({expect}) => ...)`.
- An assertion on a context that has a default or that the file assigns to, such
  as `t = prepared(t)` (`reject/ava-replaced-context`).
- In AVA, a planned `t.pass()` in a helper (`reject/ava-context-in-a-helper`).
- A type check that only the compiler reads, `if (0) { expect(a).toBe(b); }`, in
  a test that holds nothing else.
- A test that fails only by throwing, such as one that ends in Testing
  Library's `screen.getByText(...)`.
