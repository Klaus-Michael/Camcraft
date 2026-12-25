//! #5777: on an A B trunnion (A about X carrying B about Z), the shipped
//! Haas post indexes the table at the start of each section: `G53 G0 Z`
//! to the safe Z, `G0 A B`, then X/Y at that height, then Z down in the
//! column of the start point (`trunFor`, `xyFirst`). The first X/Y
//! traverse never runs at the clearance height there, so the
//! first-traverse law (#2901) reads only the steel in that column: a
//! clamp far from it and over the clearance height does not hold the
//! post. A clamp in the column still does, and so does the far clamp
//! under a user's copy of the post or on a mill that is no trunnion.
//!
//! Provenance: our own tests over a made-up trunnion (round numbers, no
//! real machine's data), a made-up block and a made-up clamp; the shop
//! rule "never traverse through uncut stock or steel" (machine-tool
//! handbooks). No vendor material.
//!
//! Gate map (#5777): covers app::operation (first_traverse_live,
//! first_traverse_entry), app::posting, assets/posts/haas.cps.

use std::collections::BTreeMap;

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, LoadMachine, SelectPost, SetPostScriptOptions,
    SetSetupWcsFromPivot, SetStock, TagFixture,
};
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::post::options::OptionValue;
use camcraft_app::schema::{Location, PostRef, PostScriptOptions};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

/// A made-up trunnion: A about X carrying B about Z, safe Z at Z0.
const TRUNNION: &str = r#"{
  "general": { "model": "EXAMPLE TRUNNION MILL", "vendor": "test", "kind": "mill" },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -500.0, "max": 500.0 }, "safe_retract": 0.0, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -600.0, "max": 600.0 }, "parts": [
            { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } }
          ] }
        ] },
        { "id": "cradle", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0],
          "travel": { "min": -120.0, "max": 120.0 }, "nose_to_axis": 400.0, "axis_to_table": 300.0, "parts": [
          { "id": "platter", "name": "B", "type": "rotary", "axis": [0.0, 0.0, 1.0] }
        ] },
        { "id": "head", "name": "head", "type": "head",
          "spindle": { "max_speed": 15000.0 },
          "tool_station": { "max_tool_length": 300.0 } }
      ] }
    ] } },
  "controller": { "post": "Haas" }
}"#;

/// The same mill with no rotary.
const THREE_AXIS: &str = r#"{
  "general": { "model": "EXAMPLE THREE AXIS MILL", "vendor": "test", "kind": "mill" },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -500.0, "max": 500.0 }, "safe_retract": 0.0, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -600.0, "max": 600.0 }, "parts": [
            { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } }
          ] }
        ] },
        { "id": "head", "name": "head", "type": "head",
          "spindle": { "max_speed": 15000.0 },
          "tool_station": { "max_tool_length": 300.0 } }
      ] }
    ] } },
  "controller": { "post": "Haas" }
}"#;

/// The face's clearance height; every clamp tops out over it.
const CLEAR: f64 = 30.0;
const CLAMP_TOP: f64 = 40.0;
const HELD: &str = "under the fixture top at Z40.000";

fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    r.unwrap_or_else(|e| panic!("{what}: {e:?}"))
}

fn face() -> OpParams {
    OpParams::Face {
        holes: Default::default(),
        tilt: None,
        blend_radius: None,
        blend_turns: false,
        stepover: 3.0,
        clearance_z: Height::fixed(CLEAR),
        cut_z: Height::fixed(9.0),
        top_z: None,
        stepdown: None,
        floor_stock: 0.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// A 40 x 40 x 10 block centred on (60, 40), a 4 mm end mill, the face
/// generated and a clamp tagged from `min` to `max`, on the machine `mch`
/// with the post `post`; `index` sets the Haas option trunnionSetups.
fn doc(mch: &str, post: PostRef, index: bool, min: Point3, max: Point3) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ok(LoadMachine::new(&world, "test".into(), Some(ok(parse_mch(mch), "machine"))), "load"));
    h.execute(&world, ok(SelectPost::new(&world, post), "post"));
    if index {
        let ov = BTreeMap::from([("trunnionSetups".to_owned(), OptionValue::Str("index".into()))]);
        let map = PostScriptOptions { by_post: BTreeMap::from([("builtin:Haas".to_owned(), ov)]) };
        h.execute(&world, ok(SetPostScriptOptions::new(&world, map), "options"));
    }
    let at = Location { pos: Point3::new(60.0, 40.0, 0.0), rot: IDENTITY_Q };
    h.execute(&world, ok(SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, at), "stock"));
    // #5455: the made-up trunnion's A and B lines meet at the WCS origin
    // (the file states no line offset), so the setup states it on the pivot.
    h.execute(&world, ok(CreateSetup::new(&world, None, None), "setup"));
    h.execute(&world, ok(SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])), "pivot"));
    let t = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, ok(AddTool::new(&world, "EM-0400-2FL", t), "tool"));
    let clamp = model::spawn(&world, "Clamp1");
    model::set_facets(&world, &clamp, cube(min, max).facets.to_vec().into());
    model::set_rev(&world, &clamp, 1);
    h.execute(&world, ok(TagFixture::new(&world, "Clamp1", None), "tagged"));
    h.execute(&world, ok(CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face()), "create"));
    h.execute(&world, ok(GenerateOperation::new(&world, "Face1"), "generate"));
    world
}

/// A clamp far off the stock, off every move and off the start's column.
fn far(mch: &str, post: PostRef, index: bool) -> World {
    doc(mch, post, index, Point3::new(150.0, 150.0, 0.0), Point3::new(160.0, 160.0, CLAMP_TOP))
}

fn haas() -> PostRef {
    PostRef::Named("Haas".into())
}

#[test]
fn a_far_clamp_over_the_clearance_posts_where_the_haas_post_indexes_the_trunnion() {
    for index in [true, false] {
        let world = far(TRUNNION, haas(), index);
        let program = posting::post_setup_unwritten(&world)
            .map(|p| p.program)
            .unwrap_or_else(|e| panic!("index {index}: the post traverses at the safe Z, so the far clamp holds nothing: {e}"));
        // The order the law now reads: lift, index, X/Y at the safe Z, then Z.
        let lines: Vec<&str> = program.lines().map(str::trim).collect();
        let lift = lines.iter().position(|l| l.starts_with("G53 G0 Z0")).unwrap_or_else(|| panic!("index {index}: no lift\n{program}"));
        let turn = lines.iter().position(|l| l.starts_with("G0 A0. B0.")).unwrap_or_else(|| panic!("index {index}: no index\n{program}"));
        let xy = lines.iter().position(|l| l.starts_with("G0 X") && !l.contains('Z')).unwrap_or_else(|| panic!("index {index}: no X/Y\n{program}"));
        assert!(lift < turn && turn < xy, "index {index}: lift, index, then X/Y\n{program}");
        let first_z = lines.iter().position(|l| !l.starts_with("G53") && l.split_whitespace().any(|w| w.starts_with('Z'))).unwrap_or(usize::MAX);
        assert!(first_z > xy, "index {index}: no Z comes down before the X/Y at the safe Z\n{program}");
    }
}

/// The first-traverse law's own lines for Face1, read live as the post
/// gate reads them (with the setup's mounted post).
fn law_lines(world: &World) -> Vec<String> {
    let e = model::find_by_name(world, "Face1").expect("op");
    let op = model::operation_of(world, &e).expect("operation");
    let cache = model::toolpath_of(world, &e).expect("cached path");
    camcraft_app::operation::first_traverse_post_warnings(world, "Face1", &op, &cache.path, &cache.warnings, None).into_iter().map(|w| w.text).collect()
}

#[test]
fn a_clamp_in_the_start_column_still_holds_the_post_on_the_trunnion() {
    let world = far(TRUNNION, haas(), true);
    assert!(law_lines(&world).is_empty(), "the far clamp stands outside the column: {:?}", law_lines(&world));
    let e = model::find_by_name(&world, "Face1").expect("op");
    let start = model::toolpath_of(&world, &e).expect("cached path").path.moves[0].from;
    let world = doc(TRUNNION, haas(), true, Point3::new(start.x - 2.0, start.y - 2.0, 0.0), Point3::new(start.x + 2.0, start.y + 2.0, CLAMP_TOP));
    let lines = law_lines(&world);
    assert!(lines.iter().any(|l| l.contains(HELD)), "the descent onto the start comes down on the clamp: {lines:?}");
    assert!(posting::post_setup_unwritten(&world).is_err(), "the post is refused");
}

#[test]
fn the_far_clamp_still_holds_a_user_copy_of_the_post_and_a_mill_without_the_trunnion() {
    let err = posting::post_setup_unwritten(&far(THREE_AXIS, haas(), false)).expect_err("no trunnion: the traverse runs at the clearance");
    assert!(err.contains(HELD), "{err}");
    let cps = ok(posting::builtin_post_text("Haas"), "the Haas post");
    let copy = std::env::temp_dir().join(format!("camcraft_first_traverse_trunnion_{}.cps", std::process::id()));
    ok(std::fs::write(&copy, format!("{cps}\n// my copy\n")), "write the copy");
    let world = far(TRUNNION, PostRef::File(copy.to_string_lossy().into_owned()), false);
    let r = posting::post_setup_unwritten(&world);
    let _ = std::fs::remove_file(&copy);
    let err = r.expect_err("a user's copy is not taken at the shipped order");
    assert!(err.contains(HELD), "{err}");
}
