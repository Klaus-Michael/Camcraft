//! Laws of the entry arcs of the converter (#7438, #4895 step a7): the
//! exact helix of the entry stage and its flat circle become one G2/G3
//! move for each arc, the helix at the ramp feed and the flat circle at the
//! cut feed, each within the fit tolerance 0.005 (design 4.6); a ramp or a
//! helix written as chords runs at the ramp feed; an arc that cannot be
//! shown within the tolerance, or that would be a straight move, is refused
//! by name.

use super::entry_arcs::{ArcSpec, ENTRY_FIT_TOL, move_error, polyline_fits, push};
use super::*;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use camcraft_pathkernel::entry::{ArcChoice, Area, Entry, EntryChoice, EntryKind, EntryPlanner, EntryStage, Exit, Heights, MaterialChoice, Proof};
use camcraft_pathkernel::guide::{Curve, Family};
use camcraft_pathkernel::plan::{Cut, Plan, Step};
use camcraft_pathkernel::{Bounds, MaterialSide, PlanePoint, Positive, Selection, Stage, ToolShape, Verdict, WorkPlane, region};
use std::f64::consts::PI;

/// The floor of the level is 4 under the stock top (setup Z 0): control 1
/// of the K0 revision 3 design (round pocket R25, tool D8, leave 0.2).
const DEPTH: f64 = 4.0;
const FEEDS: (f64, f64, f64) = (1000.0, 300.0, 500.0);

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn pp(x: f64, y: f64, d: f64) -> PlanePoint {
    PlanePoint::new(p(x, y), d).unwrap()
}

fn square(x0: f64, s: f64) -> Region {
    Region::new(vec![Loop::new(vec![p(x0, x0), p(x0 + s, x0), p(x0 + s, x0 + s), p(x0, x0 + s)]).unwrap()]).unwrap()
}

/// The helix entry of control 1 (D6 at 3 degrees, chords within `chord_tol`),
/// the first cut from its end and the exit.
fn control1_plan(chord_tol: f64) -> (Plan, Entry) {
    let circle: Vec<Point2> = (0..720).map(|i| f64::from(i) * PI / 360.0).map(|a| p(25.0 * a.cos(), 25.0 * a.sin())).collect();
    let bounds = Bounds::new(Some(square(-60.0, 120.0)), Region::empty(), 0.0, -10.0).unwrap();
    let sel = Selection::face(circle, vec![]).unwrap();
    let tool = ToolShape::disc(4.0, 0.0, false, 20.0).unwrap();
    let r = region(&sel, MaterialSide::Inside, &bounds, WorkPlane::setup_xy(-DEPTH).unwrap(), tool, 0.2).unwrap();
    let stage = EntryStage::new(Heights::new(DEPTH, 0.3, 10.0).unwrap(), ArcChoice::new(5.0, 90.0).unwrap(), chord_tol).unwrap();
    let choice = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(3.0)).unwrap());
    let cut = Cut::new(Curve::new(vec![pp(3.0, 0.0, 0.0), pp(3.0, 5.0, 0.0)], None, false, 0, Family::Row).unwrap(), None).unwrap();
    let s: &dyn EntryPlanner = &stage;
    let e = match s.entry(&cut, &r, &Region::empty(), &choice).unwrap() {
        Verdict::Done { out, .. } => out,
        other => panic!("the helix of control 1 is planned: {other:?}"),
    };
    let exit = Exit::new(None, 10.0 + DEPTH, DEPTH).unwrap();
    (Plan::new(vec![Step::Entry(e.clone()), Step::Cut(cut), Step::Exit(exit)]).unwrap(), e)
}

fn emit(plan: &Plan, level: f64) -> Result<Emitted, EmitRefusal> {
    let f = EmitFeeds::new(FEEDS.0, FEEDS.1, FEEDS.2).unwrap();
    emit_plan(plan, WorkPlane::setup_xy(level).unwrap(), EmitHeights::new(10.0, 0.0).unwrap(), f)
}

/// The moves of the entry's arcs: each move before the first cut that has
/// an arc, and the moves from the first of them to the cut.
fn entry_moves(out: &Emitted) -> &[crate::cl::Move] {
    let cut = out.cut_moves[0].start;
    let first = out.path.moves.iter().position(|m| m.arc.is_some()).unwrap();
    &out.path.moves[first..cut]
}

/// Law: the exact helix and its flat circle are one G2/G3 move for each arc
/// (9 helical half arcs, then 2 flat half arcs), with no line move among
/// them, each within 0.005 of its kernel arc (measured here at 1000
/// fractions of the sweep, independently of the converter's own bound).
#[test]
fn a_helix_entry_becomes_one_g2_g3_move_for_each_arc() {
    let (plan, e) = control1_plan(ENTRY_FIT_TOL);
    let out = emit(&plan, -DEPTH).unwrap();
    let moves = entry_moves(&out);
    assert_eq!(moves.len(), e.arcs().len(), "one move for each arc");
    assert_eq!(moves.len(), 9 + 2);
    for (m, a) in moves.iter().zip(e.arcs()) {
        let arc = m.arc.unwrap_or_else(|| panic!("a line move among the entry arcs: {m:?}"));
        assert_eq!(arc.ccw, a.sweep() > 0.0, "the sense of the kernel arc (G3 here)");
        let mut worst = 0.0f64;
        for k in 0..=1000 {
            let f = f64::from(k) / 1000.0;
            let q = arc.point_at(m.from, m.to, f).unwrap();
            let (at, d) = a.point(f);
            worst = worst.max((q.x - at.x).hypot(q.y - at.y).hypot(q.z - (d - DEPTH)));
        }
        assert!(worst <= ENTRY_FIT_TOL, "an arc move {worst} off its kernel arc");
    }
    let end = moves[8].to;
    assert!((end.x - 3.0).abs() < 1e-9 && end.y.abs() < 1e-9 && end.z == -DEPTH, "the helix ends at S on the floor: {end:?}");
    let close = moves[10].to;
    assert!((close.x - end.x).hypot(close.y - end.y) < 1e-9 && close.z == -DEPTH && moves[9].to.z == -DEPTH, "the flat circle closes at S: {close:?}");
}

/// Law: the helical arcs run at the ramp feed, the flat circle at the cut
/// feed; the move down to the helix start, in the air, at the plunge feed.
#[test]
fn the_helix_runs_at_the_ramp_feed_and_the_flat_circle_at_the_cut_feed() {
    let (plan, _) = control1_plan(ENTRY_FIT_TOL);
    let out = emit(&plan, -DEPTH).unwrap();
    let moves = entry_moves(&out);
    let feeds: Vec<Option<f64>> = moves.iter().map(|m| m.feed).collect();
    assert_eq!(&feeds[..9], &[Some(FEEDS.2); 9][..], "the helix at the ramp feed");
    assert_eq!(&feeds[9..], &[Some(FEEDS.0); 2][..], "the flat circle at the cut feed");
    assert!(moves.iter().all(|m| m.kind == MoveKind::Feed));
    assert!(moves[..9].iter().all(|m| m.to.z < m.from.z) && moves[9..].iter().all(|m| m.to.z == m.from.z));
}

/// Law (refusal `ENTRY_ARC_FIT`, through the converter): a helix that the
/// entry stage proved as chords 0.05 off its arcs (chord tolerance 0.05) is
/// not replaced by the arcs in silence: the arcs would leave the proved
/// moves by more than 0.005. Refused at the entry step, by name.
#[test]
fn a_helix_proved_as_coarse_chords_is_refused_by_name() {
    let (plan, e) = control1_plan(0.05);
    assert!(!e.arcs().is_empty());
    let r = emit(&plan, -DEPTH).map(|_| ()).unwrap_err();
    assert_eq!((r.reason(), r.step()), (ENTRY_ARC_FIT, Some(0)));
}

/// Law: a ramp written as chords (no exact arcs) runs at the ramp feed; an
/// air entry keeps the plunge feed (`each_step_kind_gives_its_moves`).
#[test]
fn a_ramp_written_as_chords_runs_at_the_ramp_feed() {
    let area = Area::new(square(-50.0, 100.0)).unwrap();
    let proof = Proof::IntoMaterial { area, angle_or_pitch: Positive::new(Stage::Entry, 5.0).unwrap() };
    let choice = EntryChoice::new(EntryKind::Ramp, 1.0, vec![]).unwrap();
    let tool = ToolShape::disc(4.0, 0.0, true, 30.0).unwrap();
    let e = Entry::new(EntryKind::Ramp, vec![pp(0.0, 0.0, 3.0)], vec![pp(10.0, 0.0, 1.0), pp(0.0, 0.0, 0.0)], proof, &choice, tool).unwrap();
    assert!(e.arcs().is_empty());
    let line = Cut::new(Curve::new(vec![pp(0.0, 0.0, 0.0), pp(5.0, 0.0, 0.0)], None, false, 0, Family::Row).unwrap(), None).unwrap();
    let plan = Plan::new(vec![Step::Entry(e), Step::Cut(line), Step::Exit(Exit::new(None, 12.0, 2.0).unwrap())]).unwrap();
    let out = emit(&plan, -2.0).unwrap();
    let down: Vec<Option<f64>> = out.path.moves.iter().filter(|m| m.kind == MoveKind::Plunge && m.to.z < 0.0).map(|m| m.feed).collect();
    assert_eq!(down, vec![Some(FEEDS.2); 2], "the ramp's two chords under the stock top at the ramp feed");
}

/// The exact half arc about (0, 0) of radius `r` from angle 0, ccw, from
/// Z `z0` to `z1`.
fn half(r: f64, z0: f64, z1: f64) -> ArcSpec {
    ArcSpec { c: p(0.0, 0.0), r, a0: 0.0, sweep: PI, z0, z1 }
}

/// Law (refusal `ENTRY_ARC_FIT`, the move): a move that does not start at
/// its arc's start (the tool 0.01 off) is refused; from the start, the move
/// is within the tolerance.
#[test]
fn an_arc_move_off_its_exact_arc_is_refused_by_name() {
    let a = half(3.0, 0.0, -0.5);
    let mut b = PathBuilder::new(Point3::new(3.0, 0.0, 0.0));
    assert_eq!(push(&mut b, &a, 500.0), Ok(()));
    assert!(move_error(&b.moves()[0], &a).is_some_and(|e| e <= 1e-6), "the lattice centre only");
    let mut off = PathBuilder::new(Point3::new(3.01, 0.0, 0.0));
    assert_eq!(push(&mut off, &a, 500.0), Err(ENTRY_ARC_FIT));
    let mut high = PathBuilder::new(Point3::new(3.0, 0.0, 0.01));
    assert_eq!(push(&mut high, &a, 500.0), Err(ENTRY_ARC_FIT), "0.01 off in Z");
}

/// Law (refusal `ENTRY_ARC_CHORD`): an arc that the path would hold as a
/// straight move (a half arc over a chord under the 0.001 arc floor) is
/// refused, never a silent chord.
#[test]
fn an_arc_the_path_would_write_as_a_line_is_refused_by_name() {
    let a = half(0.0004, 0.0, 0.0);
    let mut b = PathBuilder::new(Point3::new(0.0004, 0.0, 0.0));
    assert_eq!(push(&mut b, &a, 1000.0), Err(ENTRY_ARC_CHORD));
}

/// The chords of `a` at `m` equal angle steps, without the start.
fn chords(a: &ArcSpec, m: u32) -> Vec<(Point2, f64)> {
    (1..=m)
        .map(|j| {
            let t = f64::from(j) / f64::from(m);
            let ang = a.a0 + a.sweep * t;
            (p(a.c.x + a.r * ang.cos(), a.c.y + a.r * ang.sin()), a.z0 + (a.z1 - a.z0) * t)
        })
        .collect()
}

/// Law (refusal `ENTRY_ARC_FIT`, the chords): the arcs replace the proved
/// chords only where those run along them within 0.005: the chords of two
/// joined half arcs at a sagitta under it pass; a point 0.006 off, chords
/// too coarse, chords that stop short or skip a joint, and a point that is
/// not finite or out of range are refused by name.
#[test]
fn chords_that_leave_their_arcs_are_refused_by_name() {
    let a = half(3.0, 1.0, 0.5);
    let b = ArcSpec { a0: PI, z0: 0.5, z1: 0.5, ..a };
    let start = (p(3.0, 0.0), 1.0);
    // 64 steps of a half turn of R3: sagitta 3 (1 - cos(pi / 128)) = 0.0009.
    let good: Vec<_> = std::iter::once(start).chain(chords(&a, 64)).chain(chords(&b, 64)).collect();
    assert_eq!(polyline_fits(&[a, b], &good), Ok(()));
    let mut bumped = good.clone();
    bumped[10].0.x += 0.006;
    assert_eq!(polyline_fits(&[a, b], &bumped), Err(ENTRY_ARC_FIT), "a point 0.006 off");
    // 8 steps: sagitta 3 (1 - cos(pi / 16)) = 0.058.
    let coarse: Vec<_> = std::iter::once(start).chain(chords(&a, 8)).chain(chords(&b, 8)).collect();
    assert_eq!(polyline_fits(&[a, b], &coarse), Err(ENTRY_ARC_FIT), "chords too coarse");
    assert_eq!(polyline_fits(&[a, b], &good[..100]), Err(ENTRY_ARC_FIT), "chords that stop before the last arc ends");
    let skip: Vec<_> = good.iter().copied().filter(|q| !(q.1 == 0.5 && q.0.y < -1.0 && q.0.x.abs() < 2.0)).collect();
    assert!(skip.last() == good.last() && skip.len() < good.len());
    assert_eq!(polyline_fits(&[a, b], &skip), Err(ENTRY_ARC_FIT), "a chord across the middle of the second arc");
    let mut nan = good.clone();
    nan[5].1 = f64::NAN;
    assert_eq!(polyline_fits(&[a, b], &nan), Err(ENTRY_ARC_FIT));
    let mut far = good.clone();
    far[5].0.x = 1e12;
    assert_eq!(polyline_fits(&[a, b], &far), Err(ENTRY_ARC_FIT));
    assert_eq!(polyline_fits(&[], &good), Err(ENTRY_ARC_FIT), "no arcs");
}

/// Law: the move bound reads no non-finite or out-of-range value as small:
/// a move at 1e12 off its arc, or with a NaN end, is never within the tolerance.
#[test]
fn the_move_bound_never_passes_a_huge_or_non_finite_move() {
    let a = half(3.0, 0.0, -0.5);
    let mut b = PathBuilder::new(Point3::new(3.0, 0.0, 0.0));
    b.push_arc(MoveKind::Feed, Point3::new(-3.0, 0.0, -0.5), Some(500.0), p(0.0, 0.0), true);
    let mut m = b.moves()[0];
    m.from.x = 1e12;
    assert!(!move_error(&m, &a).is_some_and(|e| e <= ENTRY_FIT_TOL));
    m.to.z = f64::NAN;
    assert!(move_error(&m, &a).is_none());
}
