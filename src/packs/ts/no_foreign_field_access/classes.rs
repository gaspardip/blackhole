use super::SlotKey;
use crate::{
    engine::{RepoCtx, TsCtx},
    packs::ts::values::{inner, is_written, member_values::blocks_identifier_resolution, symbol},
};
use oxc::{
    ast::{
        AstKind,
        ast::{
            Class, ClassElement, ExportDefaultDeclarationKind, Expression, IdentifierReference,
            MethodDefinitionKind, ModuleExportName, PropertyDefinitionType, PropertyKey, Statement,
        },
    },
    syntax::{node::NodeId, scope::ScopeId, symbol::SymbolId},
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
}

pub(super) struct ClassSummary {
    pub name: String,
    pub has_extends: bool,
    pub decorated: bool,
    constructor_returns_value: bool,
    instance: Members,
    statics: Members,
}

impl ClassSummary {
    fn new(ts: &TsCtx<'_>, class: &Class<'_>, returning: &HashSet<ScopeId>) -> Self {
        let mut decorated = !class.decorators.is_empty();
        let mut constructor_returns_value = false;
        let mut instance = Members::default();
        let mut statics = Members::default();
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
                        constructor_returns_value |= method
                            .value
                            .scope_id
                            .get()
                            .is_some_and(|scope| returning.contains(&scope));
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
            has_extends: class.heritage_expression().is_some(),
            decorated,
            constructor_returns_value,
            instance,
            statics,
        }
    }

    pub(super) fn owns_field(&self, name: &str, is_static: bool) -> bool {
        if self.decorated || (!is_static && self.constructor_returns_value) {
            return false;
        }
        let side = if is_static {
            &self.statics
        } else {
            &self.instance
        };
        side.fields.contains(name) && !side.accessors.contains(name) && !side.unresolved_accessor
    }
}

fn returning_constructors(ts: &TsCtx<'_>) -> HashSet<ScopeId> {
    let scoping = ts.semantic.scoping();
    let mut enclosing = HashMap::new();
    for scope in ts.counted(scoping.scope_descendants_from_root()) {
        let flags = scoping.scope_flags(scope);
        if flags.is_constructor() {
            enclosing.insert(scope, scope);
        } else if !flags.is_var()
            && let Some(parent) = scoping.scope_parent_id(scope)
            && let Some(&constructor) = enclosing.get(&parent)
        {
            enclosing.insert(scope, constructor);
        }
    }
    ts.nodes()
        .filter_map(|node| match node.kind() {
            AstKind::ReturnStatement(ret) if ret.argument.is_some() => {
                enclosing.get(&node.scope_id()).copied()
            }
            _ => None,
        })
        .collect()
}

pub(crate) struct ClassSource {
    path: Arc<str>,
    path_hash: u64,
    classes: HashMap<u32, Arc<ClassSummary>>,
    declared: HashMap<SymbolId, u32>,
    exports: HashMap<String, u32>,
}

impl ClassSource {
    pub(crate) fn new(ts: &TsCtx<'_>, path: Arc<str>) -> Self {
        let returning = returning_constructors(ts);
        let mut classes = HashMap::new();
        let mut declared = HashMap::new();
        for node in ts.nodes() {
            if let AstKind::Class(class) = node.kind()
                && class.is_declaration()
            {
                classes.insert(
                    class.span.start,
                    Arc::new(ClassSummary::new(ts, class, &returning)),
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
        }
    }

    pub(super) fn declared(self: &Arc<Self>, binding: SymbolId) -> Option<ClassAt> {
        self.declared.get(&binding).map(|&offset| self.at(offset))
    }

    pub(super) fn exported(self: &Arc<Self>, export: &str) -> Option<ClassAt> {
        self.exports.get(export).map(|&offset| self.at(offset))
    }

    fn at(self: &Arc<Self>, offset: u32) -> ClassAt {
        ClassAt {
            key: ClassKey {
                source: Arc::clone(self),
                offset,
            },
            summary: Arc::clone(&self.classes[&offset]),
        }
    }
}

#[derive(Clone)]
pub(super) struct ClassKey {
    source: Arc<ClassSource>,
    offset: u32,
}

impl PartialEq for ClassKey {
    fn eq(&self, other: &Self) -> bool {
        self.offset == other.offset && same_source(&self.source, &other.source)
    }
}

impl Eq for ClassKey {}

impl Hash for ClassKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.source.path_hash.hash(state);
        self.offset.hash(state);
    }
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

    pub(super) fn local_offset(&self, source: &Arc<ClassSource>) -> Option<u32> {
        same_source(&self.key.source, source).then_some(self.key.offset)
    }
}

impl RepoCtx<'_, '_> {
    pub(super) fn class_source(
        &self,
        ts: &TsCtx<'_>,
        path: &str,
    ) -> Result<Option<Arc<ClassSource>>, String> {
        let Some(dependency) = self.dependency(path)? else {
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
