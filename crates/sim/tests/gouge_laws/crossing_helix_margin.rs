//! #8220: true meetings at one depth that a per-chord depth read of an
//! XY arc had to keep by a sagitta margin. Each pair meets in truth within
//! 5e-3 mm of one depth, at the default chord tolerance or a coarse one:
//! a spiral that bows farther off its chord than a circle, a spiral chord
//! whose point runs off its angle, a steep spiral's twice radius ramp,
//! chords that cross no steeper than their turn, a shallow meeting, a
//! near-tangent meeting, a meeting near an end and a steep helix near
//! tangent. The law now clears an arc pair only by proving the two whole
//! curves apart (`crossing_apart`), and every one of these still crosses
//! (#8220 decision record).
//!
//! Gate map (#8220): covers camcraft_sim::verify (crossing).
//!
//! Provenance: a helix linear in Z over its sweep (RS-274 G2/G3 with a Z
//! word) and the second-derivative bound of linear interpolation (public
//! numerical analysis); fixtures from our own fuzz of the law against the
//! true curves.

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{crossed_pairs, crossed_pairs_all, verify_crossed_pairs, verify_crossed_pairs_all};

fn feed(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Feed, a, b, Some(400.0))
}

/// The pairs at chord tolerance `tol`, the same for the generators' law
/// and the verifier's, bucketed and all-pairs.
fn pairs_at(moves: Vec<Move>, tol: f64) -> Vec<[usize; 2]> {
    let t = Toolpath { moves, ..Toolpath::default() };
    let all = crossed_pairs_all(&t, tol);
    assert_eq!(crossed_pairs(&t, tol), all, "the bucketed law and the reference agree");
    assert_eq!(verify_crossed_pairs(&t, tol), all, "the verifier reads the pair the same");
    assert_eq!(verify_crossed_pairs_all(&t, tol), all, "the verifier's reference too");
    all
}

/// A circular helix about `c` of radius `r` from angle `th0` through
/// `sweep` (counter-clockwise when `ccw`), from `z0` to `z1`.
fn helix(c: (f64, f64), r: f64, th0: f64, sweep: f64, ccw: bool, (z0, z1): (f64, f64)) -> Move {
    let th1 = th0 + if ccw { sweep } else { -sweep };
    let at = |th: f64, z: f64| Point3::new(c.0 + r * th.cos(), c.1 + r * th.sin(), z);
    feed(at(th0, z0), at(th1, z0 + (z1 - z0))).with_arc(Point2::new(c.0, c.1), ccw)
}

/// A spiral about `c` whose radius runs from `r0` to `r1` as it turns
/// `sweep` from angle `th0`, from `z0` to `z1` (the fuzz's own ends).
fn spiral(c: (f64, f64), (r0, r1): (f64, f64), th0: f64, sweep: f64, ccw: bool, (z0, z1): (f64, f64)) -> Move {
    let at = |s: f64| {
        let (th, r) = (th0 + if ccw { sweep * s } else { -sweep * s }, r0 + (r1 - r0) * s);
        Point3::new(c.0 + r * th.cos(), c.1 + r * th.sin(), z0 + (z1 - z0) * s)
    };
    feed(at(0.0), at(1.0)).with_arc(Point2::new(c.0, c.1), ccw)
}

/// A straight feed from `p` to `q` (the fuzz's own reading of the end).
fn line(p: (f64, f64, f64), q: (f64, f64, f64)) -> Move {
    feed(Point3::new(p.0, p.1, p.2), Point3::new(p.0 + (q.0 - p.0), p.1 + (q.1 - p.1), p.2 + (q.2 - p.2)))
}

#[test]
fn a_spiral_chord_keeps_the_margin_of_its_radius_ramp() {
    // A clockwise spiral about the origin, radius 0.224 out to 4.371 over
    // 0.491 rad, and a straight feed that passes its one XY meeting point
    // at its depth (dz 0 in truth). The spiral bows 0.008 off a chord
    // where a circle of its radius bows 0.002, so the circle's sagitta
    // read the true meeting as apart.
    let spiral = feed(Point3::new(0.219798, 0.041720, 0.0), Point3::new(4.171380, -1.305614, -0.1))
        .with_arc(Point2::new(0.0, 0.0), false);
    let line = feed(Point3::new(4.179508, -2.598862, 2.947074), Point3::new(0.645202, 2.249714, -3.052926));
    assert_eq!(pairs_at(vec![spiral, line], 0.01), vec![[0, 1]]);
}

#[test]
fn a_spiral_chord_reads_its_depth_at_its_own_parameter() {
    // A counter-clockwise spiral, radius 0.336 out to 5.216 over 0.082
    // rad, and a straight feed that meets it once at sine 0.955 at one
    // depth (dz 0 in truth), on its third chord of four at t 0.57. That
    // chord point's angle about the centre is 0.66 of the chord's turn,
    // and the chord drops 0.125 mm: read there, the spiral is 0.011 mm off
    // the feed, past the tolerance and the margin.
    let spiral = feed(Point3::new(1.714168, 0.597074, 0.0), Point3::new(6.588710, 0.341928, 0.5))
        .with_arc(Point2::new(1.381542, 0.644062), true);
    let line = feed(Point3::new(3.978527, -2.184605, 2.990486), Point3::new(5.704973, 2.866535, -2.347550));
    assert_eq!(pairs_at(vec![spiral, line], 0.01), vec![[0, 1]]);
}

#[test]
fn a_steep_spiral_keeps_twice_its_radius_ramp_in_the_sagitta() {
    // A clockwise spiral from radius 7.99 in to 0.65 over 0.99 rad and a
    // straight feed that meet once at sine 0.88, the feed 0.003 above in
    // truth. The spiral's chords bow by |p''| <= hypot(r, 2 |dr / dtheta|):
    // with |dr / dtheta| alone the margin reads the pair as apart.
    let s = spiral((0.0, 0.0), (7.988227321807798, 0.6506886060346839), 2.147512375177934, 0.990400332109129, false, (0.0, -0.5));
    let l = line((-2.0223719581542996, 2.5977196620094674, 2.8535880522889925), (-1.1893929076953522, 8.539617162092796, -3.1464119477110075));
    assert_eq!(pairs_at(vec![s, l], 0.01), vec![[0, 1]]);
}

#[test]
fn chords_crossing_no_steeper_than_their_turn_keep_the_band() {
    // Two circles near tangent: they meet in truth at dz -0.001, 0.05 mm
    // from B's start, but B's chords there do not cross A's. Another pair
    // of their chords crosses at sine 0.17, no steeper than the chords'
    // own turn, so the depths read there say nothing of the curves': the
    // pair keeps the whole-band rule and crosses.
    let a = helix((-2.084, -0.643), 2.1898822830840308, -1.8481606523322704, 4.720637133627813, false, (0.6607942323131524, 0.4354004120051456));
    let b = helix(
        (-1.2165713861837546, -0.6002753647843009),
        1.3714021195100505,
        -0.41235548340283756,
        5.508518676561794,
        true,
        (0.4398597561644074, 0.39602435733996566),
    );
    assert_eq!(pairs_at(vec![a, b], 0.01), vec![[0, 1]]);
}

/// A helix of radius 3.57 and a straight feed climbing 0.1 per mm that
/// meet at sine 0.24, the feed 0.004 above the helix in truth, at the
/// default chord tolerance.
fn shallow_meet() -> Vec<Move> {
    vec![
        helix((2.092, 1.356), 3.5702759664770256, -0.6044603532396482, 5.394902787092302, true, (1.316112015787759, -1.2597643224101893)),
        line((11.379970314633393, -0.7378885181683845, -0.1063531726671012), (-5.435879995208806, 10.619679861786786, 1.8936468273328988)),
    ]
}

#[test]
fn a_shallow_meeting_keeps_the_reach_over_the_chords_sine() {
    // At sine 0.24 the true meeting lies up to sag / sin along the feed
    // from the chords' meeting point, four times the sagitta: a reach of
    // the sagitta alone reads the feed 0.004 above as apart.
    assert_eq!(pairs_at(shallow_meet(), 0.01), vec![[0, 1]]);
}

#[test]
fn a_reach_over_the_curves_own_sine_keeps_a_near_tangent_meeting() {
    // Two circles near tangent (true sine 0.029) that meet at dz -0.001
    // and -0.006 at the default chord tolerance. Their chords cross at
    // sine 0.24, more than their joint turn, so the pair is read; the
    // curves cross far shallower, and a reach over the chords' own sine
    // reads the meeting at dz -0.001 as apart.
    let a = helix((-0.799, 4.181), 1.3350569140826167, 2.9302048729247314, 2.6488185694263184, false, (-2.743388762305936, -2.8698605329092763));
    let b = helix(
        (0.769679722250734, 3.6756353238837893),
        2.982131404773703,
        0.9472161826644161,
        6.0044052323567225,
        true,
        (-2.7295224194762984, -2.777303958129119),
    );
    assert_eq!(pairs_at(vec![a, b], 0.01), vec![[0, 1]]);
}

#[test]
fn a_helix_meeting_near_an_end_keeps_its_arc_length_in_the_margin() {
    // Two circles (true sine 0.15) that meet at one depth 1% of B's
    // sweep from its start, and 0.04 apart elsewhere, at the default chord
    // tolerance. The margin needs the pi / 2 arc length per chord length
    // to keep the true meeting.
    let a = helix((4.766, 1.274), 1.988320731645973, 0.8634039768682609, 1.672836314104719, true, (-0.39253112388228084, -0.2594110396955846));
    let b = helix(
        (8.229837650690648, -2.493998463732236),
        7.0765219481897885,
        -0.7469420279679762,
        3.857491808325203,
        false,
        (-0.5126380960332568, -0.20566865141753166),
    );
    assert_eq!(pairs_at(vec![a, b], 0.01), vec![[0, 1]]);
}

#[test]
fn a_steep_helix_near_tangent_keeps_its_meeting_at_a_coarse_tolerance() {
    // Two helices near tangent (true sine 0.045) that meet once at one
    // depth, at chord tolerance 0.1. The steep small helix (radius 0.58,
    // 0.6 mm down over 72 deg) is read off its chord: the margin keeps
    // the true meeting by its reach over the curves' sine.
    let a = helix((3.128, -4.744), 0.576606052087691, -1.748706245109742, 1.2544678716605973, true, (1.208758480914125, 0.6097941927398647));
    let b = helix(
        (3.2302691412646554, -3.9187592000095757),
        1.4071596313739838,
        0.29903022334414153,
        4.399155395660882,
        false,
        (1.1616987447428289, 1.1266913784103882),
    );
    assert_eq!(pairs_at(vec![a, b], 0.1), vec![[0, 1]]);
}
