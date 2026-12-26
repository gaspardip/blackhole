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

// Only a literal, or a `const` that holds one: anything else may change while the tests run.
fn constant<'a>(ctx: &TsCtx<'a>, condition: &'a Expression<'a>) -> Option<bool> {
    let condition = unwrapped(ctx, condition);
    let held = condition
        .get_identifier_reference()
        .and_then(|name| const_initializer(ctx, name));
    truthy(ctx, held.map_or(condition, |held| unwrapped(ctx, held)))
}

fn statements(kind: AstKind<'_>) -> &[Statement<'_>] {
    match kind {
        AstKind::Program(file) => &file.body,
        AstKind::FunctionBody(body) => &body.statements,
        AstKind::BlockStatement(block) => &block.body,
        AstKind::SwitchCase(case) => &case.consequent,
        _ => &[],
    }
}
