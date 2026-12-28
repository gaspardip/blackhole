use super::{
    native_properties::{owner_properties, protected_global},
    test_context::{SINON, callback_kind, runner},
    values::{MemberKeys, key, literal, path, resolve},
};
use crate::engine::TsCtx;
use oxc::ast::{
    AstKind,
    ast::{
        AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty, Expression,
        IdentifierReference, MemberExpression,
    },
};

use std::ops::ControlFlow;

fn native<'a>(ctx: &TsCtx<'a>, expr: &'a Expression<'a>) -> Option<fn(&str) -> bool> {
    owner_properties(&path(ctx, expr)?)
}
fn protected_member<'a>(ctx: &TsCtx<'a>, m: &'a MemberExpression<'a>) -> bool {
    native(ctx, m.object()).is_some_and(|protected| MemberKeys(ctx).read(m).is_none_or(protected))
}

fn protected_identifier(ctx: &TsCtx<'_>, id: &IdentifierReference<'_>) -> bool {
    ctx.semantic.is_reference_to_global_variable(id) && protected_global(id.name.as_str())
}

pub(super) enum Leaf<'a> {
    Identifier(&'a IdentifierReference<'a>),
    Target(&'a AssignmentTarget<'a>),
}

pub(super) fn for_each_assignment_leaf<'a>(
    root: &'a AssignmentTarget<'a>,
    mut visit: impl FnMut(Leaf<'a>) -> ControlFlow<()>,
) -> ControlFlow<()> {
    let target = |candidate: &'a AssignmentTargetMaybeDefault<'a>| match candidate {
        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(default) => {
            Some(&default.binding)
        }
        other => other.as_assignment_target(),
    };
    let mut pending = vec![root];
    while let Some(next) = pending.pop() {
        match next {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                visit(Leaf::Identifier(id))?;
            }
            AssignmentTarget::ArrayAssignmentTarget(array) => {
                pending.extend(array.elements.iter().flatten().filter_map(target));
                pending.extend(array.rest.iter().map(|rest| &rest.target));
            }
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                pending.extend(object.rest.iter().map(|rest| &rest.target));
                for property in &object.properties {
                    match property {
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                            pending.extend(target(&p.binding));
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(p) => {
                            visit(Leaf::Identifier(&p.binding))?;
                        }
                    }
                }
            }
            target => visit(Leaf::Target(target))?,
        }
    }
    ControlFlow::Continue(())
}

pub(super) enum WriteTarget<'a> {
    Assignment(&'a AssignmentTarget<'a>),
    #[cfg(feature = "development-rules")]
    Update(&'a oxc::ast::ast::SimpleAssignmentTarget<'a>),
    Delete(&'a Expression<'a>),
}

pub(super) fn write_target(kind: AstKind<'_>) -> Option<WriteTarget<'_>> {
    match kind {
        AstKind::AssignmentExpression(assignment) => {
            Some(WriteTarget::Assignment(&assignment.left))
        }
        #[cfg(feature = "development-rules")]
        AstKind::UpdateExpression(update) => Some(WriteTarget::Update(&update.argument)),
        AstKind::UnaryExpression(unary) if unary.operator.is_delete() => {
            Some(WriteTarget::Delete(&unary.argument))
        }
        _ => None,
    }
}

pub(super) fn writes<'a>(ctx: &TsCtx<'a>, node: AstKind<'a>) -> bool {
    match write_target(node) {
        Some(WriteTarget::Assignment(target)) => for_each_assignment_leaf(target, |leaf| {
            let protected = match leaf {
                Leaf::Identifier(id) => protected_identifier(ctx, id),
                Leaf::Target(target) => target
                    .as_member_expression()
                    .is_some_and(|m| protected_member(ctx, m)),
            };
            if protected {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .is_break(),
        Some(WriteTarget::Delete(expression)) => expression
            .get_member_expr()
            .is_some_and(|m| protected_member(ctx, m)),
        #[cfg(feature = "development-rules")]
        Some(WriteTarget::Update(_)) => false,
        None => false,
    }
}

pub(super) enum Mutation {
    Assign,
    DefineMany,
    SetProperty,
    Delete,
}

use super::values::Invocation;
impl Invocation<'_> {
    pub(super) fn mutation(&self) -> Option<Mutation> {
        match self.path.as_deref()? {
            ["Object", "assign"] | ["Object.assign"] => Some(Mutation::Assign),
            ["Object", "defineProperties"] | ["Object.defineProperties"] => {
                Some(Mutation::DefineMany)
            }
            ["Object" | "Reflect", "defineProperty"]
            | ["Reflect", "set"]
            | ["Object.defineProperty" | "Reflect.defineProperty" | "Reflect.set"] => {
                Some(Mutation::SetProperty)
            }
            ["Reflect", "deleteProperty"] | ["Reflect.deleteProperty"] => Some(Mutation::Delete),
            _ => None,
        }
    }
}
pub(super) fn call_writes<'a>(ctx: &TsCtx<'a>, call: &Invocation<'a>) -> bool {
    let Some(kind) = call.mutation() else {
        return false;
    };
    let Some(protected) = call.arg(0).and_then(|e| native(ctx, e)) else {
        return false;
    };
    let defines =
        |e| super::values::any_property(ctx, e, |p| key(ctx, &p.key).is_none_or(protected));
    match kind {
        Mutation::SetProperty | Mutation::Delete => call.arg(1).is_some_and(|e| {
            literal(ctx, e).map_or_else(|| !resolve(ctx, e).is_literal(), protected)
        }),
        Mutation::DefineMany => call.arg(1).is_some_and(defines),
        Mutation::Assign => ctx
            .counted(call.args.iter().skip(1))
            .flatten()
            .any(|e| defines(e)),
    }
}

fn observation<'a>(ctx: &TsCtx<'a>, call: &Invocation<'a>) -> bool {
    if call.unreadable_args.is_some() || call.args.len() != 2 {
        return false;
    }
    let Some(opts) = call.arg(1).and_then(|e| super::values::properties(ctx, e)) else {
        return false;
    };
    !opts.unknown
        && opts.named.len() == 1
        && opts.named.get("spy").is_some_and(|p| {
            !p.method && matches!(resolve(ctx,&p.value),Expression::BooleanLiteral(v) if v.value)
        })
}

pub(super) fn banned_mock_method(method: &str) -> bool {
    matches!(
        method,
        "stubGlobal"
            | "unstable_mockModule"
            | "importMock"
            | "createMockFromModule"
            | "genMockFromModule"
            | "setMock"
            | "replaceProperty"
            | "enableAutomock"
    )
}

fn local_class<'a>(
    ctx: &TsCtx<'a>,
    receiver: &'a Expression<'a>,
) -> Option<(&'a oxc::ast::ast::Class<'a>, bool)> {
    match resolve(ctx, receiver) {
        Expression::NewExpression(new) => {
            let id = super::values::binding_value(ctx, &new.callee).get_identifier_reference()?;
            match super::values::declaration(ctx, id)? {
                AstKind::Class(class) => Some((class, false)),
                _ => None,
            }
        }
        Expression::ThisExpression(this) => {
            let function = super::values::enclosing_functions(ctx, this.node_id.get())
                .find(|node| matches!(node.kind(), AstKind::Function(_)))?;
            let nodes = ctx.semantic.nodes();
            let AstKind::MethodDefinition(method) = nodes.parent_kind(function.id()) else {
                return None;
            };
            ctx.ancestors(method.node_id.get())
                .find_map(|node| match node.kind() {
                    AstKind::Class(class) => Some((class, method.r#static)),
                    _ => None,
                })
        }
        _ => None,
    }
}

pub(super) fn replacement_method<'a>(
    ctx: &TsCtx<'a>,
    receiver: &'a Expression<'a>,
    method: &str,
) -> bool {
    matches!(
        method,
        "mockImplementation"
            | "mockImplementationOnce"
            | "mockReturnValue"
            | "mockReturnValueOnce"
            | "mockResolvedValue"
            | "mockResolvedValueOnce"
            | "mockRejectedValue"
            | "mockRejectedValueOnce"
            | "mockReturnThis"
            | "withImplementation"
            | "mockStepResult"
            | "mockStepError"
            | "callsFake"
    ) && !own_method(ctx, receiver, method)
}

fn own_method<'a>(ctx: &TsCtx<'a>, receiver: &'a Expression<'a>, method: &str) -> bool {
    local_class(ctx, receiver).is_some_and(|(class, is_static)| {
        ctx.counted(class.body.body.iter()).any(|element| {
            matches!(element, oxc::ast::ast::ClassElement::MethodDefinition(m)
                if m.r#static == is_static && super::values::static_name(ctx, &m.key).is_some_and(|name| name == method))
        })
    })
}

// What a Sinon stub is told to do when it is called.
fn sinon_answer<'a>(
    ctx: &TsCtx<'a>,
    call: &Invocation<'a>,
    owner: &'a Expression<'a>,
    method: &str,
) -> bool {
    let by_name = match method {
        "returns" | "returnsArg" | "returnsThis" | "resolvesArg" | "resolvesThis" | "throwsArg"
        | "throwsException" => true,
        // tap asserts with `t.resolves(promise)`.
        "resolves" => !matches!(owner.get_inner_expression(), Expression::Identifier(_)),
        // Assertion libraries have these two as well.
        "rejects" | "throws" => false,
        _ if method.starts_with("yields") || method.starts_with("callsArg") => true,
        _ => return false,
    };
    // `spy.should.throws(TypeError)` asserts.
    (method != "throws" || super::no_assertionless_tests::should_subject(ctx, owner).is_none())
        && (runner(ctx, call).module == Some(SINON)
            || by_name && loads_sinon(ctx) && !own_method(ctx, owner, method))
}

fn loads_sinon(ctx: &TsCtx<'_>) -> bool {
    *ctx.resolution.loads_sinon.get_or_init(|| {
        ctx.nodes()
            .any(|node| super::values::loaded_module(ctx, node.kind()) == Some(SINON))
    })
}

// `this.sandbox.stub(rates, "tax")`
fn sandbox_member<'a>(
    ctx: &TsCtx<'a>,
    call: &Invocation<'a>,
    owner: &'a Expression<'a>,
    method: &str,
) -> bool {
    let of_sandbox = match method {
        "stub" => true,
        "replace" | "replaceGetter" | "replaceSetter" | "define" => {
            call.arg(2).is_some() && loads_sinon(ctx)
        }
        _ => return false,
    };
    // `api.stub(`/rates/${id}`, "1.1")` has an address in the first place.
    let text = |arg| {
        matches!(
            resolve(ctx, arg),
            Expression::StringLiteral(_)
                | Expression::TemplateLiteral(_)
                | Expression::BinaryExpression(_)
        )
    };
    of_sandbox
        && call.arg(0).is_some_and(|arg| !text(arg))
        && call.arg(1).is_some_and(|arg| literal(ctx, arg).is_some())
        && !own_method(ctx, owner, method)
}

pub(super) fn framework_call<'a>(ctx: &TsCtx<'a>, call: &Invocation<'a>) -> bool {
    if super::values::receiver(ctx, call.callee).is_some_and(|(owner, method)| {
        replacement_method(ctx, owner, method)
            || sinon_answer(ctx, call, owner, method)
            || sandbox_member(ctx, call, owner, method)
            || node_double(ctx, call, owner, method)
    }) {
        return true;
    }
    if let Some(parts) = &call.path {
        let origin = super::values::origin_path(ctx, call.callee).map(|(origin, _)| origin);
        return framework_path(ctx, call, origin, parts);
    }
    super::values::any_assigned_path(ctx, call.callee, |origin, path| {
        framework_path(ctx, call, Some(origin), path)
    }) || super::values::receiver(ctx, call.callee).is_some_and(|(owner, method)| {
        super::values::any_assigned_path(ctx, owner, |origin, path| {
            let mut parts = path.to_vec();
            parts.push(method);
            framework_path(ctx, call, Some(origin), &parts)
        })
    })
}

// node:test's `mock` watches a function unless it is given something to put in its place. In a helper
// that takes a test's context, only the name `mock` shows what it is.
fn node_double<'a>(
    ctx: &TsCtx<'a>,
    call: &Invocation<'a>,
    owner: &'a Expression<'a>,
    method: &str,
) -> bool {
    let watched = match method {
        "module" | "fn" => 0,
        "method" | "getter" | "setter" | "property" => 2,
        _ => return false,
    };
    let replaces = |given: Option<&'a Expression<'a>>| {
        method == "property"
            || given.is_none_or(|value| {
                !super::values::resolves_to_global(ctx, value, "undefined")
                    && super::values::properties(ctx, value).is_none()
            })
    };
    let mut given = ctx.counted(call.args.iter().skip(watched)).copied();
    (call.unreadable_args.is_some() || given.any(replaces))
        && super::values::any_value(ctx, owner, |owner| {
            super::values::receiver(ctx, owner)
                .map(|(_, name)| name)
                .or_else(|| super::values::unpacked_parameter(ctx, owner))
                .is_some_and(|name| name == "mock")
                || super::ava_contexts::contexts(ctx).mocks_through(ctx, owner)
                || super::values::origin_path(ctx, owner).is_some_and(|(_, path)| node_mock(&path))
        })
}

// `test.mock` and `mock` are the same object.
pub(super) fn node_mock(path: &[&str]) -> bool {
    matches!(path, ["node:test", .., "mock"])
}

/// Bun's own `mock` does what its `jest` does.
pub(super) fn in_jest_names<'p, 'a>(path: &'p [&'a str]) -> &'p [&'a str] {
    match path {
        ["bun:test", "mock"] => &["bun:test", "jest", "fn"],
        ["bun:test", "mock", "module"] => &["bun:test", "jest", "mock"],
        _ => path,
    }
}

fn framework_path<'a>(
    ctx: &TsCtx<'a>,
    call: &Invocation<'a>,
    origin: Option<super::values::Origin>,
    parts: &[&str],
) -> bool {
    if parts.len() == 2
        && matches!(parts[0], "vi" | "vitest" | "jest")
        && origin != Some(super::values::Origin::Global)
    {
        return false;
    }
    let given = || {
        call.template_arg
            || call.unreadable_args.is_some()
            || call
                .arg(0)
                .is_some_and(|e| !super::values::resolves_to_global(ctx, e, "undefined"))
    };
    match in_jest_names(parts) {
        [
            "@tauri-apps/api/mocks",
            "mockIPC" | "mockWindows" | "mockConvertFileSrc",
        ] => true,
        [owner, m] | ["vitest" | "@jest/globals" | "bun:test", owner, m]
            if matches!(*owner, "vi" | "vitest" | "jest") =>
        {
            match *m {
                "fn" => given(),
                "mockObject" | "mock" | "doMock" => *owner == "jest" || !observation(ctx, call),
                m => banned_mock_method(m),
            }
        }
        [SINON, "stub" | "fake" | "mock"] => given(),
        // `sinon.spy(rates.tax)` runs the real function.
        [SINON, "spy"] => {
            matches!(call.args.as_slice(), [Some(only)] if callback_kind(ctx, only).is_some())
        }
        [
            SINON,
            "replace" | "replaceGetter" | "replaceSetter" | "define" | "createStubInstance",
            ..,
        ] => true,
        _ => false,
    }
}
