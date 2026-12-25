//! #7407 (slice 1): "Do not touch" on Rotary Guided and Rotary Parallel,
//! through the operation layer, on the rotary suite's laid bar
//! (`common::rotary_bar`: wall r6 over x -16..-2, a shoulder cone to
//! x 2, the neck r5 to x 16). Before #7407 both kinds refused the
//! protected picks by name. Now:
//!
//! - the command takes them, and the project file keeps them;
//! - no ball centre of the program comes within the ball radius plus
//!   the clearance of a protected face, by the plain point-to-facet
//!   distance; the live post gate finds no problem;
//! - a pass that crosses a protected face stops before it and goes on
//!   after it, and the notes name the face;
//! - the axis and the guides still read the whole model.
//!
//! Provenance: our own fixtures over our own commands; no vendor
//! material.

use std::sync::Arc;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{EditOperationParams, GenerateOperation, History, SetOperationDoNotTouch};
use camcraft_app::geometry::{Point3, Triangle, feature::Features};
use camcraft_app::operation::{DoNotTouch, FeatureSel, GeoSel, Height, OpParams, RadialHeight};
use camcraft_app::stock_sim::dist_seg_tri;
use camcraft_app::world::new_world;
use camcraft_app::{model, operation, project};
use flecs_ecs::prelude::World;

use crate::common::rotary_bar::{Kind, R, world_for};

const CLEAR: f64 = 0.5;
/// The low radial retract of the Parallel relink pin, mm.
const RETRACT_R: f64 = 7.0;

fn features(world: &World) -> Arc<Features> {
    let e = model::find_by_name(world, "bar").expect("bar");
    model::features_of(world, &e).expect("features")
}

/// Each face of the bar whose facets all pass `keep`, with its facets.
fn faces(world: &World, keep: impl Fn(&Triangle) -> bool) -> Vec<(GeoSel, Vec<Triangle>)> {
    let e = model::find_by_name(world, "bar").expect("bar");
    let tris = model::facets_of(world, &e).expect("facets");
    features(world)
        .faces
        .iter()
        .filter_map(|f| {
            let ts: Vec<Triangle> = f.facets.iter().map(|&i| tris[i as usize]).collect();
            (!ts.is_empty() && ts.iter().all(&keep))
                .then(|| (GeoSel { entity: "bar".into(), feature: FeatureSel::Face(f.id) }, ts))
        })
        .collect()
}

/// The neck's end cap at x 16.
fn end_cap(world: &World) -> Vec<(GeoSel, Vec<Triangle>)> {
    let cap = faces(world, |t| [t.a, t.b, t.c].iter().all(|p| (p.x - 16.0).abs() < 1e-6));
    assert_eq!(cap.len(), 1, "one end cap");
    cap
}

/// The shoulder cone's faces (x -2..2) on the +y side: a pass over them
/// cuts the wall before and the neck after.
fn shoulder(world: &World) -> Vec<(GeoSel, Vec<Triangle>)> {
    let s = faces(world, |t| [t.a, t.b, t.c].iter().all(|p| p.x >= -2.0 - 1e-6 && p.x <= 2.0 + 1e-6 && p.y > 1.0));
    assert!(!s.is_empty(), "the shoulder has faces on +y");
    s
}

fn protect(world: &World, picks: &[(GeoSel, Vec<Triangle>)]) {
    protect_at(world, picks, CLEAR);
}

fn protect_at(world: &World, picks: &[(GeoSel, Vec<Triangle>)], clearance: f64) {
    let dnt = DoNotTouch { clearance, picks: picks.iter().map(|(g, _)| g.clone()).collect() };
    let mut h = History::default();
    h.execute(world, SetOperationDoNotTouch::new(world, "OP", dnt).expect("the rotary kind takes 'Do not touch'"));
}

/// The generation's refusal, in its own words.
fn refusal(world: &World) -> String {
    let e = model::find_by_name(world, "OP").expect("op");
    let op = model::operation_of(world, &e).expect("operation");
    match operation::generate(world, &op, "OP") {
        Ok((path, warns)) => panic!("generated {} moves ({} warning(s)), not refused", path.moves.len(), warns.len()),
        Err(e) => e.to_string(),
    }
}

fn generate(world: &World) -> Toolpath {
    let e = model::find_by_name(world, "OP").expect("op");
    let op = model::operation_of(world, &e).expect("operation");
    let (path, warns) = operation::generate(world, &op, "OP").unwrap_or_else(|e| panic!("generates: {e}"));
    let blocking: Vec<_> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "verify is silent: {blocking:?}");
    path
}

/// Every ball centre along the program: each posed move's end, and ten
/// points on the straight chord from the centre before.
fn centres(path: &Toolpath) -> Vec<Point3> {
    let mut out = Vec::new();
    let mut prev: Option<Point3> = None;
    for m in &path.moves {
        let Some(a) = m.axis else { continue };
        let c = Point3::new(m.to.x + a[0] * R, m.to.y + a[1] * R, m.to.z + a[2] * R);
        if let Some(p) = prev {
            for i in 1..10 {
                let t = f64::from(i) / 10.0;
                out.push(Point3::new(p.x + (c.x - p.x) * t, p.y + (c.y - p.y) * t, p.z + (c.z - p.z) * t));
            }
        }
        out.push(c);
        prev = Some(c);
    }
    out
}

fn nearest(c: Point3, picks: &[(GeoSel, Vec<Triangle>)]) -> f64 {
    picks.iter().flat_map(|(_, ts)| ts).map(|t| dist_seg_tri(c, c, t)).fold(f64::INFINITY, f64::min)
}

/// The program keeps the clearance from `picks`; the plain one did not.
fn assert_clear(plain: &Toolpath, path: &Toolpath, picks: &[(GeoSel, Vec<Triangle>)]) {
    assert!(centres(plain).iter().any(|c| nearest(*c, picks) < R + CLEAR), "the plain program comes near the picks");
    for c in centres(path) {
        let d = nearest(c, picks);
        assert!(d >= R + CLEAR - 1e-6, "a ball centre at {c:?} stands {d:.4} mm from a protected face");
    }
    assert!(
        path.notes.iter().any(|n| n.contains("stop before 'Do not touch'") && n.contains("go on after it")),
        "the notes name the stops: {:?}",
        path.notes
    );
}

fn feeds(path: &Toolpath) -> usize {
    path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count()
}

#[test]
fn both_rotary_finishes_stop_short_of_a_protected_end_cap() {
    for kind in [Kind::Guided, Kind::Parallel] {
        let world = world_for(kind);
        let plain = generate(&world);
        let cap = end_cap(&world);
        protect(&world, &cap);
        let path = generate(&world);
        assert_clear(&plain, &path, &cap);
        assert!(feeds(&path) > 0, "{kind:?}: the rest of the bar is still cut");
        // The live post gate reads the cached program against the same items.
        let mut h = History::default();
        h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
        let problems = operation::avoid::live_avoid_problems(&world);
        assert!(problems.is_empty(), "{kind:?}: the post gate finds nothing: {problems:?}");
    }
}

#[test]
fn a_pass_over_a_protected_shoulder_stops_before_it_and_goes_on_after_it() {
    for kind in [Kind::Guided, Kind::Parallel] {
        let world = world_for(kind);
        let plain = generate(&world);
        let sh = shoulder(&world);
        protect(&world, &sh);
        let path = generate(&world);
        assert_clear(&plain, &path, &sh);
        // The cut on the +y side (within some 60 degrees of it) runs on
        // both sides of the shoulder.
        let cut: Vec<Point3> = path
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed)
            // A pass along the bar may be one long move: read both ends.
            .flat_map(|m| {
                m.axis.into_iter().flat_map(move |a| [m.from, m.to].map(|p| Point3::new(p.x + a[0] * R, p.y + a[1] * R, p.z + a[2] * R)))
            })
            .filter(|c| c.y > 0.5 * c.z.abs() + 2.0)
            .collect();
        assert!(cut.iter().any(|c| c.x < -6.0), "{kind:?}: the wall before the shoulder is cut");
        assert!(cut.iter().any(|c| c.x > 6.0), "{kind:?}: the neck after it is cut");
    }
}

#[test]
fn the_project_file_keeps_the_rotary_protected_picks() {
    let world = world_for(Kind::Guided);
    let dir = std::env::temp_dir().join(format!("camcraft-7407-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let plain_file = dir.join("plain.camproj");
    project::save(&world, &plain_file).expect("save");
    let text = std::fs::read_to_string(&plain_file).expect("read");
    assert!(!text.contains("do_not_touch"), "an empty list writes nothing");
    let cap = end_cap(&world);
    protect(&world, &cap);
    let file = dir.join("guarded.camproj");
    project::save(&world, &file).expect("save");
    let w = new_world();
    project::load(&w, &file).expect("a rotary op with 'Do not touch' loads");
    let e = model::find_by_name(&w, "OP").expect("op");
    let op = model::operation_of(&w, &e).expect("operation");
    assert_eq!(op.area.do_not_touch.picks, vec![cap[0].0.clone()]);
    assert_eq!(op.area.do_not_touch.clearance, CLEAR);
    let _ = std::fs::remove_dir_all(&dir);
}


/// #7407 pre-review S1: a Lift link is read against the keep-out in the
/// kernel. With Guided's retract cylinder at ball-centre radius 10 (1 mm
/// over the wall for the 3 mm ball), the Lift over a shoulder protected
/// at 2 mm runs within the clearance: the kernel refuses by name, with the remedy, before any
/// move number reaches the user.
#[test]
fn a_lift_over_a_protected_shoulder_inside_the_clearance_is_refused_with_the_remedy() {
    let world = world_for(Kind::Guided);
    let e = model::find_by_name(&world, "OP").expect("op");
    let mut params = model::operation_of(&world, &e).expect("operation").params.clone();
    let OpParams::RotaryGuided { retract_z, .. } = &mut params else { panic!("a Rotary Guided op") };
    *retract_z = Some(Height::fixed(10.0));
    let mut h = History::default();
    h.execute(&world, EditOperationParams::new(&world, "OP", params).expect("the low retract"));
    let sh = shoulder(&world);
    protect_at(&world, &sh, 2.0);
    let why = refusal(&world);
    assert!(why.contains("Rotary Guided: a link between passes comes within the 2.000 mm clearance of 'Do not touch' bar face"), "{why}");
    assert!(why.contains("raise the retract"), "the remedy: {why}");
}

/// #7407 pre-review S2: the generation-time full-tool proof stays on for
/// the rotary kinds when the trim is intact. At a 12 mm clearance on the
/// end cap the trim keeps every sampled centre clear, but the posed
/// flutes come a hair inside between samples: the proof refuses by name
/// (taking the rotary kinds off that proof turns this into a program).
#[test]
fn the_full_tool_proof_still_judges_a_trimmed_rotary_parallel() {
    let world = world_for(Kind::Parallel);
    let cap = end_cap(&world);
    protect_at(&world, &cap, 12.0);
    let why = refusal(&world);
    assert!(why.contains("Rotary Parallel: violates 'Do not touch' bar face"), "{why}");
}

/// #7407 pre-review S1, Rotary Parallel: every move the radial relink
/// writes over a gap is read against the keep-out in the kernel. With
/// the retract cylinder at radius 7 (`retract_r`, the tip 1 mm over the
/// wall), the relink over a shoulder protected at 2 mm runs within the
/// clearance: refused by name, with the remedy.
#[test]
fn a_relink_over_a_protected_shoulder_inside_the_clearance_is_refused_with_the_remedy() {
    // With a stock to leave the refusal names the allowance, so the
    // grown ball's radius in its words is not read as the tool's own.
    for leave in [0.0, 0.4] {
        let world = world_for(Kind::Parallel);
        let e = model::find_by_name(&world, "OP").expect("op");
        let mut params = model::operation_of(&world, &e).expect("operation").params.clone();
        let OpParams::RotaryParallel { clearance_r, retract_r, stock_to_leave, .. } = &mut params else { panic!("a Rotary Parallel op") };
        (*clearance_r, *retract_r) = (Some(RadialHeight::absolute(30.0)), Some(RadialHeight::absolute(RETRACT_R)));
        *stock_to_leave = leave;
        let mut h = History::default();
        h.execute(&world, EditOperationParams::new(&world, "OP", params).expect("the low retract"));
        let sh = shoulder(&world);
        protect_at(&world, &sh, 2.0);
        let why = refusal(&world);
        assert!(why.contains("Rotary Parallel: a link between passes comes within the 2.000 mm clearance of 'Do not touch' bar face"), "{why}");
        assert!(why.contains("raise the retract"), "the remedy: {why}");
        let named = why.contains("(Rotary Parallel planned the ball grown by the 0.400 mm stock to leave)");
        assert_eq!(named, leave > 0.0, "the allowance is named exactly when there is one: {why}");
    }
}

/// #7407 with #7409: a stock to leave and "Do not touch" together. The
/// kernel plans the ball grown by the allowance, and the spec's clearance
/// carries it: the real ball keeps the clearance plus the allowance from
/// the protected cap, the full-tool proof and the post gate pass, and the
/// cut stops at that reach - not the allowance further out.
#[test]
fn a_stock_to_leave_and_a_protected_end_cap_keep_the_clearance_plus_the_allowance() {
    const LEAVE: f64 = 0.4;
    for kind in [Kind::Guided, Kind::Parallel] {
        let world = world_for(kind);
        let e = model::find_by_name(&world, "OP").expect("op");
        let mut params = model::operation_of(&world, &e).expect("operation").params.clone();
        let (OpParams::RotaryGuided { stock_to_leave, .. } | OpParams::RotaryParallel { stock_to_leave, .. }) = &mut params else {
            panic!("a rotary ball finish")
        };
        *stock_to_leave = LEAVE;
        let mut h = History::default();
        h.execute(&world, EditOperationParams::new(&world, "OP", params).expect("the stock to leave"));
        let plain = generate(&world);
        let cap = end_cap(&world);
        protect(&world, &cap);
        let path = generate(&world);
        let reach = R + CLEAR + LEAVE;
        assert!(centres(&plain).iter().any(|c| nearest(*c, &cap) < reach), "{kind:?}: the plain program comes near the cap");
        let near = centres(&path).into_iter().map(|c| nearest(c, &cap)).fold(f64::INFINITY, f64::min);
        assert!(near >= reach - 1e-6, "{kind:?}: a ball centre stands {near:.4} mm from the cap, inside {reach}");
        assert!(near < reach + 0.3, "{kind:?}: the nearest centre stands {near:.4} mm off, the allowance counted twice");
        let says = |what: &str| path.notes.iter().any(|n| n.contains(what));
        assert!(says("stop before 'Do not touch'") && says("(clearance 0.500 mm)") && says("0.400 mm stock to leave"), "{kind:?}: {:?}", path.notes);
        h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
        let problems = operation::avoid::live_avoid_problems(&world);
        assert!(problems.is_empty(), "{kind:?}: the post gate finds nothing: {problems:?}");
    }
}
