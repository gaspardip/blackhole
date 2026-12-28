use super::ava_contexts::{AVA, contexts};
use super::test_context::{
    CHAI, Runner, SINON, callback_body, callback_kind, context_parameter, named_symbol, runner,
};
use super::unreached::unreached;
use super::values::{Invocation, Origin};
use crate::engine::{Family, Findings, Gate, Rule, Run, TsCtx};
use oxc::{
    ast::{
        AstKind,
        ast::{ArrowFunctionBody, Expression, MemberExpression, Statement},
    },
    span::GetSpan,
    syntax::{node::NodeId, symbol::SymbolId},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    rc::Rc,
};
pub(crate) const RULE: Rule = Rule {
    id: "ts/no-assertionless-tests",
    family: Family::Tests,
    gate: Gate::Blocking,
    provenance: "Agents write tests that exercise code without assertions or assert a constant.",
    fix: "Assert the behaviour the test names, on a value the code under test produced, in code the test reaches.",
    run: Run::Ts(check),
};
fn literal(ctx: &TsCtx<'_>, e: &Expression<'_>) -> bool {
    let e = super::values::unwrapped(ctx, e);
    e.is_literal() || matches!(e,Expression::TemplateLiteral(t) if t.expressions.is_empty())
}
// What a name is sure to hold: a later write may not have run, and a copy keeps the value from before it.
fn settled<'a>(ctx: &TsCtx<'a>, expr: &'a Expression<'a>) -> &'a Expression<'a> {
    use super::values::{declaration, initializer, unwrapped};
    let mut value = unwrapped(ctx, expr);
    let mut seen = HashSet::new();
    while let Expression::Identifier(id) = value
        && ctx.take_work(1)
        && seen.insert(id.span)
        && let Some(next) = initializer(ctx, id)
    {
        let next = unwrapped(ctx, next);
        if let Expression::Identifier(source) = next
            && matches!(
                declaration(ctx, source),
                None | Some(AstKind::ImportSpecifier(_) | AstKind::ImportDefaultSpecifier(_))
            )
        {
            break;
        }
        value = next;
    }
    value
}
// Verdicts follow binding aliases only: a field read sees whatever the code under test left there.
fn same<'a>(ctx: &TsCtx<'a>, a: &'a Expression<'a>, b: &'a Expression<'a>) -> bool {
    use super::values::{same_key, same_string_bytes, symbol, unwrapped};
    let (a, b) = (unwrapped(ctx, a), unwrapped(ctx, b));
    match (a, b) {
        (Expression::Identifier(_), Expression::Identifier(_)) => {
            let (a, b) = (settled(ctx, a), settled(ctx, b));
            match (a, b) {
                (Expression::Identifier(x), Expression::Identifier(y)) => {
                    match (symbol(ctx, x), symbol(ctx, y)) {
                        (Some(x), Some(y)) => x == y,
                        (None, None) => same_key(ctx, x.name.as_str(), y.name.as_str()),
                        _ => false,
                    }
                }
                _ => a.span() == b.span(),
            }
        }
        (Expression::StringLiteral(x), Expression::StringLiteral(y)) => {
            same_string_bytes(ctx, x.value.as_bytes(), y.value.as_bytes())
        }
        (Expression::NumericLiteral(x), Expression::NumericLiteral(y)) => {
            x.value.to_bits() == y.value.to_bits()
        }
        (Expression::BigIntLiteral(x), Expression::BigIntLiteral(y)) => {
            same_key(ctx, x.value.as_str(), y.value.as_str())
        }
        (x, y) if literal(ctx, x) && literal(ctx, y) => same_key(
            ctx,
            x.span().source_text(ctx.text),
            y.span().source_text(ctx.text),
        ),
        _ => false,
    }
}
// node:assert's verdicts, shared by AVA's `t.<method>` of the same shape.
fn constant_arg<'a>(ctx: &TsCtx<'a>, call: &super::values::Invocation<'a>) -> bool {
    matches!(call.written(), [Some(arg), ..] if literal(ctx, arg))
}
fn same_args<'a>(ctx: &TsCtx<'a>, call: &super::values::Invocation<'a>) -> bool {
    matches!(call.written(), [Some(a), Some(b), ..] if same(ctx, a, b))
}
// Each can pass on a constant whatever the code under test did; any other may be reading what it did.
const VALUE_MATCHERS: &str = "toAppearAfter toAppearBefore toBe toBeAfter toBeAfterOrEqualTo \
    toBeArray toBeArrayOfSize toBeBefore toBeBeforeOrEqualTo toBeBetween toBeBigInt toBeBoolean \
    toBeCloseTo toBeDate toBeDateString toBeDefined toBeEmpty toBeEmptyObject toBeEven \
    toBeExtensible toBeFalse toBeFalsy toBeFinite toBeFrozen toBeFunction toBeGreaterThan \
    toBeGreaterThanOrEqual toBeHexadecimal toBeInTheDOM toBeInTheDocument toBeInstanceOf \
    toBeInteger toBeLessThan toBeLessThanOrEqual toBeNaN toBeNegative toBeNegativeInfinity \
    toBeNil toBeNull toBeNullable toBeNullish toBeNumber toBeObject toBeOdd toBeOnTheScreen \
    toBeOneOf toBePositive toBePositiveInfinity toBeSealed toBeString toBeSymbol toBeTrue \
    toBeTruthy toBeTypeOf toBeUndefined toBeValidDate toBeVisible toBeWithin toContain \
    toContainAllEntries toContainAllKeys toContainAllValues toContainAnyEntries \
    toContainAnyValues toContainElement toContainEntry toContainEqual toContainKey \
    toContainValue toContainValues toEndWith toEqual toEqualCaseInsensitive \
    toEqualIgnoringWhitespace toHaveBeenCalledAfter toHaveBeenCalledBefore \
    toHaveBeenCalledExactlyOnceWith toHaveBeenCalledOnce toHaveLength toHaveProperty toHaveSize \
    toInclude toIncludeAllMembers toIncludeAllPartialMembers toIncludeAnyMembers \
    toIncludeMultiple toIncludeRepeated toIncludeSameMembers toIncludeSamePartialMembers toMatch \
    toMatchFileSnapshot toMatchInlineSnapshot toMatchObject toMatchSnapshot toPartiallyContain \
    toSatisfyAny toStartWith toStrictEqual toThrow toThrowError toThrowWithMessage a above an \
    approximately below by calledAfter calledBefore closeTo contain contains containSubset eq \
    eql eqls equal equals fail greaterThan greaterThanOrEqual gt gte haveOwnProperty \
    haveOwnPropertyDescriptor include includes instanceOf instanceof key keys least length \
    lengthOf lessThan lessThanOrEqual lt lte match matches matchSnapshot members most nothing \
    oneOf ownProperty ownPropertyDescriptor pass property respondsTo respondTo string \
    within withTest";
// What chai, sinon-chai and chai-as-promised check as soon as the property is read.
const CHECKING_PROPERTIES: &str = "Arguments NaN arguments called calledOnce calledThrice \
    calledTwice calledWithNew callable empty exist exists extensible false finite frozen fulfilled \
    iterable notCalled null numeric ok rejected sealed true undefined";
// What leads on to them. A runner without chai has none but `not`, and throws on the read after one.
const LEADING_WORDS: &str = "also always and at be been but does eventually has have is not of same \
    still that to which with";
// Between `should` and a method also stand the words that change how the method compares.
const COMPARING_WORDS: &str = "a all an any contain contains deep include includes itself length \
    lengthOf nested ordered own";
fn has_chai(module: &str) -> bool {
    module == "vitest" || CHAI.contains(&module)
}
// should.js gives every value a `should` too, but there `a.should.be.true` checks only when called.
fn loads_chai(ctx: &TsCtx<'_>) -> bool {
    *ctx.resolution.loads_chai.get_or_init(|| {
        let mut chai = false;
        for node in ctx.nodes() {
            match super::values::loaded_module(ctx, node.kind()) {
                Some("should") => return false,
                Some(module) => chai |= has_chai(module) || module.starts_with("chai/"),
                None => (),
            }
        }
        chai
    })
}
fn among(words: &str, name: &str) -> bool {
    words.split(' ').any(|known| known == name)
}
// The `a` of `a.should.not`. A runner without chai has no `should`, and throws on the read after it.
pub(super) fn should_subject<'a>(
    ctx: &TsCtx<'a>,
    chain: &'a Expression<'a>,
) -> Option<&'a Expression<'a>> {
    use super::values::{MemberKeys, resolve};
    let mut chain = resolve(ctx, chain);
    let mut seen = HashSet::new();
    while let Some(link) = chain.get_member_expr()
        && seen.insert(chain.span())
    {
        ctx.record_work(1);
        match MemberKeys(ctx).read(link)? {
            "should" => return Some(link.object()),
            word if link.optional()
                || !among(LEADING_WORDS, word) && !among(COMPARING_WORDS, word) =>
            {
                return None;
            }
            _ => chain = resolve(ctx, link.object()),
        }
    }
    None
}
fn should_method<'a>(ctx: &TsCtx<'a>, node: NodeId, callee: &'a Expression<'a>) -> bool {
    let method = super::values::inner(ctx, callee).get_member_expr();
    method.is_some_and(|m| !m.optional() && should_subject(ctx, m.object()).is_some())
        && !object_method(ctx, node, callee)
}
// Methods that every object and function has. None of them checks anything.
const OBJECT_METHODS: &str = "hasOwnProperty isPrototypeOf propertyIsEnumerable toLocaleString \
    toString valueOf";
fn object_method<'a>(ctx: &TsCtx<'a>, node: NodeId, callee: &'a Expression<'a>) -> bool {
    use super::values::{MemberKeys, inner, outer};
    let method = inner(ctx, callee).get_member_expr();
    match method.and_then(|method| MemberKeys(ctx).read(method)) {
        // What `assert.equal.bind(assert)` returns can still be called elsewhere.
        Some("bind") => matches!(outer(ctx, node), Some(AstKind::ExpressionStatement(_))),
        name => name.is_some_and(|name| among(OBJECT_METHODS, name)),
    }
}
// Whether a property that checks when it is read does so on a constant.
fn checking_property<'a>(ctx: &TsCtx<'a>, node: AstKind<'a>) -> Option<bool> {
    use super::values::{MemberKeys, member_object};
    let property = node.as_member_expression_kind()?;
    let name = MemberKeys(ctx).read_kind(property)?;
    if property.optional() || !among(CHECKING_PROPERTIES, name) {
        return None;
    }
    let object = member_object(property);
    if let Some(subject) = should_subject(ctx, object) {
        return loads_chai(ctx).then(|| constant(ctx, subject));
    }
    let mut led = false;
    let expect = expectation(ctx, object, |link| {
        let word = MemberKeys(ctx)
            .read(link)
            .filter(|name| !link.optional() && among(LEADING_WORDS, name));
        led |= word.is_some_and(|name| name != "not");
        word.is_some()
    })?;
    (led || assertion_runner(ctx, &expect).module.is_some_and(has_chai))
        .then(|| expect.arg(0).is_some_and(|subject| constant(ctx, subject)))
}
// The `expect(a)` that a chain such as `expect(a).to.not` starts with.
fn expectation<'a>(
    ctx: &TsCtx<'a>,
    chain: &'a Expression<'a>,
    mut follows: impl FnMut(&'a MemberExpression<'a>) -> bool,
) -> Option<Rc<Invocation<'a>>> {
    use super::values::{MemberKeys, call_expr, inner, invoked, resolve};
    // Jasmine's `expect(a).withContext('why')` is `expect(a)` with a message.
    let explained = |chain| {
        let link = inner(ctx, &call_expr(chain)?.callee).get_member_expr()?;
        (MemberKeys(ctx).read(link)? == "withContext").then_some(link)
    };
    let mut chain = resolve(ctx, chain);
    let mut seen = HashSet::new();
    while let Some(m) = chain.get_member_expr().or_else(|| explained(chain))
        && seen.insert(chain.span())
    {
        ctx.record_work(1);
        if !follows(m) {
            return None;
        }
        chain = resolve(ctx, m.object());
    }
    let expect = invoked(ctx, call_expr(chain)?);
    let builds = matches!(
        assertion_runner(ctx, &expect).short(),
        Some(["expect"] | ["expect", "soft"])
    );
    builds.then_some(expect)
}
fn constant<'a>(ctx: &TsCtx<'a>, subject: &'a Expression<'a>) -> bool {
    literal(ctx, settled(ctx, subject))
}
fn tautology<'a>(
    ctx: &TsCtx<'a>,
    call: &super::values::Invocation<'a>,
    parts: super::test_context::Runner<'a>,
) -> bool {
    use super::values::receiver;
    let first = call.arg(0);
    if parts == ["assert"] {
        return constant_arg(ctx, call);
    }
    if matches!(parts.first(), Some(&("assert" | "should"))) {
        // `sinon.assert.callOrder(a, a, b)` asks about the calls, not about the spies.
        let asks_a_spy = parts.module == Some(SINON) && parts != ["assert", "match"];
        return !asks_a_spy && same_args(ctx, call);
    }
    let Some((object, matcher)) = receiver(ctx, call.callee) else {
        return false;
    };
    if !VALUE_MATCHERS.split(' ').any(|name| name == matcher) {
        return false;
    }
    let subject = match expectation(ctx, object, |_| true) {
        Some(expect) => expect.arg(0),
        None => should_subject(ctx, object),
    };
    let Some(subject) = subject else {
        return false;
    };
    constant(ctx, subject)
        && call.unreadable_args.is_none()
        && ctx
            .counted(call.args.iter())
            .all(|arg| arg.is_some_and(|value| literal(ctx, settled(ctx, value))))
        || first.is_some_and(|arg| same(ctx, subject, arg))
}
fn assertion_runner<'a>(ctx: &TsCtx<'a>, call: &Invocation<'a>) -> Runner<'a> {
    let named = runner(ctx, call);
    // `cy` of `cy.assertTotal(3)` is a global that no runner provides.
    let provided = |name: &&str| {
        named.module.is_some()
            || named.test_or_suite()
            || name.starts_with("expect")
            || name.starts_with("assert")
    };
    if named.first().is_some_and(provided) {
        return named;
    }
    contexts(ctx).asserting(ctx, call).unwrap_or_default()
}
type Finding = (usize, Option<&'static str>);
const PRESUMED_TITLE: &str = "cannot read the first argument, so the function after it counts as the test; if the first is a macro, put a title before it";
const UNPLANNED_PASS: &str =
    "`t.pass()` proves nothing unless `t.plan(n)` counts it; assert on what the code produced";
const AVA_ASSERTIONS: &[&str] = &[
    "fail",
    "assert",
    "truthy",
    "falsy",
    "true",
    "false",
    "is",
    "not",
    "deepEqual",
    "notDeepEqual",
    "like",
    "throws",
    "throwsAsync",
    "notThrows",
    "notThrowsAsync",
    "regex",
    "notRegex",
    "snapshot",
];

// AVA hands each test its assertions as the callback's first parameter (`t.is(...)`).
fn context_call<'a>(ctx: &TsCtx<'a>, callee: &'a Expression<'a>) -> Option<(SymbolId, &'a str)> {
    let (owner, key) = super::values::receiver(ctx, callee)?;
    let id = match key {
        "plan" | "pass" => context_parameter(ctx, owner, |r, index| {
            index == 0 && r.is_ava() && r.test_not_hook()
        }),
        _ if AVA_ASSERTIONS.contains(&key) => named_symbol(ctx, owner),
        _ => None,
    }
    .filter(|&id| contexts(ctx).holds(id, AVA))?;
    Some((id, key))
}

// One link of a chain can check something, so a chain of two may hold two assertions.
fn member_check<'a>(ctx: &TsCtx<'a>, callee: &'a Expression<'a>) -> Option<u32> {
    let member = super::values::inner(ctx, callee).get_member_expr()?;
    let key = super::values::MemberKeys(ctx).read(member)?;
    (named_as_check(key) || (key == "expect" && made_by_supertest(ctx, member.object())))
        .then(|| member.object().span().end)
}

// `cart.assertTotal(3)`, but not `expect.assertions(1)`.
fn named_as_check(key: &str) -> bool {
    let rest = key.strip_prefix("assert").or(key.strip_prefix("expect"));
    rest.is_some_and(|rest| rest.starts_with(|next: char| !next.is_lowercase()))
}

fn made_by_supertest<'a>(ctx: &TsCtx<'a>, mut expr: &'a Expression<'a>) -> bool {
    use super::values::{Origin, call_expr, invoked, origin_path, resolve};
    let mut known = ctx.resolution.supertest_made.borrow_mut();
    let mut steps = Vec::new();
    let made = loop {
        expr = resolve(ctx, expr);
        ctx.record_work(1);
        // A step met again before its answer is known goes in a circle.
        if let Some(&made) = known.get(&expr.span()) {
            break made;
        }
        known.insert(expr.span(), false);
        steps.push(expr.span());
        let maker = if let Some(member) = expr.get_member_expr() {
            Some(member.object())
        } else if let Some((origin, path)) = origin_path(ctx, expr) {
            break origin != Origin::Global && path.first() == Some(&"supertest");
        } else {
            call_expr(expr).and_then(|call| {
                let callee = invoked(ctx, call).callee;
                callback_kind(ctx, callee).map_or(Some(callee), returned)
            })
        };
        let Some(maker) = maker else {
            break false;
        };
        expr = maker;
    };
    if made {
        known.extend(ctx.counted(steps.into_iter()).map(|step| (step, true)));
    }
    made
}

fn returned(function: AstKind<'_>) -> Option<&Expression<'_>> {
    let body = match function {
        AstKind::Function(f) => f.body.as_deref()?,
        AstKind::ArrowFunctionExpression(f) => match &f.body {
            ArrowFunctionBody::FunctionBody(body) => body,
            value => return value.as_expression(),
        },
        _ => return None,
    };
    match body.statements.last()? {
        Statement::ReturnStatement(end) => end.argument.as_ref(),
        _ => None,
    }
}

type Assertions = BTreeMap<u32, (NodeId, Option<Finding>)>;

#[derive(Default)]
struct Plans {
    planned: HashSet<SymbolId>,
    passes: Vec<(u32, SymbolId)>,
}

impl Plans {
    // `t.plan(n)` makes AVA count the assertions run, so reaching a counted `t.pass()` is checked.
    fn settle(self, assertions: &mut Assertions) {
        for (start, id) in self.passes {
            if self.planned.contains(&id)
                && let Some((_, finding)) = assertions.get_mut(&start)
            {
                *finding = None;
            }
        }
    }
}

// An assertion outside any runner: `expectX(...)`, `h.assertX(...)`, a supertest request's or AVA's.
fn record_assertion<'a>(
    ctx: &TsCtx<'a>,
    (id, callee, call, start): (
        NodeId,
        &'a Expression<'a>,
        &super::values::Invocation<'a>,
        u32,
    ),
    position: impl FnOnce() -> usize,
    assertions: &mut Assertions,
    plans: &mut Plans,
) {
    // AVA binds `plan` to its test, so `const plan = t.plan; plan(1)` plans too.
    if let Some((id, "plan")) = context_call(ctx, super::values::binding_value(ctx, callee)) {
        plans.planned.insert(id);
    }
    if callee.get_identifier_reference().is_some_and(|id| {
        let name = id.name.as_str();
        (name.starts_with("expect") && name != "expect")
            || (name.starts_with("assert") && name != "assert")
    }) {
        assertions.entry(start).or_insert((id, None));
        return;
    }
    if let Some(at) = member_check(ctx, callee) {
        assertions.insert(at, (id, None));
        return;
    }
    match context_call(ctx, callee) {
        Some((_, "plan")) | None => {}
        Some((context, "pass")) => {
            plans.passes.push((start, context));
            assertions.insert(start, (id, Some((position(), Some(UNPLANNED_PASS)))));
        }
        Some((_, key)) => {
            let constant = match key {
                "assert" | "truthy" | "falsy" | "true" | "false" => constant_arg(ctx, call),
                "is" | "not" | "deepEqual" | "notDeepEqual" | "like" => same_args(ctx, call),
                _ => false,
            };
            assertions.insert(start, (id, constant.then(|| (position(), None))));
        }
    }
}

pub(super) struct Inventory {
    pub(super) cases: Vec<NodeId>,
    assertions: Assertions,
    helpers: BTreeMap<u32, oxc::span::Span>,
    unseen: BTreeSet<u32>,
    tests: Vec<(Option<Finding>, Option<oxc::span::Span>)>,
}

impl Inventory {
    pub(super) fn assertions(&self) -> Vec<NodeId> {
        self.assertions.values().map(|&(id, _)| id).collect()
    }
}

fn count(assertions: &mut Assertions, start: u32, node: NodeId, constant: Option<usize>) {
    let (_, finding) = assertions.entry(start).or_insert((node, None));
    *finding = constant.map(|at| (at, None)).or(*finding);
}
// What `expect` offers besides checking: setting it up, describing a value and naming a subject.
const PREPARING_WORDS: &str = "addEqualityTesters addSnapshotSerializer any anything \
    arrayContaining arrayOf assertions closeTo configure element extend getState hasAssertions \
    objectContaining schemaMatching setState stringContaining stringMatching";
fn checks_nothing<'a>(ctx: &TsCtx<'a>, callee: &'a Expression<'a>, parts: Runner<'a>) -> bool {
    match parts.short() {
        _ if parts.last == Some("withContext") => true,
        // `sinon.assert.expose(target)`, `sinon.assert.pass(name)`
        Some(["assert", "expose" | "pass"]) => true,
        // Chai's `expect(a).closeTo(1, 0.1)` checks, the description `expect.closeTo(1)` does not.
        Some(["expect", name] | ["expect", "not", name]) => {
            among(PREPARING_WORDS, name)
                && super::values::receiver(ctx, callee)
                    .is_none_or(|(chain, _)| expectation(ctx, chain, |_| true).is_none())
        }
        _ => false,
    }
}

// The body that `adds()` or the subtest `t.test('adds', adds)` runs, and whether only another file
// shows it. node:test's own `test`, unlike a global one, takes options or a body first.
fn started<'a>(ctx: &TsCtx<'a>, call: &Invocation<'a>) -> (Option<oxc::span::Span>, bool) {
    let subtest = contexts(ctx)
        .subtest(ctx, call)
        .and_then(|_| Runner::from_path(ctx, Origin::Module, &["node:test", "test"]));
    let Some(subtest) = subtest else {
        let called = callback_kind(ctx, call.callee).and_then(callback_body);
        return (called, contexts(ctx).hands_one_to_importers(ctx, call));
    };
    let body = call.test_body(ctx, subtest);
    (body, body.is_none() && !call.bodyless(ctx, subtest))
}

// The functions of this file that a call is handed, `load().then(check)`.
fn handed<'a>(
    ctx: &TsCtx<'a>,
    call: &Invocation<'a>,
) -> impl Iterator<Item = (u32, oxc::span::Span)> {
    let functions = ctx.counted(call.args.iter().flatten());
    functions.filter_map(|&arg| Some((arg.span().start, callback_body(callback_kind(ctx, arg)?)?)))
}

pub(super) fn inventory(ctx: &TsCtx<'_>) -> Inventory {
    let mut cases = Vec::new();
    let mut assertions = Assertions::new();
    let mut helpers = BTreeMap::new();
    let mut unseen = BTreeSet::new();
    let mut tests = Vec::new();
    let mut plans = Plans::default();
    let unreached = unreached(ctx);
    for n in ctx.nodes() {
        let Some(c) = super::values::site(ctx, n.kind()) else {
            if !unreached[n.id().index()]
                && let Some(constant) = checking_property(ctx, n.kind())
            {
                let at = n.kind().span().start;
                count(&mut assertions, at, n.id(), constant.then_some(at as usize));
            }
            continue;
        };
        let inv = c.call;
        let position = || match n.kind() {
            AstKind::CallExpression(call) => super::values::call_position(ctx, call),
            _ => c.span.start as usize,
        };
        let parts = assertion_runner(ctx, &inv);
        let runs = !unreached[n.id().index()];
        // A test that never runs is still reported, as one that asserts nothing.
        if !runs && !parts.test_not_hook() {
            continue;
        }
        if should_method(ctx, n.id(), c.callee) {
            let constant = tautology(ctx, &inv, Runner::default()).then(position);
            count(&mut assertions, c.span.start, n.id(), constant);
            continue;
        }
        helpers.extend(handed(ctx, &inv).filter(|_| runs));
        if parts.is_empty() {
            let (body, elsewhere) = started(ctx, &inv);
            helpers.extend(body.map(|body| (c.span.start, body)));
            if elsewhere {
                unseen.insert(c.span.start);
            }
            record_assertion(
                ctx,
                (n.id(), c.callee, &inv, c.span.start),
                position,
                &mut assertions,
                &mut plans,
            );
        }
        let Some(&base) = parts.first() else {
            continue;
        };
        // `should.exist(a)`, on what `chai.should()` returns.
        let should = base == "should" && parts != ["should"] && parts.module.is_some();
        if base.starts_with("expect") || base.starts_with("assert") || should {
            if checks_nothing(ctx, c.callee, parts) || object_method(ctx, n.id(), c.callee) {
                continue;
            }
            if matches!(
                parts.short(),
                Some(["expect"] | ["expect", "soft" | "poll"])
            ) {
                if parts == ["expect"]
                    && inv
                        .arg(0)
                        .is_some_and(|value| literal(ctx, super::values::resolve(ctx, value)))
                    && super::values::outer(ctx, n.id())
                        .and_then(|kind| kind.as_member_expression_kind())
                        .is_none()
                {
                    count(&mut assertions, c.span.start, n.id(), Some(position()));
                }
                continue;
            }
            let constant = tautology(ctx, &inv, parts).then(position);
            count(&mut assertions, c.span.start, n.id(), constant);
        }
        if !parts.test_not_hook() || parts.todo {
            continue;
        }
        let skip = super::no_skipped_tests::skip_option(ctx, &inv, parts);
        if skip.is_some_and(|(_, on, _)| on == Some("todo")) {
            continue;
        }
        let case = parts.case(inv.callee);
        let body = inv.test_body(ctx, parts);
        let bodyless = case && body.is_none() && inv.bodyless(ctx, parts);
        // A macro's body is judged where it is declared, and each registration is the case.
        if case && runs && !bodyless && !parts.ava_macro() {
            cases.push(n.id());
        }
        // A suite or a step needs no assertion of its own, but a constant one inside it is reported.
        // A skip without a body is reported as a skip.
        if body.is_some() || bodyless && !parts.skipped && skip.is_none() {
            let note = inv.presumes_title(ctx, parts).then_some(PRESUMED_TITLE);
            tests.push((case.then(|| (position(), note)), body.filter(|_| runs)));
        }
    }
    plans.settle(&mut assertions);
    Inventory {
        cases,
        assertions,
        helpers,
        unseen,
        tests,
    }
}

fn check(ctx: &TsCtx<'_>, findings: &mut Findings) {
    if super::test_context::type_test(ctx.path) {
        return;
    }
    let Inventory {
        tests,
        assertions,
        helpers,
        unseen,
        ..
    } = inventory(ctx);
    report_assertions(ctx, tests, &assertions, &helpers, &unseen, findings);
}

fn report_assertions(
    ctx: &TsCtx<'_>,
    tests: Vec<(Option<Finding>, Option<oxc::span::Span>)>,
    assertions: &Assertions,
    helpers: &BTreeMap<u32, oxc::span::Span>,
    unseen: &BTreeSet<u32>,
    findings: &mut Findings,
) {
    let mut at = BTreeSet::new();
    for (case, body) in tests {
        let mut pending = Vec::from_iter(body);
        let mut seen = std::collections::HashSet::new();
        let mut asserted = false;
        while let Some(body) = pending.pop() {
            ctx.record_work(1);
            if !seen.insert(body) {
                continue;
            }
            let mut scope = assertions.range(body.start..body.end).peekable();
            asserted |= scope.peek().is_some();
            asserted |= unseen.range(body.start..body.end).next().is_some();
            at.extend(scope.filter_map(|(_, &(_, finding))| {
                ctx.record_work(1);
                finding
            }));
            pending.extend(helpers.range(body.start..body.end).map(|(_, &helper)| {
                ctx.record_work(1);
                helper
            }));
        }
        if let Some(finding) = case
            && !asserted
        {
            at.insert(finding);
        }
    }
    for (pos, note) in at {
        findings.report(pos, note);
    }
}
