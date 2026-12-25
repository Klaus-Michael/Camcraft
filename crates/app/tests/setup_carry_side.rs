//! #874: the machined stock carried into a setup turned side-on - a plate
//! faced flat in Setup1, stood on its edge in Setup2 with "what Setup1
//! leaves behind" as its stock. The carried body is never smaller than
//! the faced plate; Setup2's rest reading and the program verdict read
//! it; a gouge Setup1 cut still reads after the turn; the verdict says
//! the stock was turned; the field engine refuses by name.
//! Provenance: our own fixtures (a faced block) over plain re-clamp
//! practice; no vendor material consulted.
//!
//! Gate map (#874, #5435): covers app::stock_sim (carry: carry_turn,
//! walk, entry, side_on_note; simulate_document, incoming_body),
//! app::rest (across, prior_plan), app::setup_stock, app::posting
//! (sim_clause), sim::stock_sim (carry_side, carry_tilt).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::{AlignPreset, parts_facets_in};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::{Backend, DEV_TOL, FIELD_BAND, FIELD_SIDE_CARRY_REFUSAL, simulate_document, with_carry_engine};
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

// #5435: a setup turned by any angle, in this binary (#3187).
#[path = "setup_carry_side/tilted.rs"]
mod tilted;

const TOOL: &str = "EM-0400-2FL";

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false, blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(cut_z + 30.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// A 60 x 60 x 16 part in a stock Z -2..18, Setup1 faced to `cut1`, and
/// Setup2 holding the part as `turn` says.
fn document(cut1: f64, turn: impl FnOnce(&World) -> AlignPartToSetup) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    add_face(&world, &mut h, "Face1", SrcRef::Stock, cut1);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, turn(&world));
    (world, h)
}

fn side_on(world: &World) -> AlignPartToSetup {
    AlignPartToSetup::angles(world, "Setup2", [-90.0, 0.0, 0.0]).expect("stand it on its edge")
}

fn add_face(world: &World, h: &mut History, name: &str, src: SrcRef, cut: f64) {
    let op = CreateOperation::new(world, name, TOOL, src, face(cut)).expect("create");
    h.execute(world, op);
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// The top of the part as Setup2 holds it.
fn part_top(world: &World) -> f64 {
    let tris = parts_facets_in(world, Some("Setup2"));
    tris.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max)
}

#[test]
fn a_faced_plate_carries_side_on_with_its_volume_and_verdict() {
    let (world, mut h) = document(16.0, side_on);
    assert_eq!(setup_stock::carry_refusal(&world, "Setup2"), None);
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    // Setup2 faces the edge down to the part: its rest reading and the
    // program verdict both read the carried body.
    let top = part_top(&world);
    add_face(&world, &mut h, "Face2", SrcRef::Entity("part".into()), top);
    // Setup1 faced the block (Z -2..18) to 16: 60 x 60 x 18 reaches Setup2,
    // 60 tall on its edge, as Face2 enters it. Never smaller; under one grid cell over a face.
    let inc = setup_stock::incoming(&world, "Setup2").expect("the carried body");
    let mut size = [inc.max[0] - inc.min[0], inc.max[1] - inc.min[1], inc.max[2] - inc.min[2]];
    assert!((size[2] - 60.0).abs() < 1e-9, "the old Y is the height: {size:?}");
    size.sort_by(f64::total_cmp);
    assert!(size[0] >= 18.0 - 1e-9 && size[0] < 18.5 && (size[1] - 60.0).abs() < 1e-9, "{size:?}");
    let real = 60.0 * 60.0 * 18.0;
    assert!(inc.volume >= real - 1e-6 && inc.volume < real * 1.03, "volume {} vs {real}", inc.volume);
    let sim = simulate_document(&world).expect("judged");
    assert_eq!(sim.dev.gouge_cells, 0, "worst {}", sim.dev.max_gouge);
    // One millimetre into the part from the new top is a gouge.
    add_face(&world, &mut h, "Face3", SrcRef::Entity("part".into()), top - 1.0);
    let sim = simulate_document(&world).expect("judged");
    assert!(sim.dev.gouge_cells > 0 && (sim.dev.max_gouge - 1.0).abs() < 1e-6, "worst {}", sim.dev.max_gouge);
}

#[test]
fn a_gouge_cut_before_a_side_on_turn_still_reads_in_the_verdict() {
    // Setup1 faces 1 mm into the part. Side-on that face is a wall the
    // new tool axis cannot see: the verdict taken before the turn keeps it.
    let (world, mut h) = document(15.0, side_on);
    add_face(&world, &mut h, "Face2", SrcRef::Entity("part".into()), part_top(&world));
    let sim = simulate_document(&world).expect("judged");
    assert!(sim.dev.gouge_cells > 0 && sim.dev.max_gouge > DEV_TOL, "the gouge is kept");
    assert!((sim.dev.max_gouge - 1.0).abs() < 1e-6, "worst {}", sim.dev.max_gouge);
}

#[test]
fn the_verdict_says_the_stock_was_turned_side_on() {
    let (world, mut h) = document(16.0, side_on);
    add_face(&world, &mut h, "Face2", SrcRef::Entity("part".into()), part_top(&world));
    let clause = camcraft_app::posting::sim_clause(&world);
    assert_eq!(clause.problem, None);
    let line = clause.not_judged.expect("the note");
    let want = "note: the stock carried from setup 'Setup1' into setup 'Setup2' is turned X -90°, Y 0°, Z 0° and read again";
    assert!(line.starts_with(want), "{line}");
    assert!(line.contains("never inside it"), "{line}");
    // A flip keeps the tool axis: no note.
    let flip = |w: &World| AlignPartToSetup::preset(w, "Setup2", AlignPreset::FlipX).expect("flip");
    let (world, mut h) = document(16.0, flip);
    add_face(&world, &mut h, "Face2", SrcRef::Entity("part".into()), part_top(&world));
    assert_eq!(camcraft_app::posting::sim_clause(&world).not_judged, None);
}

#[test]
fn the_field_engine_refuses_the_side_on_carry_by_name() {
    let (world, mut h) = document(16.0, side_on);
    add_face(&world, &mut h, "Face2", SrcRef::Entity("part".into()), part_top(&world));
    let err = with_carry_engine(Backend::Field { band: FIELD_BAND }, || simulate_document(&world)).expect_err("refused");
    assert!(err.contains(FIELD_SIDE_CARRY_REFUSAL), "{err}");
}

/// #7396: a part whose contoured walls stand off the stock lattice,
/// carried side-on. Setup1 contours the 30.6 x 20.6 outline (X -+15.3,
/// Y -+10.3) through the whole 44 x 30 x 16 stock with a 10 mm end mill (the
/// blank's corners within its reach); Setup2 stands
/// it on its edge. What reaches Setup2 holds the part, so its incoming box
/// holds the finished part's box on every face - never inside one (the
/// centre-read box stopped at X -+15.25 on the 0.5 mm lattice).
#[test]
fn a_contoured_part_carried_side_on_reads_an_incoming_box_that_holds_it() {
    const MILL: &str = "EM-1000-4FL";
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.3, -10.3, 0.0), Point3::new(15.3, 10.3, 16.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 44.0, dy: 30.0, dz: 16.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, MILL, tool).expect("add tool"));
    let face_tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, face_tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    let wall = OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: Height::fixed(30.0),
        top_z: Height::fixed(16.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 8.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Wall", MILL, SrcRef::Entity("part".into()), wall).expect("contour"));
    h.execute(&world, GenerateOperation::new(&world, "Wall").expect("generate"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, side_on(&world));
    add_face(&world, &mut h, "Face2", SrcRef::Entity("part".into()), part_top(&world));
    let inc = setup_stock::incoming(&world, "Setup2").expect("the carried body");
    let tris = parts_facets_in(&world, Some("Setup2"));
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for q in tris.iter().flat_map(|t| [t.a, t.b, t.c]) {
        for (i, v) in [q.x, q.y, q.z].into_iter().enumerate() {
            lo[i] = lo[i].min(v);
            hi[i] = hi[i].max(v);
        }
    }
    for i in 0..3 {
        assert!(
            inc.min[i] <= lo[i] + 1e-6 && inc.max[i] >= hi[i] - 1e-6,
            "axis {i}: incoming {:?}..{:?} must hold the part {lo:?}..{hi:?}",
            inc.min,
            inc.max
        );
    }
}

#[test]
fn a_non_multiple_blank_carried_side_on_never_overhangs_its_declared_bounds() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-12.0, -8.0, 0.0), Point3::new(12.0, 8.0, 27.15))));
    let at = Location { pos: Point3::new(0.0, 0.0, -1.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 48.60, dy: 29.50, dz: 28.15 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    // Contour with EM-0400-2FL (dia 10.16 mm) leaves ~2.14 mm outer perimeter slivers along +-X (48.60)
    // and full height -1.0..27.15 (28.15) while clearing a deep channel around the part.
    let wall = OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: Height::fixed(30.0),
        top_z: Height::fixed(27.15),
        bottom_z: Height::fixed(0.0),
        stepdown: 10.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Wall", TOOL, SrcRef::Entity("part".into()), wall).expect("contour"));
    h.execute(&world, GenerateOperation::new(&world, "Wall").expect("generate"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, side_on(&world));
    add_face(&world, &mut h, "Face2", SrcRef::Entity("part".into()), part_top(&world));
    let inc = setup_stock::incoming(&world, "Setup2").expect("carried body");
    let sx = inc.max[0] - inc.min[0];
    let sy = inc.max[1] - inc.min[1];
    let sz = inc.max[2] - inc.min[2];
    assert!((sx - 48.60).abs() <= 1e-6, "X span {sx} overhung 48.60: {inc:?}");
    assert!((sy - 28.15).abs() <= 1e-6, "Y span {sy} overhung 28.15: {inc:?}");
    assert!((sz - 29.50).abs() < 1e-6, "Z span {sz} expected 29.50: {inc:?}");
    let max_vol = 48.60 * 29.50 * 28.15;
    assert!(
        inc.volume < max_vol * 0.90,
        "contour channel must leave reduced slivers, got volume {} vs {max_vol}",
        inc.volume
    );
}
