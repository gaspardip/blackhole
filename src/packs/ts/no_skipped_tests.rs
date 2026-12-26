use super::ava_contexts::contexts;
use super::test_context::{
    Runner, TestOption, callback_parameter, callback_sites, context_parameter, enclosing_runners,
};
use super::values::{
    Invocation, call_expr, declaration, destructured, enclosing_functions, member_span, receiver,
    resolve, symbol,
};
use crate::engine::{Family, Findings, Gate, Rule, Run, TsCtx};
use oxc::{
    ast::{
        AstKind,
        ast::{BindingPattern, Expression},
    },
    span::GetSpan,
    syntax::node::NodeId,
};
use std::collections::{BTreeSet, HashSet};
pub(crate) const RULE: Rule = Rule {
    id: "ts/no-skipped-tests",
    family: Family::Tests,
    gate: Gate::Blocking,
    provenance: "Agents skip, focus or stub out a failing test to get a green run. Upstream accepts 255, 257, 261 and 266 differ because an unbound `context` is the runner's suite alias.",
    fix: "Make the test pass or delete it with the behaviour it covered. A skipped test proves nothing.",
    run: Run::Ts(check),
};
fn name_at<'a>(ctx: &TsCtx<'a>, callee: &'a Expression<'a>) -> usize {
    callee
        .get_member_expr()
        .map_or_else(|| callee.span(), |m| member_span(ctx, m))
        .start as usize
}

// Mocha's `this.skip()` and Jasmine's `pending()`. An object inside the test has a `this` of its own.
fn body_skip<'a>(ctx: &TsCtx<'a>, id: NodeId, callee: &'a Expression<'a>) -> bool {
    if super::values::resolves_to_global(ctx, callee, "pending") {
        return enclosing_runners(ctx, id).any(|r| r.test_or_hook());
    }
    let Some((owner, "skip")) = receiver(ctx, callee) else {
        return false;
    };
    let Expression::ThisExpression(this) = resolve(ctx, owner) else {
        return false;
    };
    enclosing_functions(ctx, this.node_id.get())
        .find(|f| matches!(f.kind(), AstKind::Function(_)))
        .is_some_and(|f| callback_sites(ctx, f.id()).any(|site| site.runner.test_or_hook()))
}

// `t.skip()`, or `skip()` where the callback destructures its context.
fn context_skip<'a>(ctx: &TsCtx<'a>, callee: &'a Expression<'a>) -> Option<()> {
    if let Some((owner, name)) = receiver(ctx, callee) {
        return context_parameter(ctx, owner, |r, index| r.context_skips(index, name)).map(drop);
    }
    let id = resolve(ctx, callee).get_identifier_reference()?;
    let AstKind::FormalParameter(parameter) = declaration(ctx, id)? else {
        return None;
    };
    let BindingPattern::ObjectPattern(pattern) = &parameter.pattern else {
        return None;
    };
    let symbol = symbol(ctx, id)?;
    let name = destructured(ctx, pattern, |b| b.symbol_id.get() == Some(symbol))?;
    callback_parameter(ctx, symbol, |r, index| r.context_skips(index, name)).map(drop)
}
pub(super) fn truthy<'a>(ctx: &TsCtx<'a>, resolved: &'a Expression<'a>) -> Option<bool> {
    match resolved {
        Expression::BooleanLiteral(v) => Some(v.value),
        Expression::StringLiteral(v) => Some(!v.value.is_empty()),
        Expression::TemplateLiteral(v) if v.expressions.is_empty() => {
            Some(!v.quasis.first()?.value.cooked.as_ref()?.is_empty())
        }
        Expression::NumericLiteral(v) => Some(v.value != 0.0 && !v.value.is_nan()),
        Expression::BigIntLiteral(v) => Some(!v.is_zero()),
        Expression::NullLiteral(_) => Some(false),
        Expression::ArrayExpression(_)
        | Expression::ObjectExpression(_)
        | Expression::RegExpLiteral(_)
        | Expression::ClassExpression(_)
        | Expression::NewExpression(_) => Some(true),
        value if value.is_function() => Some(true),
        Expression::Identifier(id)
            if ["undefined", "NaN"].contains(&id.name.as_str())
                && ctx.semantic.is_reference_to_global_variable(id) =>
        {
            Some(false)
        }
        _ => None,
    }
}
// Where the options skip the test, the option that is known to be on, and what they skip.
pub(super) fn skip_option<'a>(
    ctx: &TsCtx<'a>,
    call: &Invocation<'a>,
    runner: Runner<'a>,
) -> Option<(usize, Option<&'static str>, Reach)> {
    for slot in runner.test_options(ctx, call).into_iter().flatten() {
        let (arg, options) = match slot {
            TestOption::Object(arg, options) => (arg, options),
            TestOption::Opaque {
                at,
                before_callback,
            } => {
                let first = call.arg(0).map(|arg| arg.span().start as usize);
                // What cannot be read here may be the title or the body.
                let reach = if before_callback && first != Some(at) {
                    Reach::Itself
                } else {
                    Reach::Nothing
                };
                return Some((at, None, reach));
            }
            TestOption::Timeout(_) => continue,
        };
        let kept = ["todo", "skip", "only", "fails", "expectFailure"]
            .into_iter()
            .filter_map(|key| {
                let property = options.named.get(key)?;
                let enabled = truthy(ctx, resolve(ctx, &property.value));
                let at = property.key.span().start as usize;
                (enabled != Some(false)).then_some((at, enabled.map(|_| key)))
            })
            .collect::<Vec<_>>();
        if let Some(&(at, _)) = kept.first() {
            return Some((at, kept.iter().find_map(|&(_, on)| on), Reach::Itself));
        }
        if options.unknown {
            return Some((arg.span().start as usize, None, Reach::Itself));
        }
    }
    None
}
fn check(ctx: &TsCtx<'_>, findings: &mut Findings) {
    report(ctx, findings);
}

// What a call that skips keeps from running.
fn reach<'a>(ctx: &TsCtx<'a>, call: &Invocation<'a>, path: Runner<'a>) -> Reach {
    // Playwright's `test.skip()` and `test.info().skip()` skip the test or suite around them.
    let around = if path.registers() {
        path.is_playwright() && call.bodyless(ctx, path)
    } else {
        receiver(ctx, call.callee)
            .is_some_and(|(owner, _)| call_expr(resolve(ctx, owner)).is_some())
    };
    if around { Reach::Around } else { Reach::Itself }
}

#[derive(Clone, Copy)]
pub(super) enum Reach {
    Itself,
    Around,
    Nothing,
}

// Reports each skip, and returns the tests and suites they keep from running.
pub(super) fn report(ctx: &TsCtx<'_>, findings: &mut Findings) -> HashSet<NodeId> {
    super::values::tracked_uses::report(ctx, RULE.id, findings);
    let contexts = contexts(ctx);
    let mut skipped = HashSet::new();
    let mut around = Vec::new();
    let mut locations = BTreeSet::new();
    let mut skips = Vec::new();
    for (id, n) in ctx.nodes_with_ids() {
        let Some(c) = super::values::site(ctx, n.kind()) else {
            continue;
        };
        let call = c.call;
        let path = super::test_context::runner(ctx, &call);
        let path = contexts.subtest(ctx, &call).unwrap_or(path);
        let skip = Some((id, None));
        let found = if path.test_or_suite() {
            if path.skipped {
                let usage = c.callee.get_inner_expression();
                let at = if matches!(usage, Expression::Identifier(_)) {
                    usage.span().start as usize
                } else {
                    path.skip_at.unwrap_or(call.callee.span().start as usize)
                };
                Some((at, skip, reach(ctx, &call, path)))
            } else {
                // Options a wrapper passes on may skip none of the tests it registers.
                skip_option(ctx, &call, path).map(|(at, on, reach)| (at, on.and(skip), reach))
            }
        } else if path.legacy_skip()
            || path.is_empty()
                && super::values::any_assigned_path(ctx, call.callee, |origin, parts| {
                    Runner::from_path(ctx, origin, parts)
                        .is_some_and(|r| r.test_or_suite() && r.skipped)
                })
        {
            Some((call.callee.span().start as usize, skip, Reach::Itself))
        } else if let Some(holder) = contexts.skips_through(ctx, call.callee) {
            Some((
                name_at(ctx, call.callee),
                Some((id, Some(holder))),
                Reach::Around,
            ))
        } else if context_skip(ctx, call.callee).is_some() || body_skip(ctx, id, call.callee) {
            Some((name_at(ctx, call.callee), skip, Reach::Around))
        } else {
            None
        };
        // An alias, a name or options several skips share are defined outside each of their calls.
        let span = c.span.start as usize..c.span.end as usize;
        if let Some((at, skip, reach)) = found {
            locations.insert(if span.contains(&at) { at } else { span.start });
            skips.extend(skip);
            match reach {
                Reach::Itself => {
                    skipped.insert(id);
                }
                Reach::Around => around.extend(skip),
                Reach::Nothing => {}
            }
        }
    }
    locations.extend(contexts.further_runs(ctx, skips, &locations));
    for at in locations {
        findings.report(at, None);
    }
    contexts.skipped(ctx, skipped, around)
}
