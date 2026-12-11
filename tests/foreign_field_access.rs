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
