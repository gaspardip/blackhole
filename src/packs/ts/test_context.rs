use super::ava_contexts::{AVA, NODE, PLAYWRIGHT, VITEST, skips};
use super::no_skipped_tests::SKIPPING_OPTIONS;
use super::values::MemberKeys;
use super::values::{
    Invocation, Origin, Properties, binding_value, call_expr, declaration, initializer, invoked,
    key, origin_path, properties, resolve, resolves_to_global, symbol, unwrapped,
};
use crate::engine::{TsCtx, source_type};
use oxc::ast::{
    AstKind,
    ast::{
        ArrowFunctionBody, BindingPattern, Expression, FormalParameters, FunctionBody, Statement,
        TSFunctionType, TSType, TSTypeAnnotation,
    },
};
use oxc::span::GetSpan;
use oxc::syntax::{node::NodeId, operator::BinaryOperator, symbol::SymbolId};

/// A file whose tests run, which leaves out a type test.
pub(super) fn test_file(ctx: &TsCtx<'_>) -> bool {
    ctx.record_string_work(ctx.path.len());
    test_file_path(ctx.path) && !type_test(ctx.path)
}

// Vitest only type-checks `add.test-d.ts`, so the compiler is what fails such a test.
pub(super) fn type_test(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(stem, _)| stem.ends_with(".test-d") || stem.ends_with(".spec-d"))
}

pub(crate) fn test_file_path(path: &str) -> bool {
    let mut parts = path.rsplit(['/', '\\']);
    let file = parts.next().unwrap_or_default();
    file.split('.').any(|part| match part {
        "test" | "spec" | "test-d" | "spec-d" | "fixture" | "mock" => true,
        "setup" | "commands" => source_type(path).is_some(),
        _ => false,
    }) || parts.any(|part| {
        matches!(
            part,
            "__tests__" | "test" | "tests" | "testing" | "test-utils"
        )
    })
}

// Whether each runner takes this path by its default patterns, and what a rename that ends it says.
pub(super) fn takers(path: &str, imports: &[(String, bool)]) -> [(&'static str, bool); 7] {
    let mut folders: Vec<&str> = path.split('/').collect();
    let file = folders.pop().unwrap_or_default();
    let (name, extension) = file.rsplit_once('.').unwrap_or((file, ""));
    let script = matches!(
        extension,
        "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "mts" | "cts"
    ) && !folders.contains(&"node_modules");
    let ends = |ends: &[&str]| ends.iter().any(|end| name.ends_with(end));
    let below = |names: &[&str]| folders.iter().any(|folder| names.contains(folder));
    let imported = |module| imports.iter().any(|(name, _)| name == module);

    let hidden = path.starts_with('.') || path.contains("/.");
    let vitest = ends(&[".test", ".spec"]);
    let jest = vitest || matches!(name, "test" | "spec") || below(&["__tests__"]);
    let folder = vitest || below(&["__tests__", "test", "tests"]);
    let node = imported("node:test")
        && !hidden
        && !extension.ends_with('x')
        && (below(&["test"])
            || name == "test"
            || name.starts_with("test-")
            || ends(&[".test", "-test", "_test"]));
    let helper = folders
        .iter()
        .skip_while(|folder| !matches!(**folder, "test" | "tests"))
        .any(|folder| matches!(folder.trim_end_matches('s'), "helper" | "fixture"));
    let ava = imported("ava")
        && !hidden
        && !name.starts_with('_')
        && !helper
        && (folder
            || name.starts_with("test-")
            || name == "test" && matches!(folders[..], [] | ["src" | "source"]));
    // A project has to configure AVA before it reads TypeScript.
    let plain_ava = ava && matches!(extension, "js" | "mjs" | "cjs");
    [
        ("`node --test` no longer takes it by default", node),
        ("AVA no longer takes it by default", plain_ava),
        ("AVA no longer takes it by default", ava),
        ("Vitest no longer takes it by default", vitest),
        ("Jest no longer takes it by default", jest),
        ("its name and folder no longer mark it as a test", folder),
        (
            "a name starts with a dot, which Mocha's patterns skip",
            folder && !hidden,
        ),
    ]
    .map(|(note, takes)| (note, script && takes))
}

pub(super) fn is_test(name: &str) -> bool {
    matches!(name, "it" | "test" | "specify")
}
fn single_statement<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Statement<'a>> {
    if !body.directives.is_empty() {
        return None;
    }
    let [statement] = body.statements.as_slice() else {
        return None;
    };
    Some(statement)
}
fn callback_value<'a>(
    callback: &'a Expression<'a>,
    statement: fn(&'a Statement<'a>) -> Option<&'a Expression<'a>>,
) -> Option<&'a Expression<'a>> {
    let body = match callback {
        Expression::FunctionExpression(f) => f.body.as_deref()?,
        Expression::ArrowFunctionExpression(f) => match &f.body {
            ArrowFunctionBody::FunctionBody(b) => b,
            other => return other.as_expression(),
        },
        _ => return None,
    };
    statement(single_statement(body)?)
}
fn expression_statement<'a>(s: &'a Statement<'a>) -> Option<&'a Expression<'a>> {
    match s {
        Statement::ExpressionStatement(s) => Some(&s.expression),
        _ => None,
    }
}
pub(super) fn single_effect<'a>(callback: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    callback_value(callback, expression_statement)
}
pub(super) fn single_value<'a>(callback: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    callback_value(callback, |s| match s {
        Statement::ReturnStatement(r) => r.argument.as_ref(),
        _ => expression_statement(s),
    })
}
pub(super) fn single_return<'a>(callback: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    // A generator returns an iterator, and a parameter default or pattern can throw first.
    let plain = |params: &FormalParameters<'_>| {
        params.rest.is_none()
            && params.items.iter().all(|p| {
                p.initializer.is_none() && matches!(p.pattern, BindingPattern::BindingIdentifier(_))
            })
    };
    match callback {
        Expression::FunctionExpression(f) if f.generator || !plain(&f.params) => return None,
        Expression::ArrowFunctionExpression(f) if !plain(&f.params) => return None,
        _ => {}
    }
    callback_value(callback, |s| match s {
        Statement::ReturnStatement(r) => r.argument.as_ref(),
        _ => None,
    })
}
pub(super) fn suite(name: &str) -> bool {
    matches!(name, "describe" | "suite" | "context")
}

pub(super) fn modifier(name: &str) -> bool {
    matches!(
        name,
        "skip"
            | "only"
            | "todo"
            | "skipIf"
            | "runIf"
            | "if"
            | "todoIf"
            | "failingIf"
            | "fixme"
            | "fail"
            | "fails"
            | "failing"
            | "expectFailure"
    )
}

// Members that return the function to register with. Bun has `if`, `serialIf` and more like them.
fn factory(name: &str) -> bool {
    matches!(
        name,
        "each" | "for" | "extend" | "override" | "scoped" | "if"
    ) || name.ends_with("If")
}

// Modules that export chai: assertions, and nothing that registers a test.
pub(super) const CHAI: [&str; 3] = ["chai", "@esm-bundle/chai", "@open-wc/testing"];

// `tspl(t, { plan: 1 })` returns the methods of `node:assert`, counted against the plan.
pub(super) const TSPL: &str = "@matteo.collina/tspl";

pub(super) const SINON: &str = "sinon";

#[derive(Clone, Copy, Default, PartialEq)]
enum ModuleRoot {
    #[default]
    None,
    DefaultTest,
    CallableTest,
    AvaTest,
    Tspl,
    Sinon,
    Unknown,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum OptionSyntax {
    #[default]
    Named,
    Flexible,
    Node,
    Playwright,
    Ava,
}

#[derive(Clone, Copy, PartialEq)]
enum Registration {
    Test,
    Suite,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Runner<'a> {
    prefix: [&'a str; 3],
    length: usize,
    module_root: ModuleRoot,
    option_syntax: OptionSyntax,
    pub(super) module: Option<&'a str>,
    pub(super) last: Option<&'a str>,
    registers: Option<Registration>,
    pub(super) skipped: bool,
    pub(super) skip_at: Option<usize>,
    pub(super) todo: bool,
}
impl<'a> Runner<'a> {
    pub(super) fn from_path(ctx: &TsCtx<'_>, origin: Origin, parts: &[&'a str]) -> Option<Self> {
        let mut result = Self {
            option_syntax: match (origin, parts.first().copied()) {
                (Origin::Global, _) | (_, Some("vitest")) => OptionSyntax::Flexible,
                (_, Some("node:test")) => OptionSyntax::Node,
                (_, Some("@playwright/test")) => OptionSyntax::Playwright,
                (_, Some("ava")) => OptionSyntax::Ava,
                _ => OptionSyntax::Named,
            },
            module: parts.first().copied().filter(|_| origin != Origin::Global),
            ..Self::default()
        };
        let names = match (origin, parts) {
            (Origin::Global, names)
            | (_, names @ ["node:timers/promises" | "timers/promises", ..]) => names,
            (Origin::Required, ["node:test", rest @ ..]) => {
                result.push("test");
                result.module_root = ModuleRoot::CallableTest;
                rest
            }
            // Up to AVA 7 the module is `test` itself, and so is its `default`.
            (Origin::Required, ["ava", rest @ ..]) => {
                result.push("test");
                result.module_root = ModuleRoot::AvaTest;
                rest
            }
            (_, ["node:test" | "@playwright/test" | "ava", rest @ ..]) => {
                result.module_root = ModuleRoot::DefaultTest;
                rest
            }
            (_, ["vitest" | "@jest/globals" | "bun:test" | "mocha", rest @ ..]) => rest,
            (_, [module, rest @ ..]) if CHAI.contains(module) => {
                rest.strip_prefix(&["default"]).unwrap_or(rest)
            }
            (
                _,
                [
                    "node:assert" | "node:assert/strict" | "assert" | "assert/strict",
                    rest @ ..,
                ],
            ) => {
                result.push("assert");
                rest.strip_prefix(&["default"]).unwrap_or(rest)
            }
            (_, [TSPL, rest @ ..]) => {
                result.module_root = ModuleRoot::Tspl;
                rest
            }
            (_, [SINON, rest @ ..]) => {
                result.module_root = ModuleRoot::Sinon;
                rest
            }
            _ => return None,
        };
        for name in ctx.counted(names.iter()) {
            result.push(name);
        }
        Some(result)
    }

    fn push(&mut self, name: &'a str) {
        match (self.module_root, name) {
            (ModuleRoot::AvaTest, "default")
            | (ModuleRoot::Tspl, "default" | "tspl")
            // `sinon.createSandbox().assert`
            | (ModuleRoot::Sinon, "default" | "createSandbox" | "sandbox" | "create")
            | (ModuleRoot::Unknown, _) => return,
            (ModuleRoot::Sinon, "assert") => (),
            // `p.end()`, `p.completed.then(f)` and `p.then(f)` wait for the plan.
            (ModuleRoot::Tspl, "end" | "completed" | "then")
            // `sinon.stub().assert`, `sinon.test`
            | (ModuleRoot::Sinon, _) => {
                self.module_root = ModuleRoot::Unknown;
                return;
            }
            (ModuleRoot::Tspl, _) => {
                self.module_root = ModuleRoot::None;
                self.push("assert");
            }
            _ => (),
        }
        // Only Playwright's `test`, also an extended one, has an `expect`: `test.step.expect?.()` does nothing.
        let itself = |last: &str| is_test(last) || last == "extend";
        if name == "expect" && self.test() && self.is_playwright() && self.last.is_some_and(itself)
        {
            self.length = 0;
        }
        let root = std::mem::take(&mut self.module_root);
        // node:test exports `skip`, `todo`, `only` and `expectFailure` beside `test`, and
        // `getTestContext().skip()` works like Playwright's `test.info().skip()`.
        if root == ModuleRoot::DefaultTest && (modifier(name) || name == "getTestContext") {
            self.push("test");
        }
        if root == ModuleRoot::CallableTest
            && matches!(
                name,
                "default"
                    | "test"
                    | "it"
                    | "describe"
                    | "suite"
                    | "before"
                    | "after"
                    | "beforeEach"
                    | "afterEach"
                    | "mock"
                    | "assert"
                    | "run"
            )
        {
            self.length = 0;
        }
        let name = if root != ModuleRoot::None && name == "default" {
            "test"
        } else {
            name
        };
        if let Some(slot) = self.prefix.get_mut(self.length) {
            *slot = name;
        }
        // Any other member, such as `test.setTimeout` or `test.step`, registers no test.
        let kept = modifier(name)
            || factory(name)
            || matches!(name, "concurrent" | "sequential" | "serial" | "macro");
        self.registers = match self.registers {
            None if self.length == 0 && is_test(name) => Some(Registration::Test),
            None if self.length == 0 && suite(name) => Some(Registration::Suite),
            // `test.describe`, `test.extend(...).describe.serial`
            Some(Registration::Test) if suite(name) => Some(Registration::Suite),
            Some(Registration::Test) if is_test(name) || kept => Some(Registration::Test),
            Some(Registration::Suite) if kept || matches!(name, "parallel" | "shuffle") => {
                Some(Registration::Suite)
            }
            _ => None,
        };
        self.skipped |= self.length > 0 && modifier(name);
        self.todo |= name == "todo";
        self.length += 1;
        self.last = Some(name);
    }
    pub(super) fn short(&self) -> Option<&[&'a str]> {
        self.prefix.get(..self.length)
    }
    pub(super) fn first(&self) -> Option<&&'a str> {
        (self.length > 0).then_some(&self.prefix[0])
    }
    pub(super) fn is_empty(&self) -> bool {
        self.length == 0
    }
}
impl<const N: usize> PartialEq<[&str; N]> for Runner<'_> {
    fn eq(&self, other: &[&str; N]) -> bool {
        self.short() == Some(other.as_slice())
    }
}

pub(super) fn runner<'a>(ctx: &TsCtx<'a>, call: &Invocation<'a>) -> Runner<'a> {
    let mut e = call.callee;
    let mut steps = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut unpacked = false;
    let mut result = loop {
        e = resolve(ctx, e);
        let span = e.span();
        if let Some(result) = ctx.resolution.runners.borrow().get(&span) {
            break *result;
        }
        if !seen.insert(span) {
            return Runner::default();
        }
        if let Some(m) = e.get_member_expr()
            && let Some(key) = MemberKeys(ctx).read(m)
            // `origin_path` knows what a default export holds.
            && (key != "default" || resolve(ctx, m.object()).get_member_expr().is_some())
        {
            let at = super::values::member_span(ctx, m).start as usize;
            steps.push((span, Some((key, at))));
            e = m.object();
            continue;
        }
        if let Some((origin, parts)) = origin_path(ctx, e) {
            let Some(result) = Runner::from_path(ctx, origin, &parts) else {
                return Runner::default();
            };
            ctx.resolution.runners.borrow_mut().insert(span, result);
            break result;
        }
        // `const { equal } = tspl(t)`
        if let Some((object, key)) = super::values::receiver(ctx, e) {
            steps.push((span, Some((key, span.start as usize))));
            unpacked |= e.get_member_expr().is_none();
            e = object;
            continue;
        }
        if let Some(c) = call_expr(e) {
            steps.push((span, None));
            e = invoked(ctx, c).callee;
            continue;
        }
        if let Expression::TaggedTemplateExpression(t) = e {
            steps.push((span, None));
            e = &t.tag;
            continue;
        }
        return Runner::default();
    };
    if unpacked && ![Some(TSPL), Some(SINON)].contains(&result.module) {
        return Runner::default();
    }
    let mut cache = ctx.resolution.runners.borrow_mut();
    for (span, key) in ctx.counted(steps.into_iter().rev()) {
        if let Some((key, at)) = key {
            if modifier(key) {
                result.skip_at = Some(at);
            }
            result.push(key);
        }
        cache.insert(span, result);
    }
    result
}

impl Runner<'_> {
    pub(super) fn test(&self) -> bool {
        self.first().is_some_and(|name| is_test(name))
    }
    pub(super) fn test_not_hook(&self) -> bool {
        self.test() && !self.hook()
    }
    // Whether a call on this path registers a test. `test.each` does not: calling its result does.
    pub(super) fn case<'a>(&self, callee: &'a Expression<'a>) -> bool {
        self.registers == Some(Registration::Test) && !self.factory(callee)
    }
    // Takes the callee an `Invocation` holds, which is already resolved.
    pub(super) fn factory<'a>(&self, callee: &'a Expression<'a>) -> bool {
        self.last.is_some_and(factory)
            && call_expr(callee).is_none()
            && !matches!(callee, Expression::TaggedTemplateExpression(_))
    }
    // Whether this path leads to a test or a suite, not to a hook or a step.
    pub(super) fn registers(&self) -> bool {
        self.registers.is_some()
    }
    pub(super) fn test_or_suite(&self) -> bool {
        self.test() || self.first().is_some_and(|name| suite(name))
    }
    pub(super) fn test_or_hook(&self) -> bool {
        self.test() || self.hook()
    }

    pub(super) fn legacy_skip(&self) -> bool {
        matches!(
            self.first().copied(),
            Some("xit" | "xtest" | "xspecify" | "xdescribe" | "xcontext" | "fit" | "fdescribe")
        )
    }

    // Whether calling `name` on the callback's parameter at `index` skips the test or expects it to
    // fail. Vitest hands `test.for` the row first and `test.each` nothing but rows.
    pub(super) fn context_skips(&self, index: usize, name: &str) -> bool {
        self.context()
            .is_some_and(|(at, held)| at == index && skips(held, name))
    }

    fn context_index(&self) -> Option<usize> {
        let index = match (self.option_syntax, self.last) {
            (OptionSyntax::Flexible, Some("each")) => return None,
            (OptionSyntax::Playwright, _) | (OptionSyntax::Flexible, Some("for")) => 1,
            (OptionSyntax::Node | OptionSyntax::Flexible, _) => 0,
            _ => return None,
        };
        self.test_or_hook().then_some(index)
    }

    // The parameter that brings a callback its assertions, and the module that defines them.
    pub(super) fn context(&self) -> Option<(usize, &'static [&'static str])> {
        match self.option_syntax {
            OptionSyntax::Ava => self.test_not_hook().then_some((0, AVA)),
            OptionSyntax::Flexible => Some((self.context_index()?, VITEST)),
            OptionSyntax::Node => Some((self.context_index()?, NODE)),
            OptionSyntax::Playwright => Some((self.context_index()?, PLAYWRIGHT)),
            OptionSyntax::Named => None,
        }
    }

    pub(super) fn is_playwright(&self) -> bool {
        self.option_syntax == OptionSyntax::Playwright
    }

    pub(super) fn is_ava(&self) -> bool {
        self.option_syntax == OptionSyntax::Ava
    }

    // `test.macro(implementation)` declares a body that each registration using it runs.
    pub(super) fn ava_macro(&self) -> bool {
        self.is_ava() && *self == ["test", "macro"]
    }

    pub(super) fn hook(&self) -> bool {
        let named = |name: &str| {
            matches!(
                name,
                "before"
                    | "beforeEach"
                    | "beforeAll"
                    | "after"
                    | "afterEach"
                    | "afterAll"
                    | "setup"
                    | "suiteSetup"
                    | "teardown"
                    | "suiteTeardown"
            )
        };
        // `test.serial.before`, `test.afterEach.always.skip`
        if self.is_ava() {
            return self.test()
                && self.prefix[1..self.length.min(3)]
                    .iter()
                    .copied()
                    .any(named);
        }
        self.last.is_some_and(named) && (self.length == 1 || self.test())
    }
}

pub(super) enum TestOption<'a> {
    Object(&'a Expression<'a>, Properties<'a>),
    Opaque { at: usize, before_callback: bool },
    Timeout(usize),
}

fn declared_signature(decl: AstKind<'_>) -> Option<&TSFunctionType<'_>> {
    let annotation = match decl {
        AstKind::FormalParameter(p) => p.type_annotation.as_deref(),
        AstKind::VariableDeclarator(v) => v.type_annotation.as_deref(),
        _ => None,
    }?;
    match annotation.type_annotation.without_parenthesized() {
        TSType::TSFunctionType(f) => Some(f),
        _ => None,
    }
}

fn declared_callback(ctx: &TsCtx<'_>, expr: &Expression<'_>) -> bool {
    expr.get_identifier_reference()
        .and_then(|id| declaration(ctx, id))
        .is_some_and(|decl| {
            matches!(decl, AstKind::Function(_)) || declared_signature(decl).is_some()
        })
}

fn callback<'a>(ctx: &TsCtx<'a>, mut expr: &'a Expression<'a>, syntax: OptionSyntax) -> bool {
    let mut seen = std::collections::HashSet::new();
    loop {
        let value = resolve(ctx, expr);
        if value.is_function() || declared_callback(ctx, value) || declared_callback(ctx, expr) {
            return true;
        }
        let Some(member) = call_expr(value)
            .and_then(|call| resolve(ctx, &call.callee).get_member_expr())
            .filter(|m| MemberKeys(ctx).read(m) == Some("bind"))
        else {
            return false;
        };
        if !seen.insert(value.span()) {
            return false;
        }
        expr = member.object();
        if syntax == OptionSyntax::Node
            && origin_path(ctx, expr).is_some_and(|(origin, path)| {
                origin == Origin::Module
                    && matches!(
                        path.split_first(),
                        Some((
                            &("node:assert" | "node:assert/strict" | "assert" | "assert/strict"),
                            ["equal"] | ["default" | "strict", "equal"]
                        ))
                    )
            })
        {
            return true;
        }
    }
}

fn string_type(annotation: &TSTypeAnnotation<'_>) -> bool {
    matches!(
        annotation.type_annotation.without_parenthesized(),
        TSType::TSStringKeyword(_)
    )
}

fn annotated_string_title<'a>(ctx: &TsCtx<'a>, mut expr: &'a Expression<'a>) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut annotated = false;
    loop {
        let value = unwrapped(ctx, expr);
        let Some(id) = value.get_identifier_reference() else {
            return annotated && value.is_function();
        };
        if !seen.insert(id.span) {
            return false;
        }
        let Some(decl) = declaration(ctx, id) else {
            return annotated && symbol(ctx, id).is_none();
        };
        let init = match decl {
            AstKind::VariableDeclarator(v)
                if matches!(v.id, BindingPattern::BindingIdentifier(_)) =>
            {
                v.init.as_ref()
            }
            AstKind::FormalParameter(p)
                if matches!(p.pattern, BindingPattern::BindingIdentifier(_)) =>
            {
                p.initializer.as_deref()
            }
            AstKind::Function(_)
            | AstKind::ImportSpecifier(_)
            | AstKind::ImportDefaultSpecifier(_)
            | AstKind::ImportNamespaceSpecifier(_) => return annotated,
            _ => return false,
        };
        annotated |= declared_signature(decl).is_some_and(|f| string_type(&f.return_type));
        let Some(init) = init else {
            return annotated;
        };
        if !annotated
            && matches!(decl, AstKind::FormalParameter(_))
            && initializer(ctx, id).is_none()
        {
            return false;
        }
        expr = init;
    }
}

fn returns_string<'a>(ctx: &TsCtx<'a>, expr: &'a Expression<'a>) -> bool {
    let Some(call) = call_expr(expr) else {
        return false;
    };
    if annotated_string_title(ctx, &call.callee) {
        return true;
    }
    let function = match binding_value(ctx, &call.callee) {
        Expression::Identifier(id) => declaration(ctx, id),
        Expression::FunctionExpression(f) => Some(AstKind::Function(f)),
        Expression::ArrowFunctionExpression(f) => Some(AstKind::ArrowFunctionExpression(f)),
        _ => None,
    };
    function
        .filter(|kind| match kind {
            AstKind::Function(f) => !f.r#async && !f.generator,
            AstKind::ArrowFunctionExpression(f) => !f.r#async,
            _ => false,
        })
        .and_then(super::function_types::returns)
        .is_some_and(string_type)
}

fn string_title<'a>(ctx: &TsCtx<'a>, arg: &'a Expression<'a>) -> bool {
    let mut pending = vec![arg];
    let mut seen = std::collections::HashSet::new();
    while let Some(expr) = pending.pop() {
        let expr = unwrapped(ctx, expr);
        if !seen.insert(expr.span()) {
            continue;
        }
        if let Some(id) = expr.get_identifier_reference()
            && let Some(kind @ (AstKind::VariableDeclarator(_) | AstKind::FormalParameter(_))) =
                declaration(ctx, id)
            && let Some(binding) = super::function_types::direct_binding(kind)
        {
            if binding.annotation.is_some_and(string_type) {
                return true;
            }
            if let Some(init) = binding.initializer
                && unwrapped(ctx, init).get_identifier_reference().is_some()
                && symbol(ctx, id)
                    .is_some_and(|s| ctx.semantic.scoping().symbol_flags(s).is_const_variable())
            {
                pending.push(init);
            }
        }
        let value = resolve(ctx, expr);
        match value {
            Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => return true,
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Addition => {
                pending.extend([&b.right, &b.left]);
            }
            _ if call_expr(value)
                .is_some_and(|call| resolves_to_global(ctx, &call.callee, "String")) =>
            {
                return true;
            }
            _ if returns_string(ctx, value) => return true,
            // `describe(Store.name, ...)`: what a class or a function is called.
            _ if value
                .get_member_expr()
                .is_some_and(|member| MemberKeys(ctx).read(member) == Some("name")) =>
            {
                return true;
            }
            _ => (),
        }
    }
    false
}

// Whether the file writes one of these options in an object, or a key that cannot be read.
fn may_write(ctx: &TsCtx<'_>, names: &[&str]) -> bool {
    let written = ctx.resolution.object_keys.get_or_init(|| {
        let properties = ctx.nodes().filter_map(|node| match node.kind() {
            AstKind::ObjectProperty(property) => Some(key(ctx, &property.key)),
            _ => None,
        });
        properties.collect()
    });
    written.contains(&None) || names.iter().any(|&name| written.contains(&Some(name)))
}

impl<'a> Runner<'a> {
    pub(super) fn test_options(
        self,
        ctx: &TsCtx<'a>,
        call: &Invocation<'a>,
    ) -> [Option<TestOption<'a>>; 2] {
        // AVA has no per-test options: it hands trailing arguments to the implementation.
        // `getTestContext().diagnostic()` is no test, only its `test()` is.
        if self.is_ava() || self.prefix[1] == "getTestContext" && self.last != Some("test") {
            return [None, None];
        }
        let object = |arg| properties(ctx, arg).map(|props| TestOption::Object(arg, props));
        let is_callback = |arg| callback(ctx, arg, self.option_syntax);
        let absent = |arg| resolves_to_global(ctx, resolve(ctx, arg), "undefined");
        let opaque = |arg| {
            let value = resolve(ctx, arg);
            !value.is_literal()
                && !matches!(value, Expression::TemplateLiteral(_))
                && !absent(arg)
                && !is_callback(arg)
        };
        let imported =
            |arg| origin_path(ctx, arg).is_some_and(|(origin, _)| origin != Origin::Global);
        let [first, second, third] = [call.arg(0), call.arg(1), call.arg(2)];
        if (self.option_syntax == OptionSyntax::Node
            || self.option_syntax == OptionSyntax::Flexible && self.length == 1)
            && let Some(first) = first
        {
            if let Some(options) = object(first) {
                return [Some(options), None];
            }
            if self.option_syntax == OptionSyntax::Node
                && third.is_none()
                && second.is_some_and(is_callback)
                && opaque(first)
                && !string_title(ctx, first)
            {
                let at = first.span().start as usize;
                if imported(first) || may_write(ctx, &SKIPPING_OPTIONS) {
                    return [
                        Some(TestOption::Opaque {
                            at,
                            before_callback: true,
                        }),
                        None,
                    ];
                }
                if may_write(ctx, &["retry", "timeout"]) {
                    return [Some(TestOption::Timeout(at)), None];
                }
            }
        }
        let mut options = second.and_then(object);
        if options.is_none()
            && matches!(
                self.option_syntax,
                OptionSyntax::Node | OptionSyntax::Flexible
            )
        {
            let before_callback = third.is_some_and(is_callback);
            let titled = !first.is_some_and(|arg| {
                is_callback(arg)
                    || self.option_syntax == OptionSyntax::Node
                        && imported(arg)
                        && !string_title(ctx, arg)
            });
            // Alone after a title, it may be the body.
            let may_be_body = titled
                && !before_callback
                && !third.is_some_and(|arg| may_hold_function(ctx, arg))
                && call.unreadable_args.is_none();
            if let Some(arg) = second
                && (self.length == 1 || before_callback)
                && opaque(arg)
                && (!may_be_body || may_write(ctx, &SKIPPING_OPTIONS))
            {
                options = Some(TestOption::Opaque {
                    at: arg.span().start as usize,
                    before_callback,
                });
            } else if self.length == 1
                && call.args.len() <= 1
                && let Some(spread) = call.unreadable_args
            {
                options = Some(TestOption::Opaque {
                    at: spread.start as usize,
                    before_callback: false,
                });
            }
        }
        let timeout = third.and_then(|arg| {
            if matches!(
                self.option_syntax,
                OptionSyntax::Node | OptionSyntax::Playwright
            ) {
                return None;
            }
            object(arg).or_else(|| {
                let second = second.filter(|_| !matches!(options, Some(TestOption::Object(..))))?;
                let read = if is_callback(arg) {
                    // Bun takes its options before the body too, and has none that skips.
                    (self.module == Some("bun:test")).then_some(second)?
                } else {
                    arg
                };
                (!absent(read)).then(|| TestOption::Timeout(read.span().start as usize))
            })
        });
        [options, timeout]
    }
}

pub(super) fn callback_kind<'a>(ctx: &TsCtx<'a>, arg: &'a Expression<'a>) -> Option<AstKind<'a>> {
    match resolve(ctx, arg) {
        Expression::ArrowFunctionExpression(f) => Some(AstKind::ArrowFunctionExpression(f)),
        Expression::FunctionExpression(f) => Some(AstKind::Function(f)),
        Expression::Identifier(id) => {
            declaration(ctx, id).filter(|kind| matches!(kind, AstKind::Function(_)))
        }
        _ => None,
    }
}

pub(super) fn callback_body(kind: AstKind<'_>) -> Option<oxc::span::Span> {
    match kind {
        AstKind::ArrowFunctionExpression(f) => Some(f.body.span()),
        AstKind::Function(f) => Some(f.body.as_ref()?.span),
        _ => None,
    }
}

pub(super) fn parameters(function: AstKind<'_>) -> Option<&FormalParameters<'_>> {
    match function {
        AstKind::Function(f) => Some(&f.params),
        AstKind::ArrowFunctionExpression(f) => Some(&f.params),
        _ => None,
    }
}

pub(super) fn returned_values<'a>(
    ctx: &TsCtx<'a>,
    function: NodeId,
    pending: &mut Vec<&'a Expression<'a>>,
) {
    for (id, node) in ctx.nodes_with_ids() {
        if let AstKind::ReturnStatement(ret) = node.kind()
            && let Some(arg) = &ret.argument
            && super::values::enclosing_functions(ctx, id)
                .next()
                .is_some_and(|n| n.id() == function)
        {
            pending.push(arg);
        }
    }
}

// A value missing here reads as no body: its test is reported, but options before it are missed.
fn may_hold_function<'a>(ctx: &TsCtx<'a>, expr: &'a Expression<'a>) -> bool {
    let mut pending = vec![expr];
    let mut seen = std::collections::HashSet::new();
    while let Some(expr) = pending.pop() {
        let value = resolve(ctx, expr);
        if !seen.insert(value.span()) {
            continue;
        }
        let holds = match value {
            Expression::Identifier(_) => !["undefined", "NaN", "Infinity"]
                .iter()
                .any(|name| resolves_to_global(ctx, value, name)),
            // `new Proxy(body, {})`
            Expression::TaggedTemplateExpression(_)
            | Expression::AssignmentExpression(_)
            | Expression::NewExpression(_) => true,
            _ => {
                value.is_function()
                    || call_expr(value).is_some()
                    || value.get_member_expr().is_some()
            }
        };
        if holds {
            return true;
        }
        pending.extend(super::values::alternatives(value));
    }
    false
}

fn declares_ava_macro<'a>(ctx: &TsCtx<'a>, value: &'a Expression<'a>) -> bool {
    call_expr(resolve(ctx, value)).is_some_and(|call| runner(ctx, &invoked(ctx, call)).ava_macro())
}

impl<'a> Invocation<'a> {
    // The arguments that can be the body this runner calls.
    pub(super) fn callbacks(
        &self,
        ctx: &TsCtx<'a>,
        runner: Runner<'a>,
    ) -> impl Iterator<Item = &'a Expression<'a>> {
        let is_node = runner.option_syntax == OptionSyntax::Node;
        let known = if runner.is_ava() {
            Some(self.ava_implementation(ctx, runner))
        } else {
            // node:test runs the `fn` of its options in place of a function passed beside them.
            self.node_options(ctx, runner)
                .and_then(|options| options.named.get("fn").map(|body| Some(&body.value)))
        };
        let called = if runner.case(self.callee) {
            // Only node:test takes a body first, and after its options it calls one argument.
            let first = self.arg(0).filter(|_| is_node);
            let title = first.is_none_or(|first| string_title(ctx, first));
            let options = first.is_some_and(|first| properties(ctx, first).is_some());
            usize::from(title)..if options { 2 } else { 3 }
        } else {
            0..self.args.len()
        };
        let all = known.is_none().then(|| {
            ctx.counted(self.args.iter())
                .take(called.end)
                .skip(called.start)
                .flatten()
                .copied()
        });
        known.flatten().into_iter().chain(all.into_iter().flatten())
    }

    // The object node:test reads as the options of a test or a suite. A hook ignores its `fn`.
    fn node_options(&self, ctx: &TsCtx<'a>, runner: Runner<'a>) -> Option<Properties<'a>> {
        if runner.option_syntax != OptionSyntax::Node || runner.hook() {
            return None;
        }
        [self.arg(0), self.arg(1)]
            .into_iter()
            .flatten()
            .find_map(|arg| properties(ctx, arg))
    }

    // Whether this case has no body to run. Vitest, Mocha and node:test pass such a test.
    pub(super) fn bodyless(&self, ctx: &TsCtx<'a>, runner: Runner<'a>) -> bool {
        !runner.is_ava()
            && self.unreadable_args.is_none()
            && !self
                .callbacks(ctx, runner)
                .any(|arg| may_hold_function(ctx, arg))
            && !self
                .node_options(ctx, runner)
                .is_some_and(|options| options.unknown)
    }

    // AVA runs `test([title], implementation, ...data)`, and the data may hold functions.
    fn ava_implementation(
        &self,
        ctx: &TsCtx<'a>,
        runner: Runner<'a>,
    ) -> Option<&'a Expression<'a>> {
        let first = self.arg(0)?;
        if runner.ava_macro() {
            return Some(
                properties(ctx, first)
                    .and_then(|object| object.named.get("exec").map(|exec| &exec.value))
                    .unwrap_or(first),
            );
        }
        if string_title(ctx, first) || self.presumes_title(ctx, runner) {
            self.arg(1)
        } else {
            Some(first)
        }
    }

    pub(super) fn presumes_title(&self, ctx: &TsCtx<'a>, runner: Runner<'a>) -> bool {
        runner.is_ava()
            && self.arg(0).is_some_and(|first| {
                callback_kind(ctx, first).is_none()
                    && properties(ctx, first).is_none()
                    && !declares_ava_macro(ctx, first)
                    && !string_title(ctx, first)
            })
    }

    pub(super) fn test_body(&self, ctx: &TsCtx<'a>, runner: Runner<'a>) -> Option<oxc::span::Span> {
        self.callbacks(ctx, runner)
            .find_map(|arg| callback_kind(ctx, arg).and_then(callback_body))
    }
}
pub(super) fn enclosing_runners<'ctx, 'a>(
    ctx: &'ctx TsCtx<'a>,
    id: oxc::syntax::node::NodeId,
) -> impl Iterator<Item = Runner<'a>> + 'ctx {
    super::values::enclosing_functions(ctx, id).map(|f| {
        callback_sites(ctx, f.id())
            .max_by_key(CallbackSite::test)
            .map_or_else(Runner::default, |site| site.runner)
    })
}

#[derive(Clone, Copy)]
pub(super) struct CallbackSite<'a> {
    pub(super) runner: Runner<'a>,
}

impl CallbackSite<'_> {
    pub(super) fn test(&self) -> bool {
        self.runner.test_not_hook()
    }
}

pub(super) fn callback_owner(runner: Runner<'_>) -> bool {
    runner.test_or_suite() || runner.hook()
}

pub(super) fn callback_sites<'ctx, 'a>(
    ctx: &'ctx TsCtx<'a>,
    function: NodeId,
) -> impl Iterator<Item = CallbackSite<'a>> + 'ctx {
    let direct = super::values::enclosing_call(ctx, function).and_then(|call| {
        let runner = runner(ctx, &call);
        (callback_owner(runner)
            && call
                .callbacks(ctx, runner)
                .any(|arg| callback_kind(ctx, arg).is_some_and(|kind| kind.node_id() == function)))
        .then_some(CallbackSite { runner })
    });
    let named = direct
        .is_none()
        .then(|| {
            ctx.resolution
                .named_callbacks
                .get_or_init(|| {
                    let mut sites = std::collections::HashMap::<_, Vec<_>>::new();
                    for node in ctx.nodes() {
                        let Some(site) = super::values::site(ctx, node.kind()) else {
                            continue;
                        };
                        let runner = runner(ctx, &site.call);
                        if !callback_owner(runner) {
                            continue;
                        }
                        // Inline callbacks are found directly; this map adds named ones and those inside an object.
                        for arg in site.call.callbacks(ctx, runner) {
                            if let Some(callback) = callback_kind(ctx, arg) {
                                sites
                                    .entry(callback.node_id())
                                    .or_default()
                                    .push(CallbackSite { runner });
                            }
                        }
                    }
                    sites
                })
                .get(&function)
        })
        .flatten();
    direct
        .into_iter()
        .chain(ctx.counted(named.into_iter().flatten().copied()))
}

// Whether `owner` names a parameter of a test's or hook's callback, bound as `t`, not `{skip}`.
pub(super) fn context_parameter<'a>(
    ctx: &TsCtx<'a>,
    owner: &'a Expression<'a>,
    accepts: impl Fn(Runner<'a>, usize) -> bool,
) -> Option<SymbolId> {
    let id = named_symbol(ctx, owner)?;
    callback_parameter(ctx, id, accepts)?
        .pattern
        .get_binding_identifier()
        .map(|_| id)
}

pub(super) fn named_symbol<'a>(ctx: &TsCtx<'a>, value: &'a Expression<'a>) -> Option<SymbolId> {
    symbol(ctx, resolve(ctx, value).get_identifier_reference()?)
}

pub(super) fn callback_parameter<'a>(
    ctx: &TsCtx<'a>,
    symbol: oxc::syntax::symbol::SymbolId,
    accepts: impl Fn(Runner<'a>, usize) -> bool,
) -> Option<&'a oxc::ast::ast::FormalParameter<'a>> {
    let declaration = ctx.semantic.symbol_declaration(symbol);
    let function = super::values::enclosing_functions(ctx, declaration.id()).next()?;
    let params = parameters(function.kind())?;
    let (index, parameter) = ctx
        .counted(params.items.iter())
        .enumerate()
        .find(|(_, p)| {
            p.pattern
                .any_binding_identifiers(&mut |id| id.symbol_id.get() == Some(symbol))
        })?;
    callback_sites(ctx, function.id())
        .any(|site| accepts(site.runner, index))
        .then_some(parameter)
}
