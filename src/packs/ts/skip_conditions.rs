use super::no_skipped_tests::{Reach, SKIPPING_OPTIONS, Stop, switched_on, truthy};
use super::test_context::{TestOption, modifier};
use super::unreached::conditional;
use super::values::{
    Invocation, MemberKeys, call_expr, initializer, invoked, required_module, resolve, symbol,
    unwrapped,
};
use crate::engine::TsCtx;
use oxc::{
    ast::{
        AstKind,
        ast::{Expression, IdentifierReference},
    },
    semantic::{AstNode, SymbolId},
    span::GetSpan,
    syntax::{node::NodeId, operator::UnaryOperator},
};
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    mem,
};

// Per skip, a hash of the condition it is under. None where it skips every time.
pub(super) fn conditions<'a>(ctx: &TsCtx<'a>, stops: &[Stop<'a>]) -> Vec<Option<u64>> {
    let mut conditions = Conditions {
        ctx,
        held: HashMap::new(),
        varies: false,
    };
    ctx.counted(stops.iter())
        .map(|stop| match stop.reach {
            Reach::Around => conditions.in_body(stop),
            _ if stop.path.legacy_skip() => None,
            _ if stop.path.is_empty() => conditions.under(None, stop.call.callee, true),
            _ => conditions.registered(stop),
        })
        .collect()
}

struct Conditions<'c, 'a> {
    ctx: &'c TsCtx<'a>,
    held: HashMap<SymbolId, (Option<u64>, bool)>,
    // Whether a name read since this was last cleared gets a value under a condition.
    varies: bool,
}

fn hashed(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

// Where a condition decides whether a name is written, what is written is not its value.
fn read<'a>(ctx: &TsCtx<'a>, expr: &'a Expression<'a>, varying: bool) -> &'a Expression<'a> {
    if !varying {
        return resolve(ctx, expr);
    }
    let mut seen = HashSet::new();
    let mut expr = unwrapped(ctx, expr);
    while let Expression::Identifier(name) = expr
        && seen.insert(name.span)
        && let Some(given) = initializer(ctx, name)
    {
        expr = unwrapped(ctx, given);
    }
    expr
}

impl<'a> Conditions<'_, 'a> {
    fn value(&mut self, expr: &'a Expression<'a>) -> &'a Expression<'a> {
        let varying = self.varying(expr);
        read(self.ctx, expr, varying)
    }

    // Whether a condition decides what this reads, as in `let slow; if (win) slow = true;`.
    fn varying(&mut self, expr: &Expression<'a>) -> bool {
        let before = mem::take(&mut self.varies);
        self.spelled(expr.node_id(), None);
        let varying = self.varies;
        self.varies |= before;
        varying
    }

    // `further` as well as `before`, where `further` holds or does not.
    fn under(
        &mut self,
        before: Option<u64>,
        further: &'a Expression<'a>,
        mut holds: bool,
    ) -> Option<u64> {
        let ctx = self.ctx;
        let varying = self.varying(further);
        let mut further = read(ctx, further, varying);
        loop {
            further = match further {
                Expression::UnaryExpression(e) if e.operator == UnaryOperator::LogicalNot => {
                    holds = !holds;
                    read(ctx, &e.argument, varying)
                }
                // `{ skip: slow && 'too slow' }`: the reason.
                Expression::LogicalExpression(e)
                    if e.operator.is_and()
                        && truthy(ctx, read(ctx, &e.right, varying)) == Some(true) =>
                {
                    read(ctx, &e.left, varying)
                }
                _ => {
                    let spelled = self.spelled(further.node_id(), None);
                    return Some(hashed((before, holds, spelled)));
                }
            }
        }
    }

    // A hash of the syntax, without layout and comments, and with the values of a name for the name.
    // `of` is the name whose value this is: `[slow, fast] = read()` holds two.
    fn spelled(&mut self, part: NodeId, of: Option<SymbolId>) -> u64 {
        let ctx = self.ctx;
        let semantic = &ctx.semantic;
        let nodes = semantic.nodes();
        let source = semantic.source_text();
        let span = nodes.kind(part).span();
        let mut hasher = DefaultHasher::new();
        let mut depths = Vec::new();
        let comments = semantic.comments_range(span.start..span.end);
        let mut cuts = ctx
            .counted(comments)
            .map(|comment| (comment.span, None))
            .collect::<Vec<_>>();
        // Oxc numbers a node before its children, and those before its next sibling.
        let inside = (part.index()..nodes.len())
            .map(|index| nodes.get_node(NodeId::from_usize(index)))
            .take_while(|node| span.contains_inclusive(node.span()));
        for node in ctx.counted(inside) {
            let above = nodes.parent_id(node.id()).index().checked_sub(part.index());
            let above = above.and_then(|at| depths.get(at)).copied().unwrap_or(0);
            let layout = matches!(node.kind(), AstKind::ParenthesizedExpression(_));
            depths.push(above + usize::from(!layout));
            if !layout {
                (node.kind().ty(), above).hash(&mut hasher);
            }
            let set = self.sets(node.kind());
            let value = match node.kind() {
                _ if set.is_some() => u64::from(set == of),
                AstKind::StringLiteral(text) => hashed(text.value),
                AstKind::TemplateElement(text) => hashed(text.value.raw),
                AstKind::RegExpLiteral(regex) => hashed(regex.span.source_text(source)),
                // `const {slow} = env` names the key only once.
                AstKind::IdentifierName(key) => {
                    key.name.hash(&mut hasher);
                    continue;
                }
                AstKind::AssignmentTargetPropertyIdentifier(key) => {
                    key.binding.name.hash(&mut hasher);
                    continue;
                }
                AstKind::IdentifierReference(name) => match self.assigned(name) {
                    Some(values) => values,
                    None => continue,
                },
                _ => continue,
            };
            cuts.push((node.span(), Some(value)));
        }
        cuts.sort_unstable();
        ctx.record_work(span.size() as usize);
        // A comma that is not the last of its list. `const [, minor] = version` needs it.
        let mut comma = false;
        let mut keep = |from: u32, to: u32, value: Option<u64>| {
            let kept = source[from as usize..to as usize].chars();
            for c in kept.filter(|c| !c.is_whitespace() && !"(;".contains(*c)) {
                if comma && !")]}".contains(c) {
                    ','.hash(&mut hasher);
                }
                comma = c == ',';
                if !",)".contains(c) {
                    c.hash(&mut hasher);
                }
            }
            if let Some(value) = value {
                (comma, value).hash(&mut hasher);
                comma = false;
            }
        };
        let mut from = span.start;
        for (cut, value) in cuts {
            keep(from, cut.start, value);
            from = cut.end;
        }
        keep(from, span.end, None);
        hasher.finish()
    }

    // The name that this node gives a value, where the name stands for its values elsewhere.
    fn sets(&self, kind: AstKind<'a>) -> Option<SymbolId> {
        let scoping = self.ctx.semantic.scoping();
        let name = match kind {
            AstKind::BindingIdentifier(name) => name.symbol_id(),
            AstKind::IdentifierReference(name) => {
                let name = scoping.get_reference(name.reference_id());
                name.symbol_id()
                    .filter(|_| name.is_write() && !name.is_read())?
            }
            _ => return None,
        };
        self.given(scoping.symbol_declaration(name)).map(|_| name)
    }

    // Whether a declaration gives a value. None for an import and a parameter.
    fn given(&self, declared: NodeId) -> Option<bool> {
        match self.ctx.semantic.nodes().kind(declared) {
            AstKind::VariableDeclarator(name) => {
                let call = name.init.as_ref().and_then(call_expr);
                let required = call.is_some_and(|call| required_module(self.ctx, call).is_some());
                (!required).then_some(name.init.is_some())
            }
            AstKind::Function(_)
            | AstKind::Class(_)
            | AstKind::TSEnumDeclaration(_)
            | AstKind::TSNamespaceDeclaration(_) => Some(true),
            _ => None,
        }
    }

    // What this file makes of a name. None for a global, an import and a parameter.
    fn assigned(&mut self, name: &IdentifierReference<'a>) -> Option<u64> {
        let symbol = symbol(self.ctx, name)?;
        if let Some(&(held, varies)) = self.held.get(&symbol) {
            self.varies |= varies;
            return held;
        }
        // What the name stands for inside its own value.
        self.held.insert(symbol, (Some(0), false));
        let before = mem::take(&mut self.varies);
        let held = self.values(symbol);
        self.held.insert(symbol, (held, self.varies));
        self.varies |= before;
        held
    }

    // The declaration of a name and all that is written to it, each with the conditions around it.
    fn values(&mut self, name: SymbolId) -> Option<u64> {
        let ctx = self.ctx;
        let nodes = ctx.semantic.nodes();
        let scoping = ctx.semantic.scoping();
        let declared = scoping.symbol_declarations(name);
        let declared = ctx
            .counted(declared)
            .filter_map(|id| Some((id, self.given(id)?)));
        let declared = declared.collect::<Vec<_>>();
        if declared.is_empty() {
            return None;
        }
        let given = declared
            .iter()
            .filter(|(_, given)| *given)
            .map(|&(id, _)| id);
        let writes = scoping.get_resolved_references(name);
        let writes = ctx.counted(writes).filter(|name| name.is_write());
        let writes = writes.filter_map(|name| {
            let mut around = ctx.ancestors(name.node_id()).map(AstNode::id);
            around.find(|&id| {
                matches!(
                    nodes.kind(id),
                    AstKind::AssignmentExpression(_) | AstKind::UpdateExpression(_)
                )
            })
        });
        let conditional = conditional(ctx);
        let above = conditional[scoping.symbol_declaration(name).index()];
        let mut values = None;
        for part in given.chain(writes) {
            self.varies |= conditional[part.index()] > above;
            let value = self.spelled(part, Some(name));
            values = Some(hashed((values, self.around(part, Some(value)))));
        }
        values
    }

    fn in_body(&mut self, stop: &Stop<'a>) -> Option<u64> {
        // Playwright calls a function it is given for the condition.
        let given = stop.call.arg(0).map(|given| self.value(given));
        let given = match given {
            Some(Expression::TemplateLiteral(_)) | None => None,
            Some(given) if !given.is_function() && truthy(self.ctx, given) == Some(true) => None,
            Some(given) => self.under(None, given, true),
        };
        self.around(stop.skip.0, given)
    }

    // `inner` as well as the conditions that can keep control from this node.
    fn around(&mut self, id: NodeId, inner: Option<u64>) -> Option<u64> {
        let ctx = self.ctx;
        let conditional = conditional(ctx);
        let mut condition = inner;
        let mut at = ctx.semantic.nodes().get_node(id);
        for parent in ctx.ancestors(id) {
            if conditional[at.id().index()] != conditional[parent.id().index()] {
                condition = match parent.kind() {
                    AstKind::IfStatement(s) => {
                        self.under(condition, &s.test, s.consequent.node_id() == at.id())
                    }
                    AstKind::ConditionalExpression(e) => {
                        self.under(condition, &e.test, e.consequent.node_id() == at.id())
                    }
                    AstKind::LogicalExpression(e) => {
                        self.under(condition, &e.left, e.operator.is_and())
                    }
                    // `t.skip?.()` skips every time: the runner has it.
                    _ if matches!(at.kind(), AstKind::ChainExpression(_)) => condition,
                    // After a `return`, in a `case`, a loop, a `try` or its `catch`: not read further.
                    kind => {
                        let caught = matches!(at.kind(), AstKind::CatchClause(_));
                        Some(hashed((condition, kind.ty(), caught)))
                    }
                };
            }
            at = parent;
        }
        condition
    }

    fn registered(&mut self, stop: &Stop<'a>) -> Option<u64> {
        let ctx = self.ctx;
        let mut condition = None;
        if stop.path.skipped {
            condition = Some(self.chained(&stop.call)?);
        }
        let slots = stop.path.test_options(ctx, &stop.call);
        for slot in slots.into_iter().flatten() {
            match slot {
                TestOption::Object(arg, options) => {
                    let varying = self.varying(arg);
                    let object = read(ctx, arg, varying).span();
                    let mut unread = options.unknown;
                    for key in SKIPPING_OPTIONS {
                        let Some(property) = options.named.get(key) else {
                            continue;
                        };
                        // Something else brings it, as in `{...slow}`, and may not always.
                        if varying && !object.contains_inclusive(property.span) {
                            unread = true;
                            continue;
                        }
                        match switched_on(ctx, stop.path, key, self.value(&property.value)) {
                            Some(true) => return None,
                            Some(false) => {}
                            None => condition = self.under(condition, &property.value, true),
                        }
                    }
                    if unread {
                        condition = self.under(condition, arg, true);
                    }
                }
                TestOption::Opaque { at, .. } => {
                    let mut args = ctx.counted(stop.call.args.iter()).flatten();
                    let arg = args.find(|arg| arg.span().start as usize == at);
                    condition = arg.map_or(condition, |arg| self.under(condition, arg, true));
                }
                TestOption::Timeout(_) => {}
            }
        }
        condition
    }

    // `describe.skipIf(win).each(rows)`: what its modifiers are given. None where one always skips.
    fn chained(&mut self, call: &Invocation<'a>) -> Option<u64> {
        let ctx = self.ctx;
        let mut condition = None;
        let mut seen = HashSet::new();
        let mut callee = resolve(ctx, call.callee);
        while seen.insert(callee.span()) {
            let mut given = None;
            if let Some(call) = call_expr(callee) {
                let call = invoked(ctx, call);
                callee = resolve(ctx, call.callee);
                given = call.arg(0);
            } else if let Expression::TaggedTemplateExpression(tagged) = callee {
                callee = resolve(ctx, &tagged.tag);
            }
            let Some(member) = callee.get_member_expr() else {
                continue;
            };
            let key = MemberKeys(ctx).read(member);
            if let Some(key @ ("skipIf" | "runIf" | "if" | "todoIf" | "failingIf")) = key {
                let skips = !matches!(key, "runIf" | "if");
                if truthy(ctx, self.value(given?)) == Some(skips) {
                    return None;
                }
                condition = self.under(condition, given?, skips);
            } else if key.is_some_and(modifier) {
                return None;
            }
            callee = resolve(ctx, member.object());
        }
        condition
    }
}
