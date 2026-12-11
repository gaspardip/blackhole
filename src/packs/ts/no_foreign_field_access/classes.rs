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
            MethodDefinitionKind, ModuleExportName, PropertyKey, Statement,
        },
    },
    syntax::{node::NodeId, symbol::SymbolId},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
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
    instance: Members,
    statics: Members,
}

impl ClassSummary {
    fn new(ts: &TsCtx<'_>, class: &Class<'_>) -> Self {
        let mut instance = Members::default();
        let mut statics = Members::default();
        for element in ts.counted(class.body.body.iter()) {
            let (key, computed, is_static, is_accessor) = match element {
                ClassElement::PropertyDefinition(field) => {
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
            has_extends: class.heritage_expression().is_some(),
            instance,
            statics,
        }
    }

    pub(super) fn owns_field(&self, name: &str, is_static: bool) -> bool {
        let side = if is_static {
            &self.statics
        } else {
            &self.instance
        };
        side.fields.contains(name) && !side.accessors.contains(name) && !side.unresolved_accessor
    }
}

pub(crate) struct ClassSource {
    path: Arc<str>,
    classes: BTreeMap<u32, Arc<ClassSummary>>,
    declared: HashMap<SymbolId, u32>,
    exports: BTreeMap<String, u32>,
}

impl ClassSource {
    pub(crate) fn new(ts: &TsCtx<'_>, path: Arc<str>) -> Self {
        let mut classes = BTreeMap::new();
        let mut declared = HashMap::new();
        for node in ts.nodes() {
            if let AstKind::Class(class) = node.kind()
                && class.is_declaration()
            {
                classes.insert(class.span.start, Arc::new(ClassSummary::new(ts, class)));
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
        let mut exports = BTreeMap::new();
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
        Self {
            path,
            classes,
            declared,
            exports,
        }
    }

    pub(super) fn declared(&self, binding: SymbolId) -> Option<ClassAt> {
        self.declared.get(&binding).map(|&offset| self.at(offset))
    }

    fn at(&self, offset: u32) -> ClassAt {
        ClassAt {
            path: Arc::clone(&self.path),
            summary: Arc::clone(&self.classes[&offset]),
            offset,
        }
    }
}

pub(super) type ClassKey = (Arc<str>, u32);

#[derive(Clone)]
pub(super) struct ClassAt {
    path: Arc<str>,
    summary: Arc<ClassSummary>,
    pub offset: u32,
}

impl ClassAt {
    pub(super) fn summary(&self) -> &ClassSummary {
        &self.summary
    }

    pub(super) fn key(&self) -> ClassKey {
        (Arc::clone(&self.path), self.offset)
    }

    pub(super) fn is_local(&self, path: &str) -> bool {
        self.path.as_ref() == path
    }
}

impl RepoCtx<'_, '_> {
    pub(super) fn imported_class(
        &self,
        ts: &TsCtx<'_>,
        path: &str,
        export: &str,
    ) -> Result<Option<ClassAt>, String> {
        let Some(dependency) = self.dependency(path)? else {
            return Ok(None);
        };
        let source = dependency.classes(self, ts)?;
        Ok(source.exports.get(export).map(|&offset| source.at(offset)))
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
