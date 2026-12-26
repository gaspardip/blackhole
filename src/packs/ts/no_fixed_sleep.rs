use super::test_context::{
    callback_sites, context_parameter, runner, single_effect, single_return,
};
use super::values::{
    Origin, any_assigned_path, call_expr, const_initializer, enclosing_functions, invoked, outer,
    path, resolve, resolves_to_global, symbol,
};
use crate::engine::{Family, Findings, Gate, Rule, Run, TsCtx};
use oxc::ast::{
    AstKind,
    ast::{Argument, AwaitExpression, Expression, NewExpression},
};
use oxc::semantic::AstNode;
use oxc::{
    span::{GetSpan, Span},
    syntax::node::NodeId,
};
use std::collections::HashSet;
pub(crate) const RULE: Rule = Rule {
    id: "ts/no-fixed-sleep",
    family: Family::Tests,
    gate: Gate::Blocking,
    provenance: "Port of landmines testing/no-fixed-sleep.",
    fix: "With fake timers, advance them (for example, await vi.advanceTimersByTimeAsync(ms)) instead of scheduling a timeout in the test. Otherwise, await a signal from the code under test.",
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

// A value the sleep arm provably fulfils with: a primitive literal or a fresh `Symbol()`, never a
// thenable the race would adopt.
fn fulfilled<'a>(ctx: &TsCtx<'a>, value: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    if !matches!(
        value.get_inner_expression(),
        Expression::Identifier(_)
            | Expression::CallExpression(_)
            | Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
    ) {
        return None;
    }
    let value = constant(ctx, value);
    match value {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_) => Some(value),
        // A description that is not a string literal may throw when converted.
        Expression::CallExpression(call)
            if resolves_to_global(ctx, &call.callee, "Symbol")
                && matches!(call.arguments.as_slice(), [] | [Argument::StringLiteral(_)]) =>
        {
            Some(value)
        }
        _ => None,
    }
}

// Whether an expected value provably equals what the sleep arm fulfils with: the same `const`
// initializer or an equal primitive literal. Field reads and objects are never folded.
fn equal<'a>(ctx: &TsCtx<'a>, won: &'a Expression<'a>, expected: &'a Expression<'a>) -> bool {
    use super::values::{same_key, same_string_bytes};
    let expected = constant(ctx, expected);
    match (won, expected) {
        (Expression::StringLiteral(x), Expression::StringLiteral(y)) => {
            same_string_bytes(ctx, x.value.as_bytes(), y.value.as_bytes())
        }
        (Expression::NumericLiteral(x), Expression::NumericLiteral(y)) => {
            x.value.to_bits() == y.value.to_bits()
        }
        (Expression::BigIntLiteral(x), Expression::BigIntLiteral(y)) => {
            same_key(ctx, x.value.as_str(), y.value.as_str())
        }
        (Expression::BooleanLiteral(x), Expression::BooleanLiteral(y)) => x.value == y.value,
        (Expression::NullLiteral(_), Expression::NullLiteral(_)) => true,
        _ => won.span() == expected.span(),
    }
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

// What the test reads of an awaited race: `None` when it drops the result, else the literals
// equality assertions in the same function hold it to, directly or through a `const`.
fn checked<'a>(
    ctx: &TsCtx<'a>,
    wait: &AwaitExpression<'a>,
    id: NodeId,
) -> Option<Vec<&'a Expression<'a>>> {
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
                        asserted(ctx, span, r.node_id())
                    })
                    .collect(),
            )
        }
        _ => Some(asserted(ctx, wait.span, id).into_iter().collect()),
    }
}

// Sleeps raced through `Promise.race` or `Promise.any` whose winning the test accepts: the race's
// result is dropped, or asserted equal to what the sleep's `.then` returns. A watchdog's winning
// fails the test instead.
fn raced_waits<'a>(
    ctx: &TsCtx<'a>,
    wait: &AwaitExpression<'a>,
    id: NodeId,
    value: &'a Expression<'a>,
) -> Vec<u32> {
    let Some(call) = call_expr(value) else {
        return Vec::new();
    };
    let race = invoked(ctx, call);
    if !matches!(
        path(ctx, race.callee).as_deref(),
        Some(["Promise", "race" | "any"])
    ) {
        return Vec::new();
    }
    let Some(Expression::ArrayExpression(arms)) = race.arg(0).map(|a| resolve(ctx, a)) else {
        return Vec::new();
    };
    let checked = checked(ctx, wait, id);
    let mut waits = Vec::new();
    for arm in arms.elements.iter().filter_map(|arm| arm.as_expression()) {
        let arm = resolve(ctx, arm);
        // The arm's value when the sleep wins: `None` for a bare sleep. A `.then` returning
        // anything but a primitive or a `Symbol()` may fail the test, so that arm is not judged.
        let (base, won) = match call_expr(arm).and_then(|c| Some((c, c.callee.get_member_expr()?)))
        {
            Some((c, m))
                if c.arguments.len() == 1
                    && super::values::MemberKeys(ctx).read(m) == Some("then") =>
            {
                let Some(won) = c.arguments[0]
                    .as_expression()
                    .and_then(|cb| single_return(constant(ctx, cb)))
                    .and_then(|won| fulfilled(ctx, won))
                else {
                    continue;
                };
                (m.object(), Some(won))
            }
            _ => (arm, None),
        };
        let base = resolve(ctx, base);
        if !sleep(ctx, base) {
            continue;
        }
        let accepted = checked.as_ref().is_none_or(|expected| {
            won.is_some_and(|won| expected.iter().any(|e| equal(ctx, won, e)))
        });
        if accepted {
            waits.push(base.span().start);
        }
    }
    waits
}

fn check(ctx: &TsCtx<'_>, findings: &mut Findings) {
    if super::test_context::test_file(ctx) {
        super::values::tracked_uses::report(ctx, RULE.id, findings);
    }
    let mut reported = HashSet::new();
    for (id, node) in ctx.nodes_with_ids() {
        let AstKind::AwaitExpression(wait) = node.kind() else {
            continue;
        };
        let value = resolve(ctx, &wait.argument);
        let found: Vec<(u32, Option<&str>)> = if sleep(ctx, value) {
            vec![(wait.span.start, None)]
        } else {
            raced_waits(ctx, wait, id, value)
                .into_iter()
                .map(|start| (start, Some(RACED)))
                .collect()
        };
        if !found.is_empty()
            && let Some(function) = enclosing_functions(ctx, id).next()
            && callback_sites(ctx, function.id())
                .any(|site| site.test() || site.runner.hook().is_some())
        {
            for (start, note) in found {
                if reported.insert(start) {
                    findings.report(start as usize, note);
                }
            }
        }
    }
}
