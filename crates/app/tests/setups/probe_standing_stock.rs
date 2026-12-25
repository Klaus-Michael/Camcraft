//! #8770: the simulation, the rest and the setup probe read one stock: after a
//! cut in the same hold, through a setup with a block of its own and no
//! operation, and when a setup holds an old copy of the block that it takes.
//! Gate map: covers app::stock_sim::route and app::rest::standing_stock.
//! Provenance: our own blocks, our own numbers.

use super::*;
use camcraft_app::setup_stock::incoming;

// Which cuts are in the program, and on which machine.
#[path = "probe_program_cuts.rs"]
mod program_cuts;
// #8849: the tilted cut before the probe, and a new block before a rest.
#[path = "probe_standing_rows.rs"]
mod rows;

// #8911: a setup with its own block and no operation before the clip.
#[path = "probe_empty_setup_block.rs"]
mod empty_setup;

/// The top of the stock that the simulation reaches `setup` with. The program
/// has to be generated.
fn top(world: &World, setup: &str) -> f64 {
    incoming(world, setup).unwrap_or_else(|e| panic!("{setup}: {e}")).max[2]
}

/// Setup3 takes what Setup2 leaves, with its probe on.
fn third(world: &World, h: &mut History) {
    h.execute(world, CreateSetup::new(world, None, Some("Setup2")).expect("Setup3"));
    if camcraft_app::setup_stock::effective(world, "Setup3") != Some(StockSource::FromPrevious) {
        h.execute(world, SetSetupStockSource::new(world, "Setup3", StockSource::FromPrevious).expect("the stock source"));
    }
    h.execute(world, SetSetupWorkOffset::new(world, "Setup3", Some(2)).expect("G56"));
    h.execute(world, SetSetupProbeWorkOffset::new(world, Some("Setup3"), true).expect("the probe"));
}

fn off(world: &World, h: &mut History) {
    h.execute(world, SetSetupProbeWorkOffset::new(world, Some("Setup2"), false).expect("off"));
}

fn status(world: &World, name: &str) -> OpStatus {
    camcraft_app::operation::status_of(world, &model::find_by_name(world, name).expect("the operation"))
}

fn face(z: f64, clearance: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
        clearance_z: Height::fixed(clearance), cut_z: Height::fixed(z), top_z: None, stepdown: None,
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    }
}

/// Row A. The part is held the same way, so the cut of Setup1 is in the stock
/// of Setup2 also with "Its own stock".
#[test]
fn the_probe_after_a_cut_in_the_same_hold_touches_what_stands() {
    let (world, mut h) = two(Some(19.5), StockSource::Own);
    assert_eq!(expects(&world, &mut h), Ok(19.5));
    assert!((top(&world, "Setup2") - 19.5).abs() < 1e-6, "the simulation");
    assert_eq!(status(&world, "ProbeWCS1"), OpStatus::Ok);
    // Another cut in Setup1: the height is a different one.
    h.execute(&world, camcraft_app::commands::EditOperationParams::new(&world, "Face1", face(18.0, 45.0)).expect("a deeper face"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generates"));
    assert_ne!(status(&world, "ProbeWCS1"), OpStatus::Ok, "the old height is stale");
    assert_eq!(expects(&world, &mut h), Ok(18.0));

    let (world, mut h) = two(None, StockSource::Own);
    assert_eq!(expects(&world, &mut h), Ok(20.0), "no cut ahead: its own block");
}

/// A hole of Setup1 beside the centre leaves the face. One at the centre takes
/// it away: the probe then goes into the hole, and the program is held.
#[test]
fn a_hole_of_the_setup_before_it_is_read_where_the_probe_touches() {
    for (x, posts) in [(-15.0, true), (0.0, false)] {
        let (world, mut h) = two(None, StockSource::Own);
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
        add_tool(&world, &mut h, "DR-0400");
        let mut hole = one_hole();
        if let OpParams::Drill { holes, .. } = &mut hole {
            holes[0].xy.x = x;
        }
        h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole).expect("drill"));
        h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
        let got = expects(&world, &mut h);
        assert!(if posts { got == Ok(20.0) } else { got.is_err() }, "hole at {x}: {got:?}");
    }
}

/// The cut of Setup1 stands behind the clip of Setup2, and Setup3 takes that.
#[test]
fn the_probe_of_a_third_setup_reads_the_cut_behind_a_clip() {
    let (world, mut h) = two(Some(19.5), StockSource::Own);
    off(&world, &mut h);
    add_tool(&world, &mut h, "DR-0400");
    h.execute(&world, CreateOperation::new(&world, "Drill2", "DR-0400", SrcRef::Stock, one_hole()).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill2").expect("generates"));
    third(&world, &mut h);
    assert_eq!(expects(&world, &mut h), Ok(19.5));
    assert!((top(&world, "Setup3") - 19.5).abs() < 1e-6, "the simulation");
}

/// Row B. Setup2 has a block of 15 that the user set, and no operation. A copy
/// that nobody changed is no block of its own.
#[test]
fn a_setup_with_its_own_block_and_no_operation_is_read() {
    for own in [None, Some(15.0)] {
        let (world, mut h) = two(Some(19.5), StockSource::Own);
        off(&world, &mut h);
        if let Some(dz) = own {
            h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz }, Default::default()).expect("its own block"));
        }
        third(&world, &mut h);
        let real = own.unwrap_or(19.5);
        assert_eq!(expects(&world, &mut h), Ok(real), "own={own:?}");
        assert!((top(&world, "Setup3") - real).abs() < 1e-6, "own={own:?}: the simulation reads {}", top(&world, "Setup3"));
    }
}

/// Row C. Setup1 has no operation, and its stock changes after Setup2 took a
/// copy. The simulation starts on the block of Setup1.
#[test]
fn the_simulation_starts_on_the_changed_stock() {
    for dz in [19.6, 20.0, 28.0, 40.0] {
        let (world, mut h) = two(None, StockSource::FromPrevious);
        off(&world, &mut h);
        h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, face(dz - 0.5, 60.0)).expect("face"));
        if dz != 20.0 {
            stock_of_setup1(&world, &mut h, dz);
        }
        h.execute(&world, GenerateOperation::new(&world, "Face2").expect("generates"));
        assert!((top(&world, "Setup2") - dz).abs() < 1e-6, "stock of {dz}: the simulation starts on {}", top(&world, "Setup2"));
        let posted = post_of(&world);
        assert!(posted.is_ok(), "stock of {dz}: {posted:?}");
        let sim = camcraft_app::stock_sim::simulate_document(&world).expect("the simulation");
        let highest = sim.surface.verts.iter().map(|v| v.z).fold(f64::NEG_INFINITY, f64::max);
        assert!((highest - (dz - 0.5)).abs() < 1e-6, "stock of {dz}: {highest} stands after the face");
    }
}

/// The program that goes at rapid into the larger stock is held.
#[test]
fn a_rapid_into_the_changed_stock_is_held() {
    let (world, mut h) = two(None, StockSource::FromPrevious);
    off(&world, &mut h);
    h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, face(19.5, 30.0)).expect("face"));
    stock_of_setup1(&world, &mut h, 40.0);
    let generated = GenerateOperation::new(&world, "Face2").map(|c| h.execute(&world, c));
    assert!(generated.is_err() || post_of(&world).is_err(), "the clearance of 30 is in a stock of 40");
}

/// A hole through the block at the probe point: its columns hold the depth of
/// the drill, which is finite, and no stock stands there.
#[test]
fn a_hole_through_the_block_at_the_probe_point_is_refused_by_name() {
    let (world, mut h) = two(None, StockSource::Own);
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
    let long = camcraft_app::tools::Tool { flute_len: 40.0, ..catalog_tool("DR-0400") };
    h.execute(&world, AddTool::new(&world, "LONG", long).expect("a drill that goes through"));
    let mut hole = one_hole();
    if let OpParams::Drill { holes, .. } = &mut hole {
        holes[0] = Hole { xy: Point2::new(0.0, 0.0), radius: 2.0, entry_z: 20.0, floor_z: 0.0, through: true, stepped: false };
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", "LONG", SrcRef::Stock, hole).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    let why = expects(&world, &mut h).expect_err("the probe goes through the hole");
    assert!(why.contains("no stock stands at the probe center"), "{why}");
}

/// The stock of Setup1 grows, and the clearance of the Face in Setup2 is in it.
/// The tool is so long that its holder touches nothing, so the holder is not the
/// check that holds this program.
#[test]
fn a_long_tool_does_not_post_a_rapid_into_the_larger_stock() {
    let mut bad = Vec::new();
    for (dz, clearance) in [(28.0, 25.0), (40.0, 30.0)] {
        let (world, mut h) = two(None, StockSource::FromPrevious);
        let long = camcraft_app::tools::Tool { flute_len: 80.0, shank_len: 60.0, ..catalog_tool("EM-0400-2FL") };
        h.execute(&world, AddTool::new(&world, "LONG", long).expect("the long tool"));
        h.execute(&world, CreateOperation::new(&world, "Face2", "LONG", SrcRef::Stock, face(19.5, clearance)).expect("face"));
        stock_of_setup1(&world, &mut h, dz);
        h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("the probe"));
        let made = GenerateOperation::new(&world, "Face2").map(|c| h.execute(&world, c)).map_err(|e| e.to_string());
        let held = made.and_then(|()| post_of(&world).map(|_| ()));
        match held {
            Err(why) if !why.contains("holder") => {}
            other => bad.push(format!("stock of {dz}, clearance of {clearance}: {other:?}")),
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The user picks `source`, also when the setup reads it with no pick: then the
/// way there goes over the other one.
fn pick(world: &World, h: &mut History, name: &str, source: StockSource) {
    use camcraft_app::setup_stock::{effective, stored};
    if stored(world, name) == Some(source) {
        return;
    }
    if effective(world, name) == Some(source) {
        let other = if source == StockSource::Own { StockSource::FromPrevious } else { StockSource::Own };
        h.execute(world, SetSetupStockSource::new(world, name, other).expect("the other source"));
    }
    h.execute(world, SetSetupStockSource::new(world, name, source).expect("the stock source"));
    assert_eq!(stored(world, name), Some(source));
}

/// Setup2 holds the part turned by 90 degrees about Z.
fn turned(world: &World, h: &mut History, source: StockSource) {
    turned_part(world, h, source, camcraft_app::geometry::cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 5.0)));
}

fn turned_part(world: &World, h: &mut History, source: StockSource, part: camcraft_app::geometry::Mesh) {
    off(world, h);
    h.execute(world, ImportModel::from_mesh("part", part));
    h.execute(world, AlignPartToSetup::angles(world, "Setup2", [0.0, 0.0, 90.0]).expect("turn"));
    pick(world, h, "Setup2", source);
}

/// The next setup, with a source that the user picked, or with none.
fn next(world: &World, h: &mut History, from: &str, name: &str, source: Option<StockSource>) {
    h.execute(world, CreateSetup::new(world, None, Some(from)).expect("the next setup"));
    if let Some(source) = source {
        pick(world, h, name, source);
    }
}

/// "Its own stock" in a different hold is a new block, also when it is as large
/// as the one before it: the cuts of Setup1 are not in it.
#[test]
fn a_new_block_of_the_same_size_has_no_cut_of_the_block_before_it() {
    for (face1, set_by_hand) in [(19.5, false), (19.5, true), (10.0, false)] {
        let (world, mut h) = two(Some(face1), StockSource::FromPrevious);
        turned(&world, &mut h, StockSource::Own);
        if set_by_hand {
            h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
            box_stock(&world, &mut h, 60.0, 60.0, 20.0);
        }
        third(&world, &mut h);
        assert_eq!(expects(&world, &mut h), Ok(20.0), "Face1 to {face1}, set_by_hand={set_by_hand}");
        assert!((top(&world, "Setup3") - 20.0).abs() < 1e-6, "Face1 to {face1}: {}", top(&world, "Setup3"));
    }
}

/// Setup2 is turned and takes what Setup1 leaves. Setup3 holds the part as
/// Setup2 does and has a block of its own: a clip, whatever Setup1 is to it.
#[test]
fn the_stock_enters_each_setup_from_the_one_directly_before_it() {
    let mut bad = Vec::new();
    for (block, picked, real) in [(15.0, false, 15.0), (15.0, true, 15.0), (19.8, false, 19.5), (19.8, true, 19.5)] {
        let (world, mut h) = two(Some(19.5), StockSource::FromPrevious);
        turned(&world, &mut h, StockSource::FromPrevious);
        next(&world, &mut h, "Setup2", "Setup3", picked.then_some(StockSource::Own));
        assert_eq!(camcraft_app::setup_stock::effective(&world, "Setup3"), Some(StockSource::Own));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("Setup3"));
        box_stock(&world, &mut h, 60.0, 60.0, block);
        next(&world, &mut h, "Setup3", "Setup4", Some(StockSource::FromPrevious));
        h.execute(&world, SetSetupWorkOffset::new(&world, "Setup4", Some(3)).expect("G57"));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup4"), true).expect("the probe"));
        let (probe, sim) = (expects(&world, &mut h), top(&world, "Setup4"));
        if probe != Ok(real) || (sim - real).abs() > 1e-6 {
            bad.push(format!("block of {block}, picked={picked}: probe {probe:?}, simulation {sim}, real {real}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The setup with the operation is the one that holds a new block, and Setup1
/// holds the part as it does. The step from Setup1 alone would be a clip.
#[test]
fn a_new_block_in_the_hold_of_an_earlier_setup_is_whole() {
    let (world, mut h) = two(Some(10.0), StockSource::FromPrevious);
    turned(&world, &mut h, StockSource::FromPrevious);
    next(&world, &mut h, "Setup1", "Setup3", Some(StockSource::Own));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup3", Some(2)).expect("G56"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("the probe"));
    assert_eq!(expects(&world, &mut h), Ok(20.0));
    assert!((top(&world, "Setup3") - 20.0).abs() < 1e-6, "{}", top(&world, "Setup3"));
}
