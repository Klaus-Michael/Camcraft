//! Stock soft-jaw presets (#1511, slice 1): the bundled preset file, the
//! soft jaw's bolt centres, screw and material, and the three doors that
//! place one - the undoable command, the MCP tool and a script.
//!
//! Gate map: covers app::accessory::jaw, app::accessory (the soft-jaw law),
//! app::commands::accessory, app::mcp::accessory_tools, app::project
//! (fixture_keys), app::script (cam.call).
//! Provenance: our own tests; the sizes are the table of issue #1511.

use super::*;

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::{self, JawMaterial, JawSpec};
use camcraft_app::commands::{AccessoryPlacement, History, InsertAccessory};
use camcraft_app::schema::Location;
use camcraft_app::world::new_world;
use camcraft_app::{fixture, model, project};

const IN: f64 = 25.4;

/// One row of the issue's table: id, vise, L x H x T (in), bolt centres (in), screw.
type Row = (&'static str, &'static str, [f64; 3], Option<f64>, Option<&'static str>);

/// The issue's table.
const TABLE: [Row; 9] = [
    ("4in-4x2x1", "4 in", [4.0, 2.0, 1.0], Some(2.5), Some("3/8 in")),
    ("4in-4x1.5x1", "4 in", [4.0, 1.5, 1.0], None, None),
    ("5in-5.2x2x1", "5 in", [5.2, 2.0, 1.0], Some(3.125), Some("3/8 in or M10")),
    ("6in-6x2x0.75", "6 in", [6.0, 2.0, 0.75], Some(3.875), Some("1/2 in or M12")),
    ("6in-6x2x1", "6 in", [6.0, 2.0, 1.0], Some(3.875), Some("1/2 in or M12")),
    ("6in-6x2x1.5", "6 in", [6.0, 2.0, 1.5], Some(3.875), Some("1/2 in or M12")),
    ("6in-6x2.5x1", "6 in", [6.0, 2.5, 1.0], Some(3.875), Some("1/2 in or M12")),
    ("8in-8x3x1", "8 in", [8.0, 3.0, 1.0], Some(4.75), Some("5/8 in")),
    ("8in-8x3x1.5", "8 in", [8.0, 3.0, 1.5], Some(4.75), Some("5/8 in")),
];

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// A preset file of one row, with `row` and the head fields given.
fn file(format: &str, version: u32, unit: &str, rows: Value) -> String {
    json!({ "format": format, "version": version, "unit": unit, "presets": rows }).to_string()
}

fn row() -> Value {
    json!({ "id": "a", "vise": "6 in", "length": 6.0, "height": 2.0, "thickness": 1.0, "bolt_centres": 3.875, "screw": "1/2 in" })
}

#[test]
fn the_bundled_presets_are_the_nine_stock_sizes_in_millimetres() {
    let all = jaw::presets().expect("the bundled file is read");
    assert_eq!(all.len(), TABLE.len(), "{all:?}");
    for (p, (id, vise, [l, h, t], bolts, screw)) in all.iter().zip(TABLE) {
        assert_eq!((p.id.as_str(), p.vise.as_str()), (id, vise));
        assert!(near(p.length, l * IN) && near(p.height, h * IN) && near(p.thickness, t * IN), "{p:?}");
        match (p.bolt_centres, bolts) {
            (Some(got), Some(want)) => assert!(near(got, want * IN), "{p:?}"),
            (None, None) => {}
            _ => panic!("bolt centres of {id}: {p:?}"),
        }
        assert_eq!(p.screw.as_deref(), screw, "{id}");
        assert_eq!(jaw::preset(id).expect("found by id"), p);
        // No vendor name rides the data: an id and a vise size only.
        assert!(p.id.chars().all(|c| c.is_ascii_digit() || "inx.-".contains(c)), "{id}");
    }
}

#[test]
fn each_preset_row_round_trips_through_the_command_and_the_project_file() {
    for (n, p) in jaw::presets().expect("presets").iter().enumerate() {
        let material = if n % 2 == 0 { JawMaterial::Aluminum } else { JawMaterial::Steel };
        let jaw = p.jaw(material);
        let Accessory::SoftJaw { width, height, thickness, spec } = &jaw else { panic!("a soft jaw: {jaw:?}") };
        assert!(near(*width, p.length) && near(*height, p.height) && near(*thickness, p.thickness), "{jaw:?}");
        assert_eq!(spec, &JawSpec { bolt_centres: p.bolt_centres, screw: p.screw.clone(), material, nest: None });

        let world = new_world();
        let mut history = History::default();
        let cmd = InsertAccessory::new(&world, &jaw, None, AccessoryPlacement::At(Location::default())).expect(&p.id);
        let name = cmd.name().to_owned();
        history.execute(&world, cmd);

        let text = serde_json::to_string(&project::collect(&world)).expect("save");
        let back = new_world();
        let notes = project::open_noted(&back, &text).expect("loads");
        assert_eq!(notes, Vec::<String>::new(), "{}", p.id);
        let read = model::find_by_name(&back, &name).and_then(|e| fixture::def_of(&back, &e)).and_then(|d| d.accessory);
        assert_eq!(read.as_ref(), Some(&jaw), "{} survives a save", p.id);
    }
}

#[test]
fn an_unknown_preset_id_and_bad_custom_sizes_are_refused_by_name() {
    let why = jaw::preset("12in-nope").expect_err("an unknown id");
    assert!(why.contains("no soft jaw preset '12in-nope'") && why.contains("6in-6x2x1") && why.contains("8in-8x3x1.5"), "{why}");

    let world = new_world();
    let refuse = |a: &Accessory| {
        let e = InsertAccessory::new(&world, a, None, AccessoryPlacement::At(Location::default()));
        e.err().map(|e| e.to_string()).unwrap_or_default()
    };
    for (bad, part) in [
        (Accessory::soft_jaw(0.0, 50.0, 20.0), "width must be more than zero"),
        (Accessory::soft_jaw(100.0, -2.0, 20.0), "height must be more than zero"),
        (Accessory::soft_jaw(100.0, 50.0, f64::NAN), "thickness must be a finite length"),
    ] {
        let why = refuse(&bad);
        assert!(why.contains("Soft jaw") && why.contains(part), "{part}: {why}");
    }
    let with = |spec: JawSpec| Accessory::SoftJaw { width: 100.0, height: 50.0, thickness: 20.0, spec };
    for (spec, part) in [
        (JawSpec { bolt_centres: Some(0.0), ..JawSpec::default() }, "bolt centres must be more than zero"),
        (JawSpec { bolt_centres: Some(f64::INFINITY), ..JawSpec::default() }, "bolt centres must be a finite length"),
        (JawSpec { bolt_centres: Some(100.0), ..JawSpec::default() }, "must be less than the width"),
        (JawSpec { screw: Some("  ".into()), ..JawSpec::default() }, "screw must not be blank"),
        (JawSpec { screw: Some("M".repeat(41)), ..JawSpec::default() }, "screw must be plain text"),
    ] {
        let why = refuse(&with(spec));
        assert!(why.contains("Soft jaw") && why.contains(part), "{part}: {why}");
    }
    // A custom jaw inside the law is placed.
    let custom = with(JawSpec { bolt_centres: Some(60.0), screw: Some("M10".into()), material: JawMaterial::Steel, nest: None });
    assert!(refuse(&custom).is_empty(), "{}", refuse(&custom));
}

#[test]
fn a_malformed_preset_file_is_a_named_refusal() {
    let good = file(jaw::FORMAT, jaw::VERSION, "in", json!([row()]));
    let read = jaw::parse(&good).expect("a good file");
    assert!(read.len() == 1 && near(read[0].length, 152.4) && near(read[0].bolt_centres.unwrap_or_default(), 98.425), "{read:?}");
    // A millimetre file is taken as it is.
    let mm = jaw::parse(&file(jaw::FORMAT, jaw::VERSION, "mm", json!([{ "id": "m", "vise": "125 mm", "length": 125.0, "height": 50.0, "thickness": 25.0 }])));
    assert!(mm.as_ref().is_ok_and(|p| near(p[0].length, 125.0) && p[0].bolt_centres.is_none() && p[0].screw.is_none()), "{mm:?}");

    let mut twice = row();
    twice["length"] = json!(7.0);
    let edit = |key: &str, v: Value| {
        let mut r = row();
        r[key] = v;
        json!([r])
    };
    for (text, part) in [
        ("{ not json".to_owned(), "soft-jaw preset file not read"),
        (json!({ "format": jaw::FORMAT, "version": 1 }).to_string(), "soft-jaw preset file not read"),
        (file("camcraft-fixtures", 1, "in", json!([row()])), "not a soft-jaw preset file"),
        (file(jaw::FORMAT, 2, "in", json!([row()])), "version 2 is not read"),
        (file(jaw::FORMAT, 1, "furlong", json!([row()])), "unit 'furlong' is not known"),
        (file(jaw::FORMAT, 1, "in", json!([])), "has no presets"),
        (file(jaw::FORMAT, 1, "in", json!([row(), twice])), "id 'a' is in the file two times"),
        (file(jaw::FORMAT, 1, "in", edit("id", json!(" "))), "blank id"),
        (file(jaw::FORMAT, 1, "in", edit("vise", json!(""))), "blank vise size"),
        (file(jaw::FORMAT, 1, "in", edit("bolt_centers", json!(3.0))), "bolt_centers"),
        (file(jaw::FORMAT, 1, "in", edit("length", json!("six"))), "soft-jaw preset file not read"),
        (file(jaw::FORMAT, 1, "in", edit("length", json!(-6.0))), "preset 'a': Soft jaw width must be more than zero"),
        (file(jaw::FORMAT, 1, "in", edit("bolt_centres", json!(6.0))), "preset 'a': Soft jaw bolt centres"),
        (file(jaw::FORMAT, 1, "in", edit("screw", json!(""))), "preset 'a': Soft jaw screw must not be blank"),
    ] {
        let why = jaw::parse(&text).expect_err(part);
        assert!(why.contains(part), "{part}: {why}");
    }
}

#[test]
fn a_project_saved_before_the_new_fields_loads_unchanged() {
    // The shape every release before #1511 saved.
    let old = json!({ "kind": "soft_jaw", "width": 152.4, "height": 50.8, "thickness": 19.05 });
    let plain = Accessory::soft_jaw(152.4, 50.8, 19.05);
    assert_eq!(serde_json::from_value::<Accessory>(old.clone()).expect("the old shape reads"), plain);
    assert_eq!(plain.jaw_spec(), Some(&JawSpec::default()));
    // A plain jaw still saves that same shape: no new key in the file.
    assert_eq!(serde_json::to_value(&plain).expect("saves"), old);

    let world = new_world();
    let mut history = History::default();
    let default = Accessory::default_of("soft_jaw").expect("soft jaw");
    let cmd = InsertAccessory::new(&world, &default, None, AccessoryPlacement::At(Location::default())).expect("jaw");
    let name = cmd.name().to_owned();
    history.execute(&world, cmd);
    let mut j: Value = serde_json::from_str(&serde_json::to_string(&project::collect(&world)).expect("save")).expect("json");
    let entities = j.get_mut("entities").and_then(Value::as_array_mut).expect("entities");
    let e = entities.iter_mut().find(|e| e.get("name").and_then(Value::as_str) == Some(name.as_str())).expect("the jaw");
    let marker = e.get_mut("fixture").and_then(Value::as_object_mut).expect("a fixture marker");
    let saved = marker.get("accessory").and_then(Value::as_object).expect("the accessory key");
    let mut keys: Vec<&str> = saved.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["height", "kind", "thickness", "width"], "a plain jaw saves no new key");
    marker.insert("accessory".into(), old);

    let back = new_world();
    let notes = project::open_noted(&back, &j.to_string()).expect("the old file loads");
    assert_eq!(notes, Vec::<String>::new());
    let read = model::find_by_name(&back, &name).and_then(|e| fixture::def_of(&back, &e)).and_then(|d| d.accessory);
    assert_eq!(read, Some(plain));
}

#[test]
fn a_soft_jaw_is_placed_from_a_preset_id_or_custom_sizes_over_mcp() {
    let mut c = Client::new();
    let listed = c.request("tools/list", json!({}));
    let add = listed["result"]["tools"].as_array().and_then(|t| t.iter().find(|t| t["name"] == "add_accessory")).cloned();
    let schema = &add.expect("add_accessory is listed")["inputSchema"]["properties"];
    let ids: Vec<&str> = schema["preset"]["enum"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    assert_eq!(ids, TABLE.map(|r| r.0), "the schema lists the preset ids");
    assert!(schema["preset"]["description"].as_str().is_some_and(|d| d.contains("5in-5.2x2x1 (5 in vise: 5.2 x 2 x 1 in, bolt centres 3.125 in, screw 3/8 in or M10)")), "{schema}");

    let refused = |c: &mut Client, args: Value| {
        let (err, body) = c.call("add_accessory", args);
        assert!(err, "should have refused, got {body}");
        body.as_str().unwrap_or_default().to_owned()
    };
    let why = refused(&mut c, json!({ "kind": "soft_jaw", "preset": "9in-9x9x9" }));
    assert!(why.contains("no soft jaw preset '9in-9x9x9'") && why.contains("4in-4x2x1"), "{why}");
    let why = refused(&mut c, json!({ "kind": "block", "preset": "6in-6x2x1" }));
    assert!(why.contains("\"preset\" is for a soft_jaw, not a 1-2-3 block"), "{why}");
    let why = refused(&mut c, json!({ "kind": "block", "material": "steel" }));
    assert!(why.contains("\"material\" is for a soft_jaw"), "{why}");
    let why = refused(&mut c, json!({ "kind": "soft_jaw", "material": "brass" }));
    assert!(why.contains("no soft jaw material 'brass'") && why.contains("aluminum, steel"), "{why}");
    let why = refused(&mut c, json!({ "kind": "soft_jaw", "dimensions": { "width": 0.0 } }));
    assert!(why.contains("Soft jaw width must be more than zero"), "{why}");
    let why = refused(&mut c, json!({ "kind": "soft_jaw", "dimensions": { "width": 100.0 }, "bolt_centres": 200.0 }));
    assert!(why.contains("bolt centres 200.000 mm must be less than the width 100.000 mm"), "{why}");
    let why = refused(&mut c, json!({ "kind": "soft_jaw", "preset": 6 }));
    assert!(why.contains("\"preset\" must be a soft jaw preset id"), "{why}");
    let (err, why) = c.call("set_accessory", json!({ "name": "Soft jaw" }));
    assert!(err && why.as_str().is_some_and(|w| w.contains("not a built-in accessory")), "a refusal places nothing: {why}");

    // A preset id: the sizes, bolt centres and screw come from the file, in mm.
    let placed = c.ok("add_accessory", json!({ "kind": "soft_jaw", "preset": "6in-6x2x1" }));
    let a = &placed["accessory"];
    assert_eq!(placed["fixture"], json!("Soft jaw"), "{placed}");
    assert_eq!((&a["width"], &a["height"], &a["thickness"]), (&json!(152.4), &json!(50.8), &json!(25.4)), "{placed}");
    assert_eq!((&a["bolt_centres"], &a["screw"], &a["material"]), (&json!(98.425), &json!("1/2 in or M12"), &json!("aluminum")), "{placed}");

    // A preset with no published holes, in steel, one size overridden.
    let steel = c.ok("add_accessory", json!({ "kind": "soft_jaw", "preset": "4in-4x1.5x1", "material": "steel",
        "dimensions": { "thickness": 30.0 }, "position": [0.0, 200.0, 0.0] }));
    let a = &steel["accessory"];
    assert_eq!((&a["width"], &a["height"], &a["thickness"]), (&json!(101.6), &json!(38.1), &json!(30.0)), "{steel}");
    assert_eq!((&a["bolt_centres"], &a["screw"], &a["material"]), (&Value::Null, &Value::Null, &json!("steel")), "{steel}");

    // Custom: every figure typed.
    let custom = c.ok("add_accessory", json!({ "kind": "soft_jaw", "position": [0.0, 400.0, 0.0],
        "dimensions": { "width": 100.0, "height": 40.0, "thickness": 20.0 }, "bolt_centres": 60.0, "screw": "M10", "material": "steel" }));
    let a = &custom["accessory"];
    assert_eq!((&a["width"], &a["bolt_centres"], &a["screw"], &a["material"]), (&json!(100.0), &json!(60.0), &json!("M10"), &json!("steel")), "{custom}");
    let name = custom["fixture"].as_str().unwrap_or_default().to_owned();

    // A resize keeps the details; null clears one; one undo each.
    let set = c.ok("set_accessory", json!({ "name": name, "dimensions": { "height": 45.0 }, "bolt_centres": null, "material": "aluminum" }));
    let a = &set["accessory"];
    assert_eq!((&a["height"], &a["bolt_centres"], &a["screw"], &a["material"]), (&json!(45.0), &Value::Null, &json!("M10"), &json!("aluminum")), "{set}");
    let (err, why) = c.call("set_accessory", json!({ "name": name, "bolt_centres": 100.0 }));
    assert!(err && why.as_str().is_some_and(|w| w.contains("must be less than the width")), "{why}");
    c.ok("undo", json!({}));
    let back = c.ok("set_accessory", json!({ "name": name, "screw": null }));
    assert_eq!((&back["accessory"]["bolt_centres"], &back["accessory"]["material"]), (&json!(60.0), &json!("steel")), "the undo restored them: {back}");
    for _ in 0..4 {
        c.ok("undo", json!({}));
    }
    let (err, why) = c.call("set_accessory", json!({ "name": "Soft jaw" }));
    assert!(err && why.as_str().is_some_and(|w| w.contains("not a built-in accessory")), "every jaw is undone: {why}");
}

#[test]
fn a_script_places_a_preset_soft_jaw_through_cam_call() {
    let run = |script: &str| {
        let dir = tempfile::tempdir().expect("a temp dir");
        std::fs::write(dir.path().join("jaw.camscript"), script).expect("the script is written");
        std::process::Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
            .current_dir(dir.path())
            .env("CAMCRAFT_NO_SEED", "1")
            .args(["script", "jaw.camscript"])
            .output()
            .expect("the CLI runs")
    };
    let good = run(r#"
const placed = cam.call("add_accessory", {kind: "soft_jaw", preset: "8in-8x3x1.5", material: "steel"});
const a = placed.accessory;
if (a.width !== 203.2 || a.height !== 76.2 || a.thickness !== 38.1 || a.bolt_centres !== 120.65
    || a.screw !== "5/8 in" || a.material !== "steel") {
  throw new Error("wrong jaw: " + JSON.stringify(placed));
}
const custom = cam.call("add_accessory", {kind: "soft_jaw", position: [0, 300, 0],
  dimensions: {width: 90, height: 30, thickness: 15}, bolt_centres: 50, screw: "M8"});
if (custom.accessory.width !== 90 || custom.accessory.bolt_centres !== 50 || custom.accessory.material !== "aluminum") {
  throw new Error("wrong custom jaw: " + JSON.stringify(custom));
}
"#);
    assert!(good.status.success(), "{}", String::from_utf8_lossy(&good.stderr));
    for (script, why) in [
        (r#"cam.call("add_accessory", {kind: "soft_jaw", preset: "7in-none"});"#, "no soft jaw preset '7in-none'"),
        (r#"cam.call("add_accessory", {kind: "soft_jaw", dimensions: {height: -1}});"#, "Soft jaw height must be more than zero"),
    ] {
        let bad = run(script);
        let stderr = String::from_utf8_lossy(&bad.stderr);
        assert!(!bad.status.success() && stderr.contains(why), "{why}: {stderr}");
    }
}
