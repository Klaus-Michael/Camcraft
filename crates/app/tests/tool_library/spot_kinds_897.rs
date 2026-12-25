//! #897: the spot drill and center drill tool kinds in the native tool
//! library and the project file. A library that holds one says version 10
//! (so an older build refuses it by its version); a library without one
//! keeps its older number, and an older file loads unchanged. The kinds'
//! own numbers are refused by name when they make no tool. The new cycle
//! word `spot_to` rides the project file; the older cycle words still read.
//!
//! Gate map (#897): covers camcraft_app::tool_library, camcraft_app::project
//! (file, params), camcraft_app::commands (tool_import).
//!
//! Provenance: our own tests over our own format. A submodule of the
//! `tool_library` suite (#3187).

use super::*;
use camcraft_app::drilling::CycleChoice;

fn def(base: &str, patch: Value) -> Value {
    let mut d = project::tool_to_json(&cat(base));
    if let (Value::Object(o), Value::Object(p)) = (&mut d, patch) {
        o.extend(p);
    }
    d
}

fn spot() -> Value {
    def("DR-0600", json!({ "kind": "spot_drill", "tip_angle": 90.0, "flute_len": 12.0 }))
}

fn center() -> Value {
    def(
        "DR-0600",
        json!({ "kind": "center_drill", "tip_angle": 60.0, "tip_diameter": 2.0, "width": 3.0, "flute_len": 12.0 }),
    )
}

fn library(version: u64, tools: &[(&str, Value)]) -> String {
    let tools: Vec<Value> = tools.iter().map(|(n, d)| json!({ "name": n, "definition": d })).collect();
    json!({ "format": "camcraft-tools", "version": version, "units": "mm", "tools": tools }).to_string()
}

#[test]
fn a_spot_drill_and_a_center_drill_save_and_reload_in_a_library_and_a_project() {
    let (w, mut h) = world_with(&[]);
    import(&w, &mut h, &library(10, &[("SD", spot()), ("CD", center())])).expect("a version 10 library is read");
    let sd = tool_named(&w, "SD").expect("the spot drill landed");
    assert_eq!(sd.kind.to_string(), "spot drill");
    assert_eq!(sd.tip_angle, 90.0);
    let cd = tool_named(&w, "CD").expect("the center drill landed");
    assert_eq!(cd.kind.to_string(), "center drill");
    assert_eq!((cd.tip_diameter, cd.width, cd.tip_angle), (2.0, 3.0, 60.0));

    let out = export_tool_library(&w).expect("export");
    let doc: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(doc["version"], json!(10), "a library with a spot kind says version 10");
    let back = parse_tool_library(&out).expect("the export reads back");
    let named = |n: &str| back.iter().find(|t| t.name == n).map(|t| t.tool.clone());
    assert_eq!(named("SD"), Some(sd.clone()));
    assert_eq!(named("CD"), Some(cd.clone()));

    let file = std::env::temp_dir().join(format!("camcraft-897-{}.camproj", std::process::id()));
    project::save(&w, &file).expect("save");
    let loaded = new_world();
    project::load(&loaded, &file).expect("load");
    std::fs::remove_file(&file).ok();
    assert_eq!(tool_named(&loaded, "SD"), Some(sd));
    assert_eq!(tool_named(&loaded, "CD"), Some(cd));
}

#[test]
fn a_library_without_the_spot_kinds_keeps_its_older_version_and_an_older_file_loads() {
    let tools = first_two();
    let (w, _) = world_with(&tools);
    let out = export_tool_library(&w).expect("export");
    let doc: Value = serde_json::from_str(&out).expect("json");
    assert_eq!(doc["version"], json!(1), "no spot kind: the older number stays");
    assert_eq!(parse_tool_library(&out).expect("an older library loads").len(), 2);
    // The newest older number still reads.
    let nine = library(9, &[("DR", def("DR-0600", json!({})))]);
    assert_eq!(parse_tool_library(&nine).expect("a version 9 library loads").len(), 1);
}

#[test]
fn the_spot_kinds_refuse_numbers_that_make_no_tool_by_name() {
    let cases = [
        (def("DR-0600", json!({ "kind": "spot_drill", "tip_angle": 0.0 })), "point angle"),
        (def("DR-0600", json!({ "kind": "spot_drill", "tip_angle": 180.0 })), "tip angle"),
        (def("DR-0600", json!({ "kind": "center_drill", "tip_angle": 60.0, "tip_diameter": 0.0, "width": 3.0 })), "pilot diameter"),
        (def("DR-0600", json!({ "kind": "center_drill", "tip_angle": 60.0, "tip_diameter": 2.0, "width": 0.0 })), "pilot length"),
        (def("DR-0600", json!({ "kind": "center_drill", "tip_angle": 0.0, "tip_diameter": 2.0, "width": 3.0 })), "cone angle"),
    ];
    for (d, word) in cases {
        let (w, mut h) = world_with(&[]);
        let err = import(&w, &mut h, &library(10, &[("T", d.clone())])).expect_err("refused");
        assert!(err.contains(word), "{d}: the refusal names the {word}: {err}");
        assert!(tool_names(&w).is_empty(), "nothing landed");
    }
}

#[test]
fn spot_to_rides_the_project_file_and_the_older_cycle_words_still_read() {
    let mut p = camcraft_app::operation::OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: camcraft_app::operation::Height::fixed(25.0),
        retract_z: None,
        top_z: camcraft_app::operation::Height::fixed(20.0),
        bottom_z: None,
        cycle: CycleChoice::spot_to(6.35).expect("mouth"),
        peck: 0.0,
        dwell: 0.0,
        feed: 100.0,
        plunge_feed: 50.0,
        holes: vec![],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    let j = project::params_to_json(&p);
    assert_eq!(j["drill"]["cycle"], json!({ "spot_to": { "mouth": 6.35 } }), "{j}");
    let back = project::params_from_json(&j).expect("reads back");
    assert_eq!(back, p);
    // An older file's words keep their meaning.
    for (word, want) in [("spot", CycleChoice::Spot), ("auto", CycleChoice::Auto), ("deep", CycleChoice::Deep)] {
        let mut old = j.clone();
        old["drill"]["cycle"] = json!(word);
        let read = project::params_from_json(&old).expect("an older cycle word reads");
        assert!(matches!(&read, camcraft_app::operation::OpParams::Drill { cycle, .. } if *cycle == want), "{word}");
    }
    if let camcraft_app::operation::OpParams::Drill { cycle, .. } = &mut p {
        *cycle = CycleChoice::Spot;
    }
    assert_eq!(project::params_to_json(&p)["drill"]["cycle"], json!("spot"), "a plain spot writes as before");
}
