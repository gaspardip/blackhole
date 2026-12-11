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
fn repeated_writes_count_diagnostic_bytes_as_work() {
    let class = "Model".repeat(128);
    let source = format!(
        "class {class} {{ value = 0 }}\nconst item = new {class}()\n{}",
        WRITE.repeat(128)
    );
    let (hits, work) = findings_with_work([("writes.ts", source.as_bytes())]);
    assert_eq!(hits.len(), 128);
    let diagnostic_bytes: usize = hits
        .iter()
        .map(|hit| hit.note.as_ref().unwrap().len())
        .sum();
    assert!(
        work >= u64::try_from(diagnostic_bytes).unwrap(),
        "{work} work for {diagnostic_bytes} diagnostic bytes"
    );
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
        let source = format!("{merges}class Model {{ value = 0 }}\n{aliases}");
        let importer = format!(
            "import {{ Alias{} as Model }} from './model'\n{INSTANCE}{WRITE}",
            size - 1
        );
        let (hits, work) = run_with_work(
            std::slice::from_ref(rule),
            &Config::default(),
            [
                ("model.ts", source.as_bytes()),
                ("app.ts", importer.as_bytes()),
            ],
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, "app.ts");
        work
    };
    let small = measure(128);
    let large = measure(512);
    assert!(large <= small * 6, "work grew from {small} to {large}");
}

#[test]
fn decorated_classes_do_not_supply_fields() {
    for source in [
        include_str!("../rules/ts/no-foreign-field-access/accept/class-decorator.ts"),
        include_str!("../rules/ts/no-foreign-field-access/accept/member-decorator.ts"),
    ] {
        assert_eq!(measure(source).0, 0, "{source}");
    }
}

#[test]
fn loop_head_initializer_is_not_receiver_evidence() {
    let source = include_bytes!("../rules/ts/no-foreign-field-access/accept/for-in-initializer.js");
    let (hits, _) = findings_with_work([("app.js", source.as_slice())]);
    assert_eq!(hits.len(), 0);
}

#[test]
fn imports_outside_the_checkout_supply_no_fields() {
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
fn bare_and_package_imports_supply_no_fields() {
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
fn directory_package_manifests_make_index_fallback_unknown() {
    let files: [(&str, &[u8]); 5] = [
        (
            "app.ts",
            include_bytes!(
                "../rules/ts/no-foreign-field-access/accept/directory-package-manifest/tree/app.ts"
            ),
        ),
        (
            "model/package.json",
            include_bytes!(
                "../rules/ts/no-foreign-field-access/accept/directory-package-manifest/tree/model/package.json"
            ),
        ),
        (
            "model/actual.ts",
            include_bytes!(
                "../rules/ts/no-foreign-field-access/accept/directory-package-manifest/tree/model/actual.ts"
            ),
        ),
        (
            "model/actual.js",
            include_bytes!(
                "../rules/ts/no-foreign-field-access/accept/directory-package-manifest/tree/model/actual.js"
            ),
        ),
        (
            "model/index.ts",
            include_bytes!(
                "../rules/ts/no-foreign-field-access/accept/directory-package-manifest/tree/model/index.ts"
            ),
        ),
    ];
    assert_eq!(measure_files(files).0, 0);
}

#[test]
fn unrelated_eval_text_preserves_declared_receiver_evidence() {
    assert_eq!(
        measure(&format!(
            "{MODEL}{INSTANCE}export const label = \"eval\"\n{WRITE}"
        ))
        .0,
        1
    );
}

#[test]
fn wrapped_class_field_keys_name_a_slot() {
    assert_eq!(
        measure(&format!(
            "class Model {{ [(<string>('value' satisfies string) as string)!] = 0 }}\n{INSTANCE}{WRITE}"
        )).0,
        1
    );
}

#[test]
fn only_accessors_for_the_written_slot_exclude_it() {
    for (key, expected) in [("[('other')]", 1), ("[key]", 1), ("[('value')]", 0)] {
        let source = format!(
            "declare const key: string\nclass Model {{ value = 0; get {key}() {{ return 0 }} }}\n{INSTANCE}{WRITE}"
        );
        assert_eq!(measure(&source).0, expected, "{key}");
    }
}

#[test]
fn computed_class_keys_use_the_enclosing_function_receiver() {
    let source = format!(
        "{MODEL}function f(this: Model) {{
            class Other extends Model {{
                [this.value++]() {{}}
                [this.value++] = 0
                accessor [this.value++] = 0
                field = this.value++
            }}
        }}"
    );
    let (hits, _) = findings_with_work([("app.ts", source.as_bytes())]);
    assert_eq!(
        hits.iter().map(|hit| hit.line).collect::<Vec<_>>(),
        [4, 5, 6]
    );
}

#[test]
fn extensionless_files_do_not_supply_or_shadow_class_evidence() {
    let importer = b"import { Model } from './model'; const item = new Model(); item.value = 1";
    let model = b"export class Model { value = 0 }";
    let files = [
        ("app.ts", importer.as_slice()),
        ("model", model.as_slice()),
        ("model.ts", model.as_slice()),
    ];
    assert_eq!(measure_files(files).0, 1);
    assert_eq!(measure_files(files[..2].iter().copied()).0, 0);
}

#[test]
fn exempt_writes_stay_silent_when_sibling_heritage_shares_a_cached_error() {
    let mut source = format!(
        "import {{ Broken }} from './broken'\n{MODEL}{INSTANCE}class Exempt extends Model {{ edit() {{"
    );
    for index in 0..64 {
        writeln!(
            source,
            "class C{index} extends Broken {{ write() {{ {WRITE} }} }}"
        )
        .unwrap();
    }
    source.push_str("} }\nclass Foreign extends Broken { write() { item.value = 2 } }");
    let (hits, _) = findings_with_work([
        ("app.ts", source.as_bytes()),
        ("broken.d.ts", b"export declare class Broken {".as_slice()),
    ]);
    assert_eq!(hits.iter().filter(|hit| hit.path == "app.ts").count(), 1);
    assert!(hits.iter().any(|hit| {
        hit.path == "app.ts"
            && hit
                .note
                .as_ref()
                .is_some_and(|note| note.contains("broken.d.ts"))
    }));
}

#[test]
fn array_assignment_holes_count_as_work() {
    let measure_holes = |holes: usize| {
        let commas = ",".repeat(holes);
        measure(&format!("{MODEL}{INSTANCE};[{commas}item.value] = [];"))
    };
    let (small_hits, small_work) = measure_holes(1);
    let (large_hits, large_work) = measure_holes(262_144);
    assert_eq!((small_hits, large_hits), (1, 1));
    assert!(
        large_work >= small_work + 262_143,
        "{small_work} -> {large_work}"
    );
}

#[test]
fn absent_bracket_keys_count_as_work() {
    let measure_key = |length: usize| {
        let key = "x".repeat(length);
        measure(&format!("{MODEL}{INSTANCE}item['{key}'] = 1;"))
    };
    let (small_hits, small_work) = measure_key(1);
    let (large_hits, large_work) = measure_key(1_048_576);
    assert_eq!((small_hits, large_hits), (0, 0));
    assert!(
        large_work >= small_work + 1_048_575,
        "{small_work} -> {large_work}"
    );
}

#[test]
fn copied_class_strings_count_as_work() {
    let shapes: [fn(&str) -> String; 4] = [
        |name| format!("class Model {{ ['{name}'] = 0 }} const item = new Model(); item.miss = 1;"),
        |name| {
            format!(
                "class Model {{ constructor(public {name} = 0) {{}} }} const item = new Model(); item.miss = 1;"
            )
        },
        |name| format!("class {name} {{ value = 0 }} const item = new {name}(); item.miss = 1;"),
        |name| {
            format!(
                "class Model {{ value = 0 }} export {{ Model as {name} }}; const item = new Model(); item.miss = 1;"
            )
        },
    ];
    for shape in shapes {
        let (small_hits, small_work) = measure(&shape("k"));
        let (large_hits, large_work) = measure(&shape(&"k".repeat(1_048_576)));
        assert_eq!((small_hits, large_hits), (0, 0));
        assert!(
            large_work >= small_work + 1_048_575,
            "{} -> {small_work} -> {large_work}",
            shape("k")
        );
    }
}

#[test]
fn imported_names_count_as_work() {
    let long = "k".repeat(1_048_576);
    let model = format!("class Model {{ value = 0 }} export {{ Model as k, Model as {long} }};");
    let measure_import = |name: &str| {
        let app = format!(
            "import {{ {name} as M }} from './model'; const item = new M(); item.value = 1;"
        );
        measure_files([("app.ts", app.as_bytes()), ("model.ts", model.as_bytes())])
    };
    let (small_hits, small_work) = measure_import("k");
    let (large_hits, large_work) = measure_import(&long);
    assert_eq!((small_hits, large_hits), (1, 1));
    assert!(
        large_work >= small_work + 1_048_575,
        "{small_work} -> {large_work}"
    );
}

#[test]
fn judged_path_bytes_count_as_work() {
    let source = b"class Model { value = 0 } const item = new Model(); item.miss = 1;".as_slice();
    let measure_path = |length: usize| {
        let path = format!("{}.ts", "p".repeat(length));
        measure_files([(path.as_str(), source)])
    };
    let (small_hits, small_work) = measure_path(1);
    let (large_hits, large_work) = measure_path(2_048);
    assert_eq!((small_hits, large_hits), (0, 0));
    assert!(
        large_work >= small_work + 2_047,
        "{small_work} -> {large_work}"
    );
}

#[test]
fn importer_path_work_is_charged_once_per_file() {
    let measure_importer = |depth: usize, imports: usize| {
        let path = format!("{}app.ts", "directory/".repeat(depth));
        let mut source = String::new();
        for index in 0..imports {
            writeln!(
                source,
                "import {{ Model as M{index} }} from './model{index}'; M{index}.value = 1;"
            )
            .unwrap();
        }
        measure_files([(path.as_str(), source.as_bytes())]).1
    };
    let path_cost = |imports| measure_importer(256, imports) - measure_importer(1, imports);
    assert_eq!(path_cost(64), path_cost(1));
}

#[test]
fn failed_dependency_parse_bytes_count_as_work() {
    let measure_dependency = |length: usize| {
        let comment = "x".repeat(length);
        let model = format!("/*{comment}*/ export declare class Model {{");
        measure_files([
            (
                "app.ts",
                b"import { Model } from './model'; const item = new Model(); item.value = 1;"
                    .as_slice(),
            ),
            ("model.d.ts", model.as_bytes()),
        ])
    };
    let (small_hits, small_work) = measure_dependency(1);
    let (large_hits, large_work) = measure_dependency(1_048_576);
    assert_eq!((small_hits, large_hits), (1, 1));
    assert!(
        large_work >= small_work + 1_048_575,
        "{small_work} -> {large_work}"
    );
}
