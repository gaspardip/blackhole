use super::{
    Import, Importer, Kind, Reader, RepoCtx, collect_imports, imports::type_import,
    resolver::repository_name,
};
use crate::{
    config::judged,
    engine::{Family, Findings, Gate, Rule, Run, TsCtx, parse_dependency, source_type},
    packs::ts::values::type_reference,
};
use oxc::ast::ast::{Declaration, Statement, TSImportEqualsDeclaration, TSModuleReference};
use oxc::{ast::AstKind, semantic::SymbolId, syntax::node::NodeId};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    io,
    path::Path,
    sync::{Arc, PoisonError},
};

pub const CYCLES: Rule = Rule {
    id: "boundary/no-import-cycles",
    family: Family::Boundary,
    gate: Gate::Blocking,
    provenance: "Modules that import each other in a circle have no order to read, test or replace them in, so none of them hides anything from the others. Adapted from the module-cycle and tangle lints of deslop-please (MIT) and the layering argument in A Philosophy of Software Design.",
    fix: "Decide which module belongs on the lower layer. Move what it uses from the higher one down into it, or into a new module both import, so the imports point one way.",
    run: Run::Repo(cycles),
};

/// One import of another repository file.
struct Edge {
    offset: u32,
    to: String,
}

/// The repository's import graph, filled in as files ask for their component.
#[derive(Default)]
pub(super) struct Graph {
    edges: BTreeMap<String, Vec<String>>,
    components: BTreeMap<String, Arc<[String]>>,
    reported: BTreeSet<String>,
}

#[derive(Default)]
struct Walk {
    index: HashMap<String, usize>,
    low: Vec<usize>,
    stack: Vec<String>,
    work: Vec<(String, usize)>,
}

impl Walk {
    fn lower(&mut self, node: usize, value: usize) {
        self.low[node] = self.low[node].min(value);
    }
}

impl Graph {
    /// Tarjan's algorithm from `start`. A component found by an earlier call is complete, so the walk stops at it.
    fn component(
        &mut self,
        start: &str,
        mut parse: impl FnMut(&str) -> Vec<String>,
    ) -> Arc<[String]> {
        if let Some(found) = self.components.get(start) {
            return Arc::clone(found);
        }
        let mut walk = Walk::default();
        self.enter(&mut walk, start.to_owned(), &mut parse);
        while let Some((node, at)) = walk.work.last_mut() {
            let next = self.edges[node.as_str()].get(*at).cloned();
            *at += 1;
            let from = walk.index[node.as_str()];
            if let Some(to) = next {
                // Anything indexed by this walk and not yet in a component is still on the stack.
                if !self.components.contains_key(&to) {
                    match walk.index.get(&to) {
                        Some(&index) => walk.lower(from, index),
                        None => self.enter(&mut walk, to, &mut parse),
                    }
                }
                continue;
            }
            let Some((node, _)) = walk.work.pop() else {
                break;
            };
            let low = walk.low[from];
            if let Some((parent, _)) = walk.work.last() {
                let parent = walk.index[parent.as_str()];
                walk.lower(parent, low);
            }
            if low == from {
                let at = walk
                    .stack
                    .iter()
                    .rposition(|member| *member == node)
                    .unwrap_or_default();
                let mut members = walk.stack.split_off(at);
                members.sort();
                let members: Arc<[String]> = members.into();
                for member in members.iter() {
                    self.components.insert(member.clone(), Arc::clone(&members));
                }
            }
        }
        Arc::clone(&self.components[start])
    }

    fn enter(
        &mut self,
        walk: &mut Walk,
        node: String,
        parse: &mut impl FnMut(&str) -> Vec<String>,
    ) {
        if !self.edges.contains_key(&node) {
            let edges = parse(&node);
            self.edges.insert(node.clone(), edges);
        }
        walk.index.insert(node.clone(), walk.low.len());
        walk.low.push(walk.low.len());
        walk.stack.push(node.clone());
        walk.work.push((node, 0));
    }

    /// The shortest path from `from` back to `to` inside `members`.
    fn path_back(&self, from: &str, to: &str, members: &[String]) -> Vec<String> {
        let mut previous: BTreeMap<&str, &str> = BTreeMap::new();
        let mut queue = VecDeque::from([from]);
        while let Some(node) = queue.pop_front() {
            if node == to {
                let mut path = vec![to.to_owned()];
                let mut at = to;
                while let Some(&before) = previous.get(at) {
                    path.push(before.to_owned());
                    at = before;
                }
                path.reverse();
                return path;
            }
            for next in self.edges.get(node).into_iter().flatten() {
                let next = next.as_str();
                if members
                    .binary_search_by(|member| member.as_str().cmp(next))
                    .is_ok()
                    && next != from
                    && !previous.contains_key(next)
                {
                    previous.insert(next, node);
                    queue.push_back(next);
                }
            }
        }
        vec![from.to_owned()]
    }
}

/// Imports that provably load another judged file when this one runs; anything less certain is no edge.
fn parse_file(ts: &TsCtx<'_>, repo: &RepoCtx<'_, '_>) -> Vec<Edge> {
    if ts.program.source_type.is_typescript_definition() {
        return Vec::new();
    }
    let imports = ts.imports.get_or_init(|| collect_imports(ts));
    let rooted = Path::new("/").join(ts.path);
    let importer = Importer::new(
        &repo.boundary.resolution,
        &rooted,
        ts.module_record.has_module_syntax,
        ts.program.source_type.is_javascript(),
    );
    let charge = ts.work_budget();
    let elide = ts.program.source_type.is_typescript() && !importer.verbatim().unwrap_or(false);
    let emitted = emitted(ts, !elide);
    let mut edges = Vec::new();
    for import in imports {
        ts.take_work(1);
        if !loads(import, &emitted) {
            continue;
        }
        if let Ok(Some(to)) = importer.agreed_target(import, &charge)
            && judged(repo.boundary.policy.exclude, &to)
        {
            edges.push(Edge {
                offset: import.offset,
                to,
            });
        }
    }
    edges
}

/// Whether `import` names a module the file loads when it runs: a call always does, a declaration only when `emitted` holds it.
fn loads(import: &Import, emitted: &BTreeSet<u32>) -> bool {
    import.name.is_some()
        && !import.builtin
        && match import.kind {
            Kind::Require | Kind::Dynamic => true,
            Kind::Static | Kind::StaticRequire => emitted.contains(&import.offset),
            Kind::TypeRequire | Kind::TypeImport | Kind::TypeDeclaration => false,
        }
}

/// Specifier offsets of top-level import declarations the compiler keeps; with `all`, every one not marked `type`.
fn emitted(ts: &TsCtx<'_>, all: bool) -> BTreeSet<u32> {
    let used = |symbol: Option<SymbolId>| symbol.is_some_and(|symbol| used(ts, symbol, &[]));
    let import_equals = |declaration: &TSImportEqualsDeclaration<'_>, kept: bool| match &declaration
        .module_reference
    {
        TSModuleReference::ExternalModuleReference(reference)
            if kept && !declaration.import_kind.is_type() =>
        {
            Some(reference.expression.span.start)
        }
        _ => None,
    };
    let mut emitted = BTreeSet::new();
    for statement in ts.counted(ts.program.body.iter()) {
        let source = match statement {
            Statement::ImportDeclaration(declaration) if !declaration.import_kind.is_type() => {
                let kept = declaration.specifiers.as_ref().is_none_or(|specifiers| {
                    all || ts.counted(specifiers.iter()).any(|specifier| {
                        !type_import(specifier) && used(specifier.local().symbol_id.get())
                    })
                });
                kept.then_some(declaration.source.span.start)
            }
            Statement::ExportAllDeclaration(declaration) if !declaration.export_kind.is_type() => {
                Some(declaration.source.span.start)
            }
            Statement::ExportFromDeclaration(declaration)
                if !declaration.export_kind.is_type()
                    && (all
                        || ts
                            .counted(declaration.specifiers.iter())
                            .any(|specifier| !specifier.export_kind.is_type())) =>
            {
                Some(declaration.source.span.start)
            }
            Statement::TSImportEqualsDeclaration(declaration) => {
                import_equals(declaration, all || used(declaration.id.symbol_id.get()))
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::TSImportEqualsDeclaration(declaration) => {
                    import_equals(declaration, true)
                }
                _ => None,
            },
            _ => None,
        };
        emitted.extend(source);
    }
    emitted
}

/// Whether the compiler keeps a use of `symbol`: a value reference outside `declare` code, or one through an import alias it keeps.
fn used(ts: &TsCtx<'_>, symbol: SymbolId, aliases: &[SymbolId]) -> bool {
    ts.counted(ts.semantic.scoping().get_resolved_references(symbol))
        .any(|reference| {
            !type_reference(reference)
                && !ambient(ts, reference.node_id())
                && match alias(ts, reference.node_id()) {
                    None => true,
                    Some(declaration) => {
                        matches!(
                            ts.semantic.nodes().parent_kind(declaration.node_id()),
                            AstKind::ExportDeclaration(_)
                        ) || declaration.id.symbol_id.get().is_some_and(|alias| {
                            !aliases.contains(&alias)
                                && used(ts, alias, &[aliases, &[symbol]].concat())
                        })
                    }
                }
        })
}

/// The `import x = a.b` declaration whose name `id` belongs to.
fn alias<'a>(ts: &TsCtx<'a>, id: NodeId) -> Option<&'a TSImportEqualsDeclaration<'a>> {
    ts.ancestors(id)
        .find(|node| !matches!(node.kind(), AstKind::TSQualifiedName(_)))
        .and_then(|node| match node.kind() {
            AstKind::TSImportEqualsDeclaration(declaration) => Some(declaration),
            _ => None,
        })
}

/// Whether `id` sits inside a `declare` declaration, which the compiler erases.
fn ambient(ts: &TsCtx<'_>, id: NodeId) -> bool {
    ts.ancestors(id).any(|node| match node.kind() {
        AstKind::TSNamespaceDeclaration(declaration) => declaration.declare,
        AstKind::TSExternalModuleDeclaration(declaration) => declaration.declare,
        AstKind::TSGlobalDeclaration(declaration) => declaration.declare,
        AstKind::Class(declaration) => declaration.declare,
        AstKind::Function(declaration) => declaration.declare,
        AstKind::VariableDeclaration(declaration) => declaration.declare,
        AstKind::TSEnumDeclaration(declaration) => declaration.declare,
        _ => false,
    })
}

/// The edges of `path` as the repository holds it now, and those bytes; none when it is not a source file or does not parse.
fn parse_dependency_file(
    ts: &TsCtx<'_>,
    repo: &RepoCtx<'_, '_>,
    reader: &Reader<'_>,
    path: &str,
) -> io::Result<Option<(Vec<Edge>, Vec<u8>)>> {
    let Some(kind) = source_type(path) else {
        return Ok(None);
    };
    let Some(bytes) = reader.read(path)? else {
        return Ok(None);
    };
    Ok(
        parse_dependency(ts, path, &bytes, kind, |child| parse_file(child, repo))
            .ok()
            .map(|edges| (edges, bytes)),
    )
}

/// The first edge in `edges` that stays inside `members` without returning to `from`.
fn into_component<'e>(edges: &'e [Edge], from: &str, members: &[String]) -> Option<&'e Edge> {
    edges
        .iter()
        .find(|edge| edge.to != from && members.binary_search(&edge.to).is_ok())
}

fn cycles(ts: &TsCtx<'_>, repo: &RepoCtx<'_, '_>, findings: &mut Findings) {
    let resolution = match &repo.boundary.resolution {
        Ok(resolution) => resolution,
        // Without the repository's file list no import resolves, and a cycle would go unreported.
        Err(error) => {
            let imports = ts.imports.get_or_init(|| collect_imports(ts));
            // Without tsconfig, assume the compiler keeps every import not marked `type`.
            let emitted = emitted(ts, true);
            if !ts.program.source_type.is_typescript_definition()
                && imports.iter().any(|import| loads(import, &emitted))
            {
                findings.fail(crate::classified(repo.boundary.inventory_fault, error));
            }
            return;
        }
    };
    let rooted = Path::new("/").join(ts.path);
    // A linked file is reported at its target.
    if !matches!(resolution.tree.follow(&rooted), Ok(path) if path == rooted) {
        return;
    }
    let Ok(name) = repository_name(&rooted) else {
        return;
    };
    let reader = resolution
        .tree
        .reader
        .expect("repository context has a reader");
    let mut graph = repo
        .boundary
        .graph
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let members = graph.component(name, |node| {
        let edges = if node == name {
            parse_file(ts, repo)
        } else {
            // An unreadable or unparseable file has no edges here; its own scan reports it.
            parse_dependency_file(ts, repo, reader, node)
                .ok()
                .flatten()
                .map_or_else(Vec::new, |(edges, _)| edges)
        };
        edges.into_iter().map(|edge| edge.to).collect()
    });
    // One finding per component, at the first import of its first path, whichever member a narrowed check scans.
    let canonical = members[0].clone();
    if members.len() < 2 || !graph.reported.insert(canonical.clone()) {
        return;
    }
    let cached: Vec<Vec<String>> = members
        .iter()
        .map(|member| graph.edges[member.as_str()].clone())
        .collect();
    let mut circle = vec![canonical.clone()];
    if let Some(to) = cached[0]
        .iter()
        .find(|to| **to != canonical && members.binary_search(to).is_ok())
    {
        circle.extend(graph.path_back(to, &canonical, &members));
    }
    drop(graph);
    // The graph may hold earlier reads, so every member, the scanned one too, must still import what the graph says.
    let mut place = None;
    for (member, cached) in members.iter().zip(&cached) {
        let current = match parse_dependency_file(ts, repo, reader, member) {
            Ok(parsed) => parsed,
            Err(error) => {
                findings.fail(error);
                return;
            }
        };
        let agrees = |edges: &[Edge]| edges.iter().map(|edge| &edge.to).eq(cached.iter());
        // The scanned file's own bytes place its finding, and the file on disk must agree with them.
        let Some((edges, bytes)) = current
            .filter(|(edges, _)| agrees(edges))
            .map(|(edges, bytes)| {
                if member == name {
                    (parse_file(ts, repo), None)
                } else {
                    (edges, Some(bytes))
                }
            })
            .filter(|(edges, _)| agrees(edges))
        else {
            findings.fail(crate::red(format!(
                "{member} changed during the scan; run the check again"
            )));
            return;
        };
        if *member == canonical {
            place = into_component(&edges, &canonical, &members)
                .map(|edge| (edge.offset as usize, bytes));
        }
    }
    let Some((offset, bytes)) = place else {
        return;
    };
    let note = format!(
        "{} modules import each other: {}",
        members.len(),
        circle.join(" -> ")
    );
    match bytes {
        None => findings.report(offset, Some(&note)),
        Some(bytes) => findings.report_in(canonical, bytes, offset, Some(&note)),
    }
}
