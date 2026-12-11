use super::{SlotKey, class_import};
use crate::{
    engine::{RepoCtx, TsCtx},
    packs::{
        boundary::TypeFileId,
        ts::values::{inner, is_written, member_values::blocks_identifier_resolution, symbol},
    },
};
use oxc::{
    ast::{
        AstKind,
        ast::{
            Class, ClassElement, ExportDefaultDeclarationKind, Expression, IdentifierReference,
            MethodDefinitionKind, ModuleExportName, PropertyDefinitionType, PropertyKey, Statement,
        },
    },
    span::GetSpan,
    syntax::{node::NodeId, symbol::SymbolId},
};
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

#[derive(Default)]
struct Members {
    fields: HashSet<String>,
    accessors: HashSet<String>,
    unresolved_accessor: bool,
    initialization_changes_receiver: bool,
}

pub(super) enum Base {
    Root,
    Unknown,
    Local(SymbolId),
    Imported(SymbolId),
}

pub(super) struct ClassSummary {
    pub name: String,
    pub decorated: bool,
    pub ambient: bool,
    base: Base,
    instance: Members,
    statics: Members,
}

impl ClassSummary {
    fn new(ts: &TsCtx<'_>, class: &Class<'_>, changing: &HashSet<(u32, bool)>, base: Base) -> Self {
        let mut decorated = !class.decorators.is_empty();
        let members = |is_static| Members {
            initialization_changes_receiver: changing.contains(&(class.span.start, is_static)),
            ..Members::default()
        };
        let mut instance = members(false);
        let mut statics = members(true);
        for element in ts.counted(class.body.body.iter()) {
            decorated |= element.has_decorator();
            if let ClassElement::MethodDefinition(method) = element {
                decorated |= ts
                    .counted(method.value.params.items.iter())
                    .any(|param| !param.decorators.is_empty())
                    || method
                        .value
                        .params
                        .rest
                        .as_ref()
                        .is_some_and(|param| !param.decorators.is_empty());
            }
            let (key, computed, is_static, is_accessor) = match element {
                ClassElement::PropertyDefinition(field)
                    if !field.declare
                        && field.r#type != PropertyDefinitionType::TSAbstractPropertyDefinition =>
                {
                    (&field.key, field.computed, field.r#static, false)
                }
                ClassElement::AccessorProperty(accessor) => {
                    (&accessor.key, accessor.computed, accessor.r#static, true)
                }
                ClassElement::MethodDefinition(method) => match method.kind {
                    MethodDefinitionKind::Get | MethodDefinitionKind::Set => {
                        (&method.key, method.computed, method.r#static, true)
                    }
                    MethodDefinitionKind::Constructor => {
                        for param in ts.counted(method.value.params.items.iter()) {
                            if param.has_modifier()
                                && let Some(id) = param.pattern.get_binding_identifier()
                            {
                                instance.fields.insert(id.name.to_string());
                            }
                        }
                        continue;
                    }
                    MethodDefinitionKind::Method => continue,
                },
                _ => continue,
            };
            let side = if is_static {
                &mut statics
            } else {
                &mut instance
            };
            let key = match key {
                PropertyKey::PrivateIdentifier(_) => continue,
                PropertyKey::StaticIdentifier(id) if !computed => Some(SlotKey::Identifier(id)),
                key => key.as_expression().map(SlotKey::Expression),
            };
            if let Some((_, name)) = key.and_then(SlotKey::read) {
                let names = if is_accessor {
                    &mut side.accessors
                } else {
                    &mut side.fields
                };
                names.insert(name.into_owned());
            } else if is_accessor {
                side.unresolved_accessor = true;
            }
        }
        Self {
            name: class
                .name()
                .map_or_else(|| "default".to_owned(), |name| name.to_string()),
            decorated,
            ambient: class.declare || ts.program.source_type.is_typescript_definition(),
            base,
            instance,
            statics,
        }
    }

    pub(super) fn has_extends(&self) -> bool {
        !matches!(self.base, Base::Root)
    }

    pub(super) fn preserves_instance(&self) -> bool {
        !self.decorated && !self.instance.initialization_changes_receiver
    }

    pub(super) fn owns_field(&self, name: &str, is_static: bool) -> bool {
        let side = if is_static {
            &self.statics
        } else {
            &self.instance
        };
        !self.decorated
            && !side.initialization_changes_receiver
            && side.fields.contains(name)
            && !side.accessors.contains(name)
            && !side.unresolved_accessor
    }
}

#[derive(Clone, Copy)]
struct Initialization {
    class: u32,
    is_static: bool,
    constructor_return: bool,
}

fn initialization_context(
    ts: &TsCtx<'_>,
    id: NodeId,
    enclosing: Option<Initialization>,
) -> Option<Initialization> {
    let nodes = ts.semantic.nodes();
    let element = nodes.parent_node(id);
    let (is_static, constructor_return) = match (nodes.kind(id), element.kind()) {
        (AstKind::Function(_), AstKind::MethodDefinition(method))
            if method.kind == MethodDefinitionKind::Constructor && method.value.node_id() == id =>
        {
            (false, true)
        }
        (AstKind::Function(_) | AstKind::TSModuleBlock(_), _) => return None,
        (_, AstKind::PropertyDefinition(field))
            if field
                .value
                .as_ref()
                .is_some_and(|value| value.node_id() == id) =>
        {
            (field.r#static, false)
        }
        (_, AstKind::AccessorProperty(field))
            if field
                .value
                .as_ref()
                .is_some_and(|value| value.node_id() == id) =>
        {
            (field.r#static, false)
        }
        (_, AstKind::StaticBlock(_)) => (true, false),
        (AstKind::ArrowFunctionExpression(_), _) => {
            return enclosing.map(|context| Initialization {
                constructor_return: false,
                ..context
            });
        }
        _ => return enclosing,
    };
    let AstKind::Class(class) = nodes.parent_kind(nodes.parent_id(element.id())) else {
        unreachable!();
    };
    Some(Initialization {
        class: class.span.start,
        is_static,
        constructor_return,
    })
}

fn changing_initializers(ts: &TsCtx<'_>) -> HashSet<(u32, bool)> {
    let nodes = ts.semantic.nodes();
    let mut contexts = vec![None; nodes.len()];
    let mut changing = HashSet::new();
    for (id, node) in ts.nodes_with_ids() {
        let enclosing = contexts[nodes.parent_id(id).index()];
        let context = initialization_context(ts, id, enclosing);
        contexts[id.index()] = context;
        if let Some(context) = context {
            let changes_receiver = match node.kind() {
                AstKind::ReturnStatement(ret) => {
                    context.constructor_return && ret.argument.is_some()
                }
                kind => escapes_this(ts, id, kind),
            };
            if changes_receiver {
                changing.insert((context.class, context.is_static));
            }
        }
    }
    changing
}

// Initialization keeps the receiver only when `this` is read as a property owner, never passed or called on.
fn escapes_this(ts: &TsCtx<'_>, id: NodeId, kind: AstKind<'_>) -> bool {
    let nodes = ts.semantic.nodes();
    match kind {
        AstKind::ThisExpression(this) => {
            let mut child = this.span;
            let mut parent = nodes.parent_id(id);
            loop {
                match nodes.kind(parent) {
                    AstKind::ParenthesizedExpression(_)
                    | AstKind::TSAsExpression(_)
                    | AstKind::TSSatisfiesExpression(_)
                    | AstKind::TSNonNullExpression(_)
                    | AstKind::TSTypeAssertion(_) => {
                        child = nodes.kind(parent).span();
                        parent = nodes.parent_id(parent);
                    }
                    AstKind::StaticMemberExpression(m) if m.object.span() == child => {
                        return called(ts, parent);
                    }
                    AstKind::ComputedMemberExpression(m) if m.object.span() == child => {
                        return called(ts, parent);
                    }
                    AstKind::PrivateFieldExpression(m) if m.object.span() == child => {
                        return called(ts, parent);
                    }
                    _ => return true,
                }
            }
        }
        AstKind::Super(_) => {
            let parent = nodes.parent_id(id);
            matches!(
                nodes.kind(parent),
                AstKind::StaticMemberExpression(_) | AstKind::ComputedMemberExpression(_)
            ) && called(ts, parent)
        }
        _ => false,
    }
}

fn called(ts: &TsCtx<'_>, member: NodeId) -> bool {
    let nodes = ts.semantic.nodes();
    let span = nodes.kind(member).span();
    let mut parent = nodes.parent_id(member);
    let mut child = span;
    while let AstKind::ParenthesizedExpression(_)
    | AstKind::TSAsExpression(_)
    | AstKind::TSNonNullExpression(_)
    | AstKind::ChainExpression(_) = nodes.kind(parent)
    {
        child = nodes.kind(parent).span();
        parent = nodes.parent_id(parent);
    }
    match nodes.kind(parent) {
        AstKind::CallExpression(call) => call.callee.span() == child,
        AstKind::TaggedTemplateExpression(tagged) => tagged.tag.span() == child,
        _ => false,
    }
}

pub(crate) struct ClassSource {
    path: Arc<str>,
    path_hash: u64,
    classes: HashMap<u32, Arc<ClassSummary>>,
    declared: HashMap<SymbolId, u32>,
    exports: HashMap<String, u32>,
    base_specifiers: HashMap<NodeId, String>,
    base_imports: HashMap<SymbolId, (NodeId, String)>,
}

impl ClassSource {
    pub(crate) fn new(ts: &TsCtx<'_>, path: Arc<str>) -> Self {
        let changing = changing_initializers(ts);
        let mut classes = HashMap::new();
        let mut declared = HashMap::new();
        let mut base_specifiers = HashMap::new();
        let mut base_imports = HashMap::new();
        for node in ts.nodes() {
            if let AstKind::Class(class) = node.kind()
                && class.is_declaration()
            {
                let base = class.heritage_expression().map_or(Base::Root, |expr| {
                    let Some(binding) = unwritten_identifier(ts, expr) else {
                        return Base::Unknown;
                    };
                    let Some((import, export)) = class_import(ts, binding) else {
                        return Base::Local(binding);
                    };
                    let Some(specifier) = import.source.value.as_str() else {
                        return Base::Unknown;
                    };
                    let declaration = import.node_id.get();
                    base_specifiers.entry(declaration).or_insert_with(|| {
                        ts.record_string_work(specifier.len());
                        specifier.to_owned()
                    });
                    base_imports.entry(binding).or_insert_with(|| {
                        ts.record_string_work(export.len());
                        (declaration, export.to_owned())
                    });
                    Base::Imported(binding)
                });
                classes.insert(
                    class.span.start,
                    Arc::new(ClassSummary::new(ts, class, &changing, base)),
                );
                if let Some(id) = &class.id {
                    declared.entry(id.symbol_id()).or_insert(class.span.start);
                }
            }
        }
        let exported_class = |binding: SymbolId, at: NodeId| {
            if blocks_identifier_resolution(ts, at) || is_written(ts, binding) {
                return None;
            }
            declared.get(&binding).copied()
        };
        let exported_reference =
            |id: &IdentifierReference<'_>| exported_class(symbol(ts, id)?, id.node_id.get());
        let mut exports = HashMap::new();
        for statement in ts.counted(ts.program.body.iter()) {
            match statement {
                Statement::ExportDeclaration(export) => {
                    if let Some(id) = export.declaration.id()
                        && let Some(class) = exported_class(id.symbol_id(), id.node_id.get())
                    {
                        exports.insert(id.name.to_string(), class);
                    }
                }
                Statement::ExportNamedDeclaration(export) => {
                    for specifier in ts.counted(export.specifiers.iter()) {
                        if let ModuleExportName::IdentifierReference(local) = &specifier.local
                            && let Some(class) = exported_reference(local)
                        {
                            exports.insert(specifier.exported.name().to_string(), class);
                        }
                    }
                }
                Statement::ExportDefaultDeclaration(export) => {
                    let class = match &export.declaration {
                        ExportDefaultDeclarationKind::ClassDeclaration(class) => match &class.id {
                            Some(id) => exported_class(id.symbol_id(), id.node_id.get()),
                            None => Some(class.span.start),
                        },
                        ExportDefaultDeclarationKind::Identifier(id) => exported_reference(id),
                        _ => None,
                    };
                    if let Some(class) = class {
                        exports.insert("default".to_owned(), class);
                    }
                }
                _ => {}
            }
        }
        let mut hasher = DefaultHasher::new();
        path.hash(&mut hasher);
        Self {
            path,
            path_hash: hasher.finish(),
            classes,
            declared,
            exports,
            base_specifiers,
            base_imports,
        }
    }

    pub(super) fn declared(self: &Arc<Self>, binding: SymbolId) -> Option<ClassAt> {
        self.declared.get(&binding).map(|&offset| self.at(offset))
    }

    pub(super) fn exported(self: &Arc<Self>, export: &str) -> Option<ClassAt> {
        self.exports.get(export).map(|&offset| self.at(offset))
    }

    pub(super) fn file(self: &Arc<Self>) -> ClassFile {
        ClassFile(Arc::clone(self))
    }

    fn at(self: &Arc<Self>, offset: u32) -> ClassAt {
        ClassAt {
            key: ClassKey {
                file: self.file(),
                offset,
            },
            summary: Arc::clone(&self.classes[&offset]),
        }
    }
}

#[derive(Clone)]
pub(super) struct ClassFile(Arc<ClassSource>);

impl ClassFile {
    pub(super) fn path(&self) -> &str {
        &self.0.path
    }

    pub(super) fn declared(&self, binding: SymbolId) -> Option<ClassAt> {
        self.0.declared(binding)
    }

    pub(super) fn base_import(&self, binding: SymbolId) -> (NodeId, &str) {
        let (declaration, export) = &self.0.base_imports[&binding];
        (*declaration, export)
    }

    pub(super) fn base_specifier(&self, declaration: NodeId) -> &str {
        &self.0.base_specifiers[&declaration]
    }
}

impl PartialEq for ClassFile {
    fn eq(&self, other: &Self) -> bool {
        same_source(&self.0, &other.0)
    }
}

impl Eq for ClassFile {}

impl Hash for ClassFile {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.path_hash.hash(state);
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct ClassKey {
    file: ClassFile,
    offset: u32,
}

fn same_source(first: &Arc<ClassSource>, second: &Arc<ClassSource>) -> bool {
    Arc::ptr_eq(first, second) || (first.path_hash == second.path_hash && first.path == second.path)
}

#[derive(Clone)]
pub(super) struct ClassAt {
    pub key: ClassKey,
    summary: Arc<ClassSummary>,
}

impl ClassAt {
    pub(super) fn summary(&self) -> &ClassSummary {
        &self.summary
    }

    pub(super) fn file(&self) -> &ClassFile {
        &self.key.file
    }

    pub(super) fn base(&self) -> &Base {
        &self.summary.base
    }

    pub(super) fn local_offset(&self, source: &Arc<ClassSource>) -> Option<u32> {
        same_source(&self.key.file.0, source).then_some(self.key.offset)
    }
}

impl RepoCtx<'_, '_> {
    pub(super) fn class_source(
        &self,
        ts: &TsCtx<'_>,
        id: TypeFileId,
    ) -> Result<Option<Arc<ClassSource>>, String> {
        let Some(dependency) = self.type_dependency(id, ts)? else {
            return Ok(None);
        };
        Ok(Some(Arc::clone(dependency.classes(self, ts)?)))
    }
}

pub(super) fn unwritten_identifier(ts: &TsCtx<'_>, expr: &Expression<'_>) -> Option<SymbolId> {
    if let Expression::Identifier(id) = inner(ts, expr) {
        runtime_symbol(ts, id).filter(|&binding| !is_written(ts, binding))
    } else {
        None
    }
}

pub(super) fn runtime_symbol(ts: &TsCtx<'_>, id: &IdentifierReference<'_>) -> Option<SymbolId> {
    if blocks_identifier_resolution(ts, id.node_id.get()) {
        return None;
    }
    symbol(ts, id)
}
