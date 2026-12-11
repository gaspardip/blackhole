use std::fmt::Write as _;

use blackhole_check::{
    config::Config,
    engine::{registry, run_with_work},
};

#[test]
fn unfinished_ancestor_walks_leave_writes_unjudged() {
    let rule = registry()
        .iter()
        .find(|rule| rule.id == "ts/no-foreign-field-access")
        .unwrap();
    let outside = "class Model { value = 0 }\nconst item = new Model()\n";
    let writes = "item.value = 1\n".repeat(768);
    let deep = format!(
        "{outside}{}{writes}{}",
        "{\n".repeat(640),
        "}\n".repeat(640)
    );
    let shallow = format!("{outside}item.value = 1\n");
    let (hits, _) = run_with_work(
        std::slice::from_ref(rule),
        &Config::default(),
        [
            ("deep.ts", deep.as_bytes()),
            ("shallow.ts", shallow.as_bytes()),
        ],
    );
    let counted = hits.iter().filter(|hit| hit.path == "deep.ts").count();
    assert!((1..768).contains(&counted), "judged {counted} deep writes");
    assert_eq!(
        hits.iter().filter(|hit| hit.path == "shallow.ts").count(),
        1
    );
}

#[test]
fn repeated_writes_scan_each_annotation_once() {
    let rule = registry()
        .iter()
        .find(|rule| rule.id == "ts/no-foreign-field-access")
        .unwrap();
    for (ty, has_owner) in [("Model", true), ("unknown", false)] {
        let measure = |size: usize| {
            let nullable = " | null".repeat(size);
            let writes = "item.value = 1\n".repeat(size);
            let source = format!(
                "class Model {{ value = 0 }}\nfunction update(item: {ty}{nullable}) {{\n{writes}}}"
            );
            let (hits, work) = run_with_work(
                std::slice::from_ref(rule),
                &Config::default(),
                [("writes.ts", source.as_bytes())],
            );
            assert_eq!(hits.len(), if has_owner { size } else { 0 });
            work
        };
        let small = measure(128);
        let large = measure(512);
        assert!(
            large <= small * 6,
            "{ty}: work grew from {small} to {large}"
        );
    }
}

#[test]
fn repeated_writes_resolve_each_merged_symbol_once() {
    let rule = registry()
        .iter()
        .find(|rule| rule.id == "ts/no-foreign-field-access")
        .unwrap();
    let measure = |size: usize| {
        let merges = "interface Model {}\n".repeat(size);
        let writes = "item.value = 1\n".repeat(size);
        let source = format!(
            "interface Model {{ value: number }}\n{merges}function edit(item: Model) {{\n{writes}}}"
        );
        let (hits, work) = run_with_work(
            std::slice::from_ref(rule),
            &Config::default(),
            [("merges.ts", source.as_bytes())],
        );
        assert!(hits.is_empty());
        work
    };
    let small = measure(128);
    let large = measure(512);
    assert!(large <= small * 6, "work grew from {small} to {large}");
}

#[test]
fn export_aliases_resolve_each_merged_symbol_once() {
    let rule = registry()
        .iter()
        .find(|rule| rule.id == "ts/no-foreign-field-access")
        .unwrap();
    let measure = |size: usize| {
        let merges = "interface Model {}\n".repeat(size);
        let aliases = (0..size).fold(String::new(), |mut aliases, n| {
            writeln!(aliases, "export {{ Model as Alias{n} }}").unwrap();
            aliases
        });
        let source = format!(
            "{merges}export class Model {{ value = 0 }}\n{aliases}const item = new Model()\nitem.value = 1\n"
        );
        let (hits, work) = run_with_work(
            std::slice::from_ref(rule),
            &Config::default(),
            [("model.ts", source.as_bytes())],
        );
        assert_eq!(hits.len(), 1);
        work
    };
    let small = measure(128);
    let large = measure(512);
    assert!(large <= small * 6, "work grew from {small} to {large}");
}
