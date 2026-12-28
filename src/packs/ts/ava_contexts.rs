use super::local_alias::is_exported;
use super::test_context::{
    Runner, callback_kind, callback_owner, named_symbol, parameters, runner,
};
use super::unreached::unreached;
use super::values::{
    Invocation, Origin, call_expr, enclosing_call, enclosing_functions, invoked, is_written, key,
    outer, parameter_index, receiver, resolve, site, symbol, type_reference,
};
use crate::engine::TsCtx;
use oxc::{
    ast::{
        AstKind,
        ast::{BindingIdentifier, BindingPattern, Expression, FormalParameter},
    },
    semantic::AstNode,
    span::GetSpan,
    syntax::{node::NodeId, reference::Reference, symbol::SymbolId},
};
use std::{
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    hash::Hash,
    iter,
    rc::Rc,
};

// What a runner hands a test, as the import path that names the same thing.
type Held = &'static [&'static str];
pub(super) const AVA: Held = &["ava"];
pub(super) const VITEST: Held = &["vitest"];
pub(super) const NODE: Held = &["node:test"];
pub(super) const PLAYWRIGHT: Held = &["@playwright/test"];
const ASSERTING: [(Held, &str, Held); 2] = [
    (VITEST, "expect", &["vitest", "expect"]),
    (NODE, "assert", &["node:test", "assert"]),
];
const SKIPPING: [(Held, &str, Held); 6] = [
    (VITEST, "skip", &["vitest", "skip"]),
    (NODE, "skip", &["node:test", "skip"]),
    (NODE, "todo", &["node:test", "todo"]),
    (PLAYWRIGHT, "skip", &["@playwright/test", "skip"]),
    (PLAYWRIGHT, "fixme", &["@playwright/test", "fixme"]),
    (PLAYWRIGHT, "fail", &["@playwright/test", "fail"]),
];
const MOCKING: [(Held, &str, Held); 1] = [(NODE, "mock", &["node:test", "mock"])];

// A name in this file that holds it.
pub(super) type Holder = (SymbolId, Held);
// Code that skips each test that runs it, or only a test that hands the holder its context.
pub(super) type Skip = (NodeId, Option<Holder>);
type Seeds<'a> = Vec<(Held, Handover<'a>)>;
type Receivers<'a> = HashMap<SymbolId, Vec<Handover<'a>>>;
// Per function, or the file, what its code leads to.
type Entered = HashMap<NodeId, Vec<(NodeId, Entry)>>;
type LocalCalls<'a> = HashMap<SymbolId, Option<Vec<Rc<Invocation<'a>>>>>;

struct Handover<'a> {
    call: NodeId,
    receiver: &'a FormalParameter<'a>,
    registers: bool,
}

// How often a function runs because of the code that leads to it.
#[derive(Clone, Copy, PartialEq)]
enum Entry {
    // Once per run of that code, on top of its other runs: a call of it, or a registration.
    Again,
    // Once per run of that code, though perhaps for the same reason as at another place.
    Alike,
    // The file does not show: a method, or a function that is returned or kept.
    Once,
    // Never, as far as the file shows: a function that nothing uses.
    Unused,
}

pub(crate) struct Contexts {
    held: HashSet<Holder>,
    // Per holder, and per name the file may have given another value, the calls that hand it over,
    // each with the holder it came from.
    skipping: HashMap<Holder, Vec<Skip>>,
    // Per function, its calls and registrations, each with the context it is registered on.
    runs: HashMap<NodeId, Vec<(NodeId, Option<SymbolId>)>>,
    left_to_importers: HashSet<SymbolId>,
}

impl Contexts {
    pub(super) fn holds(&self, symbol: SymbolId, held: Held) -> bool {
        self.held.contains(&(symbol, held))
    }

    // `t.assert.equal(...)` and `({expect}) => expect(...).toBe(...)`, read as the imported ones.
    pub(super) fn asserting<'a>(
        &self,
        ctx: &TsCtx<'a>,
        call: &Invocation<'a>,
    ) -> Option<Runner<'a>> {
        let mut keys = Vec::new();
        let mut seen = HashSet::new();
        let mut expr = call.callee;
        let owner = loop {
            expr = resolve(ctx, expr);
            if !seen.insert(expr.span()) {
                return None;
            }
            if let Some((object, key)) = receiver(ctx, expr) {
                keys.push(key);
                expr = object;
            } else if let Some(inner) = call_expr(expr) {
                expr = invoked(ctx, inner).callee;
            } else {
                break symbol(ctx, expr.get_identifier_reference()?)?;
            }
        };
        keys.reverse();
        ASSERTING.into_iter().find_map(|(context, name, member)| {
            let rest = if self.holds(owner, member) {
                &keys[..]
            } else if self.holds(owner, context) {
                keys.strip_prefix(&[name])?
            } else {
                return None;
            };
            Runner::from_path(ctx, Origin::Module, &[member, rest].concat())
        })
    }

    // `t.test(...)`, read as a global test: node:test's reading takes a title from a loop for options.
    pub(super) fn subtest<'a>(&self, ctx: &TsCtx<'a>, call: &Invocation<'a>) -> Option<Runner<'a>> {
        self.on_context(ctx, call).filter(|&name| name == "test")?;
        let mut read = Runner::from_path(ctx, Origin::Global, &["test"])?;
        read.module = Some("node:test");
        Some(read)
    }

    // `t.skip()`, and `skip()` where the context or its `skip` was handed over.
    pub(super) fn skips_through<'a>(
        &self,
        ctx: &TsCtx<'a>,
        callee: &'a Expression<'a>,
    ) -> Option<Holder> {
        self.holder(ctx, callee, &SKIPPING)
    }

    // `t.mock`, and `mock` where the context or its `mock` was handed over.
    pub(super) fn mocks_through<'a>(&self, ctx: &TsCtx<'a>, value: &'a Expression<'a>) -> bool {
        !self.skipping.is_empty() && self.holder(ctx, resolve(ctx, value), &MOCKING).is_some()
    }

    fn holder<'a>(
        &self,
        ctx: &TsCtx<'a>,
        value: &'a Expression<'a>,
        members: &[(Held, &str, Held)],
    ) -> Option<Holder> {
        let (owner, name) = receiver(ctx, value).map_or((value, None), |(o, k)| (o, Some(k)));
        let symbol = named_symbol(ctx, owner)?;
        members
            .iter()
            .filter_map(|&(context, key, member)| match name {
                Some(name) => (name == key).then_some((symbol, context)),
                None => Some((symbol, member)),
            })
            .find(|holder| self.skipping.contains_key(holder))
    }

    // A skip counts where it is written, and once more for each further run this returns.
    pub(super) fn further_runs(
        &self,
        ctx: &TsCtx<'_>,
        mut skips: Vec<Skip>,
        reported: &BTreeSet<usize>,
    ) -> Vec<usize> {
        let span = |id| ctx.semantic.nodes().get_node(id).span();
        let encloses = |function, id| span(function).contains_inclusive(span(id));
        let mut further = Vec::new();
        let mut climbed = HashSet::new();
        while let Some(skip) = skips.pop() {
            let Some((function, receiving, mut runs)) = self.runs_around(ctx, skip, &mut climbed)
            else {
                continue;
            };
            // A callback written inline runs where it stands. A stored or returned one may not.
            if receiving != Some(function) && enclosing_call(ctx, function).is_some() {
                skips.push((function, skip.1.filter(|_| receiving.is_some())));
            }
            // A function that calls itself skips no further test, nor does one called again within
            // the function that received the context.
            runs.retain(|&(call, _)| !encloses(function, call));
            let within = |call| receiving.is_some_and(|receiving| encloses(receiving, call));
            let beyond = runs.iter().filter(|&&(call, _)| !within(call));
            let beyond = beyond.map(|&(call, _)| span(call).start as usize);
            // Every skip in the function stands for the same run, or a new run could take its place.
            let counted = beyond
                .clone()
                .min_by_key(|at| (!reported.contains(at), *at));
            let counted = counted.filter(|_| !runs.iter().any(|&(call, _)| within(call)));
            further.extend(beyond.filter(|&at| Some(at) != counted));
            skips.extend(runs);
        }
        further
    }

    // The function around a skip, the one that received its context, and the calls that run it.
    fn runs_around(
        &self,
        ctx: &TsCtx<'_>,
        (id, holder): Skip,
        climbed: &mut HashSet<Skip>,
    ) -> Option<(NodeId, Option<NodeId>, Vec<Skip>)> {
        let nodes = ctx.semantic.nodes();
        let span = |id| nodes.get_node(id).span();
        // Outside the function that received the context, a variable of the file carries it.
        let receiving = holder
            .and_then(|(symbol, _)| {
                let declared = ctx.semantic.symbol_declaration(symbol).id();
                enclosing_functions(ctx, declared).next().map(AstNode::id)
            })
            .filter(|&receiving| span(receiving).contains_inclusive(span(id)));
        let holder = holder.filter(|_| receiving.is_some());
        let function = ctx
            .ancestors(id)
            .take_while(|node| climbed.insert((node.id(), holder)))
            .find(|node| runs_code(node.kind()))
            .map(AstNode::id)?;
        let runs = if let Some(holder) = holder.filter(|_| receiving == Some(function)) {
            ctx.counted(self.skipping[&holder].iter())
                .copied()
                .collect()
        } else {
            ctx.counted(self.runs.get(&function).into_iter().flatten())
                .filter(|(_, on)| on.is_none_or(|on| self.skipping.contains_key(&(on, NODE))))
                .map(|&(call, _)| (call, holder))
                .collect()
        };
        Some((function, receiving, runs))
    }

    // The tests and suites these skips keep from running, or the file, beside those skipped themselves.
    pub(super) fn skipped(
        &self,
        ctx: &TsCtx<'_>,
        mut skipped: HashSet<NodeId>,
        mut skips: Vec<Skip>,
    ) -> HashSet<NodeId> {
        let nodes = ctx.semantic.nodes();
        let call = |id| site(ctx, nodes.kind(id)).map(|site| site.call);
        let registers = |id| call(id).is_some_and(|c| runner(ctx, &c).registers());
        let on_context = |id| call(id).is_some_and(|c| self.on_context(ctx, &c).is_some());
        let mut climbed = HashSet::new();
        while let Some(skip) = skips.pop() {
            let Some((function, receiving, mut runs)) = self.runs_around(ctx, skip, &mut climbed)
            else {
                continue;
            };
            if function == nodes.program().node_id() {
                skipped.insert(function);
            }
            if receiving != Some(function) {
                let holder = skip.1.filter(|_| receiving.is_some());
                runs.extend(inline_call(ctx, function).map(|call| (call, holder)));
            }
            while let Some((run, holder)) = runs.pop() {
                ctx.record_work(1);
                let subtest = || holder.is_none() && on_context(run);
                if skipped.contains(&run) || registers(run) || subtest() {
                    skipped.insert(run);
                } else if let Some(outer) = inline_call(ctx, run) {
                    // `test('a', slowly(() => { ... }))` hands on what `slowly` returns.
                    runs.push((outer, holder));
                } else {
                    skips.push((run, holder));
                }
            }
        }
        skipped
    }

    // How often the code around each of these calls runs when those do not. None where it cannot,
    // and zero where only a function that nothing uses leads to it.
    pub(super) fn running(
        &self,
        ctx: &TsCtx<'_>,
        stopped: impl Fn(NodeId) -> bool,
        calls: &[NodeId],
    ) -> Vec<Option<usize>> {
        let nodes = ctx.semantic.nodes();
        let span = |id| nodes.get_node(id).span();
        // Per node, the function whose code it is part of, or the file. None where nothing runs.
        let mut part_of = Vec::<Option<NodeId>>::with_capacity(nodes.len());
        for node in ctx.nodes() {
            let id = node.id();
            part_of.push(if stopped(id) {
                None
            } else if runs_code(node.kind()) {
                Some(id)
            } else {
                part_of[nodes.parent_id(id).index()]
            });
        }
        let mut entered = Entered::new();
        let mut unknown = Vec::new();
        let mut handed_on = Vec::new();
        for node in ctx.nodes().filter(|node| parameters(node.kind()).is_some()) {
            let function = node.id();
            let known = ctx.counted(self.runs.get(&function).into_iter().flatten());
            let known = known
                .map(|&(call, _)| call)
                .filter(|&call| !unreached(ctx)[call.index()])
                .filter(|&call| !span(function).contains_inclusive(span(call)));
            let known = Vec::from_iter(known);
            if known.is_empty() {
                unknown.push((function, function, handed(ctx, function)));
            } else if let Some((declared, bound)) = declared_as(ctx, function)
                && declares_function(nodes.kind(declared))
            {
                let calls = HashSet::<_>::from_iter(&known);
                let mut uses = uses(ctx, declared, &bound);
                uses.retain(|&using| {
                    let call = outer(ctx, using).map(|around| around.node_id());
                    !call.is_some_and(|call| calls.contains(&call))
                        && handed(ctx, using) == Entry::Alike
                });
                handed_on.extend(uses.into_iter().map(|using| (using, function)));
            }
            for call in known {
                if let Some(from) = part_of[call.index()] {
                    let entry = (function, entry(ctx, call));
                    entered.entry(from).or_default().push(entry);
                }
            }
        }
        // Where the file does not show what runs a function, it runs where its name, or the name of
        // what holds it, is used, and with the code around it if nothing uses that.
        let mut named = HashMap::new();
        while let Some((code, at, entry)) = unknown.pop() {
            // `up ? check : log` may drop the name and still run itself.
            let around = part_of[at.index()].and(part_of[nodes.parent_id(at).index()]);
            let Some(around) = around else {
                continue;
            };
            let Some((declared, bound)) = declared_as(ctx, at) else {
                entered.entry(around).or_default().push((code, entry));
                continue;
            };
            let itself = declares_function(nodes.kind(declared));
            if let Some(&given) = named.get(&declared) {
                let part = if given { Entry::Alike } else { entry };
                entered.entry(declared).or_default().push((code, part));
                continue;
            }
            let uses = uses(ctx, declared, &bound);
            let uses = Vec::from_iter(uses.iter().map(|&using| (using, handed(ctx, using))));
            // `up.use(plugin)` hands over what `plugin` holds.
            let given = uses.iter().any(|&(_, entry)| entry == Entry::Alike);
            named.insert(declared, given);
            let part = if given { Entry::Alike } else { entry };
            entered.entry(declared).or_default().push((code, part));
            unknown.extend(uses.iter().map(|&(using, entry)| {
                let entry = if itself { entry } else { Entry::Alike };
                (declared, using, entry)
            }));
            if uses.is_empty() {
                let mut symbols = bound.iter().filter_map(|name| name.symbol_id.get());
                let unused = itself && !symbols.any(|name| is_exported(ctx, name));
                let entry = if unused { Entry::Unused } else { Entry::Alike };
                entered.entry(around).or_default().push((declared, entry));
            }
        }
        // `rows.forEach(check)` beside a call of `check` runs it more often. That it runs at all, the
        // calls have to show.
        let program = nodes.program().node_id();
        let live = flood(ctx, vec![program], |code| {
            let next = entered.get(&code).into_iter().flatten();
            next.map(|&(next, _)| next).collect()
        });
        handed_on.retain(|(_, function)| live.contains(function));
        for (using, function) in handed_on {
            if let Some(from) = part_of[using.index()] {
                let entry = (function, Entry::Alike);
                entered.entry(from).or_default().push(entry);
            }
        }
        let times = times_entered(ctx, program, &entered);
        let times = |call: &NodeId| times.get(&part_of[call.index()]?).copied();
        ctx.counted(calls.iter()).map(times).collect()
    }

    // The member called on the context of a node:test test, such as `test` in `t.test(...)`.
    fn on_context<'a>(&self, ctx: &TsCtx<'a>, call: &Invocation<'a>) -> Option<&'a str> {
        let (owner, name) = receiver(ctx, call.callee)?;
        self.skipping
            .contains_key(&(named_symbol(ctx, owner)?, NODE))
            .then_some(name)
    }

    pub(super) fn hands_one_to_importers<'a>(
        &self,
        ctx: &TsCtx<'a>,
        call: &Invocation<'a>,
    ) -> bool {
        named_symbol(ctx, call.callee)
            .is_some_and(|callee| self.left_to_importers.contains(&callee))
            && ctx
                .counted(call.args.iter())
                .flatten()
                .any(|arg| named_symbol(ctx, arg).is_some_and(|value| self.holds(value, AVA)))
    }
}

pub(super) fn contexts<'ctx>(ctx: &'ctx TsCtx<'_>) -> &'ctx Contexts {
    ctx.resolution.contexts.get_or_init(|| {
        let mut tests = Seeds::new();
        let mut handed = Receivers::new();
        let mut runs = HashMap::<_, Vec<_>>::new();
        let mut called = Vec::new();
        for node in ctx.nodes() {
            let Some(site) = site(ctx, node.kind()) else {
                continue;
            };
            let call = node.id();
            let runner = runner(ctx, &site.call);
            if !runner.is_empty() {
                for arg in site.call.callbacks(ctx, runner) {
                    if let Some(callback) = callback_kind(ctx, arg) {
                        let registered = runs.entry(callback.node_id()).or_default();
                        registered.push((call, None));
                    }
                    if let Some((index, held)) = runner.context()
                        && let Some(receiver) = callback_receiver(ctx, arg, index)
                    {
                        let handover = Handover {
                            call,
                            receiver,
                            registers: true,
                        };
                        tests.push((held, handover));
                    }
                }
            } else if let Some(helper) = callback_kind(ctx, site.call.callee) {
                runs.entry(helper.node_id()).or_default().push((call, None));
                for (index, arg) in ctx.counted(site.call.args.iter()).enumerate() {
                    if let Some(value) = arg.and_then(|arg| named_symbol(ctx, arg))
                        && let Some(receiver) = parameter(helper, index)
                    {
                        handed.entry(value).or_default().push(Handover {
                            call,
                            receiver,
                            registers: false,
                        });
                    }
                }
            } else if let Some((owner, name)) = receiver(ctx, site.call.callee)
                && let Some(context) = named_symbol(ctx, owner)
                // `t.test`, `t.beforeEach`: a node:test context registers the way its module does.
                && let Some(runner) = Runner::from_path(ctx, Origin::Module, &[NODE[0], name])
                && let Some((index, _)) = runner.context()
            {
                for arg in site.call.callbacks(ctx, runner) {
                    if let Some(callback) = callback_kind(ctx, arg) {
                        let registered = runs.entry(callback.node_id()).or_default();
                        registered.push((call, Some(context)));
                    }
                    if let Some(receiver) = callback_receiver(ctx, arg, index) {
                        handed.entry(context).or_default().push(Handover {
                            call,
                            receiver,
                            registers: true,
                        });
                    }
                }
            } else if let Some(callee) = named_symbol(ctx, site.call.callee) {
                called.push(callee);
            }
        }
        Contexts {
            held: held(ctx, &tests, &handed, true).into_keys().collect(),
            skipping: held(ctx, &tests, &handed, false),
            runs,
            left_to_importers: left_to_importers(ctx, called),
        }
    })
}

fn held<'a>(
    ctx: &TsCtx<'a>,
    tests: &Seeds<'a>,
    handed: &Receivers<'a>,
    certain: bool,
) -> HashMap<Holder, Vec<Skip>> {
    let tests = ctx.counted(tests.iter());
    let mut pending = VecDeque::from_iter(tests.map(|(held, handover)| (*held, None, handover)));
    let mut parameters = HashMap::new();
    let mut skips = HashMap::<Holder, Vec<Skip>>::new();
    while let Some((held, from, handover)) = pending.pop_front() {
        // A skip that is never reached is still reported.
        if certain && unreached(ctx)[handover.call.index()] {
            continue;
        }
        let skip = (handover.call, from.filter(|_| !handover.registers));
        let read = (handover.receiver.node_id(), handover.registers, held);
        let received = parameters
            .entry(read)
            .or_insert_with(|| received(ctx, handover, held, certain));
        for &holder in ctx.counted(received.iter()) {
            let calls = skips.entry(holder).or_default();
            if calls.is_empty() {
                let handed = ctx.counted(handed.get(&holder.0).into_iter().flatten());
                pending.extend(handed.map(|handover| (holder.1, Some(holder), handover)));
            }
            calls.push(skip);
        }
    }
    skips
}

fn runs_code(kind: AstKind<'_>) -> bool {
    parameters(kind).is_some() || matches!(kind, AstKind::Program(_))
}

fn inline_call(ctx: &TsCtx<'_>, function: NodeId) -> Option<NodeId> {
    let call = outer(ctx, function)?;
    site(ctx, call).map(|_| call.node_id())
}

// The function, class or variable whose value this is part of.
fn declared_as<'a>(
    ctx: &TsCtx<'a>,
    id: NodeId,
) -> Option<(NodeId, Vec<&'a BindingIdentifier<'a>>)> {
    let around = ctx.ancestors(id);
    iter::once(ctx.semantic.nodes().get_node(id))
        .chain(around.take_while(|node| !runs_code(node.kind())))
        .find_map(|node| {
            let names = match node.kind() {
                AstKind::Function(function) if function.is_declaration() => {
                    Vec::from_iter(&function.id)
                }
                AstKind::Class(class) if class.is_declaration() => Vec::from_iter(&class.id),
                AstKind::VariableDeclarator(variable) => variable.id.get_binding_identifiers(),
                _ => return None,
            };
            Some((node.id(), names))
        })
}

pub(super) fn skips(held: Held, name: &str) -> bool {
    SKIPPING
        .iter()
        .any(|&(context, skip, _)| context == held && skip == name)
}

fn parameter(function: AstKind<'_>, index: usize) -> Option<&FormalParameter<'_>> {
    parameters(function)?.items.get(index)
}

fn callback_receiver<'a>(
    ctx: &TsCtx<'a>,
    callback: &'a Expression<'a>,
    index: usize,
) -> Option<&'a FormalParameter<'a>> {
    parameter(callback_kind(ctx, callback)?, index)
}

fn received<'a>(
    ctx: &TsCtx<'a>,
    handover: &Handover<'a>,
    held: Held,
    certain: bool,
) -> Vec<Holder> {
    let parameter = handover.receiver;
    // Mocha passes nothing to a callback whose only parameter has a default.
    if certain && handover.registers && parameter.initializer.is_some() {
        return Vec::new();
    }
    let bound = |pattern: &BindingPattern<'a>| {
        let symbol = pattern.get_binding_identifier()?.symbol_id.get()?;
        // What the file assigns to may no longer be what the runner handed over.
        (!certain || !is_written(ctx, symbol)).then_some(symbol)
    };
    let BindingPattern::ObjectPattern(object) = &parameter.pattern else {
        return Vec::from_iter(bound(&parameter.pattern).map(|symbol| (symbol, held)));
    };
    ctx.counted(object.properties.iter())
        .filter_map(|property| {
            let name = key(ctx, &property.key)?;
            let (_, _, member) = ASSERTING
                .into_iter()
                .chain(SKIPPING)
                .chain(MOCKING)
                .find(|&(context, member, _)| context == held && member == name)?;
            Some((bound(&property.value)?, member))
        })
        .collect()
}

fn flood<T: Copy + Eq + Hash>(
    ctx: &TsCtx<'_>,
    mut pending: Vec<T>,
    next: impl Fn(T) -> Vec<T>,
) -> HashSet<T> {
    let mut reached = HashSet::new();
    while let Some(value) = pending.pop() {
        ctx.record_work(1);
        if reached.insert(value) {
            pending.extend(next(value));
        }
    }
    reached
}

// `process.on('exit', check)` reads as a global runner, and may stand beside `process.off`.
fn entry(ctx: &TsCtx<'_>, call: NodeId) -> Entry {
    let runner = site(ctx, ctx.semantic.nodes().kind(call)).map(|site| runner(ctx, &site.call));
    match runner {
        Some(runner) if runner.is_empty() || callback_owner(runner) => Entry::Again,
        _ => Entry::Alike,
    }
}

// `up.route({handler: check})` hands it to a call as `up.route(check)` does.
fn handed(ctx: &TsCtx<'_>, value: NodeId) -> Entry {
    let itself = ctx.semantic.nodes().get_node(value).span();
    let around = ctx.ancestors(value).map(AstNode::kind);
    let around = around.take_while(|&kind| !runs_code(kind));
    let callees = around.filter_map(|kind| site(ctx, kind).map(|site| site.callee.span()));
    let mut callees = callees.filter(|callee| !callee.contains_inclusive(itself));
    if callees.next().is_some() {
        Entry::Alike
    } else {
        Entry::Once
    }
}

// Where the code outside a declaration reads what it declares.
fn uses(ctx: &TsCtx<'_>, declared: NodeId, bound: &[&BindingIdentifier<'_>]) -> Vec<NodeId> {
    let span = |id| ctx.semantic.nodes().get_node(id).span();
    let names = bound.iter().filter_map(|name| name.symbol_id.get());
    let scoping = ctx.semantic.scoping();
    let uses = names.flat_map(|name| ctx.counted(scoping.get_resolved_references(name)));
    let uses = uses.filter(|using| !type_reference(using));
    uses.map(Reference::node_id)
        .filter(|&using| !span(declared).contains_inclusive(span(using)))
        .collect()
}

fn declares_function(declared: AstKind<'_>) -> bool {
    match declared {
        AstKind::VariableDeclarator(variable) => {
            let value = variable.init.as_ref().map(Expression::get_inner_expression);
            value.is_some_and(Expression::is_function)
        }
        _ => parameters(declared).is_some(),
    }
}

// Functions that call each other in a circle all run as often as the circle is entered.
fn times_entered(ctx: &TsCtx<'_>, program: NodeId, entered: &Entered) -> HashMap<NodeId, usize> {
    let mut finished = Vec::new();
    let mut seen = HashSet::new();
    let mut callers = Entered::new();
    let mut pending = vec![(program, false)];
    while let Some((code, left)) = pending.pop() {
        if left {
            finished.push(code);
        } else if seen.insert(code) {
            pending.push((code, true));
            for &(next, entry) in ctx.counted(entered.get(&code).into_iter().flatten()) {
                callers.entry(next).or_default().push((code, entry));
                pending.push((next, false));
            }
        }
    }
    let callers = |code| ctx.counted(callers.get(&code).into_iter().flatten());
    let mut times = HashMap::from([(program, 1_usize)]);
    while let Some(code) = finished.pop() {
        if times.contains_key(&code) {
            continue;
        }
        let circle = flood(ctx, vec![code], |code| {
            let callers = callers(code).map(|&(caller, _)| caller);
            callers.filter(|code| !times.contains_key(code)).collect()
        });
        let mut again = 0_usize;
        let mut alike = 0;
        for &(caller, entry) in circle.iter().flat_map(|&code| callers(code)) {
            match (entry, times.get(&caller)) {
                (Entry::Again, Some(&runs)) => again = again.saturating_add(runs),
                (Entry::Alike, Some(&runs)) => alike = runs.max(alike),
                (Entry::Once, Some(&runs)) => alike = runs.min(1).max(alike),
                _ => {}
            }
        }
        let runs = again.saturating_add(alike);
        times.extend(circle.into_iter().map(|code| (code, runs)));
    }
    times
}

fn left_to_importers(ctx: &TsCtx<'_>, called: Vec<SymbolId>) -> HashSet<SymbolId> {
    let mut pending = called;
    let mut seen = HashSet::new();
    let mut supplied_here = Vec::new();
    let mut forwards = HashMap::<_, Vec<_>>::new();
    let mut calls = LocalCalls::new();
    while let Some(parameter) = pending.pop() {
        if !seen.insert(parameter) {
            continue;
        }
        let Some(sources) = parameters_forwarded_into(ctx, parameter, &mut calls) else {
            supplied_here.push(parameter);
            continue;
        };
        for source in sources {
            forwards.entry(source).or_default().push(parameter);
            pending.push(source);
        }
    }
    let supplied_here = flood(ctx, supplied_here, |parameter| {
        ctx.counted(forwards.get(&parameter).into_iter().flatten())
            .copied()
            .collect()
    });
    seen.retain(|parameter| !supplied_here.contains(parameter));
    seen
}

fn parameters_forwarded_into<'a>(
    ctx: &TsCtx<'a>,
    parameter: SymbolId,
    calls: &mut LocalCalls<'a>,
) -> Option<Vec<SymbolId>> {
    let AstKind::FormalParameter(declared) = ctx.semantic.symbol_declaration(parameter).kind()
    else {
        return None;
    };
    if declared.initializer.is_some() || is_written(ctx, parameter) {
        return None;
    }
    let function = enclosing_functions(ctx, declared.node_id()).next()?;
    let index = parameter_index(parameters(function.kind())?, parameter)?;
    let named = match function.kind() {
        AstKind::Function(function) => function.id.as_ref(),
        _ => None,
    };
    let name = match (named, outer(ctx, function.id())?) {
        (Some(name), _) => name,
        (None, AstKind::VariableDeclarator(declarator)) => {
            declarator.id.get_binding_identifier()?
        }
        (None, AstKind::ExportDefaultDeclaration(_)) => return Some(Vec::new()),
        _ => return None,
    }
    .symbol_id
    .get()?;
    calls
        .entry(name)
        .or_insert_with(|| calls_of_a_module_export(ctx, name))
        .as_ref()?
        .iter()
        .map(|call| named_symbol(ctx, call.arg(index)?))
        .collect()
}

fn calls_of_a_module_export<'a>(
    ctx: &TsCtx<'a>,
    name: SymbolId,
) -> Option<Vec<Rc<Invocation<'a>>>> {
    let scoping = ctx.semantic.scoping();
    if scoping.symbol_scope_id(name) != scoping.root_scope_id() || !is_exported(ctx, name) {
        return None;
    }
    let mut calls = Vec::new();
    for reference in ctx.counted(scoping.get_resolved_references(name)) {
        let written = ctx.semantic.nodes().get_node(reference.node_id());
        match outer(ctx, written.id())? {
            _ if type_reference(reference) => {}
            AstKind::ExportSpecifier(_) | AstKind::ExportDefaultDeclaration(_) => {}
            user @ AstKind::CallExpression(call)
                if call.callee.get_inner_expression().span() == written.span() =>
            {
                calls.push(site(ctx, user)?.call);
            }
            _ => return None,
        }
    }
    Some(calls)
}
