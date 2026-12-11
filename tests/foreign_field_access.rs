use std::fmt::Write as _;

use blackhole_check::{
    config::Config,
    engine::{registry, run_with_work},
};

fn measure(source: &str) -> (usize, u64) {
    measure_files([("writes.ts", source.as_bytes())])
}

fn measure_files<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> (usize, u64) {
    let rule = registry()
        .iter()
        .find(|rule| rule.id == "ts/no-foreign-field-access")
        .unwrap();
    let (hits, work) = run_with_work(std::slice::from_ref(rule), &Config::default(), files);
    (hits.len(), work)
}

fn assert_linear_writes(build: impl Fn(usize) -> String, writes: impl Fn(usize) -> usize) {
    let (small_hits, small_work) = measure(&build(128));
    let (large_hits, large_work) = measure(&build(512));
    eprintln!(
        "128: {small_hits} hits, {small_work} work; 512: {large_hits} hits, {large_work} work"
    );
    assert_eq!(small_hits, writes(128));
    assert_eq!(large_hits, writes(512));
    assert!(large_work <= small_work * 6);
}

const MODEL: &str = "class Model { value = 0 }\n";
const INSTANCE: &str = "const item = new Model()\n";
const WRITE: &str = "item.value = 1\n";

fn parens(expression: &str, depth: usize) -> String {
    format!("{}{expression}{}", "(".repeat(depth), ")".repeat(depth))
}

fn blocks(writes: &str, depth: usize) -> String {
    format!("{}{writes}{}", "{\n".repeat(depth), "}\n".repeat(depth))
}

#[test]
fn deep_blocks_judge_every_write_with_linear_work() {
    let rule = registry()
        .iter()
        .find(|rule| rule.id == "ts/no-foreign-field-access")
        .unwrap();
    let shallow = format!("{MODEL}{INSTANCE}{WRITE}");
    let measure_deep = |writes, depth| {
        let deep = format!("{MODEL}{INSTANCE}{}", blocks(&WRITE.repeat(writes), depth));
        let (hits, work) = run_with_work(
            std::slice::from_ref(rule),
            &Config::default(),
            [
                ("deep.ts", deep.as_bytes()),
                ("shallow.ts", shallow.as_bytes()),
            ],
        );
        assert_eq!(
            hits.iter().filter(|hit| hit.path == "shallow.ts").count(),
            1
        );
        (
            hits.iter().filter(|hit| hit.path == "deep.ts").count(),
            work,
        )
    };
    let (small_hits, small_work) = measure_deep(192, 160);
    let (large_hits, large_work) = measure_deep(768, 640);
    eprintln!(
        "192: {small_hits} hits, {small_work} work; 768: {large_hits} hits, {large_work} work"
    );
    assert_eq!(small_hits, 192);
    assert_eq!(large_hits, 768);
    assert!(large_work <= small_work * 6);
}

#[test]
fn repeated_writes_resolve_parenthesized_initializers_once() {
    assert_linear_writes(
        |n| {
            format!(
                "{MODEL}const item = {}\n{}",
                parens("new Model()", n),
                WRITE.repeat(n)
            )
        },
        |n| n,
    );
}

#[test]
fn repeated_writes_resolve_parenthesized_constructors_once() {
    assert_linear_writes(
        |n| {
            format!(
                "{MODEL}const item = new {}()\n{}",
                parens("Model", n),
                WRITE.repeat(n)
            )
        },
        |n| n,
    );
}

#[test]
fn repeated_writes_inside_nested_blocks_have_linear_work() {
    assert_linear_writes(
        |n| format!("{MODEL}{INSTANCE}{}", blocks(&WRITE.repeat(n), n / 4)),
        |n| n,
    );
}

#[test]
fn typed_this_writes_inside_nested_blocks_have_linear_work() {
    assert_linear_writes(
        |n| {
            format!(
                "{MODEL}function update(this: Model) {{\n{}}}",
                blocks(&"this.value = 1\n".repeat(n), n / 4)
            )
        },
        |n| n,
    );
}

fn nested_classes(depth: usize, heritage: &str, each_level: &str, innermost: &str) -> String {
    let mut source = format!("{MODEL}{INSTANCE}class Base {{}}\n");
    for level in 0..depth {
        writeln!(
            source,
            "class C{level}{heritage} {{ update() {{\n{each_level}"
        )
        .unwrap();
    }
    format!("{source}{innermost}{}", "} }\n".repeat(depth))
}

#[test]
fn repeated_writes_inside_nested_classes_have_linear_work() {
    assert_linear_writes(|n| nested_classes(n / 4, "", "", &WRITE.repeat(n)), |n| n);
}

#[test]
fn a_write_at_each_nested_class_level_has_linear_work() {
    assert_linear_writes(
        |n| nested_classes(n / 4, " extends Base", WRITE, ""),
        |n| n / 4,
    );
}

#[test]
fn repeated_writes_resolve_parenthesized_heritage_once() {
    assert_linear_writes(
        |n| {
            format!(
                "{MODEL}{INSTANCE}class Base {{}}\nclass Unrelated extends {} {{ update() {{\n{}}} }}",
                parens("Base", n),
                WRITE.repeat(n)
            )
        },
        |n| n,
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

fn measure_wildcard_imports(imports: usize, mappings: usize, relative_first: bool) -> (usize, u64) {
    let mut package = String::from(r##"{"imports":{"#model/*":"./model.ts""##);
    for index in 0..mappings {
        write!(package, r##","#{index}/*":"./unused.ts""##).unwrap();
    }
    package.push_str("}}");

    let mut model = String::new();
    let mut writes = "void 0\n".repeat(128);
    let mut names = Vec::new();
    for index in 0..imports {
        names.push(format!("C{index}"));
        writeln!(model, "export class C{index} {{ value = 0 }}").unwrap();
        writeln!(
            writes,
            "const item{index} = new C{index}()\nitem{index}.value = 1"
        )
        .unwrap();
    }
    let relative_write = "const relative = new Relative()\nrelative.value = 1\n";
    let (first, last) = if relative_first {
        (relative_write, "")
    } else {
        ("", relative_write)
    };
    let app = format!(
        "import {{ {} }} from '#model/entry'\nimport {{ Relative }} from './relative'\n{first}{writes}{last}",
        names.join(", ")
    );
    measure_files([
        ("app.ts", app.as_bytes()),
        ("model.ts", model.as_bytes()),
        ("package.json", package.as_bytes()),
        ("relative.ts", b"export class Relative { value = 0 }"),
    ])
}

#[test]
fn named_imports_share_resolution_work_within_a_declaration() {
    let (single_hits, single_work) = measure_wildcard_imports(1, 2_000, false);
    let (_, single_baseline) = measure_wildcard_imports(1, 0, false);
    let (_, many_baseline) = measure_wildcard_imports(64, 0, false);
    let (first_hits, first_work) = measure_wildcard_imports(64, 2_000, true);
    let (last_hits, last_work) = measure_wildcard_imports(64, 2_000, false);
    assert_eq!(single_hits, 2);
    assert_eq!((first_hits, last_hits), (65, 65));
    let mapping_work = single_work - single_baseline;
    assert!(mapping_work > 0);
    assert!(first_work.max(last_work) <= many_baseline + mapping_work);
}
