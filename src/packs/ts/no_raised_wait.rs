use super::{
    no_assertionless_tests::inventory,
    no_fixed_sleep::promise,
    no_test_removal::Side,
    test_context::{callback_kind, runner},
    unreached::statements,
    values::{Site, call_expr, enclosing_functions, outer, site},
};
use crate::engine::{self, DiffCtx, DiffFindings, Family, Gate, Rule, Run, TsCtx, source_type};
use oxc::{
    ast::{
        AstKind,
        ast::{Expression, NumericLiteral},
    },
    span::{GetSpan, Span},
    syntax::node::NodeId,
};
use std::{collections::BTreeMap, io};

pub(crate) const RULE: Rule = Rule {
    id: "ts/no-raised-wait",
    family: Family::Tests,
    gate: Gate::Blocking,
    provenance: "Diff framing from deslop-please (MIT); no wait check there.",
    fix: "Put the old number back and await what the check needs: the promise the code under test returns, an event it emits, or a condition the runner polls. If that code waits on a timer, move the runner's fake clock. If real time has to pass, a person approves the head.",
    run: Run::Diff(check),
};

const HELPERS: [&str; 4] = ["delay", "sleep", "timeout", "wait"];

/// The calls that register the test and its suites, up to their titles, then the statement before
/// the wait, its own and the next.
type Place = Vec<String>;

struct Wait {
    test: NodeId,
    length: f64,
    at: usize,
}

fn check(ctx: &mut DiffCtx<'_>, findings: &mut DiffFindings) -> io::Result<()> {
    if ctx.approved {
        return Ok(());
    }
    let (base, head) = (Side::new(ctx.base), Side::new(ctx.head));
    for change in ctx.changes {
        let (old, new) = (change.old().unwrap_or(&change.path), &change.path);
        if ctx.head_excludes.is_match(new) {
            continue;
        }
        let (Some(old_kind), Some(new_kind)) = (source_type(old), source_type(new)) else {
            continue;
        };
        let (Some(before), Some(after)) = (
            ctx.base.historical_blob(old, ctx.batch)?,
            ctx.head.historical_blob(new, ctx.batch)?,
        ) else {
            continue;
        };
        let before = ctx.batch.read(before)?;
        let (before, _) = base.count(old, &before, old_kind, ctx.batch, waits)?;
        if before.is_empty() {
            continue;
        }
        let bytes = ctx.batch.read(after)?;
        let (after, _) = head.count(new, &bytes, new_kind, ctx.batch, waits)?;
        for (length, wait) in raised(before, after) {
            let note = format!("{length} -> {}", wait.length);
            engine::locate(&RULE, new, &bytes, wait.at, note, &mut findings.diagnostics);
        }
    }
    Ok(())
}

/// The waits of the head that grew, with the number each had before.
fn raised(base: Vec<(Place, Wait)>, head: Vec<(Place, Wait)>) -> impl Iterator<Item = (f64, Wait)> {
    let mut places = BTreeMap::<Place, [Vec<Wait>; 2]>::new();
    for (side, waits) in [base, head].into_iter().enumerate() {
        for (place, wait) in waits {
            places.entry(place).or_default()[side].push(wait);
        }
    }
    let same = |[base, head]: &[Vec<Wait>; 2]| {
        let one_test = |waits: &[Wait]| waits.iter().all(|wait| wait.test == waits[0].test);
        base.len() == head.len() && one_test(base) && one_test(head)
    };
    places
        .into_values()
        .filter(same)
        // Waits that trade places keep their numbers.
        .filter(|[base, head]| lengths(base) != lengths(head))
        .flat_map(|[base, head]| base.into_iter().zip(head))
        .filter(|(was, is)| is.length > was.length)
        .map(|(was, is)| (was.length, is))
}

fn lengths(waits: &[Wait]) -> Vec<f64> {
    let mut lengths = waits.iter().map(|wait| wait.length).collect::<Vec<_>>();
    lengths.sort_by(f64::total_cmp);
    lengths
}

/// The fixed waits that stand directly in a titled test and have an assertion after them.
fn waits<'a>(ts: &TsCtx<'a>) -> Vec<(Place, Wait)> {
    let awaited = ts
        .nodes_with_ids()
        .filter_map(|(id, node)| match node.kind() {
            AstKind::AwaitExpression(awaited) => Some((id, length(ts, &awaited.argument)?)),
            _ => None,
        });
    let awaited = awaited.collect::<Vec<_>>();
    if awaited.is_empty() {
        return Vec::new();
    }
    let numbers = ts.nodes().filter_map(|node| match node.kind() {
        AstKind::NumericLiteral(number) => Some(number.span),
        _ => None,
    });
    let left_out = numbers.chain(ts.comments.iter().map(|comment| comment.span));
    let left_out = left_out.map(|span| (span.start, span.end));
    let left_out = left_out.collect::<BTreeMap<_, _>>();
    let spelled = |span: Span| {
        let mut text = String::new();
        let mut from = span.start;
        for (&start, &end) in left_out.range(span.start..span.end) {
            text.push_str(&ts.text[from as usize..start as usize]);
            from = end;
        }
        text.push_str(&ts.text[from as usize..span.end as usize]);
        text.retain(|c| !c.is_whitespace());
        text
    };
    let taking = |function: NodeId| site(ts, outer(ts, function)?);
    let titled = |site: &Site<'a>| {
        let title = site.call.arg(0)?;
        let title = callback_kind(ts, title).is_none().then_some(title)?;
        let [callee, title] = [site.callee, title].map(|part| spelled(part.span()));
        Some(callee + &title)
    };
    let assertions = inventory(ts).assertions().into_iter();
    let assertions = assertions.map(|id| ts.semantic.nodes().kind(id).span());
    let assertions = assertions.collect::<Vec<_>>();
    let placed = |(id, length): (NodeId, &NumericLiteral<'_>)| {
        let mut around = enclosing_functions(ts, id);
        let test = around.next()?;
        let case = taking(test.id())?;
        if !runner(ts, &case.call).case(case.call.callee) {
            return None;
        }
        let mut inside = ts.ancestors(id).take_while(|node| node.id() != test.id());
        if inside.any(|node| polls(node.kind())) {
            return None;
        }
        let [before, own, after] = neighbours(ts, id)?;
        let end = test.kind().span().end;
        let later = |check: &Span| check.start >= own.end && check.end <= end;
        if !assertions.iter().any(later) {
            return None;
        }
        let mut place = vec![titled(&case)?];
        place.extend(around.filter_map(|function| titled(&taking(function.id())?)));
        place.extend([before, own, after].map(spelled));
        let wait = Wait {
            test: test.id(),
            length: length.value,
            at: length.span.start as usize,
        };
        Some((place, wait))
    };
    awaited.into_iter().filter_map(placed).collect()
}

fn length<'a>(ts: &TsCtx<'a>, awaited: &'a Expression<'a>) -> Option<&'a NumericLiteral<'a>> {
    let length = if let Expression::NewExpression(created) = awaited.get_inner_expression() {
        let timer = promise(ts, created)?;
        timer.arg(1)?
    } else {
        let call = call_expr(awaited)?;
        let waits = match call.callee.get_inner_expression() {
            Expression::Identifier(name) => HELPERS.contains(&name.name.as_str()),
            Expression::StaticMemberExpression(member) => member.property.name == "waitForTimeout",
            _ => false,
        };
        // `timeout(100, promise)` is a limit.
        let [length] = call.arguments.as_slice() else {
            return None;
        };
        length.as_expression().filter(|_| waits)?
    };
    match length.get_inner_expression() {
        Expression::NumericLiteral(number) if awaited.span().contains_inclusive(number.span) => {
            Some(number)
        }
        _ => None,
    }
}

fn polls(kind: AstKind<'_>) -> bool {
    matches!(
        kind,
        AstKind::WhileStatement(_) | AstKind::DoWhileStatement(_)
    )
}

/// The statement before the one that holds the node, that one and the next, in the same block.
fn neighbours(ts: &TsCtx<'_>, id: NodeId) -> Option<[Span; 3]> {
    let inner = ts.semantic.nodes().kind(id).span();
    ts.ancestors(id).find_map(|node| {
        let block = statements(node.kind());
        let own = block
            .iter()
            .position(|statement| statement.span().contains_inclusive(inner))?;
        let at = |i| block.get(i).map_or_else(Span::default, GetSpan::span);
        let before = own.checked_sub(1).map_or_else(Span::default, at);
        Some([before, at(own), at(own + 1)])
    })
}
