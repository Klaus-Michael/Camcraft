//! The 3D Finish and a face selection (#4734): the picked faces limit
//! where the path cuts - the tool centre keeps within a tool radius of
//! their footprint - and a pick that cannot limit the path (a wall the
//! tool axis sees edge-on) is named in a note, never silently read as
//! the whole model. The fixture is a 40 x 30 x 20 block with a slot
//! 6 mm wide and 5 mm deep along Y (floor at z 15, x -3..3).
//! Gate map: covers app::operation (finish_picks, generate: the 3D
//! Finish arm, finish_clip).
//! Provenance: this suite's original fixture; the law is the Prime
//! Directive's "correct, or visibly refused".

use super::*;
use camcraft_app::geometry::{Mesh, Triangle};

// #8063: an include that limits nothing leaves the path of a 3D Finish alone.
#[path = "finish3d_include.rs"]
mod finish3d_include;

/// The catalog ball, 3 mm across.
const BALL: &str = "BN-0300";
const BALL_R: f64 = 1.5;
/// The slot: x -HALF..HALF, the block's whole length in Y, floor at FLOOR.
const HALF: f64 = 3.0;
const FLOOR: f64 = 15.0;
const TOP: f64 = 20.0;
const LEN: f64 = 15.0;

/// The slotted block: the XZ profile swept along Y, every wall and cap
/// split at the profile's own stations so the mesh is one closed solid.
fn slotted_block() -> Mesh {
    // The profile, counter-clockwise seen from -Y (x right, z up).
    let prof: [(f64, f64); 12] = [
        (-20.0, 0.0), (-HALF, 0.0), (HALF, 0.0), (20.0, 0.0), (20.0, FLOOR), (20.0, TOP),
        (HALF, TOP), (HALF, FLOOR), (-HALF, FLOOR), (-HALF, TOP), (-20.0, TOP), (-20.0, FLOOR),
    ];
    let at = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    for i in 0..prof.len() {
        let (p, q) = (prof[i], prof[(i + 1) % prof.len()]);
        quad(at(p, -LEN), at(p, LEN), at(q, LEN), at(q, -LEN));
    }
    let rects = [(-20.0, 0.0, -HALF, FLOOR), (-HALF, 0.0, HALF, FLOOR), (HALF, 0.0, 20.0, FLOOR), (-20.0, FLOOR, -HALF, TOP), (HALF, FLOOR, 20.0, TOP)];
    for (x0, z0, x1, z1) in rects {
        quad(at((x0, z0), -LEN), at((x1, z0), -LEN), at((x1, z1), -LEN), at((x0, z1), -LEN));
        quad(at((x0, z1), LEN), at((x1, z1), LEN), at((x1, z0), LEN), at((x0, z0), LEN));
    }
    Mesh::from_facets(f)
}

fn slot_world() -> World {
    let world = world_with(Some(ImportModel::from_mesh("part", slotted_block())), 0.0, TOP);
    let ball = catalog().into_iter().find(|(n, _)| *n == BALL).map(|(_, t)| t).expect("catalog ball");
    History::default().execute(&world, AddTool::new(&world, BALL, ball).expect("tool"));
    world
}

/// The face of the part whose facets all satisfy `on`.
fn face_where(world: &World, on: impl Fn(&Point3) -> bool) -> GeoSel {
    let e = model::find_by_name(world, "part").expect("part");
    let fs = model::features_of(world, &e).expect("features");
    let tris = model::facets_of(world, &e).expect("facets");
    let face = fs
        .faces
        .iter()
        .find(|face| {
            !face.facets.is_empty()
                && face.facets.iter().all(|&i| {
                    let t = tris[i as usize];
                    [t.a, t.b, t.c].iter().all(&on)
                })
        })
        .expect("the face is in the model");
    GeoSel { entity: "part".into(), feature: FeatureSel::Face(face.id) }
}

fn floor(world: &World) -> GeoSel {
    face_where(world, |p| (p.z - FLOOR).abs() < 1e-9)
}

/// The slot wall at x = `x`.
fn wall(world: &World, x: f64) -> GeoSel {
    face_where(world, |p| (p.x - x).abs() < 1e-9 && p.z >= FLOOR - 1e-9)
}

/// A Parallel 3D Finish along Y over `src`, down to the slot's floor.
fn finish(src: SrcRef) -> Operation {
    let params = OpParams::Finish3D {
        pattern: camcraft_app::finishing3d::FinishPattern::Parallel,
        direction_angle: 90.0,
        stepover: Some(0.5),
        tolerance: 0.05,
        // #4627: Auto - the quarter-of-cusp chord every pre-field file fit.
        chord_tolerance: None, stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(TOP + 1.0),
        bottom_z: Height::fixed(FLOOR),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        fill_openings: None,
        gap_link: camcraft_app::finishing3d::GapLink::Jump,
        waterlines: true,
        stepdown: None,
        pass_start: Default::default(),
        holder_tilt: None,
        picks: Default::default(),
        boundary_pass: false,
        boundary_feed: None,
    };
    let mut o = op(src, params, AreaControls::default());
    o.tool = BALL.into();
    o
}

/// How far `p` stands outside the slot's footprint, in XY.
fn off_slot(p: &Point3) -> f64 {
    (p.x.abs() - HALF).max(p.y.abs() - LEN).max(0.0)
}

#[test]
fn finish3d_keeps_its_cut_within_a_tool_radius_of_the_picked_faces() {
    let world = slot_world();
    // The whole model: the path covers the block from side to side.
    let (whole, _) = run(&world, &finish(SrcRef::Entity("part".into()))).expect("the whole block");
    assert!(feeds(&whole).iter().any(|p| p.x.abs() > 15.0), "the whole model is cut out to its sides");

    // The slot's three faces picked: every feed point keeps to them.
    let picks = vec![floor(&world), wall(&world, -HALF), wall(&world, HALF)];
    let (path, _) = run(&world, &finish(SrcRef::Selection(picks))).expect("the picked slot generates");
    let pts = feeds(&path);
    assert!(!pts.is_empty(), "the slot is cut");
    let worst = pts.iter().map(off_slot).fold(0.0, f64::max);
    assert!(worst <= BALL_R + EPS, "a feed point stands {worst:.3} mm off the picked faces, past the tool radius {BALL_R}");
    assert!(pts.iter().any(|p| (p.z - FLOOR).abs() < 0.05 && p.x.abs() < 1.0), "the ball reaches the picked floor");
    assert!(pts.iter().any(|p| p.y < -LEN + 1.0) && pts.iter().any(|p| p.y > LEN - 1.0), "the slot is cut from end to end");
    // Every plunge lands over the picks too: nothing re-enters off them.
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Plunge) {
        assert!(off_slot(&m.to) <= BALL_R + EPS, "a plunge at ({:.3}, {:.3}) is off the picked faces", m.to.x, m.to.y);
    }
    assert!(!path.notes.iter().any(|n| n.contains("cannot limit")), "a usable pick leaves no note: {:?}", path.notes);
}

#[test]
fn finish3d_names_a_pick_that_cannot_limit_the_path() {
    let world = slot_world();
    // One wall alone: the tool axis sees it edge-on, so it bounds no area.
    let (path, _) = run(&world, &finish(SrcRef::Selection(vec![wall(&world, HALF)]))).expect("the wall pick generates");
    let note = path.notes.iter().find(|n| n.contains("cannot limit the path")).unwrap_or_else(|| panic!("the pick is named: {:?}", path.notes));
    assert!(note.starts_with("3D Finish machines the whole model"), "{note}");
    assert!(feeds(&path).iter().any(|p| p.x.abs() > 15.0), "the note tells the truth: the whole model is cut");

    // The floor with that wall: the floor limits the path, and no note lies.
    let (path, _) = run(&world, &finish(SrcRef::Selection(vec![floor(&world), wall(&world, HALF)]))).expect("floor and wall");
    assert!(!path.notes.iter().any(|n| n.contains("cannot limit")), "{:?}", path.notes);
    let worst = feeds(&path).iter().map(off_slot).fold(0.0, f64::max);
    assert!(worst <= BALL_R + EPS, "a feed point stands {worst:.3} mm off the picked floor");
}

// #8105: the clip of an area keeps the arcs of the rings on their circles.
#[path = "finish3d_clip_arcs.rs"]
mod finish3d_clip_arcs;
