use super::local_alias::is_exported;
use super::test_context::{Runner, callback_kind, named_symbol, parameters, runner};
use super::values::{
    Invocation, Origin, call_expr, enclosing_call, enclosing_functions, invoked, is_written, key,
    outer, parameter_index, receiver, resolve, site, symbol, type_reference,
};
use crate::engine::TsCtx;
use oxc::{
    ast::{
        AstKind,
        ast::{BindingPattern, Expression, FormalParameter},
    },
    semantic::AstNode,
    span::GetSpan,
    syntax::{node::NodeId, symbol::SymbolId},
};
use std::{
    collections::{HashMap, HashSet, VecDeque, hash_map::Entry},
    hash::Hash,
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

// A name in this file that holds it.
pub(super) type Holder = (SymbolId, Held);
// Code that skips each test that runs it, or only a test that hands the holder its context.
type Skip = (NodeId, Option<Holder>);
type Receivers<'a> = HashMap<SymbolId, Vec<Handover<'a>>>;
type LocalCalls<'a> = HashMap<SymbolId, Option<Vec<Rc<Invocation<'a>>>>>;

struct Handover<'a> {
    call: NodeId,
    receiver: &'a BindingPattern<'a>,
    registers: bool,
}

pub(crate) struct Contexts {
    // Per holder, the calls that hand it over, each with the holder it came from.
    held: HashMap<Holder, Vec<Skip>>,
    // Per function, its calls and registrations, each with the context it is registered on.
    runs: HashMap<NodeId, Vec<(NodeId, Option<SymbolId>)>>,
    left_to_importers: HashSet<SymbolId>,
}

impl Contexts {
    pub(super) fn holds(&self, symbol: SymbolId, held: Held) -> bool {
        self.held.contains_key(&(symbol, held))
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

    // `t.skip()`, and `skip()` where the context or its `skip` was handed over.
    pub(super) fn skips_through<'a>(
        &self,
        ctx: &TsCtx<'a>,
        callee: &'a Expression<'a>,
    ) -> Option<Holder> {
        let (owner, name) = receiver(ctx, callee).map_or((callee, None), |(o, k)| (o, Some(k)));
        let symbol = named_symbol(ctx, owner)?;
        SKIPPING
            .into_iter()
            .filter_map(|(context, skip, member)| match name {
                Some(name) => (name == skip).then_some((symbol, context)),
                None => Some((symbol, member)),
            })
            .find(|holder| self.held.contains_key(holder))
    }

    // A skip counts where it is written, and once more for each further call this returns.
    pub(super) fn further_runs(&self, ctx: &TsCtx<'_>, mut skips: Vec<Skip>) -> Vec<NodeId> {
        let span = |id| ctx.semantic.nodes().get_node(id).span();
        let encloses = |function, id| span(function).contains_inclusive(span(id));
        let mut further = Vec::new();
        let mut climbed = HashSet::new();
        while let Some((id, holder)) = skips.pop() {
            // Outside the function that received the context, a variable of the file carries it.
            let receiving = holder
                .and_then(|(symbol, _)| {
                    let declared = ctx.semantic.symbol_declaration(symbol).id();
                    enclosing_functions(ctx, declared).next().map(AstNode::id)
                })
                .filter(|&receiving| encloses(receiving, id));
            let holder = holder.filter(|_| receiving.is_some());
            let Some(function) = ctx
                .ancestors(id)
                .take_while(|node| climbed.insert((node.id(), holder)))
                .find(|node| parameters(node.kind()).is_some())
                .map(AstNode::id)
            else {
                continue;
            };
            let mut runs = Vec::new();
            if let Some(holder) = holder.filter(|_| receiving == Some(function)) {
                runs.extend(ctx.counted(self.held[&holder].iter()));
            } else {
                let calls = ctx.counted(self.runs.get(&function).into_iter().flatten());
                let calls = calls.filter(|(_, on)| on.is_none_or(|on| self.holds(on, NODE)));
                runs.extend(calls.map(|&(call, _)| (call, holder)));
                // A callback written inline runs where it stands. A stored or returned one may not.
                if enclosing_call(ctx, function).is_some() {
                    skips.push((function, holder));
                }
            }
            // A function that calls itself skips no further test, nor does one called again within
            // the function that received the context.
            runs.retain(|&(call, _)| !encloses(function, call));
            let calls = runs.iter().skip(1).map(|&(call, _)| call);
            further.extend(
                calls.filter(|&call| receiving.is_none_or(|receiving| !encloses(receiving, call))),
            );
            skips.extend(runs);
        }
        further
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
        let mut tests = VecDeque::new();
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
                        let received = received(ctx, receiver, held);
                        tests.extend(received.into_iter().map(|holder| (holder, (call, None))));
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
                            receiver: &receiver.pattern,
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
            held: held(ctx, tests, &handed),
            runs,
            left_to_importers: left_to_importers(ctx, called),
        }
    })
}

fn held<'a>(
    ctx: &TsCtx<'a>,
    mut pending: VecDeque<(Holder, Skip)>,
    handed: &Receivers<'a>,
) -> HashMap<Holder, Vec<Skip>> {
    let mut held = HashMap::<Holder, Vec<Skip>>::new();
    while let Some((holder, from)) = pending.pop_front() {
        ctx.record_work(1);
        match held.entry(holder) {
            Entry::Occupied(mut calls) => calls.get_mut().push(from),
            Entry::Vacant(calls) => {
                calls.insert(vec![from]);
                for handover in ctx.counted(handed.get(&holder.0).into_iter().flatten()) {
                    let from = (handover.call, (!handover.registers).then_some(holder));
                    let received = received(ctx, handover.receiver, holder.1);
                    pending.extend(received.into_iter().map(|holder| (holder, from)));
                }
            }
        }
    }
    held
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
) -> Option<&'a BindingPattern<'a>> {
    let receiver = parameter(callback_kind(ctx, callback)?, index)?;
    // Mocha passes nothing to a callback whose only parameter has a default.
    receiver.initializer.is_none().then_some(&receiver.pattern)
}

// What the file assigns to may no longer be what the runner handed over.
fn bound(ctx: &TsCtx<'_>, pattern: &BindingPattern<'_>) -> Option<SymbolId> {
    let symbol = pattern.get_binding_identifier()?.symbol_id.get()?;
    (!is_written(ctx, symbol)).then_some(symbol)
}

fn received<'a>(ctx: &TsCtx<'a>, pattern: &'a BindingPattern<'a>, held: Held) -> Vec<Holder> {
    let BindingPattern::ObjectPattern(object) = pattern else {
        return Vec::from_iter(bound(ctx, pattern).map(|symbol| (symbol, held)));
    };
    ctx.counted(object.properties.iter())
        .filter_map(|property| {
            let name = key(ctx, &property.key)?;
            let (_, _, member) = ASSERTING
                .into_iter()
                .chain(SKIPPING)
                .find(|&(context, member, _)| context == held && member == name)?;
            Some((bound(ctx, &property.value)?, member))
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
