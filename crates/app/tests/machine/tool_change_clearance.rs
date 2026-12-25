//! The tool change clause of the program gate (`posting_index_swing`): a
//! machine whose tool station states `change_drop` (a side-mount arm pulls
//! the tool down out of the taper before it turns) and a rotary that turns
//! the work has each change judged against the swept work: the incoming
//! tool's tip that far below the nose - or the changer's own steel,
//! `change_reach` below it, when lower - must clear the sweep by the
//! margin. Once per change; machines that state no drop are untouched.
//! The first op's change, and a change after a stop or a trip home (the
//! table may have moved), is judged on the whole sweep; a later one on the
//! work as the last op's setup holds it.
//!
//! Provenance: our own tests over a made-up A B trunnion mill (round
//! numbers, no real machine's data) and a made-up block of stock.

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    LoadMachine, SetPostOptions, SetSetupWcsFromPivot, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::machine::parse_mch;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::{index_swing::MARGIN_MM, post_options, verification_gate};
use camcraft_app::schema::{BetweenSetups, Location, PostOptions};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

/// A made-up trunnion: A about X carrying B about Z, the B platter's
/// centre on the A line (its `offset` stated as zero: a nested rotary
/// whose offset is unstated is not judged, #1973), the nose 400 above
/// the pivot at the safe Z, the changer pulling tools 100 down and
/// reaching 160 down itself. `{STATION}` is the tool station's body.
const MILL: &str = r#"{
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
          { "id": "platter", "name": "B", "type": "rotary", "axis": [0.0, 0.0, 1.0], "offset": [0.0, 0.0, 0.0] }
        ] },
        { "id": "head", "name": "head", "type": "head",
          "spindle": { "max_speed": 15000.0 },
          "tool_station": { {STATION} } }
      ] }
    ] } },
  "controller": { "post": "Haas" }
}"#;

const CHANGER: &str = r#""change_drop": 100.0, "change_reach": 160.0"#;

fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    r.unwrap_or_else(|e| panic!("{what}: {e:?}"))
}

/// A 100 x 100 block `h` tall standing on the pivot, and one 10 mm end
/// mill per entry of `lens` (nose to tip), each facing the top in turn.
fn doc(station: &str, h: f64, lens: &[f64]) -> World {
    doc_on(&MILL.replace("{STATION}", station), 0.0, h, lens)
}

/// The example mill with the changer, its B platter's centre `z` above
/// the A line (B `offset` (0, 0, z)).
fn mill_offset(z: f64) -> String {
    MILL.replace("{STATION}", CHANGER).replace(r#""offset": [0.0, 0.0, 0.0]"#, &format!(r#""offset": [0.0, 0.0, {z:.1}]"#))
}

/// [`doc`] on the machine file `mill`.
fn doc_on(mill: &str, pivot_z: f64, h: f64, lens: &[f64]) -> World {
    let world = camcraft_app::world::new_world();
    let mut hist = History::default();
    let m = ok(parse_mch(mill), "the example mill parses");
    hist.execute(&world, ok(LoadMachine::new(&world, "test".into(), Some(m)), "machine"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: h }, Location { pos: Point3::new(0.0, 0.0, 0.0), ..Location::default() });
    hist.execute(&world, ok(stock, "stock"));
    hist.execute(&world, ok(CreateSetup::new(&world, None, None), "setup"));
    on_pivot(&world, &mut hist, "Setup1", pivot_z);
    for (i, len) in lens.iter().enumerate() {
        add_op(&world, &mut hist, i, *len, h);
    }
    world
}

/// #5455: each block stands on the pivot, so the setup states its WCS
/// origin on it. The stated figure is the platter's own offset from the
/// A line (#7971 audit): that is the meeting point the chain's lines are
/// placed from (`fixture_turning::chain_refusal` agrees a stated zero
/// with the offset), so the zero is known to be the platter centre and
/// the chain judges the change from the A line.
fn on_pivot(world: &World, hist: &mut History, setup: &str, pivot_z: f64) {
    hist.execute(world, ok(SetSetupWcsFromPivot::new(world, setup, Some([0.0, 0.0, pivot_z])), "pivot"));
}

/// One 10 mm end mill `len` long (nose to tip), tool EM`i`, and op OP`i`
/// facing the top of a block `h` tall, in the active setup.
fn add_op(world: &World, hist: &mut History, i: usize, len: f64, h: f64) {
    let tool = format!("EM{i}");
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    t.diameter = 10.0;
    t.shank_d = 10.0;
    t.rpm = 6000.0;
    t.feed = 500.0;
    t.flute_len = 15.0;
    t.shank_len = 15.0;
    t.holder_len = len - t.flute_len - t.shank_len;
    assert!(t.holder_len > 0.0, "the holder takes up the rest of the length");
    hist.execute(world, ok(AddTool::new(world, &tool, t), "tool"));
    let flat = OpParams::Slot {
        a: Point2::new(-30.0, 0.0),
        b: Point2::new(30.0, 0.0),
        width: 10.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(h + 20.0),
        retract_z: Some(Height::fixed(h + 3.0)),
        top_z: Height::fixed(h),
        bottom_z: Height::fixed(h - 1.0),
        stepdown: 1.0,
        stepover: 3.0,
        feed: 500.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    };
    let op = format!("OP{i}");
    hist.execute(world, ok(CreateOperation::new(world, &op, &tool, SrcRef::Stock, flat), "op"));
    hist.execute(world, ok(GenerateOperation::new(world, &op), "generate"));
}

/// Two setups, each its own block standing on the pivot (`h1`, then `h2`
/// tall) and one op: OP0 on a 100 mm tool in Setup1, OP1 on a 150 mm one in
/// Setup2. The change to EM1 finds the table as Setup1 left it.
fn two_setups(h1: f64, h2: f64) -> World {
    let world = camcraft_app::world::new_world();
    let mut hist = History::default();
    let m = ok(parse_mch(&MILL.replace("{STATION}", CHANGER)), "the example mill parses");
    hist.execute(&world, ok(LoadMachine::new(&world, "test".into(), Some(m)), "machine"));
    for (i, (h, len)) in [(h1, 100.0), (h2, 150.0)].into_iter().enumerate() {
        hist.execute(&world, ok(CreateSetup::new(&world, None, None), "setup"));
        on_pivot(&world, &mut hist, &format!("Setup{}", i + 1), 0.0);
        let at =Location { pos: Point3::new(0.0, 0.0, 0.0), ..Location::default() };
        hist.execute(&world, ok(SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: h }, at), "stock"));
        add_op(&world, &mut hist, i, len, h);
    }
    world
}

/// [`two_setups`], but Setup1 holds the part turned (a 90 degree turn
/// about X, aligned to the imported block before its stock is set, so the
/// stock is not captured) and Setup2 states its zero on the pivot as
/// usual. The change to EM1 is judged on the work as Setup1 left it -
/// work the chain's lines do not read.
fn two_setups_turned_first(h1: f64, h2: f64) -> World {
    let world = camcraft_app::world::new_world();
    let mut hist = History::default();
    let m = ok(parse_mch(&MILL.replace("{STATION}", CHANGER)), "the example mill parses");
    hist.execute(&world, ok(LoadMachine::new(&world, "test".into(), Some(m)), "machine"));
    // The part for the alignment: a block inside Setup1's stock.
    hist.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 10.0))));
    for (i, (h, len)) in [(h1, 100.0), (h2, 150.0)].into_iter().enumerate() {
        hist.execute(&world, ok(CreateSetup::new(&world, None, None), "setup"));
        if i == 0 {
            hist.execute(&world, ok(AlignPartToSetup::angles(&world, "Setup1", [90.0, 0.0, 0.0]), "turn"));
        }
        on_pivot(&world, &mut hist, &format!("Setup{}", i + 1), 0.0);
        let at = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Location::default() };
        hist.execute(&world, ok(SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: h }, at), "stock"));
        add_op(&world, &mut hist, i, len, h);
    }
    world
}

/// Run straight on at the setup change: no re-clamp stop between them.
fn run_on(world: &World) {
    let next = PostOptions { between_setups: BetweenSetups::Continue, ..post_options(world) };
    History::default().execute(world, SetPostOptions::new(world, next).expect("between setups"));
}

fn change_lines(world: &World) -> Vec<String> {
    verification_gate(world).into_iter().filter(|p| p.contains("tool change")).collect()
}

/// The block's farthest corner from the pivot.
fn sweep(h: f64) -> f64 {
    (50.0f64 * 50.0 + 50.0 * 50.0 + h * h).sqrt()
}

#[test]
fn a_tool_that_clears_the_change_posts() {
    // 400 - 100 - 100 = 200 over a sweep of 165.8.
    let world = doc(CHANGER, 150.0, &[100.0]);
    assert!(verification_gate(&world).is_empty(), "{:?}", verification_gate(&world));
}

#[test]
fn a_tool_that_clears_the_index_but_not_the_change_is_refused_by_name() {
    // The index: 400 - 150 = 250 over 165.8 clears. The change: 150.
    let world = doc(CHANGER, 150.0, &[150.0]);
    let lines = verification_gate(&world);
    assert_eq!(lines.len(), 1, "only the change is refused: {lines:?}");
    let l = &lines[0];
    assert!(l.starts_with("OP0: the tool change to EM0 pulls it 100.000 mm below the spindle nose over the work"), "{l}");
    assert!(l.contains("its tip (150.000 mm long) is then 150.000 mm above the A centerline"), "{l}");
    assert!(l.contains(&format!("sweep {:.3} mm", sweep(150.0))), "{l}");
    let clearance = 150.0 - sweep(150.0);
    assert!(l.contains(&format!("a clearance of {clearance:.3} mm against the {MARGIN_MM:.1} mm needed")), "{l}");
    let out = std::env::temp_dir().join(format!("camcraft_change_{}.nc", std::process::id()));
    let err = camcraft_app::posting::post_setup(&world, &out).expect_err("a change that hits must not post");
    assert!(err.contains("OP0: the tool change to EM0"), "{err}");
    assert!(!out.exists(), "a refused post writes nothing");
}

#[test]
fn the_changers_own_steel_is_judged_under_a_short_tool() {
    // A 40 mm tool hangs 140 below the nose; the arm reaches 160.
    let world = doc(CHANGER, 250.0, &[40.0]);
    let lines = change_lines(&world);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("the changer's own steel, 160.000 mm below the nose, is then 240.000 mm above"), "{}", lines[0]);
    assert!(lines[0].contains(&format!("a clearance of {:.3} mm", 240.0 - sweep(250.0))), "{}", lines[0]);
}

#[test]
fn one_change_is_judged_once_and_each_change_by_its_own_tool() {
    // Two ops on one tool: one change. A second, longer tool: a second
    // change, judged on that tool's length.
    let world = doc(CHANGER, 150.0, &[150.0, 150.0]);
    assert_eq!(change_lines(&world).len(), 2, "two tools, two changes: {:?}", change_lines(&world));
    let world = doc(CHANGER, 150.0, &[100.0, 150.0]);
    let lines = change_lines(&world);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("OP1: the tool change to EM1"), "{}", lines[0]);
}

#[test]
fn a_change_is_judged_where_the_last_op_left_the_table() {
    // EM1's tip hangs 400 - 100 - 150 = 150 above the pivot at its change.
    // After Setup1's 50 mm block it clears by 100, though Setup2's 150 mm
    // block sweeps 165.8.
    // Running straight on: no stop lets the table move before the change.
    let world = two_setups(50.0, 150.0);
    run_on(&world);
    assert!(verification_gate(&world).is_empty(), "{:?}", verification_gate(&world));
    // After Setup1's 150 mm block it clears by nothing, though Setup2's
    // 50 mm block sweeps only 86.6.
    let world = two_setups(150.0, 50.0);
    run_on(&world);
    let lines = verification_gate(&world);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("OP1: the tool change to EM1"), "{}", lines[0]);
    assert!(lines[0].contains("stand 150.000 mm above it as setup Setup1 holds them, a clearance of 0.000 mm"), "{}", lines[0]);
}

#[test]
fn a_change_after_a_stop_is_judged_on_the_whole_sweep() {
    // The re-clamp stop at the setup change (the default) lets the
    // operator move the table: EM1's change is judged on Setup2's whole
    // sweep, 150 against 165.8, though Setup1's 50 mm block left it 100
    // clear.
    let world = two_setups(50.0, 150.0);
    let lines = change_lines(&world);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("OP1: the tool change to EM1"), "{}", lines[0]);
    assert!(lines[0].contains(&format!("sweep {:.3} mm", sweep(150.0))), "{}", lines[0]);
    assert!(lines[0].contains("(after a stop: the table may have moved)"), "{}", lines[0]);
    // Running straight on, the table stays where Setup1 left it.
    run_on(&world);
    assert!(change_lines(&world).is_empty(), "{:?}", change_lines(&world));
}

#[test]
fn a_machine_that_states_no_drop_is_unaffected() {
    let world = doc(r#""max_tool_length": 300.0"#, 150.0, &[150.0]);
    assert!(verification_gate(&world).is_empty(), "{:?}", verification_gate(&world));
}

#[test]
fn a_garbled_changer_length_refuses_the_file_by_name() {
    for bad in [r#""change_drop": "deep""#, r#""change_drop": -1.0"#, r#""change_reach": true"#] {
        let err = parse_mch(&MILL.replace("{STATION}", bad)).expect_err("never read as unstated");
        assert!(err.contains("tool_station.change_") && err.contains("must be a length of 0 or more"), "{bad}: {err}");
    }
    let m = ok(parse_mch(&MILL.replace("{STATION}", r#""change_drop": null"#)), "null states nothing");
    assert_eq!(m.change_drop, None);
    let m = ok(parse_mch(&MILL.replace("{STATION}", CHANGER)), "stated");
    assert_eq!((m.change_drop, m.change_reach), (Some(100.0), Some(160.0)));
}

#[test]
fn a_later_change_on_a_trunnion_with_a_raised_platter_is_judged_from_the_a_line() {
    // The B platter's centre 40 above the A line: a 125 mm block's top
    // stands 165 above the line. The 100 mm tool's change (the first,
    // the whole sweep about the A line) clears; the 150 mm tool's tip,
    // 400 - 100 - 150 = 150 above the line at its change, does not.
    let mill = mill_offset(40.0);
    assert!(mill.contains(r#""offset": [0.0, 0.0, 40.0]"#), "the offset is stated");
    let world = doc_on(&mill, 40.0, 125.0, &[100.0, 150.0]);
    let lines = change_lines(&world);
    assert_eq!(lines.len(), 1, "{:?}", verification_gate(&world));
    assert!(lines[0].starts_with("OP1: the tool change to EM1"), "{}", lines[0]);
    // #5455: the merged helper's op stands in a named setup, so the line
    // names it, as the two-setups test above does.
    assert!(lines[0].contains("stand 165.000 mm above it as setup Setup1 holds them, a clearance of -15.000 mm"), "{}", lines[0]);
}

#[test]
fn a_later_change_on_a_trunnion_with_a_lowered_platter_is_judged_from_the_a_line() {
    // The B platter's centre 40 below the A line: a 160 mm block's top
    // stands 120 above the line, and the 150 mm tool's tip at its
    // change, 150 above it, clears by 30. Measured from the platter
    // centre it would read 160, and refuse a change that clears.
    let world = doc_on(&mill_offset(-40.0), -40.0, 160.0, &[100.0, 150.0]);
    assert!(change_lines(&world).is_empty(), "{:?}", verification_gate(&world));
    assert!(verification_gate(&world).is_empty(), "{:?}", verification_gate(&world));
}

#[test]
fn the_first_change_on_a_trunnion_names_the_sweep_about_the_a_line() {
    // The whole sweep of the first op's change is the sweep about the A
    // line through every B turn, and says so, as the index swing does.
    let world = doc_on(&mill_offset(40.0), 40.0, 125.0, &[150.0]);
    let lines = change_lines(&world);
    assert_eq!(lines.len(), 1, "{:?}", verification_gate(&world));
    assert!(lines[0].starts_with("OP0: the tool change to EM0"), "{}", lines[0]);
    assert!(lines[0].contains("(about the A centerline through every B turn)"), "{}", lines[0]);
}

#[test]
fn a_tool_change_from_a_turned_setup_is_refused_by_name() {
    // #7971 audit: Setup1 holds the part turned, and the change to EM1 is
    // judged on the work as Setup1 left it - work the chain's lines do
    // not read. The change is not judged, so the post is refused by name;
    // the numbers below (150 over a 50 mm table) would clear, so only
    // the refusal stands the test up. OP0's own index swing is refused
    // too, and names no tool change, so the needle takes one line.
    let world = two_setups_turned_first(50.0, 150.0);
    run_on(&world);
    let lines = change_lines(&world);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("OP1: setup 'Setup1' holds the part turned"), "{}", lines[0]);
    assert!(lines[0].contains("the tool change is not judged, so the post is refused"), "{}", lines[0]);
    let out = std::env::temp_dir().join(format!("camcraft_change_turned_{}.nc", std::process::id()));
    let err = camcraft_app::posting::post_setup(&world, &out).expect_err("a refused change must not post");
    assert!(err.contains("the tool change is not judged"), "{err}");
    assert!(!out.exists(), "a refused post writes nothing");
}
