use crate::{
    engine::{RepoCtx, TsCtx},
    packs::ts::{
        function_types::bindings::declarations,
        values::{inner, is_written, static_name, symbol},
    },
};
use oxc::{
    ast::{
        AstKind,
        ast::{
            Class, ClassElement, ExportDefaultDeclarationKind, Expression, IdentifierReference,
            MethodDefinitionKind, ModuleExportName, Statement,
        },
    },
    syntax::symbol::SymbolId,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Default)]
struct Members {
    fields: BTreeSet<String>,
    accessors: BTreeSet<String>,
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
            if let Some(name) = static_name(ts, key)
                && let Some(name) = name.as_js_str().as_str()
            {
                let names = if is_accessor {
                    &mut side.accessors
                } else {
                    &mut side.fields
                };
                names.insert(name.to_owned());
            } else if is_accessor && computed {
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

struct ExportedClass {
    offset: u32,
    unwritten: bool,
}

impl ExportedClass {
    fn binding(ts: &TsCtx<'_>, binding: SymbolId) -> Option<Self> {
        Some(Self {
            offset: class_declaration(ts, binding)?,
            unwritten: !is_written(ts, binding),
        })
    }

    fn reference(ts: &TsCtx<'_>, id: &IdentifierReference<'_>) -> Option<Self> {
        Self::binding(ts, symbol(ts, id)?)
    }
}

pub(crate) struct ClassSource {
    path: Arc<str>,
    classes: BTreeMap<u32, ClassSummary>,
    exports: BTreeMap<String, ExportedClass>,
}

impl ClassSource {
    pub(crate) fn new(ts: &TsCtx<'_>, path: Arc<str>) -> Self {
        let classes = ts
            .nodes()
            .filter_map(|node| match node.kind() {
                AstKind::Class(class) if class.is_declaration() => {
                    Some((class.span.start, ClassSummary::new(ts, class)))
                }
                _ => None,
            })
            .collect();
        let mut exports = BTreeMap::new();
        for statement in ts.counted(ts.program.body.iter()) {
            match statement {
                Statement::ExportDeclaration(export) => {
                    if let Some(id) = export.declaration.id()
                        && let Some(class) = ExportedClass::binding(ts, id.symbol_id())
                    {
                        exports.insert(id.name.to_string(), class);
                    }
                }
                Statement::ExportNamedDeclaration(export) => {
                    for specifier in ts.counted(export.specifiers.iter()) {
                        if let ModuleExportName::IdentifierReference(local) = &specifier.local
                            && let Some(class) = ExportedClass::reference(ts, local)
                        {
                            exports.insert(specifier.exported.name().to_string(), class);
                        }
                    }
                }
                Statement::ExportDefaultDeclaration(export) => {
                    let class = match &export.declaration {
                        ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                            Some(ExportedClass {
                                offset: class.span.start,
                                unwritten: class
                                    .id
                                    .as_ref()
                                    .is_none_or(|id| !is_written(ts, id.symbol_id())),
                            })
                        }
                        ExportDefaultDeclarationKind::Identifier(id) => {
                            ExportedClass::reference(ts, id)
                        }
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
            exports,
        }
    }
}

pub(super) struct ClassAt {
    pub source: Arc<ClassSource>,
    pub offset: u32,
}

impl ClassAt {
    pub(super) fn summary(&self) -> &ClassSummary {
        &self.source.classes[&self.offset]
    }

    pub(super) fn is(&self, path: &str, offset: u32) -> bool {
        self.offset == offset && self.source.path.as_ref() == path
    }

    pub(super) fn same_declaration(&self, other: &Self) -> bool {
        self.is(&other.source.path, other.offset)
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
        Ok(source
            .exports
            .get(export)
            .filter(|class| class.unwritten)
            .map(|class| ClassAt {
                source: Arc::clone(source),
                offset: class.offset,
            }))
    }
}

pub(super) fn unwritten_identifier(ts: &TsCtx<'_>, expr: &Expression<'_>) -> Option<SymbolId> {
    if let Expression::Identifier(id) = inner(ts, expr) {
        symbol(ts, id).filter(|&binding| !is_written(ts, binding))
    } else {
        None
    }
}

pub(super) fn class_declaration(ts: &TsCtx<'_>, binding: SymbolId) -> Option<u32> {
    let nodes = ts.semantic.nodes();
    declarations(ts, binding).find_map(|(id, _)| class_start(nodes.kind(id)))
}

fn class_start(kind: AstKind<'_>) -> Option<u32> {
    if let AstKind::Class(class) = kind
        && class.is_declaration()
    {
        return Some(class.span.start);
    }
    None
}
