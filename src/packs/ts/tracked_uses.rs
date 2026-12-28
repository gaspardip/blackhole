use super::{MemberKeys, Origin, origin_path, resolve, unwrapped};
use crate::engine::{Findings, TsCtx};
use crate::packs::ts::{
    ava_contexts::contexts,
    double_mutations::{banned_mock_method, in_jest_names, node_mock, replacement_method},
    no_fixed_sleep::{self, SleepApi, sleep_api},
    no_flake_masking,
    test_context::{CHAI, Runner, SINON, TSPL, test_file},
};
use oxc::ast::{
    AstKind, MemberExpressionKind,
    ast::{
        AssignmentOperator, BindingPattern, ComputedMemberExpression, Expression, MemberExpression,
        UnaryOperator,
    },
};
use oxc::span::{GetSpan, Span};
use oxc::syntax::{node::NodeId, symbol::SymbolId};
use std::collections::HashSet;

fn normalized_prefix<'a>(ctx: &TsCtx<'a>, callee: &'a Expression<'a>) -> usize {
    let callee = resolve(ctx, callee);
    if let Some((Origin::Global, path)) = origin_path(ctx, callee) {
        match path.as_slice() {
            ["Reflect", "apply"] => return 3,
            ["Function", "prototype", "call", "call"] => return 2,
            _ => {}
        }
    }
    let Some(member) = callee.get_member_expr() else {
        return 0;
    };
    let method = member.object();
    if origin_path(ctx, method).is_none()
        && !super::super::strict_msw::tracked(ctx, method)
        && !super::receiver(ctx, method)
            .is_some_and(|(owner, _)| contexts(ctx).mocks_through(ctx, owner))
    {
        return 0;
    }
    match MemberKeys(ctx).read(member) {
        Some("bind" | "call") => 1,
        Some("apply") => 2,
        _ => 0,
    }
}

fn mock_value(origin: Origin, path: &[&str]) -> bool {
    if node_mock(path) {
        return true;
    }
    let ((Origin::Global, names) | (_, ["vitest" | "@jest/globals" | "bun:test", names @ ..])) =
        (origin, in_jest_names(path))
    else {
        return false;
    };
    matches!(names, ["vi" | "vitest" | "jest", method] if banned_mock_method(method))
        || matches!(
            names,
            ["vi" | "vitest" | "jest"]
                | [
                    "vi" | "vitest" | "jest",
                    "mock" | "doMock" | "mockObject" | "fn"
                ]
        )
}

pub(super) struct Escape {
    rule: &'static str,
    start: usize,
    message: String,
}

impl Escape {
    fn new(ctx: &TsCtx<'_>, rule: &'static str, span: Span) -> Self {
        Self::described(ctx, rule, span, |name| {
            format!("cannot read how `{name}` is used here; call it by name")
        })
    }

    fn described(
        ctx: &TsCtx<'_>,
        rule: &'static str,
        span: Span,
        message: impl FnOnce(&str) -> String,
    ) -> Self {
        let name = span.source_text(ctx.text);
        ctx.record_string_work(name.len());
        Self {
            rule,
            start: span.start as usize,
            message: message(name),
        }
    }
}

fn owner<'a>(ctx: &TsCtx<'a>, value: &'a Expression<'a>) -> Option<&'static str> {
    if super::super::strict_msw::tracked(ctx, value) {
        return Some("ts/strict-msw");
    }
    if super::receiver(ctx, value).is_some_and(|(owner, key)| replacement_method(ctx, owner, key))
        || contexts(ctx).mocks_through(ctx, value)
    {
        return Some("ts/no-test-doubles");
    }
    if let Expression::ThisExpression(t) = super::resolve(ctx, value)
        && super::super::test_context::enclosing_runners(ctx, t.node_id.get())
            .next()
            .is_some_and(super::super::test_context::callback_owner)
    {
        return Some("ts/no-skipped-tests");
    }
    let (origin, path) = origin_path(ctx, value)?;
    if mock_value(origin, &path) {
        return Some("ts/no-test-doubles");
    }
    if origin != Origin::Global && sleep_api(origin, &path) == Some(SleepApi::PromisedTimeout) {
        return Some(no_fixed_sleep::RULE.id);
    }
    let runner = Runner::from_path(ctx, origin, &path)?;
    let names = runner.short();
    let single_name = matches!(names, Some([_]));
    // `Mocha` is also the class that a script starts test files with.
    let whole_module = runner.is_empty()
        && runner.module.is_some_and(|name| {
            ![SINON, TSPL].contains(&name)
                && !CHAI.contains(&name)
                && (name != "mocha" || test_file(ctx))
        });
    if whole_module
        || (runner.test_or_suite() && (runner.skipped || single_name))
        || (single_name && runner.legacy_skip())
    {
        return Some("ts/no-skipped-tests");
    }
    if no_flake_masking::api(&runner).is_some() {
        return Some(no_flake_masking::RULE.id);
    }
    sleep_api(Origin::Global, names?).map(|_| no_fixed_sleep::RULE.id)
}

fn inspect_value<'a>(ctx: &TsCtx<'a>, value: &'a Expression<'a>, escapes: &mut Vec<Escape>) {
    let mut pending = vec![value];
    let mut seen = HashSet::new();
    while let Some(value) = pending.pop() {
        let value = unwrapped(ctx, value);
        let resolved = resolve(ctx, value);
        if let Expression::ConditionalExpression(branch) = resolved {
            if seen.insert(branch.span) {
                pending.extend([&branch.alternate, &branch.consequent]);
            }
            continue;
        }
        let mut rules = Vec::new();
        if let Some(rule) = owner(ctx, value) {
            rules.push(rule);
        } else if let Expression::Identifier(_) = resolved {
            super::any_value(ctx, value, |candidate| {
                if let Some(rule) = owner(ctx, candidate)
                    && !rules.contains(&rule)
                {
                    rules.push(rule);
                }
                false
            });
        }
        for rule in rules {
            let span = value
                .get_member_expr()
                .map_or_else(|| value.span(), |m| super::member_span(ctx, m));
            escapes.push(Escape::new(ctx, rule, span));
        }
    }
}

// A statement putting back a timer saved from the same global path (`globalThis.setTimeout = originalSetTimeout`) hides no call to it.
// Read syntactically, through one fixed alias of a global path at most: resolving other aliases or
// computed keys would let a different place pass as the same one.
fn restored<'a>(
    ctx: &TsCtx<'a>,
    assignment: NodeId,
    target: &'a MemberExpression<'a>,
    value: &'a Expression<'a>,
) -> bool {
    let Expression::Identifier(saved) = super::inner(ctx, value) else {
        return false;
    };
    // `with` can shadow the receiver at the restore.
    if super::has_with(ctx) {
        return false;
    }
    let (
        Some(AstKind::ExpressionStatement(_)),
        Some(AstKind::VariableDeclarator(declarator)),
        Some(symbol),
        Some(mut place),
        Some(key),
    ) = (
        super::outer(ctx, assignment),
        super::declaration(ctx, saved),
        super::symbol(ctx, saved),
        global_place(ctx, target.object()),
        target
            .static_property_name()
            .and_then(oxc::str::JSStr::as_str),
    )
    else {
        return false;
    };
    let Some(init) = declarator
        .init
        .as_ref()
        .filter(|_| !global_property(ctx, symbol))
    else {
        return false;
    };
    place.push(key);
    let from = match &declarator.id {
        BindingPattern::BindingIdentifier(_) => global_place(ctx, init),
        // `const { setTimeout: saved } = globalThis`
        BindingPattern::ObjectPattern(pattern) => {
            pattern
                .properties
                .iter()
                .find_map(|p| match (&p.value, p.key.static_name()) {
                    (
                        BindingPattern::BindingIdentifier(b),
                        Some(oxc::ast::StaticPropertyName::Borrowed(name)),
                    ) if !p.computed && b.symbol_id.get() == Some(symbol) => {
                        let mut from = global_place(ctx, init)?;
                        from.push(name.as_str()?);
                        Some(from)
                    }
                    _ => None,
                })
        }
        _ => None,
    };
    let roots = place
        .iter()
        .take_while(|part| super::global_object(part))
        .count();
    from.as_ref() == Some(&place) && sleep_api(Origin::Global, &place[roots..]).is_some()
}

// A top-level `var` in a classic script is a property of the global object, so writing that property repoints it.
fn global_property(ctx: &TsCtx<'_>, symbol: SymbolId) -> bool {
    let scoping = ctx.semantic.scoping();
    ctx.program.source_type.is_script()
        && scoping.symbol_scope_id(symbol) == scoping.root_scope_id()
        && scoping
            .symbol_flags(symbol)
            .is_function_scoped_declaration()
}

// The static member path from an unshadowed global, or from a fixed alias of a global object name.
fn global_place<'a>(ctx: &TsCtx<'a>, mut expr: &'a Expression<'a>) -> Option<Vec<&'a str>> {
    let mut place = Vec::new();
    loop {
        expr = super::inner(ctx, expr);
        if let Expression::Identifier(id) = expr {
            place.push(if ctx.semantic.is_reference_to_global_variable(id) {
                id.name.as_str()
            } else {
                alias_of(ctx, id)?
            });
            place.reverse();
            return Some(place);
        }
        let member = expr.as_member_expression()?;
        place.push(member.static_property_name()?.as_str()?);
        expr = member.object();
    }
}

// The global object name a never-reassigned binding initialized straight from it stands for
// (`const root = globalThis`). Only those names, since the file-wide check watches every rebind of them.
fn alias_of<'a>(ctx: &TsCtx<'a>, id: &oxc::ast::ast::IdentifierReference<'_>) -> Option<&'a str> {
    let Some(AstKind::VariableDeclarator(alias)) = super::declaration(ctx, id) else {
        return None;
    };
    match (&alias.id, super::inner(ctx, alias.init.as_ref()?)) {
        (BindingPattern::BindingIdentifier(b), Expression::Identifier(root))
            if !global_property(ctx, b.symbol_id.get()?)
                && super::global_object(root.name.as_str())
                && ctx.semantic.is_reference_to_global_variable(root) =>
        {
            Some(root.name.as_str())
        }
        _ => None,
    }
}

// The callee of a call that defines a timer place on the global object.
fn defined_timer<'a>(ctx: &TsCtx<'a>, node: AstKind<'a>) -> Option<Span> {
    let (callee, target) = super::site_target(ctx, node)?;
    let many = match target.global_path()? {
        ["Object" | "Reflect", "defineProperty"] => false,
        ["Object", "defineProperties"] => true,
        _ => return None,
    };
    let call = target.expand(ctx, false);
    let object = call.arg(0)?;
    let key_or_descriptors = call.arg(1)?;
    // A key that resolves to a literal other than a string names no timer.
    let reaches = |key: Option<&str>, expr: Option<&'a Expression<'a>>| {
        (key.is_some() || !expr.is_some_and(|e| resolve(ctx, e).is_literal()))
            && no_fixed_sleep::may_reach_global_sleep(ctx, object, key)
    };
    let defines = if many {
        super::any_property(ctx, key_or_descriptors, |p| {
            reaches(super::key(ctx, &p.key), p.key.as_expression())
        })
    } else {
        reaches(
            super::literal(ctx, key_or_descriptors),
            Some(key_or_descriptors),
        )
    };
    defines.then(|| callee.span())
}

fn unreadable_global_key<'a>(ctx: &TsCtx<'a>, member: &'a ComputedMemberExpression<'a>) -> bool {
    MemberKeys(ctx)
        .read_kind(MemberExpressionKind::Computed(member))
        .is_none()
        && !resolve(ctx, &member.expression).is_literal()
        && no_fixed_sleep::may_reach_global_sleep(ctx, &member.object, None)
}

// Timer places on the global object that a test reaches in ways the sleep rule cannot follow.
fn hidden_timers(ctx: &TsCtx<'_>) -> Vec<Escape> {
    if !super::super::test_context::test_file(ctx) {
        return Vec::new();
    }
    let rule = no_fixed_sleep::RULE.id;
    ctx.nodes()
        .filter_map(|node| match node.kind() {
            kind @ AstKind::CallExpression(_) => defined_timer(ctx, kind).map(|span| {
                Escape::described(ctx, rule, span, |name| {
                    format!("`{name}` may redefine a global timer here, which hides later sleeps; leave the timers as they are")
                })
            }),
            AstKind::ComputedMemberExpression(m) if unreadable_global_key(ctx, m) => {
                Some(Escape::new(ctx, rule, m.span))
            }
            _ => None,
        })
        .collect()
}

// A restore only reaches the built-in global object when no use of its names can point them elsewhere.
fn may_rebind_global_object(ctx: &TsCtx<'_>) -> bool {
    ctx.nodes().any(|node| {
        let AstKind::IdentifierReference(id) = node.kind() else {
            return false;
        };
        let named = (super::global_object(id.name.as_str())
            && ctx.semantic.is_reference_to_global_variable(id))
            || alias_of(ctx, id).is_some();
        if !named {
            return false;
        }
        let other = |key: &str| super::global_object(key) || matches!(key, "valueOf" | "__defineGetter__" | "__defineSetter__");
        match super::outer(ctx, node.id()) {
            Some(AstKind::UnaryExpression(u)) if u.operator == UnaryOperator::Typeof => false,
            Some(AstKind::TSTypeQuery(_) | AstKind::TSQualifiedName(_)) => false,
            Some(kind) if let Some(member) = kind.as_member_expression_kind() => {
                !matches!(super::member_object(member).get_inner_expression(), Expression::Identifier(object) if object.span == id.span)
                    || match member {
                        // Only a literal or a const binding of one, since a property key can be reassigned.
                        MemberExpressionKind::Computed(m) => super::member_values::selector_key(ctx, &m.expression),
                        m => m.static_property_name(),
                    }
                    .and_then(oxc::str::JSStr::as_str)
                    .is_none_or(other)
            }
            Some(AstKind::VariableDeclarator(d)) => match &d.id {
                // `const { setTimeout } = globalThis` reads named properties.
                BindingPattern::ObjectPattern(p) => {
                    p.rest.is_some()
                        || !p.properties.iter().all(|p| {
                            !p.computed && super::static_name(ctx, &p.key).is_some_and(|key| key.as_js_str().as_str().is_some_and(|key| !other(key)))
                        })
                }
                // `const root = globalThis` is checked through its own uses when it stays a fixed alias.
                BindingPattern::BindingIdentifier(b) => b.symbol_id.get().is_none_or(|symbol| {
                    global_property(ctx, symbol)
                        || !ctx.counted(ctx.semantic.scoping().get_resolved_references(symbol)).all(|r| {
                        matches!(ctx.semantic.nodes().kind(r.node_id()), AstKind::IdentifierReference(r) if alias_of(ctx, r).is_some())
                    })
                }),
                _ => true,
            },
            _ => true,
        }
    })
}

// `test[key] = value` reads no member of `test`; `test[key] ??= value` does.
fn only_written(ctx: &TsCtx<'_>, member: NodeId, span: Span) -> bool {
    matches!(
        super::outer(ctx, member),
        Some(AstKind::AssignmentExpression(a))
            if a.operator == AssignmentOperator::Assign && a.left.span() == span
    )
}

fn escapes(ctx: &TsCtx<'_>) -> Vec<Escape> {
    let mut targets = HashSet::new();
    for node in ctx.nodes() {
        if let Some(site) = super::site(ctx, node.kind()) {
            targets.extend(ctx.counted(site.call.intrinsic_targets.iter().copied()));
        }
    }
    let mut escapes = hidden_timers(ctx);
    let rebound = std::cell::OnceCell::new();
    let rebound = || *rebound.get_or_init(|| may_rebind_global_object(ctx));
    let mut inspect = |value| inspect_value(ctx, value, &mut escapes);
    let mut fields = Vec::new();
    let mut projections = HashSet::new();
    for node in ctx.nodes() {
        if let Some(m) = node.kind().as_member_expression_kind()
            && let Some(prop) = MemberKeys(ctx)
                .read_kind(m)
                .and_then(|k| super::projection(ctx, super::member_object(m), k))
        {
            projections.insert(prop.span);
        }
        match node.kind() {
            AstKind::CallExpression(call) if super::merged(ctx, call).is_none() => {
                for arg in call
                    .arguments
                    .iter()
                    .skip(normalized_prefix(ctx, &call.callee))
                    .filter_map(|a| a.as_expression())
                {
                    if !targets.contains(&arg.span()) {
                        inspect(arg);
                    }
                }
            }
            AstKind::ArrayExpression(array) => {
                for element in array.elements.iter().filter_map(|el| el.as_expression()) {
                    inspect(element);
                }
            }
            AstKind::NewExpression(new) => {
                for arg in new.arguments.iter().filter_map(|a| a.as_expression()) {
                    inspect(arg);
                }
            }
            AstKind::ReturnStatement(ret) => {
                if let Some(arg) = &ret.argument {
                    inspect(arg);
                }
            }
            AstKind::ArrowFunctionExpression(f) => {
                if let Some(body) = f.body.as_expression() {
                    inspect(body);
                }
            }
            AstKind::PropertyDefinition(p) => {
                if let Some(v) = &p.value {
                    inspect(v);
                }
            }
            AstKind::FormalParameter(p) => {
                if let Some(v) = &p.initializer {
                    inspect(v);
                }
            }
            AstKind::AssignmentExpression(a)
                if a.left.as_member_expression().is_some_and(|target| {
                    a.operator != AssignmentOperator::Assign
                        || !restored(ctx, node.id(), target, &a.right)
                        || rebound()
                }) =>
            {
                inspect(&a.right);
            }
            AstKind::ObjectProperty(p) => fields.push(p),
            AstKind::SpreadElement(s) => inspect(&s.argument),
            AstKind::ComputedMemberExpression(m)
                if super::literal(ctx, &m.expression).is_none()
                    && !only_written(ctx, node.id(), m.span) =>
            {
                inspect(&m.object);
            }
            _ => {}
        }
    }
    for prop in fields {
        if !projections.contains(&prop.span) {
            inspect(&prop.value);
        }
    }
    escapes
}

pub(in crate::packs::ts) fn report(ctx: &TsCtx<'_>, rule: &str, findings: &mut Findings) {
    for usage in ctx.counted(ctx.resolution.escapes.get_or_init(|| escapes(ctx)).iter()) {
        if usage.rule == rule {
            ctx.record_string_work(usage.message.len());
            findings.report(usage.start, Some(&usage.message));
        }
    }
}
