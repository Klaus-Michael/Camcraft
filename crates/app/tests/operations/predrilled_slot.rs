//! #1449 (third slice): a Slot with pre-drilled entry plunges down the
//! hole a Drill operation ahead of it in the same setup made - only where
//! the stock the program ahead leaves PROVES the hole open under the
//! tool's disc plus clearance, and only when the hole lies inside the
//! slot's cutter-centre band. No drill, a hole outside the band or a
//! round-floor slot keeps the asked entry, said by name. The flag is an
//! ordinary parameter edit (undoable) and an MCP field on the Slot.
//!
//! Gate map (#1449): covers app::operation (predrilled_entry, the Slot
//! arm of generate, job's drills ahead, sane's pocket-and-slot refusal),
//! app::mcp (add/edit).
//! Provenance: our own fixtures; no vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::mcp::Server;
use camcraft_app::model;
use camcraft_app::operation::{Height, KindInfo, OpParams, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{ToolKind, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use serde_json::{Value, json};

const TOP: f64 = 20.0;
/// The floor of the part's 20 x 20 pocket the slot runs in.
const FLOOR: f64 = 12.0;
/// The relief under the pocket's centre, so a drill tip below the floor
/// cuts only air of the part.
const RELIEF_FLOOR: f64 = 2.0;

fn flip(t: &Triangle) -> Triangle {
    Triangle::new(t.a, t.c, t.b)
}

/// The flat ring at `z` between the squares of half widths `o` and `i`.
fn ring(o: f64, i: f64, z: f64, f: &mut Vec<Triangle>) {
    let sq = |h: f64| [(-h, -h), (h, -h), (h, h), (-h, h)];
    let (o, i) = (sq(o), sq(i));
    let p = |(x, y): (f64, f64)| Point3::new(x, y, z);
    for k in 0..4 {
        let n = (k + 1) % 4;
        f.push(Triangle::new(p(o[k]), p(o[n]), p(i[n])));
        f.push(Triangle::new(p(o[k]), p(i[n]), p(i[k])));
    }
}

/// A 40 x 40 x [-10, 20] block with a closed pocket and its relief.
fn block() -> Mesh {
    let mut f = Vec::new();
    let outer = cube(Point3::new(-20.0, -20.0, -10.0), Point3::new(20.0, 20.0, TOP));
    f.extend(outer.facets[4..12].iter().cloned());
    f.extend(outer.facets[0..2].iter().cloned());
    let walls = |lo: f64, hi: f64, half: f64, f: &mut Vec<Triangle>| {
        let c = cube(Point3::new(-half, -half, lo), Point3::new(half, half, hi));
        f.extend(c.facets[4..12].iter().map(flip));
    };
    let relief = 3.1;
    ring(20.0, 10.0, TOP, &mut f);
    walls(FLOOR, TOP, 10.0, &mut f);
    ring(10.0, relief, FLOOR, &mut f);
    walls(RELIEF_FLOOR, FLOOR, relief, &mut f);
    let c = cube(Point3::new(-relief, -relief, RELIEF_FLOOR), Point3::new(relief, relief, RELIEF_FLOOR + 1.0));
    f.extend(c.facets[0..2].iter().map(flip));
    Mesh::from_facets(f)
}

fn world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", block()));
    let at = Location { pos: Point3::new(0.0, 0.0, -10.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 30.0 }, at).expect("stock"));
    for name in ["DR-0600", "EM-0400-2FL"] {
        let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
    }
    (world, h)
}

/// One Ø6 hole at the pocket's centre, tip at Z 5 (full Ø6 by Z 6.8).
fn drill() -> OpParams {
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: TOP, floor_z: 5.0, through: false, stepped: false };
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 15.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    }
}

fn kind_of(variant: &str) -> usize {
    (0..KindInfo::ALL.len())
        .find(|&i| format!("{:?}", seed_params(i).kind()) == variant)
        .unwrap_or_else(|| panic!("no kind {variant}"))
}

/// A 10 mm slot (-5, 0) -> (5, 0) in the pocket, Z 20 to the floor in
/// 4 mm steps, entered by a helix; Ø4 tool, so the band is ±3 mm.
fn slot(predrilled: bool, floor_radius: f64) -> OpParams {
    let mut p = seed_params(kind_of("Slot"));
    if let OpParams::Slot { a, b, width, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, helix_radius, links, floor_radius: fr, .. } = &mut p {
        (*a, *b, *width, *stock_to_leave) = (Point2::new(-5.0, 0.0), Point2::new(5.0, 0.0), 10.0, 0.0);
        (*clearance_z, *retract_z) = (Height::fixed(TOP + 15.0), Some(Height::fixed(TOP + 2.0)));
        (*top_z, *bottom_z, *stepdown, *stepover) = (Height::fixed(TOP), Height::fixed(FLOOR), 4.0, 1.6);
        (*entry, *helix_radius, *fr) = (Entry3D::Helix, 1.0, floor_radius);
        links.approach.predrilled = predrilled;
    }
    p
}

fn create(world: &World, h: &mut History, name: &str, tool: &str, p: OpParams) {
    h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Entity("block".into()), p).expect("create"));
}

fn generate(world: &World, h: &mut History, name: &str) -> Toolpath {
    let (path, warnings) = generate_warned(world, h, name);
    assert!(warnings.is_empty(), "{name}: verify silent: {warnings:?}");
    path
}

/// The path and Verify's warnings, for a case that must warn.
fn generate_warned(world: &World, h: &mut History, name: &str) -> (Toolpath, Vec<Warning>) {
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let e = model::find_by_name(world, name).expect("op");
    let tp = model::toolpath_of(world, &e).unwrap_or_else(|| panic!("{name} generated no path"));
    (tp.path.clone(), tp.warnings.clone())
}

/// The job: the drill (when asked) then the slot; the slot's path.
fn job(with_drill: bool, p: OpParams) -> Toolpath {
    let (world, mut h) = world();
    if with_drill {
        create(&world, &mut h, "D1", "DR-0600", drill());
        generate(&world, &mut h, "D1");
    }
    create(&world, &mut h, "S1", "EM-0400-2FL", p);
    generate(&world, &mut h, "S1")
}

/// The first descent onto `z`: a straight feed down at the centre?
fn plunged_at_centre(t: &Toolpath, z: f64) -> bool {
    t.moves
        .iter()
        .find(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9 && (m.to.z - z).abs() < 1e-9)
        .is_some_and(|m| m.arc.is_none() && [m.from.x, m.from.y, m.to.x, m.to.y].iter().all(|v| v.abs() < 1e-9))
}

fn helix_moves(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.arc.is_some() && m.to.z < m.from.z - 1e-9).count()
}

fn noted(t: &Toolpath, s: &str) -> bool {
    t.notes.iter().any(|n| n.contains(s))
}

#[test]
fn a_slot_plunges_down_the_drilled_hole_to_full_depth() {
    let t = job(true, slot(true, 0.0));
    assert!([16.0, FLOOR].iter().all(|&z| plunged_at_centre(&t, z)), "{:?}", t.notes);
    assert_eq!(helix_moves(&t), 0, "no helix where the hole serves: {:?}", t.notes);
    assert!(noted(&t, "down the pre-drilled hole at (0.000, 0.000)"), "{:?}", t.notes);
}

#[test]
fn without_the_drill_the_slot_keeps_its_helix_and_says_why() {
    let t = job(false, slot(true, 0.0));
    assert!(!plunged_at_centre(&t, 16.0));
    assert!(helix_moves(&t) > 0);
    assert!(noted(&t, "no drilling operation ahead of this operation"), "{:?}", t.notes);
}

#[test]
fn with_the_flag_off_the_slot_never_reads_the_drill() {
    let t = job(true, slot(false, 0.0));
    assert!(!plunged_at_centre(&t, 16.0));
    assert!(!noted(&t, "pre-drilled"), "{:?}", t.notes);
}

#[test]
fn a_round_floor_slot_keeps_its_entry_and_says_so() {
    let (world, mut h) = world();
    let mut ball = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    ball.kind = ToolKind::BallNose;
    h.execute(&world, AddTool::new(&world, "BALL-4", ball).expect("tool"));
    create(&world, &mut h, "D1", "DR-0600", drill());
    generate(&world, &mut h, "D1");
    let mut p = slot(true, 2.0);
    if let OpParams::Slot { width, .. } = &mut p {
        *width = 4.0;
    }
    create(&world, &mut h, "S1", "BALL-4", p);
    let (t, warnings) = generate_warned(&world, &mut h, "S1");
    assert!(noted(&t, "pre-drilled entry is not read on a round-floor slot yet"), "{:?}", t.notes);
    assert!(!plunged_at_centre(&t, 16.0), "{:?}", t.notes);
    // #5784: a slot as wide as the ball has no room for the asked helix;
    // its axial dives into the stock are warned of by name, not silent.
    assert!(
        matches!(warnings.as_slice(), [Warning::StandInDive { dives, .. }] if *dives >= 1),
        "S1: one stand-in dive warning: {warnings:?}"
    );
}

#[test]
fn the_slot_flag_is_an_undoable_edit_and_other_kinds_still_refuse_it() {
    let (world, mut h) = world();
    create(&world, &mut h, "S1", "EM-0400-2FL", slot(false, 0.0));
    let read = |w: &World| {
        let e = model::find_by_name(w, "S1").expect("op");
        model::operation_of(w, &e).and_then(|o| o.params.links().map(|l| l.approach.predrilled))
    };
    h.execute(&world, EditOperationParams::new(&world, "S1", slot(true, 0.0)).expect("edit"));
    assert_eq!(read(&world), Some(true));
    h.undo(&world);
    assert_eq!(read(&world), Some(false));
    h.redo(&world);
    assert_eq!(read(&world), Some(true));
    // The 2D Adaptive reads the flag too since the fourth slice; a Contour still refuses it.
    let mut off = seed_params(kind_of("Contour"));
    if let Some(l) = off.links_mut() {
        l.approach.predrilled = true;
    }
    let err = CreateOperation::new(&world, "C1", "EM-0400-2FL", SrcRef::Entity("block".into()), off)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("pre-drilled entry is read by the 2D Pocket") && err.contains("the Slot only"), "{err}");
}

#[test]
fn mcp_sets_and_undoes_the_slot_flag() {
    let mut s = Server::new();
    let mut id = 0;
    let mut call = |name: &str, args: Value| -> (bool, Value) {
        id += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = s.handle(&msg).expect("a reply");
        let r = &reply["result"];
        let err = r["isError"] == json!(true);
        (err, if err { r["content"][0]["text"].clone() } else { r["structuredContent"].clone() })
    };
    let model = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/Milling-test.step");
    for (name, args) in [
        ("import_model", json!({ "path": model.to_string_lossy(), "name": "part" })),
        ("set_stock", json!({ "from_model": "part" })),
        ("add_tool", json!({ "catalog": "EM-0400-2FL" })),
        ("add_operation", json!({ "kind": "slot", "tool": "EM-0400-2FL", "source": "part", "name": "S" })),
    ] {
        let (err, body) = call(name, args);
        assert!(!err, "{name}: {body}");
    }
    let (err, body) = call("edit_operation", json!({ "name": "S", "params": { "links": { "approach": { "predrilled": true } } } }));
    assert!(!err, "{body}");
    assert_eq!(body["params"].pointer("/slot/links/approach/predrilled"), Some(&json!(true)), "{body}");
    let (err, body) = call("undo", json!({}));
    assert!(!err, "{body}");
    let (_, job) = call("get_job", json!({}));
    assert!(!job.to_string().contains("predrilled"), "undone: {job}");
}
