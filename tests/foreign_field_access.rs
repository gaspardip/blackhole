use std::fmt::Write as _;

use blackhole_check::{
    config::Config,
    engine::{Finding, registry, run_with_work},
};

fn measure(source: &str) -> (usize, u64) {
    measure_files([("writes.ts", source.as_bytes())])
}

fn measure_files<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> (usize, u64) {
    let (hits, work) = findings_with_work(files);
    (hits.len(), work)
}

fn findings_with_work<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> (Vec<Finding>, u64) {
    let rule = registry()
        .iter()
        .find(|rule| rule.id == "ts/no-foreign-field-access")
        .unwrap();
    run_with_work(std::slice::from_ref(rule), &Config::default(), files)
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

#[test]
fn replaced_or_decorated_classes_do_not_prove_fields() {
    for source in [
        include_str!("../rules/ts/no-foreign-field-access/accept/constructor-replacement.ts"),
        include_str!("../rules/ts/no-foreign-field-access/accept/class-decorator.ts"),
        include_str!("../rules/ts/no-foreign-field-access/accept/member-decorator.ts"),
    ] {
        assert_eq!(measure(source).0, 0, "{source}");
    }
}

#[test]
fn loop_head_initializer_does_not_prove_the_receiver() {
    let source = include_bytes!("../rules/ts/no-foreign-field-access/accept/for-in-initializer.js");
    let (hits, _) = findings_with_work([("app.js", source.as_slice())]);
    assert_eq!(hits.len(), 0);
}

#[test]
fn imports_outside_the_checkout_do_not_prove_fields() {
    let (hits, _) = findings_with_work([
        (
            "app.mjs",
            include_bytes!(
                "../rules/ts/no-foreign-field-access/accept/outside-checkout/tree/app.mjs"
            )
            .as_slice(),
        ),
        (
            "model.mjs",
            include_bytes!(
                "../rules/ts/no-foreign-field-access/accept/outside-checkout/tree/model.mjs"
            )
            .as_slice(),
        ),
    ]);
    assert_eq!(hits.len(), 0);
}

#[test]
fn bare_and_package_imports_do_not_prove_fields() {
    let files: [(&str, &[u8]); 4] = [
        (
            "app.mts",
            b"
import type { Model as Bare } from 'pkg'
import type { Model as Mapped } from '#model'
function write(bare: Bare, mapped: Mapped) {
    bare.value = 1
    mapped.value = 1
}
",
        ),
        (
            "node_modules/pkg/index.d.ts",
            b"export declare class Model { value: number }",
        ),
        (
            "model.d.ts",
            b"export declare class Model { value: number }",
        ),
        (
            "package.json",
            br##"{"imports":{"#model":"./model.d.ts"}}"##,
        ),
    ];
    let (hits, _) = findings_with_work(files);
    assert_eq!(hits.len(), 0);
}

#[test]
fn ambient_base_does_not_prove_the_runtime_constructor() {
    let (hits, _) = findings_with_work([
        (
            "app.mts",
            include_bytes!(
                "../rules/ts/no-foreign-field-access/accept/ambient-runtime-base/tree/app.mts"
            )
            .as_slice(),
        ),
        (
            "base.d.mts",
            include_bytes!(
                "../rules/ts/no-foreign-field-access/accept/ambient-runtime-base/tree/base.d.mts"
            )
            .as_slice(),
        ),
        (
            "base.mjs",
            include_bytes!(
                "../rules/ts/no-foreign-field-access/accept/ambient-runtime-base/tree/base.mjs"
            )
            .as_slice(),
        ),
    ]);
    assert!(hits.is_empty(), "{} unexpected findings", hits.len());
}

#[test]
fn a_constructor_can_install_a_setter_on_this() {
    let source =
        include_str!("../rules/ts/no-foreign-field-access/accept/constructor-defines-setter.ts");
    assert_eq!(measure(source).0, 0);
}

#[test]
fn a_base_constructor_can_pass_this_to_an_observable() {
    let source =
        include_str!("../rules/ts/no-foreign-field-access/accept/constructor-observable.ts");
    assert_eq!(measure(source).0, 0);
}

#[test]
fn a_base_constructor_can_assign_this_to_another_object() {
    let source =
        include_str!("../rules/ts/no-foreign-field-access/accept/constructor-assigns-this.ts");
    assert_eq!(measure(source).0, 0);
}

#[test]
fn imported_class_heritage_is_shared_across_writers() {
    let measure = |size| {
        let mut files = vec![("class0.ts".to_owned(), "export class Model {}".to_owned())];
        for index in 1..size {
            let base = index - 1;
            files.push((
                format!("class{index}.ts"),
                format!("import {{ Model as Base }} from './class{base}'; export class Model extends Base {{ value = 0 }}"),
            ));
        }
        let leaf = size - 1;
        let writer = format!("import {{ Model }} from './class{leaf}';\n{INSTANCE}{WRITE}");
        for index in 0..size {
            files.push((format!("writer{index}.ts"), writer.clone()));
        }
        measure_files(
            files
                .iter()
                .map(|(path, source)| (path.as_str(), source.as_bytes())),
        )
    };
    let (small_hits, small_work) = measure(64);
    let (large_hits, large_work) = measure(256);
    eprintln!(
        "64: {small_hits} hits, {small_work} work; 256: {large_hits} hits, {large_work} work"
    );
    assert_eq!((small_hits, large_hits), (64, 256));
    assert!(large_work <= small_work * 6, "{small_work} -> {large_work}");
}
