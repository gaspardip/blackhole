mod common;
use common::{Result, git};
use std::{collections::BTreeMap, fs, path::Path};

const VITEST: &str = "import {beforeEach, describe, expect, it} from 'vitest';\n";
const NODE: &str = "import {beforeEach, describe, expect, it} from 'node:test';\n";
const PLAYWRIGHT: &str = "import {expect, test} from '@playwright/test';\n";
const MOCHA: &str = "import {expect} from 'chai';\n";
const BUN: &str = "import {beforeEach, describe, expect, it} from 'bun:test';\n";

const ONE_STOPS: &str = "tests outside a skip 1 -> 0";
const ONE_OF_TWO_STOPS: &str = "tests outside a skip 2 -> 1";
const ONE_BODY_STOPS: &str =
    "tests outside a skip 1 -> 0, assertions per call of their helper 2 -> 1";

// Name, runner, the file before and after, and the note the change gets.
const CASES: &[(&str, &str, &str, &str, &str)] = &[
    // Another finding of the file accounts for each test that stops.
    (
        "one-more-skip",
        VITEST,
        "it<a> it<b>",
        "it.skip<a> it<b>",
        "",
    ),
    (
        "one-skip-for-two",
        VITEST,
        "describe('s', () => { it<a> it<b> }); it<c>",
        "describe.skip('s', () => { it<a> it<b> }); it<c>",
        "tests outside a skip 3 -> 1",
    ),
    (
        "one-removed",
        VITEST,
        "it<a> it<b>",
        "it<a>",
        "test cases 2 -> 1, assertions 2 -> 1",
    ),
    (
        "one-removed-and-one-stopped",
        VITEST,
        "describe.skip('s', () => { it<a> }); it<b> it<c> it<d>",
        "describe.skip('s', () => { it<a> it<b> }); it<c>",
        "test cases 4 -> 3, tests outside a skip 3 -> 1, assertions 4 -> 3",
    ),
    // What the skip is part of.
    (
        "legacy-name",
        MOCHA,
        "xdescribe('s', () => { it<a> }); it<b>",
        "xdescribe('s', () => { it<a> it<b> });",
        ONE_STOPS,
    ),
    (
        "bare-skip",
        PLAYWRIGHT,
        "test.describe('s', () => { test.skip(({browserName}) => browserName === 'webkit', 'slow'); test<a> }); test<b>",
        "test.describe('s', () => { test.skip(({browserName}) => browserName === 'webkit', 'slow'); test<a> test<b> });",
        ONE_STOPS,
    ),
    (
        "skipped-step",
        PLAYWRIGHT,
        "test.describe.skip('s', () => { test<a> }); test('b', async () => { await test.step.skip('x', async () => {}); expect(1).toBe(1); }); test<c>",
        "test.describe.skip('s', () => { test<a> test<c> }); test('b', async () => { await test.step.skip('x', async () => {}); expect(1).toBe(1); });",
        ONE_OF_TWO_STOPS,
    ),
    (
        "skipped-table",
        VITEST,
        "describe.skip('s', () => { it<a> }); it.skipIf(process.env.CI).for([1])<b> it<c>",
        "describe.skip('s', () => { it<a> it<c> }); it.skipIf(process.env.CI).for([1])<b>",
        ONE_STOPS,
    ),
    (
        "unreadable-title",
        NODE,
        "for (const title of ['x']) describe(title, () => { it<a> }); describe('s', {skip: true}, () => { it<b> }); it<c>",
        "for (const title of ['x']) describe(title, () => { it<a> }); describe('s', {skip: true}, () => { it<b> it<c> });",
        ONE_OF_TWO_STOPS,
    ),
    (
        "wrapped-test",
        VITEST,
        "describe.skip('s', () => { it<a> }); it('b', withApp(() => { expect(1).toBe(1); })); it<c>",
        "describe.skip('s', () => { it<a> it('b', withApp(() => { expect(1).toBe(1); })); }); it<c>",
        ONE_OF_TWO_STOPS,
    ),
    (
        "wrapped-suite",
        NODE,
        "describe.skip('s', () => { it<a> }); describe('r', withApp(() => { it<b> })); it<c>",
        "describe.skip('s', () => { it<a> describe('r', withApp(() => { it<b> })); }); it<c>",
        ONE_OF_TWO_STOPS,
    ),
    (
        "options-before-the-body",
        VITEST,
        "describe('s', options, () => { it<a> }); it<b>",
        "describe('s', options, () => { it<a> it<b> });",
        ONE_STOPS,
    ),
    (
        "spread-options",
        NODE,
        "describe({...options}, () => { it<a> }); it<b>",
        "describe({...options}, () => { it<a> it<b> });",
        ONE_STOPS,
    ),
    (
        "skipped-subtest",
        NODE,
        "describe.skip('s', () => { it<a> }); it('b', async (t) => { await t.test('x', {skip: true}, () => {}); expect(1).toBe(1); }); it<c>",
        "describe.skip('s', () => { it<a> it<c> }); it('b', async (t) => { await t.test('x', {skip: true}, () => {}); expect(1).toBe(1); });",
        ONE_OF_TWO_STOPS,
    ),
    (
        "subtest-hook",
        NODE,
        "describe.skip('s', () => { it<a> }); it('b', (t) => { t.beforeEach((u) => u.skip()); expect(1).toBe(1); }); it<c>",
        "describe.skip('s', () => { it<a> it<c> }); it('b', (t) => { t.beforeEach((u) => u.skip()); expect(1).toBe(1); });",
        ONE_OF_TWO_STOPS,
    ),
    // From a skip in a body to the tests it stops.
    (
        "this-in-a-hook",
        MOCHA,
        "describe('s', () => { before(function () { this.skip(); }); it<a> }); it<b>",
        "describe('s', () => { before(function () { this.skip(); }); it<a> it<b> });",
        ONE_STOPS,
    ),
    (
        "inner-suite",
        VITEST,
        "describe('o', () => { describe('s', () => { beforeEach((c) => c.skip()); it<a> }); it<b> }); it<c>",
        "describe('o', () => { describe('s', () => { beforeEach((c) => c.skip()); it<a> it<c> }); it<b> });",
        ONE_OF_TWO_STOPS,
    ),
    (
        "parallel-suite",
        PLAYWRIGHT,
        "test.describe.parallel('s', () => { test.beforeEach(({}, info) => info.skip()); test<a> }); test<b> test<c>",
        "test.describe.parallel('s', () => { test.beforeEach(({}, info) => info.skip()); test<a> test<c> }); test<b>",
        ONE_OF_TWO_STOPS,
    ),
    (
        "shuffled-suite",
        VITEST,
        "describe.shuffle('s', () => { beforeEach((c) => c.skip()); it<a> }); it<b> it<c>",
        "describe.shuffle('s', () => { beforeEach((c) => c.skip()); it<a> it<c> }); it<b>",
        ONE_OF_TWO_STOPS,
    ),
    (
        "suite-of-a-table",
        VITEST,
        "describe.each([1])('s %d', () => { beforeEach((c) => c.skip()); it<a> }); it<b> it<c>",
        "describe.each([1])('s %d', () => { beforeEach((c) => c.skip()); it<a> it<c> }); it<b>",
        ONE_OF_TWO_STOPS,
    ),
    (
        "hook-of-a-setup",
        VITEST,
        "const setup = () => { beforeEach((c) => c.skip()); }; describe('s', () => { setup(); it<a> }); it<b>",
        "const setup = () => { beforeEach((c) => c.skip()); }; describe('s', () => { setup(); it<a> it<b> });",
        ONE_STOPS,
    ),
    (
        "hook-of-a-callback",
        VITEST,
        "describe('s', () => { [1].forEach(() => { beforeEach((c) => c.skip()); }); it<a> }); it<b>",
        "describe('s', () => { [1].forEach(() => { beforeEach((c) => c.skip()); }); it<a> it<b> });",
        ONE_STOPS,
    ),
    (
        "hook-of-a-conditional-suite",
        VITEST,
        "const maybe = process.env.CI ? describe : describe.skip; maybe('s', withApp(() => { beforeEach((c) => c.skip()); it<a> })); it<b> it<c>",
        "const maybe = process.env.CI ? describe : describe.skip; maybe('s', withApp(() => { beforeEach((c) => c.skip()); it<a> it<c> })); it<b>",
        ONE_OF_TWO_STOPS,
    ),
    (
        "wrapped-body",
        PLAYWRIGHT,
        "test('a', traced(slowly(async () => { test.skip(); expect(1).toBe(1); }))); test.describe.skip('s', () => { test<b> }); test<c>",
        "test('a', traced(slowly(async () => { test.skip(); expect(1).toBe(1); }))); test.describe.skip('s', () => { test<b> test<c> });",
        ONE_STOPS,
    ),
    (
        "outer-context-in-a-subtest",
        NODE,
        "it('a', async (t) => { await t.test('x', () => { t.skip(); }); expect(1).toBe(1); }); describe.skip('s', () => { it<b> }); it<c>",
        "it('a', async (t) => { await t.test('x', () => { t.skip(); }); expect(1).toBe(1); }); describe.skip('s', () => { it<b> it<c> });",
        ONE_STOPS,
    ),
    (
        "hook-in-a-wrapped-subtest",
        NODE,
        "it('a', async (t) => { await t.test('x', slowly(() => { beforeEach((c) => c.skip()); })); expect(1).toBe(1); }); describe.skip('s', () => { it<b> }); it<c>",
        "it('a', async (t) => { await t.test('x', slowly(() => { beforeEach((c) => c.skip()); })); expect(1).toBe(1); }); describe.skip('s', () => { it<b> it<c> });",
        ONE_OF_TWO_STOPS,
    ),
    (
        "helper-without-a-context",
        VITEST,
        "const prepare = (c) => c?.skip(); prepare(); it('a', (c) => { prepare(c); expect(1).toBe(1); }); it('b', (c) => { prepare(); expect(1).toBe(1); });",
        "const prepare = (c) => c?.skip(); prepare(); it('a', () => { expect(1).toBe(1); }); beforeEach((c) => { prepare(c); }); it('b', () => { expect(1).toBe(1); });",
        ONE_STOPS,
    ),
    (
        "hook-of-something-else",
        MOCHA,
        "import {player} from './player.js'; const off = () => { pending('flaky'); }; it('o', off); player.before(off); describe.skip('s', () => { it<a> }); it<b> it<c>",
        "import {player} from './player.js'; const off = () => { pending('flaky'); }; it('o', off); player.before(off); describe.skip('s', () => { it<a> it<c> }); it<b>",
        ONE_OF_TWO_STOPS,
    ),
    // From the file to the tests that run.
    (
        "shared-body",
        VITEST,
        "const body = () => { it<a> }; describe('r', body); describe.skip('s', body);",
        "const body = () => { it<a> }; describe.skip('s', body);",
        ONE_BODY_STOPS,
    ),
    (
        "shared-body-still-mentioned",
        VITEST,
        "const body = () => { it<a> }; describe('r', body); describe.skip('s', body);",
        "const body = () => { it<a> }; void body; describe.skip('s', body);",
        ONE_BODY_STOPS,
    ),
    (
        "helper-of-a-skipped-suite",
        VITEST,
        "const add = () => { it<a> }; describe.skip('s', () => { add(); }); it<b>",
        "describe.skip('s', () => { it<a> }); it<b>",
        "",
    ),
    (
        "body-of-a-conditional-suite",
        VITEST,
        "const maybe = process.env.CI ? describe : describe.skip; const body = () => { it<a> }; maybe('s', body); it<b>",
        "const maybe = process.env.CI ? describe : describe.skip; const body = () => { it<a> it<b> }; maybe('s', body);",
        ONE_STOPS,
    ),
    (
        "callback-in-a-skipped-suite",
        VITEST,
        "describe.skip('s', () => { [1].forEach(() => { it<a> }); }); it<b>",
        "describe.skip('s', () => { [1].forEach(() => { it<a> it<b> }); });",
        ONE_STOPS,
    ),
    (
        "named-callback",
        VITEST,
        "function cases() { it<a> } describe.skip('s', () => { it<b> }); [1].forEach(cases);",
        "function cases() { it<a> } describe.skip('s', () => { it<b> [1].forEach(cases); });",
        ONE_STOPS,
    ),
    (
        "bound-body",
        VITEST,
        "const cases = () => { it<a> }; const bound = cases.bind(null); describe.skip('s', () => { it<b> }); describe('a', bound);",
        "const cases = () => { it<a> }; const bound = cases.bind(null); describe.skip('s', () => { it<b> describe('a', bound); });",
        ONE_STOPS,
    ),
    (
        "named-callback-and-its-type",
        VITEST,
        "function cases() { it<a> } type Cases = typeof cases; describe.skip('s', () => { it<b> }); [1].forEach(cases);",
        "function cases() { it<a> } type Cases = typeof cases; describe.skip('s', () => { it<b> [1].forEach(cases); });",
        ONE_STOPS,
    ),
    (
        "bodies-in-a-list",
        VITEST,
        "const suites = [function one() { it<a> }]; describe.skip('s', () => { it<b> }); suites.forEach((add) => add());",
        "const suites = [function one() { it<a> }]; describe.skip('s', () => { it<b> suites.forEach((add) => add()); });",
        ONE_STOPS,
    ),
    (
        "body-out-of-an-object",
        VITEST,
        "const {add} = {add() { it<a> }}; describe.skip('s', () => { it<b> }); [1].forEach(add);",
        "const {add} = {add() { it<a> }}; describe.skip('s', () => { it<b> [1].forEach(add); });",
        ONE_STOPS,
    ),
    (
        "bodies-in-an-object",
        VITEST,
        "const suites = { a() { it<a> } }; describe.skip('s', () => { it<b> }); Object.values(suites).forEach((add) => add());",
        "const suites = { a() { it<a> } }; describe.skip('s', () => { it<b> Object.values(suites).forEach((add) => add()); });",
        ONE_STOPS,
    ),
    (
        "names-in-a-circle",
        VITEST,
        "var suites = [() => { it<a> }, all]; var all = [suites]; describe.skip('s', () => { it<b> }); suites.forEach((add) => add());",
        "var suites = [() => { it<a> }, all]; var all = [suites]; describe.skip('s', () => { it<b> suites.forEach((add) => add()); });",
        ONE_STOPS,
    ),
    (
        "class-of-tests",
        VITEST,
        "class Suite { add() { it<a> } } describe.skip('s', () => { it<b> }); new Suite().add();",
        "class Suite { add() { it<a> } } describe.skip('s', () => { it<b> new Suite().add(); });",
        ONE_STOPS,
    ),
    (
        "class-in-a-variable",
        VITEST,
        "const Suite = class Cases { add() { it<a> } }; describe.skip('s', () => { it<b> }); new Suite().add();",
        "const Suite = class Cases { add() { it<a> } }; describe.skip('s', () => { it<b> new Suite().add(); });",
        ONE_STOPS,
    ),
    (
        "exported-and-recursive",
        VITEST,
        "export function walk(n) { if (n) walk(n - 1); it<a> } describe.skip('s', () => { it<b> }); it<c>",
        "export function walk(n) { if (n) walk(n - 1); it<a> } describe.skip('s', () => { it<b> it<c> });",
        ONE_OF_TWO_STOPS,
    ),
    // Code that is never reached runs nothing.
    (
        "test-after-a-throw-in-the-file",
        VITEST,
        "it<a> it<b>",
        "it<a> throw new Error('later'); it<b>",
        "test cases 2 -> 1, assertions 2 -> 1",
    ),
    (
        "body-called-after-a-return",
        VITEST,
        "function add() { it<a> } describe('s', () => { it<b> add(); });",
        "function add() { it<a> } describe('s', () => { it<b> return; add(); });",
        "tests outside a skip 2 -> 1, assertions that always run 2 -> 1",
    ),
    (
        "body-also-named-after-a-return",
        VITEST,
        "const add = () => { it<a> }; [1].forEach(add); describe('s', () => { it<b> add(); });",
        "const add = () => { it<a> }; [1].forEach(add); describe('s', () => { it<b> return; add(); });",
        "assertions per call of their helper 3 -> 2",
    ),
    // An assertion of another kind than `expect` that a condition can keep from running.
    (
        "supertest-under-a-condition",
        "import request from 'supertest';\n",
        "it('a', () => request(app).get('/').expect(200));",
        "it('a', () => { if (up) return; return request(app).get('/').expect(200); });",
        "assertions that always run 1 -> 0",
    ),
    (
        "ava-under-a-condition",
        "import test from 'ava';\n",
        "test('a', (t) => { t.is(sum(1, 2), 3); });",
        "test('a', (t) => { if (up) return; t.is(sum(1, 2), 3); });",
        "assertions that always run 1 -> 0",
    ),
    (
        "ava-pass-under-a-condition",
        "import test from 'ava';\n",
        "test('a', (t) => { t.plan(1); t.pass(); });",
        "test('a', (t) => { t.plan(1); if (up) return; t.pass(); });",
        "assertions that always run 1 -> 0",
    ),
    (
        "own-assertion-under-a-condition",
        "import {assertTotal} from './totals.js';\n",
        "it('a', () => { assertTotal(3); });",
        "it('a', () => { if (up) return; assertTotal(3); });",
        "assertions that always run 1 -> 0",
    ),
    // A skip whose condition changes, next to other causes.
    (
        "changed-condition-and-one-removed",
        VITEST,
        "it.skipIf(win)<a> it.skipIf(win)<b>",
        "it.skip<a>",
        "test cases 2 -> 1, tests outside a plain or changed skip 2 -> 0, assertions 2 -> 1",
    ),
    (
        "changed-condition-and-one-stopped",
        VITEST,
        "describe.skipIf(win)('s', () => { it<a> }); it<b>",
        "describe.skip('s', () => { it<a> it<b> });",
        "tests outside a skip 1 -> 0, tests outside a plain or changed skip 2 -> 0",
    ),
    (
        "changed-condition-and-one-more-skip",
        VITEST,
        "it.skipIf(win)<a> it<b>",
        "it.skip<a> it.skip<b>",
        "tests outside a plain or changed skip 2 -> 0",
    ),
    // A test whose runner a condition picks is a test case.
    (
        "picked-test-removed",
        VITEST,
        "it<a> (win ? it.skip : it)<b>",
        "it<a>",
        "test cases 2 -> 1, assertions 2 -> 1",
    ),
    (
        "picked-test-never-reached",
        VITEST,
        "it<a> (win ? it.skip : it)<b>",
        "it<a> throw new Error('later'); (win ? it.skip : it)<b>",
        "test cases 2 -> 1, assertions 2 -> 1",
    ),
    (
        "picked-test-emptied",
        VITEST,
        "it<a> (win ? it.skip : it)<b>",
        "it<a> (win ? it.skip : it)('b', undefined);",
        "test cases 2 -> 1, assertions 2 -> 1",
    ),
    (
        "picked-test-as-another-starts",
        VITEST,
        "it<a> it.skip<b>",
        "(win ? it.skip : it)<a> it<b>",
        "",
    ),
    (
        "picked-title-removed",
        VITEST,
        "it<a> (win ? it.skip : it)('b');",
        "it<a>",
        "",
    ),
    (
        "picked-suite-unwrapped",
        VITEST,
        "(win ? describe.skip : describe)('s', () => { it<a> });",
        "it<a>",
        "",
    ),
];

const ONE_SKIPS_MORE: &str = "tests outside a plain or changed skip 1 -> 0";

// Runner and the file before and after: its one test may now be skipped where it ran.
const SKIPS_MORE: &[(&str, &str, &str)] = &[
    // The condition a runner is given.
    (VITEST, "it.skipIf(win)<a>", "it.skip<a>"),
    (VITEST, "it.skipIf(win)<a>", "it.skipIf(true)<a>"),
    (VITEST, "it.skipIf(win)<a>", "it.skipIf(2 > 1)<a>"),
    (VITEST, "it.skipIf(win)<a>", "it.skipIf(win || ci)<a>"),
    (VITEST, "it.skipIf(win)<a>", "it.skipIf(!win)<a>"),
    (VITEST, "it.skipIf(win)<a>", "it.runIf(win)<a>"),
    (VITEST, "it.skipIf(win)<a>", "it.skipIf()<a>"),
    (
        VITEST,
        "it.skipIf(win).skipIf(win)<a>",
        "it.skipIf(win).skipIf(ci)<a>",
    ),
    (
        VITEST,
        "it.skipIf(win).skipIf(win)<a>",
        "it.skipIf(win).only<a>",
    ),
    (VITEST, "it.runIf(win)<a>", "it.runIf(false)<a>"),
    (VITEST, "it.skipIf(win)<a>", "it.skip.skipIf(win)<a>"),
    (BUN, "it.if(win)<a>", "it.if(ci)<a>"),
    (BUN, "it.if(win)<a>", "it.skipIf(win)<a>"),
    (BUN, "it.todoIf(win)<a>", "it.todoIf(ci)<a>"),
    (BUN, "it.failingIf(win)<a>", "it.failingIf(ci)<a>"),
    (
        VITEST,
        "it.skipIf(win).each([1])<a>",
        "it.skipIf(ci).each([1])<a>",
    ),
    (
        VITEST,
        "it.skipIf(win).each`x`<a>",
        "it.skipIf(ci).each`x`<a>",
    ),
    (
        VITEST,
        "it.skipIf(win)<a>",
        "it.skipIf(win)('a', {skip: ci}, BODY);",
    ),
    (
        MOCHA,
        "(win ? describe.skip : describe)('s', () => { it<a> });",
        "xdescribe('s', () => { it<a> });",
    ),
    // An option.
    (
        NODE,
        "it('a', {skip: win}, BODY);",
        "it('a', {skip: true}, BODY);",
    ),
    (
        NODE,
        "it('a', {skip: win}, BODY);",
        "it('a', {skip: 'slow'}, BODY);",
    ),
    (
        NODE,
        "it('a', {skip: win}, BODY);",
        "it('a', {skip: win || ci}, BODY);",
    ),
    (
        NODE,
        "it('a', {skip: win}, BODY);",
        "it('a', {skip: win, only: ci}, BODY);",
    ),
    (
        NODE,
        "it('a', {skip: win}, BODY);",
        "it('a', {skip: win, only: true}, BODY);",
    ),
    (
        NODE,
        "it('a', {skip: win}, BODY);",
        "it('a', {skip: win || 'slow'}, BODY);",
    ),
    (
        NODE,
        "it('a', {skip: win}, BODY);",
        "it.skip('a', {skip: win}, BODY);",
    ),
    (
        MOCHA,
        "describe('s', {skip: win}, () => { it<a> });",
        "xdescribe('s', {skip: win}, () => { it<a> });",
    ),
    (NODE, "it('a', {...win}, BODY);", "it('a', {...ci}, BODY);"),
    (
        VITEST,
        "describe('s', win, () => { it<a> });",
        "describe('s', ci, () => { it<a> });",
    ),
    (
        VITEST,
        "it.skipIf(win)('a', {skip: log}, BODY);",
        "it.skipIf(ci)('a', {skip: log}, BODY);",
    ),
    (
        VITEST,
        "it.skipIf(win)('a', {...log}, BODY);",
        "it.skipIf(ci)('a', {...log}, BODY);",
    ),
    // A runner that a condition picks.
    (VITEST, "(win ? it.skip : it)<a>", "(ci ? it.skip : it)<a>"),
    (VITEST, "(win ? it.skip : it)<a>", "it.skip<a>"),
    (
        VITEST,
        "const maybe = win ? it.skip : it; maybe<a>",
        "const maybe = win || ci ? it.skip : it; maybe<a>",
    ),
    (
        VITEST,
        "const maybe = win ? it.skip : it; maybe<a>",
        "const maybe = it.skip; maybe<a>",
    ),
    // A skip in a body.
    (
        NODE,
        "it('a', (t) => { t.skip(win); A });",
        "it('a', (t) => { t.skip(ci); A });",
    ),
    (
        VITEST,
        "it('a', (t) => { t.skip(win, 'slow'); A });",
        "it('a', (t) => { t.skip('slow'); A });",
    ),
    (
        VITEST,
        "it('a', (t) => { t.skip(win, 'slow'); A });",
        "it('a', (t) => { t.skip(`slow on ${win}`); A });",
    ),
    (
        PLAYWRIGHT,
        "test('a', () => { test.skip(win, 'slow'); A });",
        "test('a', () => { test.skip(); A });",
    ),
    (
        PLAYWRIGHT,
        "test('a', () => { test.skip(win, 'slow'); A });",
        "test('a', () => { test.skip(true, 'slow'); A });",
    ),
    (
        PLAYWRIGHT,
        "test.skip(({isMobile}) => isMobile); test<a>",
        "test.skip(({isMobile}) => !isMobile); test<a>",
    ),
    (
        PLAYWRIGHT,
        "test.skip(({isMobile}) => isMobile); test<a>",
        "test.skip(); test<a>",
    ),
    (
        NODE,
        "it('a', (t) => { if (win) t.skip(); A });",
        "it('a', (t) => { t.skip(); A });",
    ),
    (
        NODE,
        "it('a', (t) => { if (win) t.skip(); A });",
        "it('a', (t) => { if (win) log(); else t.skip(); A });",
    ),
    (
        NODE,
        "it('a', (t) => { if (win) if (ci) t.skip(); A });",
        "it('a', (t) => { if (ci) t.skip(); A });",
    ),
    (
        NODE,
        "it('a', (t) => { win ? t.skip() : log(); A });",
        "it('a', (t) => { win ? log() : t.skip(); A });",
    ),
    (
        NODE,
        "it('a', (t) => { win && t.skip(); A });",
        "it('a', (t) => { win || t.skip(); A });",
    ),
    (
        NODE,
        "it('a', (t) => { win && (ci || t.skip()); A });",
        "it('a', (t) => { win && (log || t.skip()); A });",
    ),
    (
        NODE,
        "it('a', (t) => { win ? ci && t.skip() : log(); A });",
        "it('a', (t) => { win ? log && t.skip() : log(); A });",
    ),
    (
        NODE,
        "beforeEach((t) => { if (win) t.skip(); }); it<a>",
        "beforeEach((t) => { if (win || ci) t.skip(); }); it<a>",
    ),
    (
        NODE,
        "beforeEach((t) => { if (win) t.skip(); }); it<a>",
        "beforeEach((t) => { if (!win) return; t.skip(); }); it<a>",
    ),
    (
        PLAYWRIGHT,
        "test('a', () => { if (win) test.skip(ci); A });",
        "test('a', () => { if (win) test.skip(); A });",
    ),
    (
        PLAYWRIGHT,
        "test('a', () => { if (win) test.skip(ci); A });",
        "test('a', () => { test.skip(ci); A });",
    ),
    // A condition that is not read: only its kind counts.
    (
        NODE,
        "it('a', (t) => { try { log(); } catch { t.skip(); } A });",
        "it('a', (t) => { t.skip(); A });",
    ),
    (
        NODE,
        "it('a', (t) => { A if (win) return; t.skip(); });",
        "it('a', (t) => { A t.skip(); });",
    ),
    (
        NODE,
        "it('a', (t) => { A if (win) { if (ci) return; t.skip(); } });",
        "it('a', (t) => { A if (win) t.skip(); });",
    ),
    (
        NODE,
        "it('a', (t) => { switch (win) { case 1: t.skip(); } A });",
        "it('a', (t) => { t.skip(); A });",
    ),
    (
        NODE,
        "it('a', (t) => { while (win) { t.skip(); break; } A });",
        "it('a', (t) => { t.skip(); A });",
    ),
    (
        NODE,
        "it('a', (t) => { if (false) t.skip(); A });",
        "it('a', (t) => { t.skip(); A });",
    ),
    (
        NODE,
        "it('a', (t) => { if (win) { try { log(); } catch { t.skip(); } } A });",
        "it('a', (t) => { try { log(); } catch { t.skip(); } A });",
    ),
    (
        NODE,
        "it('a', (t) => { while (win) { t.skip(); break; } A });",
        "it('a', (t) => { switch (win) { case 1: t.skip(); } A });",
    ),
    // The values of a name.
    (
        VITEST,
        "const off = win; it.skipIf(off)<a>",
        "const off = win || ci; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "const off = false; it.skipIf(win || off)<a>",
        "const off = true; it.skipIf(win || off)<a>",
    ),
    (
        VITEST,
        "const os = win; const off = os; it.skipIf(!!off)<a>",
        "const os = ci; const off = os; it.skipIf(!!off)<a>",
    ),
    (
        VITEST,
        "let off = win; it.skipIf(off)<a>",
        "let off = win; off = ci; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let off = win; if (ci) off = true; it.skipIf(off)<a>",
        "let off = win; off = true; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let off = win; while (off) off = win(off); it.skipIf(off)<a>",
        "let off = win; while (off) off = ci(off); it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let off = win; it.skipIf(off)<a>",
        "let off = win; off ||= ci; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let off = 0; it.skipIf(off)<a>",
        "let off = 0; off++; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let off = win; off++; it.skipIf(off)<a>",
        "let off = win; off--; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let off = win; const next = () => off++; it.skipIf(next())<a>",
        "let off = ci; const next = () => off++; it.skipIf(next())<a>",
    ),
    (
        VITEST,
        "let off = win; if (ci) off = true; it.skipIf(off)<a>",
        "let off = log; if (ci) off = true; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let off = win; it.skipIf(off)<a>",
        "let off = win; [off] = ci; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let off = win; try { log(); } catch { off = true; } it.skipIf(off)<a>",
        "let off = win; try { log(); off = true; } catch {} it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let off; if (win) off = true; it.skipIf(off)<a>",
        "let off; off = true; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let on; if (win) on = true; it.runIf(!on)<a>",
        "let on; if (win || ci) on = true; it.runIf(!on)<a>",
    ),
    (
        VITEST,
        "let off; if (win) off = ci; const on = off; it.skipIf(on)<a>",
        "let off; off = ci; const on = off; it.skipIf(on)<a>",
    ),
    (
        VITEST,
        "let off; if (win) off = true; it('a', ({skip}) => { if (off) skip(); A });",
        "let off; off = true; it('a', ({skip}) => { if (off) skip(); A });",
    ),
    (
        VITEST,
        "let off; if (win) off = true; it('a', ({skip}) => { skip(off); A });",
        "let off; off = true; it('a', ({skip}) => { skip(off); A });",
    ),
    (
        VITEST,
        "let env; if (win) env = {off: true}; it.skipIf(env?.off)<a>",
        "let env; env = {off: true}; it.skipIf(env?.off)<a>",
    ),
    (
        NODE,
        "let skip; try { log(); } catch { skip = 'no log'; } it('a', {skip}, BODY);",
        "let skip; skip = 'no log'; it('a', {skip}, BODY);",
    ),
    (
        NODE,
        "let slow; if (win) slow = {skip: true}; it('a', slow, BODY);",
        "let slow; slow = {skip: true}; it('a', slow, BODY);",
    ),
    (
        NODE,
        "let slow; if (win) slow = {skip: true}; it('a', {...slow, timeout: log}, BODY);",
        "let slow; slow = {skip: true}; it('a', {...slow, timeout: log}, BODY);",
    ),
    (
        VITEST,
        "let off; if (win) off = true; it.skipIf(off && 'slow')<a>",
        "let off; off = true; it.skipIf(off && 'slow')<a>",
    ),
    (
        NODE,
        "let why; if (win) why = 'slow'; it('a', {skip: ci && why}, BODY);",
        "let why; why = 'slow'; it('a', {skip: ci && why}, BODY);",
    ),
    (
        VITEST,
        "let off; if (win) off = true; var b = c; var c = b; it.skipIf(off && b)<a>",
        "let off; off = true; var b = c; var c = b; it.skipIf(off && b)<a>",
    ),
    (
        VITEST,
        "function off() { return win; } it.skipIf(off())<a>",
        "function off() { return true; } it.skipIf(off())<a>",
    ),
    (
        VITEST,
        "const off = () => win; it.skipIf(off())<a>",
        "const off = async () => win; it.skipIf(off())<a>",
    ),
    (
        VITEST,
        "const off = () => win; it.skipIf(!off())<a>",
        "const off = () => { win }; it.skipIf(!off())<a>",
    ),
    (
        VITEST,
        "const {off} = win; it.skipIf(off)<a>",
        "const {off} = ci; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "const [off, on] = win; it.skipIf(off)<a>",
        "const [off, on] = win; it.skipIf(on)<a>",
    ),
    (
        VITEST,
        "const [, off] = win; it.skipIf(off)<a>",
        "const [off] = win; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "const {off} = win; it.skipIf(off)<a>",
        "const {on} = win; it.skipIf(on)<a>",
    ),
    (
        VITEST,
        "const [off, on] = win; it.skipIf(off && on)<a>",
        "const [off, on] = win; it.skipIf(off && off)<a>",
    ),
    (
        VITEST,
        "let x, off, on; [x, off, on] = win; it.skipIf(x && on)<a>",
        "let x, off, on; [x, off, on] = win; it.skipIf(x && off)<a>",
    ),
    (
        VITEST,
        "let off; [, off] = win; it.skipIf(off)<a>",
        "let off; [off] = win; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let off; ({off} = win); it.skipIf(off)<a>",
        "let on; ({on} = win); it.skipIf(on)<a>",
    ),
    (
        VITEST,
        "var off = win; it.skipIf(off || ci)<a>",
        "var off = win; var off = true; it.skipIf(off || ci)<a>",
    ),
    (
        VITEST,
        "function off(): boolean; function off() { return win; } it.skipIf(off())<a>",
        "function off(): boolean; function off() { return true; } it.skipIf(off())<a>",
    ),
    (
        VITEST,
        "namespace Os { export const off = win; } it.skipIf(Os.off)<a>",
        "namespace Os { export const off = true; } it.skipIf(Os.off)<a>",
    ),
    (
        VITEST,
        "class Os { static win = win; } it.skipIf(Os.win)<a>",
        "class Os { static win = true; } it.skipIf(Os.win)<a>",
    ),
    (
        VITEST,
        "enum Os { win = 0 } it.skipIf(Os.win)<a>",
        "enum Os { win = 1 } it.skipIf(Os.win)<a>",
    ),
    (
        VITEST,
        "for (const x of win) for (const y of ci) it.skipIf(x)<a>",
        "for (const x of win) for (const y of ci) it.skipIf(y)<a>",
    ),
    (
        VITEST,
        "const off = (a, b) => a; it.skipIf(off(win, ci))<a>",
        "const off = (a, b) => b; it.skipIf(off(win, ci))<a>",
    ),
    (
        VITEST,
        "const off = (a, b) => a; it.skipIf(off(win, ci))<a>",
        "const off = (b, a) => a; it.skipIf(off(win, ci))<a>",
    ),
    // What a condition compares with.
    (
        VITEST,
        "it.skipIf(win === 'win 32')<a>",
        "it.skipIf(win === 'win32')<a>",
    ),
    (
        VITEST,
        "it.skipIf(win === 'ci')<a>",
        "it.skipIf(win === ci)<a>",
    ),
    (
        VITEST,
        "it.skipIf(win === `win ${ci}`)<a>",
        "it.skipIf(win === `win${ci}`)<a>",
    ),
    (
        VITEST,
        "it.skipIf(/a b/.test(win))<a>",
        "it.skipIf(/ab/.test(win))<a>",
    ),
    (
        VITEST,
        "it.skipIf(win.match('/ci/'))<a>",
        "it.skipIf(win.match(/ci/))<a>",
    ),
    // What a condition is made of, where its text without layout stays the same.
    (
        VITEST,
        "const on = () => { return win; }; it.runIf(on())<a>",
        "const on = () => { return\n win; }; it.runIf(on())<a>",
    ),
    (
        VITEST,
        "it.skipIf(win && (ci || log))<a>",
        "it.skipIf((win && ci) || log)<a>",
    ),
    (
        VITEST,
        "it.skipIf(win(ci(log)))<a>",
        "it.skipIf(win(ci)(log))<a>",
    ),
    (
        VITEST,
        "it.skipIf(win(log(ci, 1)))<a>",
        "it.skipIf(win(log(ci), 1))<a>",
    ),
    // An optional call skips every time.
    (
        PLAYWRIGHT,
        "test('a', () => { test.skip?.(); A }); test('b', () => { test.skip(win); A });",
        "test('a', () => { test.skip?.(); A }); test('b', () => { test.skip?.(); A });",
    ),
    // The test moves.
    (
        VITEST,
        "describe.skipIf(win)('s', () => { it<a> describe.skip('t', () => {}); });",
        "describe.skipIf(win)('s', () => { describe.skip('t', () => { it<a> }); });",
    ),
];

const SKIPS_NO_MORE: &[(&str, &str, &str)] = &[
    (VITEST, "it.skip<a>", "it.skipIf(win)<a>"),
    (VITEST, "it.only<a>", "it.skip<a>"),
    (VITEST, "it.skipIf(true)<a>", "it.skip<a>"),
    (VITEST, "it.runIf(false)<a>", "it.skip<a>"),
    (VITEST, "it.skipIf(win)<a>", "it<a>"),
    (VITEST, "it.skipIf(win)<a>", "it.runIf(!win)<a>"),
    (VITEST, "it.skipIf(win)<a>", "it.skipIf(!!win)<a>"),
    (
        VITEST,
        "it.skipIf(win && ci)<a>",
        "it.skipIf( // both\n win && // and\n\tci /* now */)<a>",
    ),
    (
        VITEST,
        "const off = win; it.skipIf(off || ci)<a>",
        "const off = win; it.skipIf(off || /* or */ ci)<a>",
    ),
    (VITEST, "it.skipIf(win)<a>", "it('a', {skip: win}, BODY);"),
    (
        PLAYWRIGHT,
        "test('a', () => { test.skip(win); A });",
        "test('a', () => { test.skip?.(win); A });",
    ),
    (
        PLAYWRIGHT,
        "test('a', () => { win && test.skip(); A });",
        "test('a', () => { win && test.skip?.(); A });",
    ),
    (
        VITEST,
        "it.skipIf(win)<a>",
        "it('a', {skip: win, only: false}, BODY);",
    ),
    (
        VITEST,
        "it.skipIf(win)<a>",
        "it('b', (t) => { if (win) t.skip(); A });",
    ),
    (
        VITEST,
        "it.runIf(win)<a>",
        "it('a', (t) => { if (win) log(); else t.skip(); A });",
    ),
    (
        VITEST,
        "it.skipIf(win)<a>",
        "it('a', (t) => { win && t.skip(); A });",
    ),
    (
        VITEST,
        "it.skipIf(win)<a>",
        "it('a', (t) => { win ? t.skip() : log(); A });",
    ),
    (
        VITEST,
        "it.skipIf(win)<a>",
        "it('a', (t) => { t.skip(win, 'slow'); A });",
    ),
    (
        VITEST,
        "it('a', (t) => { t.skip('slow'); A });",
        "it('a', (t) => { t.skip(`slow`); A });",
    ),
    (
        PLAYWRIGHT,
        "test('a', () => { if (win) test.skip(ci); A });",
        "test('a', () => { if (win) if (ci) test.skip(); A });",
    ),
    (
        NODE,
        "it('a', (t) => { t.skip(`slow on ${win}`); A });",
        "it('a', (t) => { t.skip(`slow on ${ci}`); A });",
    ),
    (
        VITEST,
        "it.skipIf(win)<a>",
        "const off = win; it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "const off = win; it.skipIf(off)<a>",
        "const slow = win; it.skipIf(slow)<b>",
    ),
    (
        VITEST,
        "let off = false; if (win) off = true; it.skipIf(off)<a>",
        "let slow = false; if (win) { slow = true; } it.skipIf(slow)<a>",
    ),
    (
        VITEST,
        "let off; if (win) off = true; it.skipIf(off)<a>",
        "let slow; if (win) { slow = true; } it.runIf(!slow)<a>",
    ),
    (
        VITEST,
        "if (win) { let off; off = true; it.skipIf(off)<a> }",
        "if (win) { it.skip<a> }",
    ),
    (
        VITEST,
        "let off, on; if (win) off = true; on = true; it.skipIf(off || on)<a> it.skipIf(on)<b>",
        "let off, on; if (win) off = true; on = true; it.skipIf(off || on)<a> it.skip<b>",
    ),
    (
        NODE,
        "let long; if (win) long = 9; const flaky = {skip: true, timeout: long}; it('a', flaky, BODY);",
        "it.skip('a', BODY);",
    ),
    (
        VITEST,
        "let off = win; if (ci) off = true; const b = (off && 'slow'); const c = b; it.skipIf(c)<a>",
        "let off = win; if (ci) off = true; const b = (off && 'late'); const c = b; it.skipIf(c)<a>",
    ),
    (
        NODE,
        "let off = win; if (ci) off = true; const slow = {skip: off && 'slow'}; it('a', slow, BODY);",
        "let off = win; if (ci) off = true; const slow = {skip: off && 'late'}; it('a', slow, BODY);",
    ),
    (
        NODE,
        "const flaky = {skip: true}; describe('s', {...flaky}, () => { it<a> });",
        "describe('s', {skip: true}, () => { it<a> });",
    ),
    (
        VITEST,
        "let off = win; it.skipIf(off || ci)<a>",
        "let off = win; log.off = off; it.skipIf(off || ci)<a>",
    ),
    (
        VITEST,
        "const os = require('os'); it.skipIf(os.win)<a>",
        "const os = require('node:os'); it.skipIf(os.win)<a>",
    ),
    (
        NODE,
        "it('a', {skip: win && 'slow'}, BODY);",
        "it('a', {skip: win && 'too slow'}, BODY);",
    ),
    (
        VITEST,
        "it.skipIf(win([ci], {log}, ci).on)<a>",
        "it.skipIf(win(\n [ci,],\n {log,},\n ci,\n).on)<a>",
    ),
    (
        VITEST,
        "const off = win; it.skipIf(log(ci, off))<a>",
        "const off = win; it.skipIf(log(ci, off,))<a>",
    ),
    (
        VITEST,
        "it.skipIf(win && !ci || log)<a>",
        "it.skipIf((win && !ci) || log)<a>",
    ),
    (
        VITEST,
        "it.skipIf(win(x => x))<a>",
        "it.skipIf(win((x) => x))<a>",
    ),
    (
        VITEST,
        "const off = () => { return win }; it.skipIf(off())<a>",
        "const off = () => { return win; }; it.skipIf(off())<a>",
    ),
    (
        VITEST,
        "function off() { return win; } it.skipIf(off())<a>",
        "function slow() { return win; } it.skipIf(slow())<a>",
    ),
    (
        VITEST,
        "const [off] = win; it.skipIf(off)<a>",
        "const [slow] = win; it.skipIf(slow)<a>",
    ),
    (
        VITEST,
        "const [off, on] = win; it.skipIf(off)<a> it.skipIf(on)<b>",
        "const [slow, on] = win; it<a> it.skipIf(on)<b>",
    ),
    (
        VITEST,
        "const [off, on] = win; it.skipIf(off)<a> it.skipIf(on)<b>",
        "const [off, on] = win; it.skipIf(on)<b> it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "let off, on; [off, on] = win; it.skipIf(off)<a> it.skipIf(on)<b>",
        "let off, on; [off, on] = win; it.skipIf(on)<b> it.skipIf(off)<a>",
    ),
    (
        VITEST,
        "const off = () => { const on = win; return on; }; it.skipIf(off())<a>",
        "const off = () => { const slow = win; return slow; }; it.skipIf(off())<a>",
    ),
    (
        VITEST,
        "const off = () => { let on; on = win; return on; }; it.skipIf(off())<a>",
        "const off = () => { let slow; slow = win; return slow; }; it.skipIf(off())<a>",
    ),
    (
        NODE,
        "it('a', {todo: win}, BODY);",
        "it('a', {skip: win}, BODY);",
    ),
    (MOCHA, "xit('a', win, BODY);", "xit('a', ci, BODY);"),
    (
        PLAYWRIGHT,
        "const maybe = win ? test.describe.skip : test.describe; maybe('s', () => { test<a> });",
        "test.describe('s', () => { test<a> });",
    ),
    (
        NODE,
        "it('a', {skip: win && 'slow'}, BODY);",
        "it('a', {skip: win}, BODY);",
    ),
    (
        NODE,
        "it('a', {...win, timeout: 1}, BODY);",
        "it('a', {...win, timeout: 1}, (t) => { t.diagnostic('x'); A });",
    ),
    (
        PLAYWRIGHT,
        "test('a', () => { test.skip(win, 'slow'); A });",
        "test('a', () => { test.skip(win, 'too slow'); A });",
    ),
    (
        VITEST,
        "(win ? it.skip : it)<a>",
        "const maybe = win ? it.skip : it; maybe<a>",
    ),
    (
        VITEST,
        "describe.skipIf(win)('s', () => { it<a> });",
        "describe('s', () => { it.skipIf(win)<a> });",
    ),
    (
        VITEST,
        "describe.skipIf(win)('s', () => { it<a> });",
        "describe.skipIf(win)('s', () => { it<a> it<b> });",
    ),
    (
        NODE,
        "for (const x of win) { beforeEach((t) => { if (x) return; t.skip(); }); } it<a>",
        "for (const y of ci) { beforeEach((t) => { if (y) return; t.skip(); }); } it<a>",
    ),
];

const ONE_MAY_NOT_ASSERT: &str = "assertions that always run 2 -> 1";

// Bodies of the second of two tests: each may end without `A`, its assertion, or hide that it failed.
const MAY_NOT_ASSERT: &[&str] = &[
    "if (up) return; A",
    "{ if (up) return; } A",
    "if (up) A",
    "if (up) log(); else A",
    "up && A",
    "up?.run(() => { A });",
    "const check = () => { A }; up.run?.(check);",
    "up ? A : log()",
    "up ? log() : A",
    "switch (up) { case 1: A }",
    "switch (up) { case 1: return; } A",
    "for (const x of xs) { if (x) continue; A }",
    "for (const x of xs) { if (x) break; A }",
    "for (const x of xs) { if (x) return; } A",
    "for (const x of xs) { switch (x) { case 1: continue; } A }",
    "a: { if (up) break a; A }",
    "a: { for (const x of xs) { if (x) break a; } A }",
    "a: for (const x of xs) { for (const y of x) { if (y) continue a; } A }",
    "try { A } catch {}",
    "try { A } finally { if (up) return; }",
    "for (const x of xs) { try { A } finally { continue; } }",
    "try { log(); } catch { A }",
    "try { log(); } catch { return; } A",
    "try { if (up) return; } finally { log(); } A",
    "while (up) { A; break; }",
    "while (up) { if (x) return; } A",
    "xs.forEach((x) => { if (x) return; A });",
    "if (up) return; const check = () => { A }; check();",
    "const check = () => { A }; if (up) check();",
    "const check = () => { A }; const all = []; if (up) check(); all.push(check);",
    "const check = () => { A }; xs.forEach(up ? check : log);",
    "const check = () => { A }; const run = up && check; run?.();",
    "let check; if (up) { check = () => { A }; } check?.();",
];

const ALWAYS_ASSERTS: &[&str] = &[
    "if (up) throw new Error('up'); A",
    "if (true) A",
    "if ((true)) A",
    "const on = true as const; if (on) A",
    "if (false) return; A",
    "log(up?.on); A",
    "try { A } finally { log(); }",
    "try { A } finally { for (const x of xs) { if (x) break; } }",
    "while (true) { A; break; }",
    "for (;;) { if (up) break; } A",
    "for (const x in xs) { if (x) break; } A",
    "for (const x of xs) { if (x) continue; } A",
    "while (up) { if (x) break; } A",
    "do { if (x) continue; } while (up); A",
    "switch (up) { case 1: break; } A",
    "xs.map((x) => { if (x) return 1; }); A",
    "const log = function () { if (up) return; }; A",
    "{ A; if (up) return; }",
    "check(); if (up) return; function check() { A }",
    "const check = () => { A }; check(); if (up) check();",
];

// What changes in a file with a `check` that asserts, and how often assertions run before and after.
const CALLS_OF_HELPERS: &[(&str, &str, &str)] = &[
    (
        "it('a', () => { check(); A });",
        "it('a', () => { A });",
        "4 -> 3",
    ),
    (
        "it('a', () => { check(); A });",
        "it('a', () => { if (up) check(); A });",
        "4 -> 3",
    ),
    (
        "it('a', () => { check(); A });",
        "it('a', () => { try { check(); } catch {} A });",
        "4 -> 3",
    ),
    (
        "it('a', () => { A check(); });",
        "it('a', () => { A if (up) return; check(); });",
        "4 -> 3",
    ),
    // The last call of a function no other file can call, and one that moves into such a function.
    (
        "const only = () => { A }; it('a', () => { only(); A });",
        "const only = () => { A }; it('a', () => { A });",
        "4 -> 3",
    ),
    (
        "export const only = () => { A }; it('a', () => { only(); A });",
        "export const only = () => { A }; it('a', () => { A });",
        "",
    ),
    (
        "it('a', () => { check(); A });",
        "it('a', () => { const later = () => { check(); }; A });",
        "4 -> 3",
    ),
    (
        "it('a', () => { A A });",
        "it('a', () => { const later = () => { A }; A });",
        "4 -> 3",
    ),
    (
        "const old = () => { check(); }; it('a', () => { A });",
        "it('a', () => { A });",
        "",
    ),
    (
        "const same = () => { A }; it('a', () => { same(); A });",
        "it('a', () => { A A });",
        "",
    ),
    (
        "function only() { A } it('a', () => { only(); A });",
        "function only() { A } it('a', () => { A });",
        "4 -> 3",
    ),
    // Each place that gives it to a suite, a hook or a step runs it.
    (
        "const cases = () => { it('s', () => { A }); }; describe('a', cases); describe('b', cases);",
        "const cases = () => { it('s', () => { A }); }; describe('b', cases);",
        "4 -> 3",
    ),
    (
        "describe('a', () => { beforeEach(check); it('b', () => { A }); });",
        "describe('a', () => { it('b', () => { A }); });",
        "4 -> 3",
    ),
    (
        "describe('a', () => { beforeEach(() => { check(); }); it('b', () => { A }); });",
        "describe('a', () => { beforeEach(check); it('b', () => { A }); });",
        "",
    ),
    (
        "import {test} from '@playwright/test'; test('a', async () => { await test.step('s', check); A });",
        "import {test} from '@playwright/test'; test('a', async () => { A });",
        "4 -> 3",
    ),
    // A helper of helpers runs each of them again.
    (
        "const twice = () => { check(); check(); }; it('a', () => { twice(); A }); it('b', () => { twice(); A });",
        "const twice = () => { check(); check(); }; it('a', () => { A }); it('b', () => { twice(); A });",
        "8 -> 6",
    ),
    (
        "it('a', () => { check(); }); it('b', () => { check(); });",
        "const run = () => { check(); }; it('a', () => { run(); }); it('b', () => { run(); });",
        "",
    ),
    // A callback runs with the code around the call it is handed to, wherever it is written.
    (
        "const wait = (x) => { log(() => { A }); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "const wait = (x) => { log(() => { A }); }; it('a', () => { A }); it('b', () => { wait(2); });",
        "5 -> 4",
    ),
    (
        "const wait = (x) => { log(() => { A }); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "const wait = (x) => { const look = () => { A }; log(look); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "",
    ),
    (
        "const wait = (x) => { log(() => { A }); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "const wait = (x) => { const seen = log(() => { A }); log(seen.x); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "",
    ),
    (
        "const wait = (x) => { log(() => { A }); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "const wait = (x) => { const seen = log(() => { A }); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "",
    ),
    // Neither does it matter whether an option or a list holds the callback, or a name holds those.
    (
        "const wait = (x) => { log({seen() { A }}); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "const wait = (x) => { log({seen() { A }}); }; it('a', () => { A }); it('b', () => { wait(2); });",
        "5 -> 4",
    ),
    (
        "const wait = (x) => { new Up([() => { A }]); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "const wait = (x) => { new Up([() => { A }]); }; it('a', () => { A }); it('b', () => { wait(2); });",
        "5 -> 4",
    ),
    (
        "const wait = (x) => { log(() => { A }); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "const wait = (x) => { log({seen: () => { A }}); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "",
    ),
    (
        "const wait = (x) => { log({seen: () => { A }}); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "const wait = (x) => { const look = {seen: () => { A }}; log(look); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "",
    ),
    (
        "const wait = (x) => { const look = {seen() { A }}; log(look); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "const wait = (x) => { const look = {seen() { A }}; log(look); }; it('a', () => { A }); it('b', () => { wait(2); });",
        "5 -> 4",
    ),
    (
        "const wait = (x) => { const look = {seen() { A }, gone() { A }}; log(look); }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "const wait = (x) => { const look = {seen() { A }, gone() { A }}; log(look); }; it('a', () => { A }); it('b', () => { wait(2); });",
        "7 -> 5",
    ),
    (
        "const wait = (x) => log(() => { A }); it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "const wait = (x) => { const seen = log(() => { A }); return seen; }; it('a', () => { wait(1); A }); it('b', () => { wait(2); });",
        "",
    ),
    // The second use of a name may take back the first.
    (
        "const look = () => { A }; it('a', () => { up.on('x', look); up.off('x', look); A });",
        "const look = () => { A }; it('a', () => { up.once('x', look); A });",
        "",
    ),
    (
        "const look = () => { A }; process.on('exit', look); process.off('exit', look);",
        "const look = () => { A }; process.once('exit', look);",
        "",
    ),
    // A name that is handed on beside calls runs once more, unless a call or a hook is what takes it.
    (
        "const all = (x) => { x.forEach(check); }; it('a', () => { all(1); A }); it('b', () => { all(2); A });",
        "const all = (x) => { x.forEach(check); }; it('a', () => { A }); it('b', () => { all(2); A });",
        "6 -> 5",
    ),
    (
        "const one = () => { A }; const all = (x) => { x.forEach(one); }; it('a', () => { all(1); A }); it('b', () => { all(2); A });",
        "const one = () => { A }; const all = (x) => { x.forEach(one); }; it('a', () => { all(1); one(); A }); it('b', () => { all(2); A });",
        "",
    ),
    (
        "const one = () => { A }; it('a', () => { one(); A }); it('b', () => { up.forEach(one); });",
        "const one = () => { A }; it('a', () => { A }); it('b', () => { up.forEach(one); });",
        "5 -> 4",
    ),
    (
        "it('a', () => { log(check()); A });",
        "it('a', () => { check(); A });",
        "",
    ),
    (
        "describe('a', () => { beforeEach(check); it('b', () => { A }); });",
        "describe('a', () => { beforeEach(() => { check(); }); it('b', () => { A }); });",
        "",
    ),
    (
        "describe('a', () => { beforeEach(check!); it('b', () => { A }); });",
        "describe('a', () => { beforeEach(check); it('b', () => { A }); });",
        "",
    ),
    (
        "it('a', () => { check(); void check; A });",
        "it('a', () => { check(); A });",
        "",
    ),
    (
        "const app = (() => { A return up; })(); it('a', () => { log(app); A });",
        "const app = (() => { A return up; })(); it('a', () => { A });",
        "",
    ),
    // Another setup is not another check.
    (
        "const setup = () => { const look = () => { A }; return {look}; }; it('a', () => { setup(); setup(); A });",
        "const setup = () => { const look = () => { A }; return {look}; }; it('a', () => { setup(); A });",
        "",
    ),
    (
        "const look = () => { A }; log(look); const setup = () => { return look; }; it('a', () => { setup(); setup(); A });",
        "const look = () => { A }; log(look); const setup = () => { return look; }; it('a', () => { setup(); A });",
        "",
    ),
    (
        "const setup = () => ({look() { A }}); it('a', () => { setup(); check(); A });",
        "const setup = () => ({look() { A }}); it('a', () => { setup(); setup(); A });",
        "5 -> 4",
    ),
    (
        "class Page { look() { A } } const setup = () => new Page(); it('a', () => { setup(); setup(); A });",
        "class Page { look() { A } } const setup = () => new Page(); it('a', () => { setup(); A });",
        "",
    ),
    (
        "const setup = () => { const up = {seen() { A }, gone() { A }}; return up; }; it('a', () => { setup(); setup(); A });",
        "const setup = () => { const up = {seen() { A }, gone() { A }}; return up; }; it('a', () => { setup(); A });",
        "",
    ),
    (
        "const setup = () => { log(() => { up.seen = () => { A }; }); }; it('a', () => { setup(); setup(); A });",
        "const setup = () => { log(() => { up.seen = () => { A }; }); }; it('a', () => { setup(); A });",
        "",
    ),
    // Functions that call each other run as often as anything enters them, in any order.
    (
        "function tree(x) { A A if (x) return; list(x); } function list(x) { A tree(x); } it('a', () => { tree(1); }); it('b', () => { list(1); });",
        "function tree(x) { A A if (x) return; list(x); } function list(x) { A tree(x); } it('b', () => { list(1); }); it('a', () => { tree(1); });",
        "",
    ),
    (
        "function tree(x) { A A list(x); } function list(x) { A tree(x); } it('a', () => { tree(1); }); it('b', () => { list(1); });",
        "function tree(x) { A A list(x); } function list(x) { A tree(x); } it('b', () => { list(1); }); it('a', () => { tree(1); });",
        "",
    ),
    (
        "function tree(x) { A A list(x); } function list(x) { A tree(x); } it('a', () => { tree(1); A }); it('b', () => { list(1); });",
        "function tree(x) { A A list(x); } function list(x) { A tree(x); } it('a', () => { A }); it('b', () => { list(1); });",
        "9 -> 6",
    ),
    // A call of `expectOne` counts through what it runs.
    (
        "const expectOne = () => { A }; it('a', () => { expectOne(); A }); it('b', () => { expectOne(); });",
        "const expectOne = () => { A }; it('a', () => { A A }); it('b', () => { expectOne(); });",
        "",
    ),
    (
        "const expectTwo = () => { A A }; it('a', () => { expectTwo(); A }); it('b', () => { expectTwo(); });",
        "const expectTwo = () => { A A }; it('a', () => { A A }); it('b', () => { expectTwo(); });",
        "7 -> 6",
    ),
    // One that holds no assertion that always runs counts itself.
    (
        "const expectUp = () => { if (!up) throw up; }; const both = () => { expectUp(); }; it('a', () => { both(); A }); it('b', () => { both(); });",
        "const expectUp = () => { if (!up) throw up; }; const both = () => { expectUp(); }; it('a', () => { A }); it('b', () => { both(); });",
        "5 -> 4",
    ),
    (
        "const expectUp = () => { if (up) { A } }; const both = () => { expectUp(); }; it('a', () => { both(); A }); it('b', () => { both(); });",
        "const expectUp = () => { if (up) { A } }; const both = () => { expectUp(); }; it('a', () => { A }); it('b', () => { both(); });",
        "5 -> 4",
    ),
    (
        "const expectIn = (x) => expect(x.body); const both = () => { expectIn(up).toBe(1); }; it('a', () => { both(); A }); it('b', () => { both(); });",
        "const expectIn = (x) => expect(x.body); const both = () => { expectIn(up).toBe(1); }; it('a', () => { A }); it('b', () => { both(); });",
        "5 -> 4",
    ),
    (
        "const expectSoon = () => { log(() => { A }); }; it('a', () => { expectSoon(); A }); it('b', () => { expectSoon(); });",
        "const expectSoon = () => { log(() => { A }); }; it('a', () => { log(() => { A }); A }); it('b', () => { expectSoon(); });",
        "",
    ),
];

// `<name>` is a test of that name, so that a case shows its skips and nothing else.
fn expand(text: &str) -> String {
    let mut parts = text.split('<');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for (name, rest) in parts.filter_map(|part| part.split_once('>')) {
        out.extend(["('", name, "', () => { expect(1).toBe(1); });", rest]);
    }
    out
}

fn judge(cases: &[(String, String, String)]) -> Result<BTreeMap<String, String>> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    git(root, &["init", "-q"])?;
    let commit = |root: &Path, head: bool| -> Result<String> {
        for (name, base, changed) in cases {
            let text = if head { changed } else { base };
            fs::write(root.join(format!("{name}.test.ts")), text)?;
        }
        git(root, &["add", "-A"])?;
        git(root, &["commit", "-qm", "case"])?;
        git(root, &["rev-parse", "HEAD"])
    };
    let (base, head) = (commit(root, false)?, commit(root, true)?);
    let out = common::command(env!("CARGO_BIN_EXE_blackhole"))
        .args(["ci", "--base", &base, "--head", &head])
        .current_dir(root)
        .output()?;
    let report = String::from_utf8(out.stdout)?;
    Ok(report
        .lines()
        .filter_map(|line| line.split_once(".test.ts:1:1 ts/no-test-removal "))
        .map(|(name, note)| (name.to_owned(), note.to_owned()))
        .collect())
}

#[test]
fn tests_that_stop() -> Result<()> {
    let cases = CASES
        .iter()
        .map(|(name, runner, base, changed, _)| {
            let file = |text| format!("{runner}{}", expand(text));
            ((*name).to_owned(), file(base), file(changed))
        })
        .collect::<Vec<_>>();
    let found = judge(&cases)?;
    let mut wrong = Vec::new();
    for &(name, _, _, _, expected) in CASES {
        let note = found.get(name).map_or("", String::as_str);
        if note != expected {
            wrong.push((name, expected, note));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn skips_whose_condition_changes() -> Result<()> {
    let more = SKIPS_MORE.iter().map(|row| (row, ONE_SKIPS_MORE));
    let rows = more
        .chain(SKIPS_NO_MORE.iter().map(|row| (row, "")))
        .collect::<Vec<_>>();
    let file = |runner, text| {
        let text = expand(text).replace("BODY", "() => { A }");
        let text = text.replace(" A ", " expect(1).toBe(1); ");
        format!("{runner}import {{ci, log, win}} from './env.js';\n{text}")
    };
    let cases = (0..)
        .zip(&rows)
        .map(|(at, ((runner, base, changed), _))| {
            (
                format!("skip-{at}"),
                file(runner, base),
                file(runner, changed),
            )
        })
        .collect::<Vec<_>>();
    let found = judge(&cases)?;
    let mut wrong = Vec::new();
    for ((name, _, _), (row, expected)) in cases.iter().zip(rows) {
        let note = found.get(name).map_or("", String::as_str);
        if note != expected {
            wrong.push((row, expected, note));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn a_condition_of_names_that_each_hold_two() -> Result<()> {
    let file = |first| {
        let names = (1..64)
            .map(|at| format!("const n{at} = n{0} || n{0};\n", at - 1))
            .collect::<Vec<_>>()
            .concat();
        let test = expand("it.skipIf(n63 || log)<a>");
        format!(
            "{VITEST}import {{ci, log, win}} from './env.js';\nconst n0 = {first};\n{names}{test}"
        )
    };
    let found = judge(&[("doubled".to_owned(), file("win"), file("ci"))])?;
    assert_eq!(found["doubled"], ONE_SKIPS_MORE);
    Ok(())
}

#[test]
fn assertions_that_may_not_run() -> Result<()> {
    let sure = MAY_NOT_ASSERT.iter().map(|body| (body, ONE_MAY_NOT_ASSERT));
    let rows = sure
        .chain(ALWAYS_ASSERTS.iter().map(|body| (body, "")))
        .collect::<Vec<_>>();
    let file = |body: &str| {
        let body = body.replace('A', "expect(1).toBe(1)");
        format!("{VITEST}{} it('b', () => {{ {body} }});", expand("it<a>"))
    };
    let cases = (0..)
        .zip(&rows)
        .map(|(at, (body, _))| (format!("body-{at}"), file("A"), file(body)))
        .collect::<Vec<_>>();
    let found = judge(&cases)?;
    let mut wrong = Vec::new();
    for ((name, _, _), (body, expected)) in cases.iter().zip(rows) {
        let note = found.get(name).map_or("", String::as_str);
        if note != expected {
            wrong.push((body, expected, note));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

fn calls_a_helper(text: &str) -> String {
    let text = format!("const check = () => {{ A }}; {text} it('z', () => {{ check(); A }});")
        .replace(" A", " expect(1).toBe(1);");
    format!("{VITEST}import {{log, up}} from './env.js';\n{text}")
}

#[test]
fn helpers_that_run_less() -> Result<()> {
    let cases = (0..)
        .zip(CALLS_OF_HELPERS)
        .map(|(at, (base, changed, _))| {
            (
                format!("calls-{at}"),
                calls_a_helper(base),
                calls_a_helper(changed),
            )
        })
        .collect::<Vec<_>>();
    let found = judge(&cases)?;
    let mut wrong = Vec::new();
    for ((name, _, _), (base, changed, fall)) in cases.iter().zip(CALLS_OF_HELPERS) {
        let expected = match *fall {
            "" => String::new(),
            fall => format!("assertions per call of their helper {fall}"),
        };
        let note = found.get(name).map_or("", String::as_str);
        if note != expected {
            wrong.push((base, changed, expected, note));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn a_helper_that_runs_less_beside_a_lost_assertion() -> Result<()> {
    let base = calls_a_helper("it('a', () => { check(); A A });");
    let found = judge(&[
        (
            "both".to_owned(),
            base.clone(),
            calls_a_helper("it('a', () => { A });"),
        ),
        (
            "one".to_owned(),
            base,
            calls_a_helper("it('a', () => { check(); A });"),
        ),
    ])?;
    assert_eq!(
        found["both"],
        "assertions 4 -> 3, assertions per call of their helper 5 -> 3"
    );
    assert_eq!(found["one"], "assertions 4 -> 3");
    Ok(())
}
