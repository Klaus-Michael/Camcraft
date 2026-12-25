//! #6981: each axis is judged against its own share of a move's feed.
//! A router with X/Y 4000 and Z 1500 mm/min may feed a shallow 3D move
//! near 4000 (X binds); a plunge stays at 1500; no axis is ever driven
//! past its own maximum, and the largest feed is not lowered further.
//! Provenance: general machine-tool kinematics; our own tests.
//! Gate map (M4.4): covers post::machine.

use camcraft_post::cl::{ArcPlane, Move, MoveKind, Toolpath};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::machine::{
    AxisLimits, Machine, MachineCheck, SourceLocation, axis_shares, feed_problem,
};

const XY: f64 = 4000.0;
const Z: f64 = 1500.0;

fn router(x: f64, y: f64, z: f64) -> Machine {
    let ax = |n: &str, f: f64| AxisLimits {
        name: n.into(),
        feed: Some(f),
        ..Default::default()
    };
    Machine {
        model: "Router".into(),
        axes: vec![ax("X", x), ax("Y", y), ax("Z", z)],
        ..Default::default()
    }
}

fn line(d: [f64; 3], feed: f64) -> Move {
    Move::new(
        MoveKind::Feed,
        Point3::new(1.0, 2.0, 3.0),
        Point3::new(1.0 + d[0], 2.0 + d[1], 3.0 + d[2]),
        Some(feed),
    )
}

/// The axis speeds a move drives at feed `f`: the straight move's
/// components, or the arc's velocity sampled densely along its sweep
/// (the measured truth, not the share law under test).
fn axis_speeds(mv: &Move, f: f64) -> [f64; 3] {
    let d = [
        mv.to.x - mv.from.x,
        mv.to.y - mv.from.y,
        mv.to.z - mv.from.z,
    ];
    let Some(arc) = mv.arc else {
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        return d.map(|x| f * x.abs() / l);
    };
    let n = 20_000;
    let len = arc.length(mv.from, mv.to).unwrap_or(0.0);
    let mut top = [0.0_f64; 3];
    let mut prev = mv.from;
    for i in 1..=n {
        let p = arc
            .point_at(mv.from, mv.to, i as f64 / n as f64)
            .unwrap_or(mv.to);
        let dt = len / n as f64 / f; // minutes per step at feed f
        for (k, d) in [p.x - prev.x, p.y - prev.y, p.z - prev.z]
            .iter()
            .enumerate()
        {
            top[k] = top[k].max(d.abs() / dt);
        }
        prev = p;
    }
    top
}

/// The law: at the ceiling no axis passes its maximum, and one per
/// mille above it some axis does (the ceiling is the largest feed) -
/// for arcs, up to the conservative in-plane bound (module doc).
fn assert_largest_safe(m: &Machine, mv: &Move, exact: bool) -> f64 {
    let c = m
        .move_feed_ceiling(axis_shares(mv))
        .expect("a driven axis states a feed");
    let lim = [XY, XY, Z];
    let v = axis_speeds(mv, c.feed);
    for k in 0..3 {
        assert!(
            v[k] <= lim[k] * (1.0 + 1e-6),
            "axis {k} at {} > {} on {mv:?}",
            v[k],
            lim[k]
        );
    }
    if exact {
        let v = axis_speeds(mv, c.feed * 1.001);
        assert!(
            (0..3).any(|k| v[k] > lim[k]),
            "the ceiling {} is not the largest on {mv:?}",
            c.feed
        );
    }
    c.feed
}

#[test]
fn single_axis_moves_keep_their_own_limit() {
    let m = router(XY, XY, Z);
    assert_eq!(
        assert_largest_safe(&m, &line([25.0, 0.0, 0.0], 1.0), true),
        XY
    );
    assert_eq!(
        assert_largest_safe(&m, &line([0.0, -25.0, 0.0], 1.0), true),
        XY
    );
    assert_eq!(
        assert_largest_safe(&m, &line([0.0, 0.0, -5.0], 1.0), true),
        Z
    );
    assert_eq!(feed_problem(&m, 0, &line([0.0, 0.0, -5.0], Z)), None);
    assert_eq!(
        feed_problem(&m, 4, &line([0.0, 0.0, -5.0], 1501.0)).as_deref(),
        Some("move 4 feeds 1501 mm/min, Z tops out at 1500")
    );
    assert_eq!(
        feed_problem(&m, 1, &line([3.0, 0.0, 0.0], 4001.0)).as_deref(),
        Some("move 1 feeds 4001 mm/min, X tops out at 4000")
    );
}

#[test]
fn a_shallow_slope_feeds_near_the_xy_limit_and_a_steep_one_is_held_by_z() {
    let m = router(XY, XY, Z);
    // 1:10 slope: X binds at 4000 * sqrt(101) / 10.
    let c = assert_largest_safe(&m, &line([10.0, 0.0, -1.0], 1.0), true);
    assert!((c - XY * 101f64.sqrt() / 10.0).abs() < 1e-9, "{c}");
    assert_eq!(feed_problem(&m, 0, &line([10.0, 0.0, -1.0], 4000.0)), None);
    // A steep wall longer in X than in Z is still held by Z, the minor
    // component: 1500 * sqrt(5) (X alone would allow 4000 * sqrt(5) / 2).
    let wall = m
        .move_feed_ceiling(axis_shares(&line([2.0, 0.0, -1.0], 1.0)))
        .expect("states feeds");
    assert_eq!(wall.axis, 2, "Z binds the wall");
    assert!((wall.feed - Z * 5f64.sqrt()).abs() < 1e-9, "{wall:?}");
    assert!(
        feed_problem(&m, 0, &line([2.0, 0.0, -1.0], 4000.0))
            .is_some_and(|p| p.contains("drives Z at 1789"))
    );
    // 45 degrees: Z binds at 1500 * sqrt(2).
    let c = assert_largest_safe(&m, &line([0.0, 7.0, 7.0], 1.0), true);
    assert!((c - Z * 2f64.sqrt()).abs() < 1e-9, "{c}");
    assert_eq!(
        feed_problem(&m, 9, &line([0.0, 7.0, -7.0], 4000.0)).as_deref(),
        Some(
            "move 9 feeds 4000 mm/min, which drives Z at 2828; Z tops out at 1500, so this move may feed at most 2121"
        )
    );
    // A general 3-D direction: whichever axis binds, it binds exactly.
    for d in [
        [3.0, 4.0, -1.0],
        [0.2, -0.1, -2.0],
        [-5.0, 1.0, 0.4],
        [1e-3, 0.0, -9.0],
    ] {
        assert_largest_safe(&m, &line(d, 1.0), true);
    }
}

#[test]
fn a_helix_and_arcs_with_z_never_drive_an_axis_past_its_limit() {
    let m = router(XY, XY, Z);
    // Helix half turn, r 5, 0.5 down: about 4002 (X/Y bind), so F4000 posts.
    let helix = Move::new(
        MoveKind::Feed,
        Point3::new(5.0, 0.0, 0.0),
        Point3::new(-5.0, 0.0, -0.5),
        Some(4000.0),
    )
    .with_arc(Point2::new(0.0, 0.0), true);
    let c = assert_largest_safe(&m, &helix, true);
    assert!(c > XY && c < XY * 1.001, "{c}");
    assert_eq!(feed_problem(&m, 0, &helix), None);
    // A steep helix, r 1, 3 down per half turn: Z binds.
    let steep = Move::new(
        MoveKind::Feed,
        Point3::new(1.0, 0.0, 0.0),
        Point3::new(-1.0, 0.0, -3.0),
        Some(4000.0),
    )
    .with_arc(Point2::new(0.0, 0.0), false);
    let c = assert_largest_safe(&m, &steep, true);
    let l = std::f64::consts::PI.hypot(3.0);
    assert!((c - Z * l / 3.0).abs() < 1e-6, "{c}");
    assert!(feed_problem(&m, 0, &steep).is_some_and(|p| p.contains("drives Z at")));
    // An arc from 30 to 60 degrees passes neither axis direction: the
    // in-plane bound is conservative there (safe, not the largest).
    let (s30, c30) = (0.5, 3f64.sqrt() / 2.0);
    let quarter = Move::new(
        MoveKind::Feed,
        Point3::new(10.0 * c30, 10.0 * s30, 0.0),
        Point3::new(10.0 * s30, 10.0 * c30, -0.2),
        Some(1.0),
    )
    .with_arc(Point2::new(0.0, 0.0), true);
    assert_largest_safe(&m, &quarter, false);
    // An arc in the XZ plane (G18) drives X and Z through the sweep:
    // held to the slower of the two.
    let xz = Move::new(
        MoveKind::Feed,
        Point3::new(0.0, 0.0, 5.0),
        Point3::new(0.0, 0.0, -5.0),
        Some(1.0),
    )
    .with_arc_in(Point2::new(0.0, 0.0), true, ArcPlane::Xz);
    assert_eq!(assert_largest_safe(&m, &xz, true), Z);
}

#[test]
fn equal_limits_are_never_tighter_than_the_slowest_axis_rule() {
    // Each straight move: the old rule's ceiling (`feed_ceiling`) is
    // never above the new one, so a move that passed still passes.
    for m in [
        router(2000.0, 2000.0, 2000.0),
        router(XY, XY, Z),
        router(11_000.0, 11_000.0, 6_000.0),
    ] {
        for d in [
            [1.0, 0.0, 0.0],
            [3.0, 4.0, -1.0],
            [0.0, 0.0, -1.0],
            [1.0, 1.0, 1.0],
            [0.1, 0.0, -10.0],
        ] {
            let old = m.feed_ceiling(d).expect("states feeds");
            let new = m
                .move_feed_ceiling(axis_shares(&line(d, 1.0)))
                .expect("states feeds")
                .feed;
            assert!(new >= old, "{d:?}: {new} < {old}");
        }
    }
}

#[test]
fn nothing_to_judge_on_a_zero_move_or_a_machine_without_feeds() {
    let m = router(XY, XY, Z);
    assert_eq!(axis_shares(&line([0.0; 3], 9000.0)), [0.0; 3]);
    assert_eq!(feed_problem(&m, 0, &line([0.0; 3], 9000.0)), None);
    let bare = Machine {
        axes: vec![AxisLimits {
            name: "Z".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(
        feed_problem(&bare, 0, &line([1.0, 0.0, -1.0], 9000.0)),
        None
    );
    // A rapid states no feed: never judged here.
    let rapid = Move::new(
        MoveKind::Rapid,
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(0.0, 0.0, 50.0),
        None,
    );
    assert_eq!(feed_problem(&m, 0, &rapid), None);
}

/// The wiring: the post's machine check passes a shallow 3D move at
/// 4000 on X/Y 4000, Z 1500 (it refused "Z tops out at 1500" before),
/// and still refuses the plunge and the 45-degree move.
#[test]
fn the_post_check_judges_each_axis_share() {
    let m = router(XY, XY, Z);
    let p = Toolpath::new(vec![
        line([10.0, 0.0, -1.0], 4000.0),
        line([0.0, 0.0, -2.0], 4000.0),
        line([2.0, 0.0, 2.0], 4000.0),
    ]);
    let mut out = MachineCheck::default();
    out.check_path(
        &m,
        Some(SourceLocation::Operation("Finish")),
        &p,
        [0.0; 3],
        [false; 3],
        false,
    );
    assert_eq!(
        out.problems,
        [
            "Finish: move 1 feeds 4000 mm/min, Z tops out at 1500",
            "Finish: move 2 feeds 4000 mm/min, which drives Z at 2828; Z tops out at 1500, so this move may feed at most 2121",
        ]
    );
}

/// A move with a tilted tool states its ends in the PART frame: a plunge
/// along a tool tilted 45 degrees about X is pure MACHINE Z, so its part-
/// frame shares say nothing about the machine axes. It keeps the
/// slowest-axis rule and wording.
#[test]
fn a_tilted_plunge_keeps_the_slowest_axis_rule() {
    let m = router(XY, XY, Z);
    let (s, c) = (
        std::f64::consts::FRAC_1_SQRT_2,
        std::f64::consts::FRAC_1_SQRT_2,
    );
    let tilted = |feed: f64| {
        let mut mv = Move::new(
            MoveKind::Feed,
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(0.0, 5.0 * s, -5.0 * c),
            Some(feed),
        );
        mv.axis = Some([0.0, -s, c]);
        mv
    };
    for f in [1600.0, 2000.0, 2121.0] {
        assert_eq!(
            feed_problem(&m, 3, &tilted(f)).as_deref(),
            Some(format!("move 3 feeds {f:.0} mm/min, Z tops out at 1500").as_str()),
            "refused as on the base"
        );
    }
    assert_eq!(feed_problem(&m, 3, &tilted(1500.0)), None);
}

/// A C-axis live-tool move (`rotary`) is stated in the part frame too: the
/// slowest-axis rule over the chord, as on the base.
#[test]
fn a_c_axis_move_keeps_the_slowest_axis_rule() {
    let m = router(XY, XY, Z);
    let mut mv = line([10.0, 0.0, -1.0], 4000.0);
    mv.rotary = Some(30.0);
    assert_eq!(
        feed_problem(&m, 7, &mv).as_deref(),
        Some("move 7 feeds 4000 mm/min, Z tops out at 1500")
    );
    mv.feed = Some(1500.0);
    assert_eq!(feed_problem(&m, 7, &mv), None);
}

/// An indexed four-side job: each side is a setup turned about X, and
/// its moves are already in that setup's frame with the tool upright (no
/// pose, or a vertical one). Those keep the per-axis rule: a 1:10 slope
/// feeds 4000 on X/Y 4000, Z 1500.
#[test]
fn an_indexed_setups_upright_moves_keep_the_per_axis_rule() {
    let m = router(XY, XY, Z);
    let plain = line([10.0, 0.0, -1.0], 4000.0);
    assert_eq!(feed_problem(&m, 0, &plain), None, "no pose");
    let mut upright = plain;
    upright.axis = Some([0.0, 0.0, 1.0]);
    assert_eq!(
        feed_problem(&m, 0, &upright),
        None,
        "a stated vertical pose"
    );
    upright.feed = Some(4100.0);
    assert!(feed_problem(&m, 0, &upright).is_some_and(|p| p.contains("drives X at 4080")));
}
