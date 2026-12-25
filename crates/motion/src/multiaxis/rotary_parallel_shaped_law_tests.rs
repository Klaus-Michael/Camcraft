//! #7523: more laws of the seated flat and bull-nose passes, each pinned
//! on its own (the second pre-review's findings): a turn in place is kept
//! as a move, so every feed is proved from the pose it starts in; the
//! test checker reads a wider shank; no turn in place repeats the pose
//! before it; the march steps by the shank's reach; near the part a
//! sample steps no further than its margin; a chord budget under the
//! depth is the depth proved; a chord off the seat by more than the
//! budget is split.
//!
//! Provenance: our own fixtures; the bar and the cutter of the fuzz case
//! are the second pre-review's.

use super::*;

/// A capped bar of `n` facets round, radius `r` from station 0 to `len`,
/// cut in pieces no longer than 1 mm along the axis.
fn capped_bar(r: f64, len: f64, n: usize) -> Vec<Triangle> {
    let ring = |x: f64, k: usize| {
        let a = std::f64::consts::TAU * (k % n) as f64 / n as f64;
        at(x, r * a.cos(), r * a.sin())
    };
    let pieces = len.ceil() as usize;
    let mut t = Vec::new();
    for p in 0..pieces {
        let (x0, x1) = (len * p as f64 / pieces as f64, len * (p + 1) as f64 / pieces as f64);
        for k in 0..n {
            t.push(Triangle::new(ring(x0, k), ring(x0, k + 1), ring(x1, k + 1)));
            t.push(Triangle::new(ring(x0, k), ring(x1, k + 1), ring(x1, k)));
        }
    }
    for k in 0..n {
        t.push(Triangle::new(at(0.0, 0.0, 0.0), ring(0.0, k + 1), ring(0.0, k)));
        t.push(Triangle::new(at(len, 0.0, 0.0), ring(len, k), ring(len, k + 1)));
    }
    t
}

/// The checker reads a shank wider than the cutter from the flute length
/// up, and nothing beside the flutes under it.
#[test]
fn the_checker_reads_a_wider_shank() {
    let cut = ShapedCutter { radius: 1.5, corner: 0.5, shank_radius: 2.4, flute_len: 2.5 };
    let (tip, up) = (at(0.0, 0.0, 0.0), az(0.0));
    assert!((under_skin(&cut, tip, up, at(2.0, 0.0, 2.6)) - 0.1).abs() < 1e-12);
    assert!((under_skin(&cut, tip, up, at(0.0, 2.3, 4.0)) - 0.1).abs() < 1e-12);
    assert_eq!(under_skin(&cut, tip, up, at(2.0, 0.0, 2.4)), 0.0);
    assert!((under_skin(&cut, tip, up, at(1.0, 0.0, 2.6)) - 0.5).abs() < 1e-12, "in the flute and the shank: the deeper");
}

/// The seated program of the second pre-review's fuzz case: a bull nose
/// on a wider shank rolled over the end edge of a round bar, by the
/// Waterline pattern the app reads the kind with. Returns the bar, its
/// axis, the cutter and the program.
fn rolled_over_the_end_edge() -> (Vec<Triangle>, Axis, ShapedCutter, Toolpath) {
    let (bar, ax) = (capped_bar(2.5, 9.0, 24), axis_x());
    let cut = ShapedCutter { radius: 1.5, corner: 0.5, shank_radius: 2.4, flute_len: 2.5 };
    let p = Finish3DParams {
        gap_link: crate::finishing3d::GapLink::Jump,
        // The app's own reading of the kind (`operation::generate`).
        pattern: crate::finishing3d::FinishPattern::Waterline,
        stepover: Some(0.3),
        tool_diameter: 3.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 15.0,
        retract_z: None,
        top_z: 2.6,
        bottom_z: -2.6,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: false,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    };
    let level = AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: Some(60.0) };
    let open = ShapedOptions { wrap: false, leave: 0.0, avoid: false, stepdown: false, pass_lead: false };
    let path = rotary_parallel_shaped(&bar, None, None, axis_x(), &p, &level, RadialHeights::NONE, (&cut, open)).expect("seated");
    (bar, ax, cut, path)
}

/// A bull nose on a wider shank rolled over the end edge of a round bar
/// (the second pre-review's fuzz case): where the seat turns the pose at
/// an unchanged tip, the turn is a move of its own, so every emitted feed
/// is proved from the pose the move before it left - not turned while it
/// travels, which carried the shank 0.0026 mm into the end edge.
#[test]
fn a_turn_in_place_is_kept_so_every_feed_is_proved_from_its_emitted_start() {
    let (bar, ax, cut, path) = rolled_over_the_end_edge();
    let d = ShapedDrop::new(&bar, &ax, &cut).expect("drop");
    let s = Seat { drop: &d, ax: &ax, r: 1.5, budget: 0.0125, cut: &cut, rho: part_rho(&bar, &ax), depth: depth_of(&cut, 0.05).min(0.0125), kind: KIND, law: None };
    let bad = unproved(&s, &path.moves);
    assert!(bad.is_empty(), "feeds not proved from their emitted start: {:?}", bad.iter().map(|&i| path.moves[i]).take(4).collect::<Vec<_>>());
    let turns = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.from == m.to).count();
    assert!(turns > 0, "the end edge is met with a turn in place");
}

/// The pose a turn in place states is the one the moves after it are read
/// from, so on the same program every turn in place differs from the pose
/// of the move before it, and no two moves in a row are the same move
/// (a turn that is held back, or repeated, would be one).
#[test]
fn no_turn_in_place_repeats_the_pose_before_it() {
    let (_, _, _, path) = rolled_over_the_end_edge();
    let mut turns = 0;
    for w in path.moves.windows(2) {
        let (prev, m) = (w[0].axis.map(p3), w[1].axis.map(p3));
        if w[1].kind != MoveKind::Rapid && w[1].from == w[1].to {
            turns += 1;
            assert!(dist(m.expect("posed"), prev.expect("posed")) > 1e-9, "a turn in place that turns nothing: {w:?}");
        }
        assert!(w[0].from != w[1].from || w[0].to != w[1].to || prev != m, "two moves alike in a row: {w:?}");
    }
    assert!(turns > 0, "the end edge is met with a turn in place");
}

/// Near the part a sample steps no further than the margin it proved: a
/// spike the rim reaches 0.8 of the depth in, for a stretch narrower than
/// two steps, is met by a sample - more than half the depth in, refused -
/// wherever the samples fall; one 0.3 of the depth in is proved.
#[test]
fn a_sampled_move_near_the_part_steps_no_further_than_its_margin() {
    let ax = axis_x();
    let cut = cutter(0.0);
    // Up and across at 45 degrees, turning 0.012 rad: sampled, not swept.
    let way = |s: f64| at(s / 2f64.sqrt(), 0.0, 10.0 + s / 2f64.sqrt());
    for (deep, proved) in [(0.8, false), (0.3, true)] {
        // The rim (read GRAZE narrower) meets the spike's point at s = 0,
        // the face leaves it at s = 2 deep: the depth peaks at `deep`.
        let p = at(R - 1.005e-4, 0.0, 10.0 + 2.0 * deep * DEEP);
        let spike = [Triangle::new(p, at(p.x + 10.0, 5.0, p.z - 10.0), at(p.x + 10.0, -5.0, p.z - 10.0))];
        let d = ShapedDrop::new(&spike, &ax, &cut).expect("drop");
        let s = seat(&d, &ax, &cut, &spike, (0.01, DEEP));
        for k in 0..40 {
            let s0 = -0.15 - 0.00037 * f64::from(k);
            let got = s.march((way(s0), az(-0.006)), (way(s0 + 0.3), az(0.006)), 0.0).expect("radial");
            assert_eq!(got, proved, "{deep} of the depth in, from {s0}");
        }
    }
}

/// A chord budget under the module's depth is the depth proved: at a
/// tolerance of 0.004 mm (budget 0.001) a face 0.0015 mm into the part is
/// refused, though the module's own 0.002 would let it pass.
#[test]
fn a_chord_budget_under_the_depth_is_the_depth_proved() {
    let ax = axis_x();
    let slab = [Triangle::new(at(-4.0, -4.0, 10.0), at(4.0, -4.0, 10.0), at(4.0, 4.0, 10.0)), Triangle::new(at(-4.0, -4.0, 10.0), at(4.0, 4.0, 10.0), at(-4.0, 4.0, 10.0))];
    let cut = cutter(0.0);
    let depth = proof_depth(&cut, 0.004, 0.25 * 0.004);
    assert!((depth - 0.001).abs() < 1e-15, "{depth}");
    let d = ShapedDrop::new(&slab, &ax, &cut).expect("drop");
    let across = |depth: f64| seat(&d, &ax, &cut, &slab, (0.001, depth)).march((at(-1.0, 0.0, 9.9985), az(0.0)), (at(1.0, 0.0, 9.9985), az(0.0)), 0.0).expect("radial");
    assert!(!across(depth), "0.0015 mm in, proved to 0.001");
    assert!(across(DEEP), "0.0015 mm in, proved to 0.002");
}

/// Between two points resting on the bar the chord is split until its
/// middle stands within the budget of the seated middle, though the move
/// proof alone would take it whole.
#[test]
fn a_chord_off_the_seat_by_more_than_the_budget_is_split() {
    let (bar, ax) = (turned_bar(256), axis_x());
    let cut = cutter(0.0);
    let d = ShapedDrop::new(&bar, &ax, &cut).expect("drop");
    let s = seat(&d, &ax, &cut, &bar, (0.005, 0.5));
    let on = |t: f64| s.at(0, ball(10.0, 13.0, t).0).expect("seated");
    let (a, b) = (on(-0.05), on(0.05));
    assert!(a.contact && b.contact, "both rest on the bar");
    assert!(s.march((a.tip, a.pose), (b.tip, b.pose), 0.0).expect("radial"), "the move proof takes the chord whole");
    let mut out = Vec::new();
    s.piece(0, a, b, 0, &mut out).expect("split");
    assert!(out.len() > 1, "the chord sags 0.0125 mm under a 0.005 budget: {out:?}");
    let mut from = a;
    for q in out {
        let mid = s.at(0, lerp(from.c, q.c, 0.5)).expect("seated");
        assert!(dist(lerp(from.tip, q.tip, 0.5), mid.tip) <= 0.005, "{from:?} {q:?}");
        from = q;
    }
}

/// The march steps by the shank's reach, not the flute's: a turn is read
/// with the lever `sqrt(wide^2 + high^2)` of the widest body, so a shank
/// 8 mm round (flute 1 mm long) over a flute of 3 mm radius splits the
/// moves of the same program into more pieces than the flute alone would
/// ask. The counts are those of the shank's lever; the flute's own lever
/// (the swing of a point 3 mm out) gives two to three moves fewer in each.
#[test]
fn the_march_step_is_set_by_the_wider_shank() {
    let (bar, ax) = (turned_bar(64), axis_x());
    let wide = |corner: f64| ShapedCutter { radius: R, corner, shank_radius: 8.0, flute_len: 1.0 };
    for (corner, name, program, moves) in [
        (0.0, "up the shoulder with a turn", [ball(34.0, 10.0, 0.0), ball(15.0, 13.0, 0.3)], 35),
        (1.0, "up the shoulder with a turn", [ball(34.0, 10.0, 0.0), ball(15.0, 13.0, 0.3)], 34),
        (1.0, "off the end edge with a turn", [ball(2.0, 13.0, 0.1), ball(-4.0, 6.0, 0.5)], 48),
    ] {
        let cut = wide(corner);
        let d = ShapedDrop::new(&bar, &ax, &cut).expect("drop");
        let s = seat(&d, &ax, &cut, &bar, (0.01, DEEP));
        let path = s.path(&feeds(&program)).expect(name);
        assert_eq!(path.moves.len(), moves, "{name}, corner {corner}");
        assert_eq!(unproved(&s, &path.moves), Vec::<usize>::new(), "{name}, corner {corner}");
    }
}
