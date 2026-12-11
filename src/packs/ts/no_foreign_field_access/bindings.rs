use super::classes::unwritten_identifier;
use crate::{
    engine::TsCtx,
    packs::ts::{
        function_types::direct_binding,
        values::{inner, is_written, symbol},
    },
};
use oxc::{
    ast::{
        AstKind,
        ast::{Expression, TSType, TSTypeAnnotation, TSTypeName},
    },
    syntax::{node::NodeId, symbol::SymbolId},
};

pub(super) fn annotation_symbol(
    ts: &TsCtx<'_>,
    annotation: &TSTypeAnnotation<'_>,
) -> Option<SymbolId> {
    let mut types = vec![&annotation.type_annotation];
    let mut reference = None;
    while let Some(ty) = types.pop() {
        match ty.without_parenthesized() {
            TSType::TSUnionType(union) => types.extend(ts.counted(union.types.iter())),
            TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_) => {}
            TSType::TSTypeReference(ty) if reference.is_none() => {
                let TSTypeName::IdentifierReference(id) = &ty.type_name else {
                    return None;
                };
                reference = Some(id);
            }
            _ => return None,
        }
    }
    symbol(ts, reference?)
}

pub(super) fn instance_candidates(
    ts: &TsCtx<'_>,
    binding: SymbolId,
) -> impl Iterator<Item = SymbolId> {
    if !ts
        .semantic
        .scoping()
        .symbol_redeclarations(binding)
        .is_empty()
    {
        return None.into_iter().chain(None);
    }
    let node = ts.semantic.symbol_declaration(binding);
    let declaration = node.kind();
    if let AstKind::CatchParameter(param) = declaration {
        let annotation = param
            .pattern
            .get_binding_identifier()
            .and(param.type_annotation.as_deref());
        return None
            .into_iter()
            .chain(annotation.and_then(|ty| annotation_symbol(ts, ty)));
    }
    let Some(direct) = direct_binding(declaration) else {
        return None.into_iter().chain(None);
    };
    let initializer = match declaration {
        AstKind::FormalParameter(param) => param.initializer.as_deref(),
        _ => direct.initializer,
    }
    .map(|expr| inner(ts, expr));
    if matches!(initializer, Some(Expression::ObjectExpression(_))) {
        return None.into_iter().chain(None);
    }
    let constructor = match initializer {
        Some(Expression::NewExpression(new))
            if matches!(declaration, AstKind::VariableDeclarator(_))
                && !is_written(ts, binding)
                && !declared_in_iteration_head(ts, node.id()) =>
        {
            unwritten_identifier(ts, &new.callee)
        }
        _ => None,
    };
    constructor
        .into_iter()
        .chain(direct.annotation.and_then(|ty| annotation_symbol(ts, ty)))
}

fn declared_in_iteration_head(ts: &TsCtx<'_>, declarator: NodeId) -> bool {
    let nodes = ts.semantic.nodes();
    let declaration = nodes.parent_id(declarator);
    let left = match nodes.parent_kind(declaration) {
        AstKind::ForInStatement(statement) => &statement.left,
        AstKind::ForOfStatement(statement) => &statement.left,
        _ => return false,
    };
    left.node_id() == declaration
}
