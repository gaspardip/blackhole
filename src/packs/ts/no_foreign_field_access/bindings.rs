use super::{Check, classes::unwritten_identifier};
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

fn annotated(check: &Check<'_, '_, '_, '_>, annotation: &TSTypeAnnotation<'_>) -> Option<SymbolId> {
    *check
        .annotations
        .borrow_mut()
        .entry(annotation.node_id.get())
        .or_insert_with(|| annotation_symbol(check.ts, annotation))
}

fn annotation_symbol(ts: &TsCtx<'_>, annotation: &TSTypeAnnotation<'_>) -> Option<SymbolId> {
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

pub(super) fn typed_this(check: &Check<'_, '_, '_, '_>, id: NodeId) -> Option<SymbolId> {
    for node in check.ts.semantic.nodes().ancestors(id) {
        if !(check.walk)() {
            return None;
        }
        match node.kind() {
            AstKind::Function(function) => {
                return annotated(
                    check,
                    function.this_param.as_ref()?.type_annotation.as_ref()?,
                );
            }
            AstKind::ClassBody(_) => return None,
            _ => {}
        }
    }
    None
}

pub(super) fn instance_candidates(
    check: &Check<'_, '_, '_, '_>,
    binding: SymbolId,
) -> impl Iterator<Item = SymbolId> {
    let ts = check.ts;
    if !ts
        .semantic
        .scoping()
        .symbol_redeclarations(binding)
        .is_empty()
    {
        return None.into_iter().chain(None);
    }
    let declaration = ts.semantic.symbol_declaration(binding).kind();
    if let AstKind::CatchParameter(param) = declaration {
        let annotation = param
            .pattern
            .get_binding_identifier()
            .and(param.type_annotation.as_deref());
        return None
            .into_iter()
            .chain(annotation.and_then(|ty| annotated(check, ty)));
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
                && !is_written(ts, binding) =>
        {
            unwritten_identifier(ts, &new.callee)
        }
        _ => None,
    };
    constructor
        .into_iter()
        .chain(direct.annotation.and_then(|ty| annotated(check, ty)))
}
