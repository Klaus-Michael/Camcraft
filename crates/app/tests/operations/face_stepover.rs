//! #8127: a Face refuses a stepover that its tool does not clear in one
//! row, and nothing posts. The document is the issue's: a 40 x 30 x 10
//! block in a 40 x 30 x 12 stock, faced on the stock at Z 10.
//!
//! Provenance: the issue's own repro; no vendor material.
//!
//! Gate map (#8127): covers app::operation::generate (the Face arm),
//! motion::machining2d::face_rows, app::posting.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateIndexableMill, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::component_library::builtins;
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{TaperTip, Tool, ToolKind, catalog};
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

/// The seeded Face (stepover 3 mm) with Cut Z at the part top.
pub(super) fn face(step: Option<f64>) -> OpParams {
    let mut p = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { stepover, cut_z, clearance_z, .. } = &mut p {
        *cut_z = Height::fixed(10.0);
        *clearance_z = Height::fixed(30.0);
        *stepover = step.unwrap_or(*stepover);
    }
    p
}

fn job(tool: Tool, params: OpParams) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 30.0, 10.0))));
    let at = Location { pos: Point3::new(20.0, 15.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 30.0, dz: 12.0 }, at).expect("stock"));
    h.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "F", "T", SrcRef::Stock, params).expect("a Face is created; generate judges it"));
    (world, h)
}

pub(super) fn mill(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog")
}

fn refusal(world: &World) -> String {
    GenerateOperation::new(world, "F").err().map(|e| e.to_string()).expect("the Face is refused")
}

#[test]
fn a_face_stepover_wider_than_the_tool_is_refused_and_does_not_post() {
    for (tool, step, words) in [
        ("EM-0200-2FL", None, "stepover 3.000 mm leaves bands the tool cannot reach (at most 2.000 mm"),
        ("EM-0600-4FL", Some(7.0), "stepover 7.000 mm leaves bands the tool cannot reach (at most 6.000 mm"),
    ] {
        let (world, mut h) = job(mill(tool), face(step));
        let why = refusal(&world);
        assert!(why.contains(words), "{tool}: {why}");
        let out = std::env::temp_dir().join(format!("camcraft-8127-{tool}-{}.nc", std::process::id()));
        let _ = std::fs::remove_file(&out);
        assert!(posting::post_setup(&world, &out).is_err(), "{tool}: nothing posts");
        assert!(!out.exists(), "{tool}: no file is written");
        // The value that the text names is the way out.
        let at_most = if tool == "EM-0200-2FL" { 2.0 } else { 6.0 };
        h.execute(&world, EditOperationParams::new(&world, "F", face(Some(at_most))).expect("edit"));
        h.execute(&world, GenerateOperation::new(&world, "F").expect("the named limit generates"));
        let e = model::find_by_name(&world, "F").expect("op");
        assert!(model::toolpath_of(&world, &e).is_some(), "{tool}: a path is cached");
    }
}

#[test]
fn the_default_stepover_still_faces_with_a_3_mm_and_a_6_mm_tool() {
    for tool in ["EM-0300-2FL", "EM-0600-4FL"] {
        let (world, _h) = job(mill(tool), face(None));
        assert!(GenerateOperation::new(&world, "F").is_ok(), "{tool}");
    }
}

/// A 200 x 160 x 20 stock about the origin and one built-in indexable mill,
/// faced `depth` deep in one level.
pub(super) fn indexable_job(body: &str, insert: &str, step: f64, depth: f64, wall: Option<Mesh>) -> (World, History) {
    let part = |id: &str| builtins().into_iter().find(|c| c.component.id() == id).expect("built-in component");
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    if let Some(m) = wall {
        h.execute(&world, ImportModel::from_mesh("wall", m));
    }
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 200.0, dy: 160.0, dz: 20.0 }, Location::default()).expect("stock"));
    h.execute(&world, CreateIndexableMill::new(&world, "T", &part(body), Some(&part(insert)), 4, &[]).expect("mill"));
    let mut p = face(Some(step));
    if let OpParams::Face { cut_z, top_z, stepdown, .. } = &mut p {
        *cut_z = Height::fixed(20.0 - depth);
        *top_z = Some(Height::fixed(20.0));
        *stepdown = Some(depth);
    }
    h.execute(&world, CreateOperation::new(&world, "F", "T", SrcRef::Stock, p).expect("create"));
    (world, h)
}

pub(super) const FACE_MILL: [&str; 2] = ["builtin:body:face-mill-50-se1204", "builtin:insert:SEHT120408"];
const HIGH_FEED: [&str; 2] = ["builtin:body:high-feed-32-wnmu0604", "builtin:insert:WNMU060408"];

/// The Y of each cutting row of the cached path of `F`, low to high, and the path.
fn rows(world: &World) -> (Vec<f64>, Toolpath) {
    let e = model::find_by_name(world, "F").expect("op");
    let path = model::toolpath_of(world, &e).expect("cached path").path.clone();
    let mut ys: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.to.x - m.from.x).abs() > 100.0)
        .map(|m| m.to.y)
        .collect();
    ys.sort_by(f64::total_cmp);
    (ys, path)
}

#[test]
fn a_mill_with_a_lead_angle_is_held_to_its_flat_at_the_tip() {
    // #8127 review: DC 50 at 45 degrees sweeps 60 at the top of its cut, and
    // DC 32 at 15 degrees sweeps 43.2. The face gets DC less two 0.8 radii.
    for (mill, dc, depth, wide) in [(FACE_MILL, 50.0, 4.0, 55.0), (HIGH_FEED, 32.0, 0.5, 40.0)] {
        let flat = dc - 1.6;
        for step in [wide, dc, flat + 0.01] {
            let (world, _h) = indexable_job(mill[0], mill[1], step, depth, None);
            let why = refusal(&world);
            assert!(why.contains(&format!("at most {flat:.3} mm")), "{} at {step}: {why}", mill[0]);
            let out = std::env::temp_dir().join(format!("camcraft-8127-lead-{dc}-{step}-{}.nc", std::process::id()));
            assert!(posting::post_setup(&world, &out).is_err() && !out.exists(), "nothing posts");
        }
        // At the limit no band stays: between two rows or along an edge.
        let (world, mut h) = indexable_job(mill[0], mill[1], flat, depth, None);
        h.execute(&world, GenerateOperation::new(&world, "F").expect("the named limit generates"));
        let (ys, path) = rows(&world);
        let mut cleared = -80.0;
        for y in &ys {
            assert!(y - flat * 0.5 <= cleared + 1e-6, "{}: a band from Y {cleared} to {}: {ys:?}", mill[0], y - flat * 0.5);
            cleared = y + flat * 0.5;
        }
        assert!(cleared >= 80.0 - 1e-6, "{}: a band from Y {cleared} to the stock edge: {ys:?}", mill[0]);
        assert!(!path.lost_coverage(), "{:?}", path.lost);
    }
}

#[test]
fn a_mill_with_a_lead_angle_says_the_band_it_leaves_at_a_wall() {
    // The wall stands along the +Y stock edge, 3 mm over Cut Z: the body is
    // 60 mm wide there, so the last row stays tangent and 5.8 mm stays.
    let wall = cube(Point3::new(-50.0, 80.0, 0.0), Point3::new(50.0, 90.0, 19.0));
    let (world, mut h) = indexable_job(FACE_MILL[0], FACE_MILL[1], 40.0, 4.0, Some(wall));
    h.execute(&world, GenerateOperation::new(&world, "F").expect("generates"));
    let (ys, path) = rows(&world);
    assert!((ys[0] - (-80.0 + 24.2)).abs() < 1e-6, "the flat reaches the free edge: {ys:?}");
    assert!((ys[ys.len() - 1] - 50.0).abs() < 1e-6, "the row at the wall is tangent to it: {ys:?}");
    assert!(path.lost.iter().any(|n| n.contains("a band up to 5.80 mm wide stays above Cut Z")), "{:?}", path.notes);
}

#[test]
fn a_flat_tip_chamfer_mill_never_reaches_the_face_limit() {
    let tip = Tool { kind: ToolKind::Taper, tip_angle: 90.0, tip_form: TaperTip::Flat, tip_diameter: 2.0, flute_len: 2.0, ..mill("EM-0600-4FL") };
    assert_eq!(tip.why_not_sane(), None);
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 30.0, dz: 12.0 }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, "T", tip).expect("tool"));
    let made = CreateOperation::new(&world, "F", "T", SrcRef::Stock, face(Some(1.0)));
    assert!(made.is_err(), "a Face takes an end mill or a bull-nose only");
}

#[test]
fn a_bull_nose_face_is_held_to_its_flat() {
    // 6 mm with a 1 mm corner radius: the flat is 4 mm.
    let bull = || Tool { kind: ToolKind::BullNose, corner_r: 1.0, ..mill("EM-0600-4FL") };
    let (world, _h) = job(bull(), face(Some(5.0)));
    let why = refusal(&world);
    assert!(why.contains("stepover 5.000 mm") && why.contains("at most 4.000 mm"), "{why}");
    let (world, _h) = job(bull(), face(Some(4.0)));
    assert!(GenerateOperation::new(&world, "F").is_ok(), "the flats meet");
}
