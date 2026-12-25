//! The turning chain of #1973 (milestone 1): workholding that rides a
//! chain of rotaries - an A cradle carrying a C platter - in place of
//! the one rotary line. A chain of one link is the one-rotary law, word
//! for word; the chain places a point by turning it about the child
//! line first, then about the parent line, each line where the machine
//! file's tree puts it at home.
//! Provenance: our own fixtures; the rigid transform is the textbook
//! composition of rotations about fixed lines (Rodrigues' formula;
//! Craig, "Introduction to Robotics", product of joint transforms).
//!
//! Gate map (M4.4): covers camcraft_sim::verify (workholding, turning_chain).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::fixture::FixtureBox;
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{
    bands_vs_workholding, rapids_vs_workholding, ChainLink, RotaryAxis, ToolGeom, TurningChain, Workholding,
};

fn tool() -> ToolGeom {
    ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 15.0,
        shank_radius: 3.0,
        shank_len: 20.0,
        holder_radius: 10.0,
        holder_len: 30.0,
    }
}

/// The tip and the radial pose at azimuth `deg` about world x.
fn at(x: f64, rho: f64, deg: f64) -> (Point3, [f64; 3]) {
    let (s, c) = deg.to_radians().sin_cos();
    (Point3::new(x, rho * c, rho * s), [0.0, c, s])
}

/// Pass at -40 deg, radial retract, index under the bar to -140 deg in
/// 2-deg chords, radial plunge back (the posed-fixture suite's link).
fn link_under_the_bar() -> Toolpath {
    let mut v = Vec::new();
    let (a, pa) = at(0.0, 6.0, -40.0);
    let (b, _) = at(0.0, 25.0, -40.0);
    v.push(Move::new(MoveKind::Feed, a, b, Some(500.0)).with_axis(pa));
    let mut prev = b;
    for k in 1..=50 {
        let (p, q) = at(0.0, 25.0, -40.0 - 2.0 * k as f64);
        v.push(Move::new(MoveKind::Rapid, prev, p, None).with_axis(q));
        prev = p;
    }
    let (c, pc) = at(0.0, 6.0, -140.0);
    v.push(Move::new(MoveKind::Plunge, prev, c, Some(100.0)).with_axis(pc));
    Toolpath::new(v)
}

fn bar_axis() -> RotaryAxis {
    RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir: [1.0, 0.0, 0.0] }
}

const SPINDLE: Option<(f64, f64)> = Some((40.0, 50.0));

#[test]
fn a_one_link_chain_judges_exactly_as_the_one_rotary_line() {
    let path = link_under_the_bar();
    let one = TurningChain::one("A", bar_axis());
    assert_eq!(one.links.len(), 1);
    assert_eq!(one.single(), Some(bar_axis()), "one link and no track is the one-rotary line");
    // A fixed table under the bar (clear in the machine frame, struck in
    // the path frame) and a fixed box above it (struck on the machine).
    let table = [FixtureBox { min: Point3::new(-50.0, -100.0, -200.0), max: Point3::new(50.0, 100.0, -40.0) }];
    let above = [FixtureBox { min: Point3::new(-5.0, -8.0, 70.0), max: Point3::new(5.0, 8.0, 80.0) }];
    let mut struck = 0;
    for fixed in [&table[..], &above[..]] {
        for turning in [&[][..], &above[..]] {
            let line = Workholding { a_turn_short: false, turning, fixed, axis: Some(bar_axis()), chain: None };
            let chain = Workholding { a_turn_short: false, turning, fixed, axis: None, chain: Some(&one) };
            assert_eq!(line.rotary(), chain.rotary());
            for spindle in [None, SPINDLE] {
                let r = rapids_vs_workholding(&path, &tool(), &line, spindle);
                assert_eq!(r, rapids_vs_workholding(&path, &tool(), &chain, spindle), "rapids {spindle:?}");
                let b = bands_vs_workholding(&path, &tool(), &line, spindle, 0.01);
                assert_eq!(b, bands_vs_workholding(&path, &tool(), &chain, spindle, 0.01), "bands {spindle:?}");
                struck += r.len() + b.len();
            }
        }
    }
    assert!(struck > 0, "the comparison must include struck moves");
}

/// An A cradle about +X whose line stands 40 mm over the C platter's
/// centre (the WCS origin), carrying a C about +Z through that centre:
/// the machine file's C `offset` is (0, 0, -40) from the A pivot.
fn ac() -> TurningChain {
    TurningChain {
        links: vec![
            ChainLink { name: "A".into(), line: RotaryAxis { origin: Point3::new(0.0, 0.0, 40.0), dir: [1.0, 0.0, 0.0] } },
            ChainLink { name: "C".into(), line: RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir: [0.0, 0.0, 1.0] } },
        ],
        track: Vec::new(),
    }
}

fn near(p: Option<Point3>, want: Point3) -> bool {
    p.is_some_and(|p| (p.x - want.x).hypot(p.y - want.y).hypot(p.z - want.z) < 1e-9)
}

#[test]
fn the_chain_turns_a_point_about_the_child_line_first_then_the_parent() {
    let c = ac();
    let q = std::f64::consts::FRAC_PI_2;
    assert!(c.single().is_none(), "two links are no one-rotary line");
    // Home: nothing moves.
    assert!(near(c.place(&[0.0, 0.0], Point3::new(10.0, 0.0, 0.0)), Point3::new(10.0, 0.0, 0.0)));
    // C alone: a quarter turn about the platter's centre line.
    assert!(near(c.place(&[0.0, q], Point3::new(10.0, 0.0, 0.0)), Point3::new(0.0, 10.0, 0.0)));
    // A alone: the platter centre swings about the line 40 mm above it.
    assert!(near(c.place(&[q, 0.0], Point3::new(0.0, 0.0, 0.0)), Point3::new(0.0, 40.0, 40.0)));
    // Both: C carries (10,0,0) to (0,10,0), then A swings it about its line.
    assert!(near(c.place(&[q, q], Point3::new(10.0, 0.0, 0.0)), Point3::new(0.0, 40.0, 50.0)));
    // A joint list that does not match the links places nothing.
    assert!(c.place(&[q], Point3::new(0.0, 0.0, 0.0)).is_none());
    assert!(c.place(&[f64::NAN, 0.0], Point3::new(0.0, 0.0, 0.0)).is_none());
}
