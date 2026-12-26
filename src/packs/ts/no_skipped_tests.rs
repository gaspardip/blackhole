use super::test_context::{
    Runner, TestOption, callback_parameter, callback_sites, context_parameter, enclosing_runners,
};
use super::values::{
    declaration, destructured, enclosing_functions, member_span, receiver, resolve, symbol,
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
use std::collections::BTreeSet;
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
fn truthy<'a>(ctx: &TsCtx<'a>, value: &'a Expression<'a>) -> Option<bool> {
    match resolve(ctx, value) {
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
        value
            if super::values::resolves_to_global(ctx, value, "undefined")
                || super::values::resolves_to_global(ctx, value, "NaN") =>
        {
            Some(false)
        }
        _ => None,
    }
}
pub(super) fn skip_option<'a>(
    ctx: &TsCtx<'a>,
    call: &super::values::Invocation<'a>,
    runner: Runner<'a>,
) -> Option<(usize, bool)> {
    for slot in runner.test_options(ctx, call).into_iter().flatten() {
        let (arg, options) = match slot {
            TestOption::Object(arg, options) => (arg, options),
            TestOption::Opaque { at, .. } => return Some((at, false)),
            TestOption::Timeout(_) => continue,
        };
        for key in ["todo", "skip", "only", "fails", "expectFailure"] {
            if let Some(property) = options.named.get(key) {
                let enabled = truthy(ctx, &property.value);
                if enabled != Some(false) {
                    return Some((
                        property.key.span().start as usize,
                        key == "todo" && enabled == Some(true),
                    ));
                }
            }
        }
        if options.unknown {
            return Some((arg.span().start as usize, false));
        }
    }
    None
}
fn check(ctx: &TsCtx<'_>, findings: &mut Findings) {
    super::values::tracked_uses::report(ctx, RULE.id, findings);
    let mut locations = BTreeSet::new();
    for (id, n) in ctx.nodes_with_ids() {
        let Some(c) = super::values::site(ctx, n.kind()) else {
            continue;
        };
        let call = c.call;
        let path = super::test_context::runner(ctx, &call);
        let position = if path.test_or_suite() {
            if path.skipped {
                let usage = c.callee.get_inner_expression();
                Some(if matches!(usage, Expression::Identifier(_)) {
                    usage.span().start as usize
                } else {
                    path.skip_at.unwrap_or(call.callee.span().start as usize)
                })
            } else {
                skip_option(ctx, &call, path).map(|(at, _)| at)
            }
        } else if path.legacy_skip()
            || path.is_empty()
                && super::values::any_assigned_path(ctx, call.callee, |origin, parts| {
                    Runner::from_path(ctx, origin, parts)
                        .is_some_and(|r| r.test_or_suite() && r.skipped)
                })
        {
            Some(call.callee.span().start as usize)
        } else if context_skip(ctx, call.callee).is_some() || body_skip(ctx, id, call.callee) {
            Some(name_at(ctx, call.callee))
        } else {
            None
        };
        // An alias, a name or options several skips share are defined outside each of their calls.
        let span = c.span.start as usize..c.span.end as usize;
        locations.extend(position.map(|at| if span.contains(&at) { at } else { span.start }));
    }
    for at in locations {
        findings.report(at, None);
    }
}
