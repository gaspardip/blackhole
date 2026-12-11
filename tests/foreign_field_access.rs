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

fn measure_wildcard_imports(
    imports: usize,
    mappings: usize,
    relative_first: bool,
    separate: bool,
) -> (Vec<Finding>, u64) {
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
    let declarations = if separate {
        let mut declarations = String::new();
        for name in &names {
            writeln!(declarations, "import {{ {name} }} from '#model/entry'").unwrap();
        }
        declarations
    } else {
        format!("import {{ {} }} from '#model/entry'\n", names.join(", "))
    };
    let app =
        format!("{declarations}import {{ Relative }} from './relative'\n{first}{writes}{last}");
    findings_with_work([
        ("app.ts", app.as_bytes()),
        ("model.ts", model.as_bytes()),
        ("package.json", package.as_bytes()),
        ("relative.ts", b"export class Relative { value = 0 }"),
    ])
}

#[test]
fn named_imports_share_resolution_work_within_a_declaration() {
    assert_shared_resolution(false);
}

#[test]
fn identical_import_declarations_share_resolution_in_both_write_orders() {
    assert_shared_resolution(true);
}

fn assert_shared_resolution(separate: bool) {
    let (single_hits, single_work) = measure_wildcard_imports(1, 2_000, false, separate);
    let (_, single_baseline) = measure_wildcard_imports(1, 0, false, separate);
    let (_, many_baseline) = measure_wildcard_imports(64, 0, false, separate);
    let (first_hits, first_work) = measure_wildcard_imports(64, 2_000, true, separate);
    let (last_hits, last_work) = measure_wildcard_imports(64, 2_000, false, separate);
    assert_eq!(single_hits.len(), 2);
    assert_eq!((first_hits.len(), last_hits.len()), (65, 65));
    for hits in [first_hits, last_hits] {
        assert!(
            hits.iter()
                .all(|hit| hit.note.as_deref().unwrap().starts_with("writes "))
        );
    }
    let mapping_work = single_work - single_baseline;
    assert!(mapping_work > 0);
    assert!(first_work.max(last_work) <= many_baseline + mapping_work);
}

#[test]
fn exhausted_resolution_reports_errors_at_writes() {
    let (hits, _) = measure_wildcard_imports(2, 40_000, false, true);
    let observed: Vec<_> = hits
        .iter()
        .map(|hit| {
            (
                hit.path.as_str(),
                hit.line,
                hit.col,
                hit.note.as_deref().unwrap(),
            )
        })
        .collect();
    let note = "package manifest resolution exceeded the work budget";
    assert_eq!(
        observed,
        [
            ("app.ts", 133, 7, note),
            ("app.ts", 135, 7, note),
            ("app.ts", 137, 10, note)
        ]
    );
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
fn identical_specifiers_with_distinct_resolution_modes_keep_distinct_field_proofs() {
    let files: [(&str, &[u8]); 4] = [
        ("app.mts", b"
import type { Model as Imported } from 'pkg' with { 'resolution-mode': 'import' }
import type { Model as Required } from 'pkg' with { 'resolution-mode': 'require' }
function write(imported: Imported, required: Required) {
  imported.value = 1
  required.value = 1
}
"),
        ("node_modules/pkg/package.json", br#"{"exports":{".":{"import":{"types":"./import.d.mts"},"require":{"types":"./require.d.cts"}}}}"#),
        ("node_modules/pkg/import.d.mts", b"export declare class Model { value: number }"),
        ("node_modules/pkg/require.d.cts", b"export declare class Model { set value(next: number) }"),
    ];
    let (hits, _) = findings_with_work(files);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, 5);
    assert_eq!(
        hits[0].note.as_deref(),
        Some("writes Model.value from outside Model; ask Model to change it")
    );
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
fn distinct_missing_imports_share_the_package_scope_walk() {
    let measure = |imports, depth| {
        let path = format!("{}app.ts", "nested/".repeat(depth));
        let mut source = String::new();
        for index in 0..imports {
            writeln!(
                source,
                "import {{ Model as Model{index} }} from './missing{index}'\nconst item{index} = new Model{index}()\nitem{index}.value = 1"
            )
            .unwrap();
        }
        let (hits, work) = findings_with_work([(path.as_str(), source.as_bytes())]);
        assert_eq!(hits.len(), 0);
        work
    };
    let depth = 256;
    let one_walk = measure(1, depth) - measure(1, 0);
    let many_walks = measure(64, depth) - measure(64, 0);
    assert!(one_walk >= u64::try_from(depth).unwrap(), "{one_walk}");
    assert_eq!(many_walks, one_walk);
}

#[test]
fn distinct_missing_bare_imports_share_the_package_search_walk() {
    let measure = |imports, depth| {
        let path = format!("{}app.mts", "nested/".repeat(depth));
        let mut source = String::new();
        for index in 0..imports {
            writeln!(
                source,
                "import type {{ Model as M{index} }} from 'missing{index:04}'; function f{index}(item: M{index}) {{ item.value = 1 }}"
            )
            .unwrap();
        }
        let (hits, work) = findings_with_work([(path.as_str(), source.as_bytes())]);
        (hits.len(), work)
    };
    let depth = 256;
    let (shallow_one_hits, shallow_one) = measure(1, 0);
    let (deep_one_hits, deep_one) = measure(1, depth);
    let (shallow_many_hits, shallow_many) = measure(512, 0);
    let (deep_many_hits, deep_many) = measure(512, depth);
    eprintln!(
        "1 import: {shallow_one} shallow, {deep_one} deep; 512 imports: {shallow_many} shallow, {deep_many} deep"
    );
    let one_walk = deep_one - shallow_one;
    assert!(one_walk >= u64::try_from(depth).unwrap(), "{one_walk}");
    assert_eq!(deep_many - shallow_many, one_walk);
    assert_eq!(
        [
            shallow_one_hits,
            deep_one_hits,
            shallow_many_hits,
            deep_many_hits
        ],
        [0; 4]
    );
}
