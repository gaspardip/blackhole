use super::test_context::{
    Runner, callback_sites, context_parameter, runner, single_effect, single_return,
};
use super::values::{
    Origin, any_assigned_path, call_expr, const_initializer, enclosing_functions, invoked, outer,
    path, resolve, symbol,
};
use crate::engine::{Family, Findings, Gate, Rule, Run, TsCtx};
use oxc::ast::{
    AstKind,
    ast::{Argument, ArrayExpression, AwaitExpression, Expression, NewExpression},
};
use oxc::semantic::AstNode;
use oxc::{
    span::{GetSpan, Span},
    syntax::node::NodeId,
};
use std::collections::{BTreeMap, BTreeSet, HashSet};
pub(crate) const RULE: Rule = Rule {
    id: "ts/no-fixed-sleep",
    family: Family::Tests,
    gate: Gate::Blocking,
    provenance: "Port of landmines testing/no-fixed-sleep.",
    fix: "Await the signal the test needs, such as the promise the code under test returns or an event it emits. If that code waits on a global timer, move the runner's fake clock instead, for example with `vi.advanceTimersByTimeAsync(ms)` in Vitest or `jest.advanceTimersByTimeAsync(ms)` in Jest.",
    run: Run::Ts(check),
};
#[derive(PartialEq, Eq)]
pub(super) enum SleepApi {
    CallbackTimeout,
    PromisedTimeout,
    Direct,
}

const GLOBAL_SLEEPS: [&[&str]; 3] = [&["setTimeout"], &["scheduler", "wait"], &["Bun", "sleep"]];

pub(super) fn sleep_api(origin: Origin, path: &[&str]) -> Option<SleepApi> {
    match (origin, path) {
        (_, ["setTimeout"]) => Some(SleepApi::CallbackTimeout),
        (_, ["node:timers/promises" | "timers/promises", "setTimeout"]) => {
            Some(SleepApi::PromisedTimeout)
        }
        (Origin::Global, _) if GLOBAL_SLEEPS.contains(&path) => Some(SleepApi::Direct),
        _ => None,
    }
}

// Whether `object[key]` may be a global sleep or an object on the way to one; `None` is a key the
// resolver cannot read.
pub(super) fn may_reach_global_sleep<'a>(
    ctx: &TsCtx<'a>,
    object: &'a Expression<'a>,
    key: Option<&str>,
) -> bool {
    any_assigned_path(ctx, object, |origin, owner| {
        origin == Origin::Global
            && GLOBAL_SLEEPS.iter().any(|sleep| {
                sleep.starts_with(owner)
                    && sleep
                        .get(owner.len())
                        .is_some_and(|next| key.is_none_or(|key| *next == key))
            })
    })
}

fn promise<'a>(ctx: &TsCtx<'a>, n: &'a NewExpression<'a>) -> bool {
    if path(ctx, &n.callee).as_deref() != Some(&["Promise"]) {
        return false;
    }
    let Some(callback) = n
        .arguments
        .first()
        .and_then(|a| a.as_expression())
        .map(|e| resolve(ctx, e))
    else {
        return false;
    };
    let params = match callback {
        Expression::ArrowFunctionExpression(f) => &f.params,
        Expression::FunctionExpression(f) => &f.params,
        _ => return false,
    };
    let Some(resolver) = params
        .items
        .first()
        .and_then(|p| p.pattern.get_binding_identifier())
        .and_then(|id| id.symbol_id.get())
    else {
        return false;
    };
    let Some(effect) = single_effect(callback).and_then(|e| call_expr(resolve(ctx, e))) else {
        return false;
    };
    let timer = invoked(ctx, effect);
    if !any_assigned_path(ctx, timer.callee, |origin, path| {
        sleep_api(origin, path) == Some(SleepApi::CallbackTimeout)
    }) {
        return false;
    }
    let Some(arg) = timer.arg(0).map(|e| resolve(ctx, e)) else {
        return false;
    };
    let callee = match arg {
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
            single_effect(arg)
                .and_then(|e| call_expr(resolve(ctx, e)))
                .map(|c| invoked(ctx, c).callee)
        }
        e => Some(e),
    };
    callee
        .and_then(Expression::get_identifier_reference)
        .and_then(|id| symbol(ctx, id))
        == Some(resolver)
}

fn sleep<'a>(ctx: &TsCtx<'a>, value: &'a Expression<'a>) -> bool {
    if let Expression::NewExpression(n) = value {
        promise(ctx, n)
    } else {
        call_expr(value).is_some_and(|call| {
            any_assigned_path(ctx, invoked(ctx, call).callee, |origin, path| {
                matches!(
                    sleep_api(origin, path),
                    Some(SleepApi::Direct | SleepApi::PromisedTimeout)
                )
            })
        })
    }
}

const RACED: &str = "when this sleep wins the race, the test carries on as after a fixed sleep; a watchdog fails it instead: `Promise.race([work, delay(ms).then(() => { throw new Error('timed out') })])`";

// Follows `const` names to their initializer and stops at anything a later write could change, or
// a name read before its declaration ends, which may still be uninitialized.
fn constant<'a>(ctx: &TsCtx<'a>, mut value: &'a Expression<'a>) -> &'a Expression<'a> {
    let mut seen = HashSet::new();
    while let Expression::Identifier(id) = value.get_inner_expression()
        && seen.insert(id.span)
        && let Some(next) = const_initializer(ctx, id)
        && next.span().end <= id.span.start
    {
        value = next;
    }
    value.get_inner_expression()
}

// `Made` is known only by the place that made it: field reads and objects are never folded.
#[derive(PartialEq, Eq, Hash)]
enum Value<'a> {
    String(&'a [u8]),
    Number(u64),
    BigInt(&'a str),
    Boolean(bool),
    Null,
    Made(Span),
}

fn evaluated<'a>(ctx: &TsCtx<'a>, value: &'a Expression<'a>) -> Value<'a> {
    match constant(ctx, value) {
        Expression::StringLiteral(x) => {
            ctx.record_string_work(x.value.len());
            Value::String(x.value.as_bytes())
        }
        Expression::NumericLiteral(x) => Value::Number(x.value.to_bits()),
        Expression::BigIntLiteral(x) => {
            ctx.record_string_work(x.value.len());
            Value::BigInt(x.value.as_str())
        }
        Expression::BooleanLiteral(x) => Value::Boolean(x.value),
        Expression::NullLiteral(_) => Value::Null,
        made => Value::Made(made.span()),
    }
}

// A value the sleep arm provably fulfils with: a primitive literal or a fresh `Symbol()`, never a
// thenable the race would adopt.
fn fulfilled<'a>(ctx: &TsCtx<'a>, value: &'a Expression<'a>) -> Option<Value<'a>> {
    if let Expression::CallExpression(call) = constant(ctx, value) {
        // A description that is not a string literal may throw when converted.
        let fresh = matches!(call.arguments.as_slice(), [] | [Argument::StringLiteral(_)])
            && matches!(constant(ctx, &call.callee), Expression::Identifier(id)
                if id.name == "Symbol" && ctx.semantic.is_reference_to_global_variable(id));
        return fresh.then_some(Value::Made(call.span));
    }
    Some(evaluated(ctx, value)).filter(|won| !matches!(won, Value::Made(_)))
}

// The literal an equality assertion holds `subject` to: `t.is(x, 'a')`, `assert.equal(x, 'a')` or
// `expect(x).toBe('a')`.
fn asserted<'a>(ctx: &TsCtx<'a>, subject: Span, id: NodeId) -> Option<&'a Expression<'a>> {
    let AstKind::CallExpression(call) = outer(ctx, id)? else {
        return None;
    };
    if call
        .arguments
        .first()?
        .as_expression()?
        .get_inner_expression()
        .span()
        != subject
    {
        return None;
    }
    let check = invoked(ctx, call);
    let parts = runner(ctx, &check);
    // AVA hands hooks the same assertions as tests.
    let ava = super::values::receiver(ctx, check.callee).is_some_and(|(owner, key)| {
        matches!(key, "is" | "deepEqual")
            && context_parameter(ctx, owner, |site| {
                site.runner.is_ava() && (site.test() || site.runner.hook().is_some())
            })
            .is_some()
    });
    if ava
        || matches!(
            parts.short(),
            Some(
                [
                    "assert",
                    "equal" | "strictEqual" | "deepEqual" | "deepStrictEqual"
                ] | [
                    "assert",
                    "strict",
                    "equal" | "strictEqual" | "deepEqual" | "deepStrictEqual"
                ]
            )
        )
    {
        return check.arg(1);
    }
    if parts.short() != Some(&["expect"]) {
        return None;
    }
    let AstKind::StaticMemberExpression(matcher) = outer(ctx, call.node_id.get())? else {
        return None;
    };
    if !matches!(
        matcher.property.name.as_str(),
        "toBe" | "toEqual" | "toStrictEqual"
    ) {
        return None;
    }
    let AstKind::CallExpression(assertion) = outer(ctx, matcher.node_id.get())? else {
        return None;
    };
    (assertion.callee.get_inner_expression().span() == matcher.span)
        .then(|| assertion.arguments.first()?.as_expression())?
}

// What the test reads of an awaited race: `None` when it drops the result, else the values
// equality assertions in the same function hold it to, directly or through a `const`.
fn checked<'a>(ctx: &TsCtx<'a>, wait: &AwaitExpression<'a>, id: NodeId) -> Option<Vec<Value<'a>>> {
    let expected = |subject, id| Some(evaluated(ctx, asserted(ctx, subject, id)?));
    let scoping = ctx.semantic.scoping();
    match outer(ctx, id) {
        Some(AstKind::ExpressionStatement(_)) => None,
        Some(AstKind::VariableDeclarator(d)) => {
            let symbol =
                d.id.get_binding_identifier()
                    .and_then(|b| b.symbol_id.get())
                    .filter(|s| scoping.symbol_flags(*s).is_const_variable());
            let function = |id| enclosing_functions(ctx, id).next().map(AstNode::id);
            let race = function(id);
            Some(
                symbol
                    .into_iter()
                    .flat_map(|s| ctx.counted(scoping.get_resolved_references(s)))
                    .filter(|r| function(r.node_id()) == race)
                    .filter_map(|r| {
                        let span = ctx.semantic.nodes().get_node(r.node_id()).span();
                        expected(span, r.node_id())
                    })
                    .collect(),
            )
        }
        _ => Some(expected(wait.span, id).into_iter().collect()),
    }
}

fn race_arms<'a>(ctx: &TsCtx<'a>, value: &'a Expression<'a>) -> Option<&'a ArrayExpression<'a>> {
    let race = invoked(ctx, call_expr(value)?);
    if !matches!(
        path(ctx, race.callee).as_deref(),
        Some(["Promise", "race" | "any"])
    ) {
        return None;
    }
    match resolve(ctx, race.arg(0)?) {
        Expression::ArrayExpression(arms) => Some(arms),
        _ => None,
    }
}

// Every awaited race over one array, judged together so a shared array is walked once.
struct Races<'a> {
    arms: &'a ArrayExpression<'a>,
    dropped: bool,
    expected: HashSet<Value<'a>>,
}

impl<'a> Races<'a> {
    // Sleeps whose winning the test accepts: a race's result is dropped, or asserted equal to what
    // the sleep's `.then` returns. A watchdog's winning fails the test instead.
    fn waits(&self, ctx: &TsCtx<'a>) -> impl Iterator<Item = u32> {
        ctx.counted(self.arms.elements.iter())
            .filter_map(|arm| arm.as_expression())
            .filter_map(|arm| {
                let arm = resolve(ctx, arm);
                // The arm's value when the sleep wins: `None` for a bare sleep. A `.then` returning
                // anything but a primitive or a `Symbol()` may fail the test, so that arm is not judged.
                let (base, won) =
                    match call_expr(arm).and_then(|c| Some((c, c.callee.get_member_expr()?))) {
                        Some((c, m))
                            if c.arguments.len() == 1
                                && super::values::MemberKeys(ctx).read(m) == Some("then") =>
                        {
                            let callback = constant(ctx, c.arguments[0].as_expression()?);
                            let won = fulfilled(ctx, single_return(callback)?)?;
                            (m.object(), Some(won))
                        }
                        _ => (arm, None),
                    };
                let base = resolve(ctx, base);
                let accepted = self.dropped || won.is_some_and(|won| self.expected.contains(&won));
                (accepted && sleep(ctx, base)).then_some(base.span().start)
            })
    }
}

// Hooks get none: a clock faked there stays fake for later tests, and `beforeAll` has no `page`.
fn clock(runner: &Runner<'_>) -> Option<&'static str> {
    let member_hook = matches!(
        runner.last,
        Some("before" | "beforeEach" | "beforeAll" | "after" | "afterEach" | "afterAll")
    );
    if member_hook || runner.hook().is_some() {
        return None;
    }
    Some(match runner.module? {
        "vitest" => {
            "if the code under test waits on a global timer, call `vi.useFakeTimers()` before that code starts, `await vi.advanceTimersByTimeAsync(ms)` here, and `vi.useRealTimers()` in `afterEach`"
        }
        "@jest/globals" => {
            "if the code under test waits on a global timer, call `jest.useFakeTimers()` before that code starts, `await jest.advanceTimersByTimeAsync(ms)` here, and `jest.useRealTimers()` in `afterEach`"
        }
        "node:test" => {
            "if the code under test waits on a global timer, call `t.mock.timers.enable({ apis: ['setTimeout', 'setInterval'] })` before that code starts and, here, once per wait, `t.mock.timers.tick(ms)` between two `await new Promise((r) => setImmediate(r))`"
        }
        "@playwright/test" => {
            "if the page waits on a global timer, call `await page.clock.install()` before it loads and `await page.clock.runFor(ms)` here"
        }
        "ava" => {
            "if the code under test waits on a global timer, register the test with `test.serial`, call `const clock = FakeTimers.install()` from `@sinonjs/fake-timers` and `t.teardown(() => clock.uninstall())` before that code starts, and `await clock.tickAsync(ms)` here"
        }
        _ => return None,
    })
}

fn check(ctx: &TsCtx<'_>, findings: &mut Findings) {
    if super::test_context::test_file(ctx) {
        super::values::tracked_uses::report(ctx, RULE.id, findings);
    }
    let mut races = BTreeMap::new();
    for (id, node) in ctx.nodes_with_ids() {
        let AstKind::AwaitExpression(wait) = node.kind() else {
            continue;
        };
        let value = resolve(ctx, &wait.argument);
        let arms = race_arms(ctx, value);
        if (arms.is_some() || sleep(ctx, value))
            && let Some(function) = enclosing_functions(ctx, id).next()
            && let Some(site) = callback_sites(ctx, function.id())
                .find(|site| site.test() || site.runner.hook().is_some())
        {
            let Some(arms) = arms else {
                findings.report(wait.span.start as usize, clock(&site.runner));
                continue;
            };
            let races = races.entry(arms.span.start).or_insert_with(|| Races {
                arms,
                dropped: false,
                expected: HashSet::new(),
            });
            match checked(ctx, wait, id) {
                Some(expected) => races.expected.extend(expected),
                None => races.dropped = true,
            }
        }
    }
    let waits: BTreeSet<_> = races.values().flat_map(|races| races.waits(ctx)).collect();
    for start in waits {
        findings.report(start as usize, Some(RACED));
    }
}
