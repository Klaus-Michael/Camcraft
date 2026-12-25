//! #6137: a tool's stated maximum chip load in the native tool library.
//! A library with a stated limit says version 11 (`MAX_CHIP_LOAD_VERSION`),
//! so an older build refuses the file by its version instead of dropping
//! the limit; the limit round-trips exactly. A library without one keeps
//! its older number, and an older version 1 file loads unchanged.
//!
//! Gate map (#6137): covers camcraft_app::tool_library, camcraft_app::commands (tool_import).
//!
//! Provenance: our own tests over our own format. A submodule of the
//! `tool_library` suite (#3187).

use super::*;
use camcraft_app::tool_library::MAX_CHIP_LOAD_VERSION;

/// The first catalog tool with a stated limit of 0.05 mm per tooth.
fn limited() -> (&'static str, Tool) {
    let (n, mut t) = catalog().into_iter().next().expect("a catalog tool");
    t.max_chip_load = Some(0.05);
    (n, t)
}

#[test]
fn a_library_with_a_stated_chip_load_limit_says_version_11_and_round_trips() {
    let (n, t) = limited();
    let (w, _) = world_with(&[(n, t.clone())]);
    let out = export_tool_library(&w).expect("export");
    let doc: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(doc["version"], json!(MAX_CHIP_LOAD_VERSION), "a stated limit steps the version: {out}");
    assert_eq!(MAX_CHIP_LOAD_VERSION, 11);
    assert_eq!(doc["tools"][0]["definition"]["max_chip_load"], json!(0.05), "the key is written");

    let back = parse_tool_library(&out).expect("this build reads its own file");
    assert_eq!(back.first().map(|l| l.tool.max_chip_load), Some(Some(0.05)), "the limit reads back");
    let (w2, mut h2) = world_with(&[]);
    import(&w2, &mut h2, &out).expect("import");
    assert_eq!(tool_named(&w2, n), Some(t), "the round trip is exact");
    assert_eq!(export_tool_library(&w2).expect("export again"), out, "a second export says the same");
}

#[test]
fn a_library_without_a_limit_keeps_its_older_version_and_an_old_v1_file_loads_unchanged() {
    let (w, _) = world_with(&first_two());
    let out = export_tool_library(&w).expect("export");
    let doc: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(doc["version"], json!(1), "no stated limit: the older number stays");
    assert!(doc["tools"][0]["definition"].get("max_chip_load").is_none(), "no key without a limit: {out}");

    // The same text read as an old version 1 file: every tool lands as it was, no limit stated.
    let (w2, mut h2) = world_with(&[]);
    import(&w2, &mut h2, &out).expect("an old v1 library loads");
    for (n, t) in first_two() {
        let got = tool_named(&w2, n).expect("landed");
        assert_eq!(got.max_chip_load, None, "{n}: an old file states no limit");
        assert_eq!(got, t, "{n}: the old file loads unchanged");
    }
    assert_eq!(export_tool_library(&w2).expect("export again"), out, "it saves again byte for byte");
}

#[test]
fn a_library_newer_than_the_chip_load_step_is_refused_by_version() {
    let next = MAX_CHIP_LOAD_VERSION + 1;
    let err = parse_tool_library(&format!(r#"{{"format":"camcraft-tools","version":{next},"tools":[]}}"#)).expect_err("newer");
    assert!(err.contains(&format!("version {next}")) && err.contains("1 to 11"), "{err}");
}
