//! #8220: two helix entries (descending XY arcs) whose Z bands overlap
//! but that pass their XY meeting point at different depths do not cross
//! at a shared depth, as two straight descents do not (#7122). A
//! rest-rough 3D Pocket was held for its coarse leg's helices passing
//! 0.04 to 1.4 mm over its rest leg's. The pair is cleared when the two
//! whole curves are proven apart in depth wherever they meet in XY.
//! Helices that meet at one depth still cross, also where a coarse chord
//! reads the meeting off its true place, so a true meeting at one depth
//! under the chords is not read away.
//!
//! Gate map (#8220): covers camcraft_sim::verify (crossing).
//!
//! Provenance: the line-line meeting point (O'Rourke, "Computational
//! Geometry in C") the law already cites, and a helix linear in Z over its
//! sweep (RS-274 G2/G3 with a Z word); our own fixtures.

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{crossed_pairs, crossed_pairs_all, verify_crossed_pairs, verify_crossed_pairs_all};

fn feed(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Feed, a, b, Some(400.0))
}

/// The pairs at chord tolerance `tol`, the same for the generators' exact
/// law and the verifier's, bucketed and all-pairs.
fn pairs_at(moves: Vec<Move>, tol: f64) -> Vec<[usize; 2]> {
    let t = Toolpath { moves, ..Toolpath::default() };
    let all = crossed_pairs_all(&t, tol);
    assert_eq!(crossed_pairs(&t, tol), all, "the bucketed law and the reference agree");
    assert_eq!(verify_crossed_pairs(&t, tol), all, "the verifier reads the pair the same");
    assert_eq!(verify_crossed_pairs_all(&t, tol), all, "the verifier's reference too");
    all
}

/// A counter-clockwise helix half turn of radius 2 about `(cx, 0)`, from
/// `z0` on the +X side down 0.5 to the -X side, over +Y.
fn half_turn(cx: f64, z0: f64) -> Move {
    feed(Point3::new(cx + 2.0, 0.0, z0), Point3::new(cx - 2.0, 0.0, z0 - 0.5)).with_arc(Point2::new(cx, 0.0), true)
}

/// Helix A about the origin from Z5.0 and helix B about (1, 0) from
/// `zb0`. They meet in XY at (0.5, 1.936): A a share acos(1/4) / pi of
/// its sweep down, at Z 4.790; B a share acos(-1/4) / pi down, at
/// `zb0 - 0.290`.
fn two_helices(zb0: f64) -> Vec<Move> {
    vec![half_turn(0.0, 5.0), half_turn(1.0, zb0)]
}

/// The `zb0` at which helix B passes the meeting point at A's depth.
fn level() -> f64 {
    let share = |c: f64| c.acos() / std::f64::consts::PI;
    5.0 - 0.5 * share(0.25) + 0.5 * share(-0.25)
}

#[test]
fn helices_that_meet_at_different_depths_do_not_cross() {
    // B passes 0.3 above A where they meet; the bands (4.5..5.0 and
    // 4.88..5.38) overlap. Before #8220 this read as a crossing.
    assert_eq!(pairs_at(two_helices(level() + 0.3), 0.01), Vec::<[usize; 2]>::new());
    // And 0.3 below.
    assert_eq!(pairs_at(two_helices(level() - 0.3), 0.01), Vec::<[usize; 2]>::new());
}

#[test]
fn helices_that_meet_at_one_depth_still_cross() {
    assert_eq!(pairs_at(two_helices(level()), 0.01), vec![[0, 1]]);
    // A micron apart is one depth too.
    assert_eq!(pairs_at(two_helices(level() + 0.001), 0.01), vec![[0, 1]]);
}

/// The helix about the origin from Z9.9 to Z9.5 over +Y, and a straight
/// leg along Y at x 0.3 descending `slope` per mm that passes the helix's
/// true XY meeting point (0.3, 1.977) at the helix's depth plus `dz`.
fn helix_and_leg(slope: f64, dz: f64) -> Vec<Move> {
    let y = (4.0f64 - 0.09).sqrt();
    let z = 9.9 - 0.4 * 0.15f64.acos() / std::f64::consts::PI + dz;
    vec![
        feed(Point3::new(2.0, 0.0, 9.9), Point3::new(-2.0, 0.0, 9.5)).with_arc(Point2::new(0.0, 0.0), true),
        feed(Point3::new(0.3, 0.0, z + slope * y), Point3::new(0.3, 5.0, z - slope * (5.0 - y))),
    ]
}

#[test]
fn a_helix_reads_its_depth_by_its_angle_against_a_straight_leg() {
    // 0.1 apart where they meet: no crossing; at one depth: a crossing.
    assert_eq!(pairs_at(helix_and_leg(0.002, 0.1), 0.01), Vec::<[usize; 2]>::new());
    assert_eq!(pairs_at(helix_and_leg(0.002, -0.1), 0.01), Vec::<[usize; 2]>::new());
    assert_eq!(pairs_at(helix_and_leg(0.002, 0.0), 0.01), vec![[0, 1]]);
}

#[test]
fn a_coarse_helix_chord_keeps_a_margin_for_its_sagitta() {
    // At chord tolerance 0.4 the half turn is three chords of 60 deg; the
    // middle one runs at y 1.732, 0.245 short of the true meeting point.
    // The leg descends 0.2 per mm and meets the helix at one depth in
    // truth, but at the chords' meeting point it reads 0.046 off the
    // helix chord, past the 5e-3 tolerance. The law reads the whole
    // curves, not the chords, so the true crossing stays.
    assert_eq!(pairs_at(helix_and_leg(0.2, 0.0), 0.4), vec![[0, 1]]);
    // Far apart, the proof clears the pair.
    assert_eq!(pairs_at(helix_and_leg(0.2, 0.5), 0.4), Vec::<[usize; 2]>::new());
}
