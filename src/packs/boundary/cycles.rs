use super::{
    Importer, RepoCtx, Resolution, collect_imports, imports::type_import,
    resolver::repository_name, work_budget,
};
use crate::{
    config::judged,
    engine::{Family, Findings, Gate, Rule, Run, TsCtx, parse_dependency, source_type},
    packs::ts::values::type_reference,
};
use oxc::ast::{AstKind, ast::ImportDeclarationSpecifier};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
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

/// Runtime imports of one file, as (specifier offset, imported file), in source order.
type Edges = Vec<(u32, String)>;

/// The repository's import graph, filled in as files ask for their component.
#[derive(Default)]
pub(super) struct Graph {
    edges: BTreeMap<String, Edges>,
    components: BTreeMap<String, Arc<[String]>>,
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
    fn component(&mut self, start: &str, mut edges_of: impl FnMut(&str) -> Edges) -> Arc<[String]> {
        if let Some(found) = self.components.get(start) {
            return Arc::clone(found);
        }
        let mut walk = Walk::default();
        self.enter(&mut walk, start.to_owned(), &mut edges_of);
        while let Some((node, at)) = walk.work.last_mut() {
            let next = self.edges[node.as_str()].get(*at).map(|(_, to)| to.clone());
            *at += 1;
            let from = walk.index[node.as_str()];
            if let Some(to) = next {
                // Anything indexed by this walk and not yet in a component is still on the stack.
                if !self.components.contains_key(&to) {
                    match walk.index.get(&to) {
                        Some(&index) => walk.lower(from, index),
                        None => self.enter(&mut walk, to, &mut edges_of),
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

    fn enter(&mut self, walk: &mut Walk, node: String, edges_of: &mut impl FnMut(&str) -> Edges) {
        self.edges
            .entry(node.clone())
            .or_insert_with(|| edges_of(&node));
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
            for (_, next) in self.edges.get(node).into_iter().flatten() {
                if members.binary_search(next).is_ok()
                    && next != from
                    && !previous.contains_key(next.as_str())
                {
                    previous.insert(next, node);
                    queue.push_back(next);
                }
            }
        }
        vec![from.to_owned()]
    }
}

/// Imports the resolver cannot follow, and type-only or elided ones, are not edges.
fn edges(ts: &TsCtx<'_>, repo: &RepoCtx<'_, '_>) -> Edges {
    let imports = ts.imports.get_or_init(|| collect_imports(ts));
    let rooted = Path::new("/").join(ts.path);
    let importer = Importer::new(
        &repo.resolution,
        &rooted,
        ts.has_module_syntax,
        ts.program.source_type.is_javascript(),
    );
    let charge = work_budget(ts);
    let elided = if importer.verbatim().unwrap_or(false) {
        BTreeSet::new()
    } else {
        elided_declarations(ts)
    };
    let mut edges = Edges::new();
    for import in imports {
        ts.take_work(1);
        if elided.contains(&import.offset) {
            continue;
        }
        let mut targets = Vec::new();
        if importer
            .read_folder(import, &|_| false, &mut targets, false, &charge, None)
            .is_err()
        {
            continue;
        }
        edges.extend(
            targets
                .into_iter()
                .filter(|(target, type_only)| !type_only && judged(repo.policy.exclude, target))
                .map(|(target, _)| (import.offset, target)),
        );
    }
    edges
}

/// Import declarations TypeScript drops from its output because every binding is used only as a type.
fn elided_declarations(ts: &TsCtx<'_>) -> BTreeSet<u32> {
    let mut elided = BTreeSet::new();
    if !ts.program.source_type.is_typescript() {
        return elided;
    }
    let scoping = ts.semantic.scoping();
    for node in ts.nodes() {
        let AstKind::ImportDeclaration(declaration) = node.kind() else {
            continue;
        };
        let Some(specifiers) = declaration.specifiers.as_ref().filter(|s| !s.is_empty()) else {
            continue;
        };
        let type_only = |specifier: &ImportDeclarationSpecifier<'_>| {
            type_import(specifier)
                || specifier.local().symbol_id.get().is_some_and(|symbol| {
                    ts.counted(scoping.get_resolved_references(symbol))
                        .all(type_reference)
                })
        };
        if ts.counted(specifiers.iter()).all(type_only) {
            elided.insert(declaration.source.span.start);
        }
    }
    elided
}

fn dependency_edges(
    ts: &TsCtx<'_>,
    repo: &RepoCtx<'_, '_>,
    resolution: &Resolution<'_, '_>,
    path: &str,
) -> Edges {
    let Some(kind) = source_type(path) else {
        return Edges::new();
    };
    let reader = resolution
        .tree
        .reader
        .expect("repository context has a reader");
    // An unreadable or unparseable file has no edges here; its own scan reports it.
    match reader.read(path) {
        Ok(Some(bytes)) => {
            parse_dependency(ts, path, &bytes, kind, |child| edges(child, repo)).unwrap_or_default()
        }
        Ok(None) | Err(_) => Edges::new(),
    }
}

fn cycles(ts: &TsCtx<'_>, repo: &RepoCtx<'_, '_>, findings: &mut Findings) {
    let Ok(resolution) = &repo.resolution else {
        return;
    };
    let rooted = Path::new("/").join(ts.path);
    // A linked file is reported at its target.
    if !matches!(resolution.tree.follow(&rooted), Ok(path) if path == rooted) {
        return;
    }
    let Ok(name) = repository_name(&rooted) else {
        return;
    };
    let mut graph = repo.graph.lock().unwrap_or_else(PoisonError::into_inner);
    let members = graph.component(name, |node| {
        if node == name {
            edges(ts, repo)
        } else {
            dependency_edges(ts, repo, resolution, node)
        }
    });
    // One finding per component, at its first path, so unrelated changes leave its ledger key alone.
    if members.len() < 2 || members[0] != name {
        return;
    }
    let Some((offset, next)) = graph.edges[name]
        .iter()
        .find(|(_, to)| to != name && members.binary_search(to).is_ok())
    else {
        return;
    };
    let mut circle = vec![name.to_owned()];
    circle.extend(graph.path_back(next, name, &members));
    findings.report(
        *offset as usize,
        Some(&format!(
            "{} modules import each other: {}",
            members.len(),
            circle.join(" -> ")
        )),
    );
}
