#![cfg(feature = "development-rules")]
mod common;
use common::{Result, git};
use std::{fs, path::Path, process::Command};

const MODULE: &str = "export const price = (net: number) => net * 2;\n\nexport const tax = (net: number) => net / 5;\n";

/// A module that loses the last import of `tax`, and the files beside it.
type Case = (&'static str, &'static [(&'static str, &'static str)]);

const SILENT: &[Case] = &[
    (
        "src/price",
        &[(
            "package.json",
            r#"{ "name": "shop", "exports": { ".": "./dist/price" } }"#,
        )],
    ),
    (
        "src/price",
        &[("package.json", r#"{ "name": "shop", "main": "price.js" }"#)],
    ),
    (
        "src/price",
        &[(
            "package.json",
            r#"{ "name": "shop", "types": "./dist/price.d.ts" }"#,
        )],
    ),
    (
        "src/price",
        &[(
            "package.json",
            "\u{feff}{ \"name\": \"shop\", \"main\": \"price.js\" }",
        )],
    ),
    (
        "shop/src/price",
        &[
            ("shop/src/package.json", r#"{ "type": "module" }"#),
            (
                "shop/package.json",
                r#"{ "name": "shop", "exports": { "./*": "./dist/*.js" } }"#,
            ),
        ],
    ),
    (
        "src/price",
        &[("package.json", r#"{ "exports": { "./*": "./dist/*.js" } }"#)],
    ),
    (
        "src/price",
        &[
            ("src/package.json", "{ {{name}} }"),
            ("package.json", r#"{ "exports": { "./*": "./dist/*.js" } }"#),
        ],
    ),
    (
        "src/price",
        &[(
            "package.json",
            r#"{ "scripts": { "build": "esbuild \"src/price.ts\" --bundle" } }"#,
        )],
    ),
    (
        "src/price",
        &[("knip.json", r#"{ "entry": ["src/price.ts!"] }"#)],
    ),
    (
        "cli",
        &[(
            "package.json",
            r#"{ "scripts": { "build": "esbuild \"cli.ts\" --bundle" } }"#,
        )],
    ),
    (
        "cli",
        &[("package.json", r#"{ "knip": { "entry": ["cli.ts!"] } }"#)],
    ),
    ("src/price", &[("rates.txt", "'#price'")]),
    ("src/price", &[("rates.txt", "`#price`")]),
    ("src/price", &[("rates.txt", "(@price)")]),
    ("src/price", &[("rates.txt", "<~price>")]),
    ("src/price", &[("rates.txt", "rates=#price;")]),
    ("src/price", &[("rates.txt", "a|#price,b")]),
    ("src/price", &[("rates.txt", "[#price]")]),
    ("src/price", &[("rates.txt", "{#price}")]),
    (
        "src/price",
        &[(
            "src/report.ts",
            "import * as money from \"./price\";\n\nconsole.log(Object.keys(money);\n",
        )],
    ),
];

const REPORTED: &[Case] = &[
    (
        "src/types",
        &[(
            "package.json",
            r#"{ "name": "shop", "types": "./dist/shop.d.ts" }"#,
        )],
    ),
    (
        "src/price",
        &[(
            "tools/package.json",
            r#"{ "name": "tools", "exports": { "./*": "./dist/*.js" } }"#,
        )],
    ),
    ("src/price", &[("package.json", "{")]),
];

fn commit(root: &Path, side: &str) -> Result<String> {
    git(root, &["add", "-A"])?;
    git(root, &["commit", "-qm", side])?;
    git(root, &["rev-parse", "HEAD"])
}

fn judge(&(module, beside): &Case) -> Result<String> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    git(root, &["init", "-q"])?;
    let file = format!("{module}.ts");
    for (path, text) in beside.iter().copied().chain([(file.as_str(), MODULE)]) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().ok_or("a file has a folder")?)?;
        fs::write(path, text)?;
    }
    let user =
        |names| format!("import {{ {names} }} from \"./{module}\";\n\nconsole.log({names});\n");
    fs::write(root.join("main.ts"), user("price, tax"))?;
    let base = commit(root, "base")?;
    fs::write(root.join("main.ts"), user("price"))?;
    let head = commit(root, "head")?;
    let out = Command::new(env!("CARGO_BIN_EXE_blackhole"))
        .current_dir(root)
        .args(["ci", "--base", &base, "--head", &head])
        .args(["--today", "2026-11-18"])
        .output()?;
    assert!(out.stderr.is_empty(), "{out:?}");
    Ok(String::from_utf8(out.stdout)?)
}

#[test]
fn an_export_its_package_or_an_unreadable_file_may_use() -> Result<()> {
    for (cases, reported) in [(SILENT, false), (REPORTED, true)] {
        for case in cases {
            let stdout = judge(case)?;
            let finding = format!("{}.ts:3:14 ts/no-orphaned-export ", case.0);
            assert_eq!(stdout.contains(&finding), reported, "{case:?}: {stdout}");
        }
    }
    Ok(())
}
