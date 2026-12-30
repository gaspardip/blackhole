use super::no_skipped_tests::truthy;
use super::values::{const_initializer, unwrapped};
use crate::engine::TsCtx;
use oxc::{
    ast::{
        AstKind,
        ast::{Expression, Statement},
    },
    syntax::node::{GetNodeId, NodeId},
};
use std::collections::HashSet;

// Per node, whether control never gets there: what follows a `return`, or stands under `if (false)`.
pub(super) fn unreached<'ctx>(ctx: &'ctx TsCtx<'_>) -> &'ctx [bool] {
    ctx.resolution.unreached.get_or_init(|| {
        let nodes = ctx.semantic.nodes();
        let mut ends = vec![false; nodes.len()];
        let mut cut = HashSet::new();
        // Oxc numbers parents before children, so backwards the parts of a statement come first.
        for index in ctx.counted((0..nodes.len()).rev()) {
            let id = NodeId::from_usize(index);
            let ends_at = |statement: &Statement<'_>| ends[statement.node_id().index()];
            ends[index] = match nodes.kind(id) {
                AstKind::ReturnStatement(_)
                | AstKind::ThrowStatement(_)
                | AstKind::BreakStatement(_)
                | AstKind::ContinueStatement(_) => true,
                AstKind::IfStatement(branch) => {
                    let then = ends_at(&branch.consequent);
                    let other = branch.alternate.as_ref();
                    let otherwise = other.is_some_and(ends_at);
                    match constant(ctx, &branch.test) {
                        Some(true) => {
                            cut.extend(other.map(GetNodeId::node_id));
                            then
                        }
                        Some(false) => {
                            cut.insert(branch.consequent.node_id());
                            otherwise
                        }
                        None => then && otherwise,
                    }
                }
                kind => {
                    let list = statements(kind);
                    let end = ctx.counted(list.iter()).position(ends_at);
                    // A function declared after the end can be called from before it.
                    let rest = end.into_iter().flat_map(|end| &list[end + 1..]);
                    let rest = rest.filter(|s| !matches!(s, Statement::FunctionDeclaration(_)));
                    cut.extend(ctx.counted(rest).map(GetNodeId::node_id));
                    end.is_some()
                }
            };
        }
        let mut unreached = Vec::<bool>::with_capacity(nodes.len());
        for node in ctx.nodes() {
            let id = node.id();
            let parent = nodes.parent_id(id);
            unreached.push(cut.contains(&id) || parent != id && unreached[parent.index()]);
        }
        unreached
    })
}

// How a statement may leave the code around it: a loop stops all but a return, a `switch` a `break`.
const RETURNS: u8 = 1;
const BREAKS: u8 = 2;
const CONTINUES: u8 = 4;

// Per node, how many conditions can keep control from it, or a `try` hide that it failed.
pub(super) fn conditional<'ctx>(ctx: &'ctx TsCtx<'_>) -> &'ctx [u32] {
    ctx.resolution.conditional.get_or_init(|| {
        let nodes = ctx.semantic.nodes();
        let mut conditional = unreached(ctx)
            .iter()
            .map(|&u| u32::from(u))
            .collect::<Vec<_>>();
        let mut leaves = vec![0; nodes.len()];
        for index in ctx.counted((0..nodes.len()).rev()) {
            if conditional[index] > 0 {
                continue;
            }
            let id = NodeId::from_usize(index);
            let kind = nodes.kind(id);
            let mut cut = |id: NodeId| conditional[id.index()] = 1;
            match kind {
                AstKind::BreakStatement(jump) if jump.label.is_none() => leaves[index] = BREAKS,
                AstKind::ContinueStatement(jump) if jump.label.is_none() => {
                    leaves[index] = CONTINUES;
                }
                AstKind::ReturnStatement(_)
                | AstKind::BreakStatement(_)
                | AstKind::ContinueStatement(_) => leaves[index] = RETURNS,
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => leaves[index] = 0,
                AstKind::ForStatement(_)
                | AstKind::ForInStatement(_)
                | AstKind::ForOfStatement(_)
                | AstKind::DoWhileStatement(_) => leaves[index] &= RETURNS,
                AstKind::SwitchStatement(_) => leaves[index] &= !BREAKS,
                AstKind::WhileStatement(turn) => {
                    leaves[index] &= RETURNS;
                    if constant(ctx, &turn.test) != Some(true) {
                        cut(turn.body.node_id());
                    }
                }
                AstKind::IfStatement(branch) if constant(ctx, &branch.test).is_none() => {
                    cut(branch.consequent.node_id());
                    branch
                        .alternate
                        .iter()
                        .for_each(|other| cut(other.node_id()));
                }
                AstKind::ConditionalExpression(branch) => {
                    cut(branch.consequent.node_id());
                    cut(branch.alternate.node_id());
                }
                AstKind::LogicalExpression(branch) => cut(branch.right.node_id()),
                AstKind::ChainExpression(_) => cut(id),
                AstKind::TryStatement(attempt) => {
                    let end = attempt.finalizer.as_ref();
                    let hides = end.is_some_and(|end| leaves[end.node_id().index()] != 0);
                    if hides || attempt.handler.is_some() {
                        cut(attempt.block.node_id());
                    }
                    attempt
                        .handler
                        .iter()
                        .for_each(|handler| cut(handler.node_id()));
                }
                AstKind::SwitchCase(case) => {
                    case.consequent.iter().for_each(|s| cut(s.node_id()));
                }
                _ => {}
            }
            let list = statements(kind);
            let end = ctx
                .counted(list.iter())
                .position(|s| leaves[s.node_id().index()] != 0);
            let rest = end.into_iter().flat_map(|end| &list[end + 1..]);
            let rest = rest.filter(|s| !matches!(s, Statement::FunctionDeclaration(_)));
            ctx.counted(rest).for_each(|s| cut(s.node_id()));
            let out = leaves[index];
            leaves[nodes.parent_id(id).index()] |= out;
        }
        for node in ctx.nodes() {
            let parent = nodes.parent_id(node.id());
            conditional[node.id().index()] += conditional[parent.index()];
        }
        conditional
    })
}

// Only a literal, or a `const` that holds one: anything else may change while the tests run.
fn constant<'a>(ctx: &TsCtx<'a>, condition: &'a Expression<'a>) -> Option<bool> {
    let condition = unwrapped(ctx, condition);
    let held = condition
        .get_identifier_reference()
        .and_then(|name| const_initializer(ctx, name));
    truthy(ctx, held.map_or(condition, |held| unwrapped(ctx, held)))
}

pub(super) fn statements(kind: AstKind<'_>) -> &[Statement<'_>] {
    match kind {
        AstKind::Program(file) => &file.body,
        AstKind::FunctionBody(body) => &body.statements,
        AstKind::BlockStatement(block) => &block.body,
        AstKind::SwitchCase(case) => &case.consequent,
        _ => &[],
    }
}
