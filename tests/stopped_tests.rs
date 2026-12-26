mod common;
use common::{Result, git};
use std::{collections::BTreeMap, fs, path::Path};

const VITEST: &str = "import {beforeEach, describe, expect, it} from 'vitest';\n";
const NODE: &str = "import {beforeEach, describe, expect, it} from 'node:test';\n";
const PLAYWRIGHT: &str = "import {expect, test} from '@playwright/test';\n";
const MOCHA: &str = "import {expect} from 'chai';\n";

const ONE_STOPS: &str = "tests outside a skip 1 -> 0";
const ONE_OF_TWO_STOPS: &str = "tests outside a skip 2 -> 1";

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
        ONE_STOPS,
    ),
    (
        "shared-body-still-mentioned",
        VITEST,
        "const body = () => { it<a> }; describe('r', body); describe.skip('s', body);",
        "const body = () => { it<a> }; void body; describe.skip('s', body);",
        ONE_STOPS,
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
        "",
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
    "const check = () => { A }; xs.forEach(up ? check : log);",
    "const check = () => { A }; const run = up && check; run?.();",
    "let check; if (up) { check = () => { A }; } check?.();",
];

const ALWAYS_ASSERTS: &[&str] = &[
    "if (up) throw new Error('up'); A",
    "if (true) A",
    "if (false) return; A",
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
