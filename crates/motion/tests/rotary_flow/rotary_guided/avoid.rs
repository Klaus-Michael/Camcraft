//! "Do not touch" on Rotary Guided (#7407, slice 1). A protected patch on
//! the plain cylinder stops each pass that would come within the
//! clearance of it. The pass goes on after the patch over a Lift link.
//! Every ball centre the program reaches keeps the ball radius plus the
//! clearance from the patch, by the plain point-to-facet distance and
//! never the kernel's own read. The full-tool swept check finds nothing.
//! The notes name the patch. An empty list, or an item that no pass
//! comes near, leaves the program as it was, move for move.
//!
//! Provenance: our own synthetic cylinder and patch; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::stock_sim::dist_seg_tri;
use camcraft_motion::verify::{AVOID_VERIFY_TOL, AvoidItem, AvoidSpec, Cutter};

use camcraft_motion::multiaxis::{AxisControl, rotary_guided_avoiding};

use super::parts::{TAU, ball, center_of, curve, cylinder, params, says, stated_axis};

const CLEAR: f64 = 0.5;

/// The cylinder's own facets over stations 16..24 and azimuths
/// 0..`sector` (radians): a patch on the surface the passes ride.
pub(super) fn patch(sector: f64) -> Vec<Triangle> {
    cylinder()
        .into_iter()
        .filter(|t| {
            let g = Point3::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0, (t.a.z + t.b.z + t.c.z) / 3.0);
            let az = g.y.atan2(g.x).rem_euclid(TAU);
            g.z > 16.0 && g.z < 24.0 && g.x.hypot(g.y) > 9.0 && az < sector
        })
        .collect()
}

fn spec(items: Vec<(&str, Vec<Triangle>)>) -> AvoidSpec {
    spec_at(items, CLEAR)
}

pub(super) fn spec_at(items: Vec<(&str, Vec<Triangle>)>, clearance: f64) -> AvoidSpec {
    AvoidSpec {
        items: items.into_iter().map(|(l, tris)| AvoidItem { label: l.into(), tris, edges: Vec::new() }).collect(),
        cutter: Cutter::of(&ball(6.0)),
        clearance,
    }
}

pub(super) fn guide() -> Vec<Point3> {
    curve(10.0, |_| 0.0, 0.0, 40.0, 40)
}

fn run(avoid: Option<&AvoidSpec>) -> Toolpath {
    plan(avoid).expect("the program")
}

fn plan(avoid: Option<&AvoidSpec>) -> Result<Toolpath, camcraft_motion::machining2d::GenError> {
    plan_at(avoid, 16.0)
}

/// The program with its clearance (and so its Lift) cylinder at ball-centre
/// radius `hop`.
fn plan_at(avoid: Option<&AvoidSpec>, hop: f64) -> Result<Toolpath, camcraft_motion::machining2d::GenError> {
    let tool = ball(6.0);
    let mut p = params(&tool, Some(2.0));
    p.clearance = hop;
    rotary_guided_avoiding(&[guide()], (&cylinder(), &stated_axis()), &p, (&AxisControl::default(), avoid))
}

/// Every ball centre along the program: each move's end, and ten
/// points on the straight chord from the centre before.
pub(super) fn centres(path: &Toolpath) -> Vec<Point3> {
    let mut out = Vec::new();
    let mut prev: Option<Point3> = None;
    for m in &path.moves {
        let Some(c) = center_of(m, 3.0) else { continue };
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

pub(super) fn nearest(c: Point3, tris: &[Triangle]) -> f64 {
    tris.iter().map(|t| dist_seg_tri(c, c, t)).fold(f64::INFINITY, f64::min)
}

#[test]
fn an_empty_list_or_an_item_no_pass_comes_near_leaves_the_program_as_it_was() {
    let plain = run(None);
    let empty = spec(Vec::new());
    let same = run(Some(&empty));
    assert_eq!(same.moves, plain.moves, "an empty list is no keep-out");
    assert_eq!(same.notes, plain.notes);
    let far = spec(vec![("far", vec![Triangle::new(Point3::new(0.0, 0.0, 500.0), Point3::new(1.0, 0.0, 500.0), Point3::new(0.0, 1.0, 500.0))])]);
    let kept = run(Some(&far));
    assert_eq!(kept.moves, plain.moves, "an item no pass comes near cuts nothing away");
    assert!(says(&kept, "no pass comes within the 0.500 mm clearance of 'Do not touch' far"), "{:?}", kept.notes);
}

#[test]
fn each_pass_stops_short_of_the_patch_and_goes_on_after_it() {
    let sector = TAU * 4.0 / 64.0;
    let tris = patch(sector);
    assert!(!tris.is_empty(), "the patch has facets");
    let plain = run(None);
    // The test means something: the plain program rides over the patch.
    assert!(centres(&plain).iter().any(|c| nearest(*c, &tris) < 3.0 + CLEAR), "the plain passes touch the patch");
    let sp = spec(vec![("patch", tris.clone())]);
    let path = run(Some(&sp));
    for c in centres(&path) {
        let d = nearest(c, &tris);
        assert!(d >= 3.0 + CLEAR, "a ball centre at {c:?} stands {d:.4} mm from the patch, inside 3 + {CLEAR}");
    }
    let hits = sp.hits_named(&path, AVOID_VERIFY_TOL).expect("the swept check runs");
    assert!(hits.is_empty(), "the full tool keeps the clearance: {hits:?}");
    // The passes over the patch's azimuths cut on both sides of it.
    let over = |c: &Point3| {
        let az = c.y.atan2(c.x).rem_euclid(TAU);
        az > 0.2 * sector && az < 0.8 * sector
    };
    let cut: Vec<Point3> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .filter_map(|m| center_of(m, 3.0))
        .filter(over)
        .collect();
    assert!(cut.iter().any(|c| c.z < 14.0), "the pass cuts before the patch");
    assert!(cut.iter().any(|c| c.z > 26.0), "and goes on after it");
    assert!(!cut.iter().any(|c| c.z > 17.0 && c.z < 23.0), "nothing is cut over the patch");
    assert!(says(&path, "stop before 'Do not touch' patch (clearance 0.500 mm) and go on after it"), "{:?}", path.notes);
    assert!(path.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count() > plain.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count(), "each stop takes a Lift link");
}

#[test]
fn a_keep_out_over_the_whole_part_is_refused_by_name() {
    let all: Vec<Triangle> = cylinder();
    let sp = spec(vec![("everything", all)]);
    let why = match plan(Some(&sp)) {
        Ok(path) => panic!("planned {} moves inside the keep-out", path.moves.len()),
        Err(e) => e.to_string(),
    };
    assert!(why.contains("every pass comes within the 0.500 mm clearance of 'Do not touch' everything"), "{why}");
}

/// #7407 pre-review S1: the Lift link is read against the keep-out too.
/// At a 3 mm clearance the hop cylinder (ball centre at radius 16, the
/// tip 6 mm over the patch) stands inside the clearance: the program is
/// refused in the kernel by name, with the remedy, never handed on to the
/// full-tool proof as a bare move number. Raised to 20 it plans, clear.
#[test]
fn a_lift_link_inside_the_clearance_is_refused_by_name_with_the_remedy() {
    let sp = spec_at(vec![("patch", patch(TAU * 4.0 / 64.0))], 3.0);
    let why = match plan_at(Some(&sp), 16.0) {
        Ok(path) => panic!("planned {} moves with the Lift inside the clearance", path.moves.len()),
        Err(e) => e.to_string(),
    };
    assert!(why.contains("a link between passes comes within the 3.000 mm clearance of 'Do not touch' patch"), "{why}");
    assert!(why.contains("raise the retract"), "the refusal says the remedy: {why}");
    let path = plan_at(Some(&sp), 20.0).expect("a higher hop clears the patch");
    let hits = sp.hits_named(&path, AVOID_VERIFY_TOL).expect("the swept check runs");
    assert!(hits.is_empty(), "the full tool keeps the clearance: {hits:?}");
    assert!(says(&path, "stop before 'Do not touch' patch (clearance 3.000 mm)"), "{:?}", path.notes);
}

/// A small plate at radius `rho` over stations 18..22 and azimuths
/// -0.1..0.1 rad: off the cylinder, up the radial of the passes there.
pub(super) fn plate(rho: f64) -> Vec<Triangle> {
    let at = |th: f64, z: f64| Point3::new(rho * th.cos(), rho * th.sin(), z);
    vec![
        Triangle::new(at(-0.1, 18.0), at(0.1, 18.0), at(0.1, 22.0)),
        Triangle::new(at(-0.1, 18.0), at(0.1, 22.0), at(-0.1, 22.0)),
    ]
}

/// #7407 pre-review S3: an item up the tool, above the ball centre, that
/// the ball never comes near: only the trim's flute capsule (a plate 4 mm
/// over the ball centres) or shank capsule (a plate 37 mm over them, past
/// the 27 mm of flute over the ball centre) sees it. The plain program
/// runs the tool through it; the kept one stops short of it and the full
/// tool keeps the clearance.
#[test]
fn an_item_up_the_flutes_or_the_shank_stops_the_pass() {
    for (name, rho, hop) in [("flute plate", 17.0, 30.0), ("shank plate", 50.0, 56.0)] {
        let tris = plate(rho);
        let sp = spec(vec![(name, tris.clone())]);
        let plain = plan_at(None, hop).expect("the plain program");
        assert!(
            centres(&plain).iter().all(|c| nearest(*c, &tris) >= 3.0 + CLEAR + 0.25),
            "{name}: the ball alone never comes within the clearance"
        );
        assert!(!sp.hits_named(&plain, AVOID_VERIFY_TOL).expect("swept").is_empty(), "{name}: the plain tool runs through it");
        let path = plan_at(Some(&sp), hop).expect("the kept program");
        let hits = sp.hits_named(&path, AVOID_VERIFY_TOL).expect("the swept check runs");
        assert!(hits.is_empty(), "{name}: the full tool keeps the clearance: {hits:?}");
        assert!(says(&path, &format!("stop before 'Do not touch' {name}")), "{name}: {:?}", path.notes);
        let near = |c: &Point3| c.y.atan2(c.x).abs() < 0.05;
        let cut: Vec<Point3> =
            path.moves.iter().filter(|m| m.kind == MoveKind::Feed).filter_map(|m| center_of(m, 3.0)).filter(near).collect();
        assert!(cut.iter().any(|c| c.z < 14.0) && cut.iter().any(|c| c.z > 26.0), "{name}: the pass goes on both sides");
    }
}
