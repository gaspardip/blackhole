use super::local_alias::is_exported;
use super::test_context::{callback_kind, named_symbol, parameters, runner};
use super::values::{
    Invocation, enclosing_functions, is_written, outer, parameter_index, site, type_reference,
};
use crate::engine::TsCtx;
use oxc::{ast::AstKind, span::GetSpan, syntax::symbol::SymbolId};
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

type Flows = HashMap<SymbolId, Vec<SymbolId>>;
type LocalCalls<'a> = HashMap<SymbolId, Option<Vec<Rc<Invocation<'a>>>>>;

pub(crate) struct AvaContexts {
    held: HashSet<SymbolId>,
    left_to_importers: HashSet<SymbolId>,
}

impl AvaContexts {
    pub(super) fn holds(&self, symbol: SymbolId) -> bool {
        self.held.contains(&symbol)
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
                .any(|arg| named_symbol(ctx, arg).is_some_and(|value| self.holds(value)))
    }
}

pub(super) fn ava_contexts<'ctx>(ctx: &'ctx TsCtx<'_>) -> &'ctx AvaContexts {
    ctx.resolution.ava_contexts.get_or_init(|| {
        let mut tests = Vec::new();
        let mut handed = Flows::new();
        let mut called = Vec::new();
        for node in ctx.nodes() {
            let Some(site) = site(ctx, node.kind()) else {
                continue;
            };
            let runner = runner(ctx, &site.call);
            if !runner.is_empty() {
                if runner.is_ava() && runner.test_not_hook() {
                    tests.extend(
                        site.call
                            .callbacks(ctx, runner)
                            .filter_map(|arg| bound(callback_kind(ctx, arg)?, 0)),
                    );
                }
            } else if let Some(helper) = callback_kind(ctx, site.call.callee) {
                for (index, arg) in ctx.counted(site.call.args.iter()).enumerate() {
                    if let Some(value) = arg.and_then(|arg| named_symbol(ctx, arg))
                        && let Some(receiver) = bound(helper, index)
                    {
                        handed.entry(value).or_default().push(receiver);
                    }
                }
            } else if let Some(callee) = named_symbol(ctx, site.call.callee) {
                called.push(callee);
            }
        }
        AvaContexts {
            held: flood(ctx, tests, &handed),
            left_to_importers: left_to_importers(ctx, called),
        }
    })
}

fn bound(function: AstKind<'_>, index: usize) -> Option<SymbolId> {
    let parameter = parameters(function)?.items.get(index)?;
    parameter.pattern.get_binding_identifier()?.symbol_id.get()
}

fn flood(ctx: &TsCtx<'_>, mut pending: Vec<SymbolId>, flows: &Flows) -> HashSet<SymbolId> {
    let mut reached = HashSet::new();
    while let Some(symbol) = pending.pop() {
        ctx.record_work(1);
        if reached.insert(symbol) {
            pending.extend(ctx.counted(flows.get(&symbol).into_iter().flatten()));
        }
    }
    reached
}

fn left_to_importers(ctx: &TsCtx<'_>, called: Vec<SymbolId>) -> HashSet<SymbolId> {
    let mut pending = called;
    let mut seen = HashSet::new();
    let mut supplied_here = Vec::new();
    let mut forwards = Flows::new();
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
    let supplied_here = flood(ctx, supplied_here, &forwards);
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
