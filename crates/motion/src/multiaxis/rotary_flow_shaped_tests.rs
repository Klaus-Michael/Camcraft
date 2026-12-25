//! #7523 slice 2: the settings Rotary Flow does not prove for a flat or
//! bull-nose cutter are refused by name, and the seat's pieces of a held
//! chord are joined again only where the whole chord is proved.
//!
//! Provenance: our own fixtures (a turned bar, a slab).

use super::*;
use crate::multiaxis::rotary_shaped_drop::tests::turned_bar;
use crate::tools::Tool;

const NONE: ShapedOptions = ShapedOptions { wrap: false, leave: 0.0, avoid: false, stepdown: false, pass_lead: false };

fn axis_x() -> Axis {
    Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) }
}

fn flat_tool() -> Tool {
    crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("a catalog flat end mill")
}

fn params(t: &Tool) -> RotaryFlowParams<'_> {
    RotaryFlowParams {
        tool: t,
        stepover: Some(1.0),
        tolerance: 0.01,
        clearance: 20.0,
        retract: None,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        pass_lead: RotaryLead::None,
        lean_about_axis: false,
    }
}

fn refusal(p: &RotaryFlowParams<'_>, c: &AxisControl, o: ShapedOptions) -> String {
    let cut = ShapedCutter::of(KIND, p.tool).expect("a flat end mill");
    let bar = turned_bar(32);
    let ring = |x: f64| (0..=32).map(|k| Point3::new(x, 13.0 * (k as f64 * 0.2).cos(), 13.0 * (k as f64 * 0.2).sin())).collect::<Vec<_>>();
    rotary_flow_shaped(&[ring(12.0), ring(20.0)], &bar, &axis_x(), p, c, (&cut, o)).map(|_| ()).expect_err("refused").to_string()
}

/// Each unproved setting is refused before any planning, in the kind's
/// own words and with its fix.
#[test]
fn each_setting_the_seat_does_not_prove_is_refused_by_name() {
    let t = flat_tool();
    let base = params(&t);
    let c = AxisControl::default();
    let cases: [(&str, RotaryFlowParams<'_>, AxisControl, ShapedOptions); 7] = [
        ("a stock to leave", params(&t), c, ShapedOptions { leave: 0.2, ..NONE }),
        ("\"Do not touch\" items", params(&t), c, ShapedOptions { avoid: true, ..NONE }),
        ("a stepdown", params(&t), c, ShapedOptions { stepdown: true, ..NONE }),
        ("a pass lead", params(&t), c, ShapedOptions { pass_lead: true, ..NONE }),
        ("a pass lead", RotaryFlowParams { pass_lead: RotaryLead::Tangential { radius: 2.0 }, ..base }, c, NONE),
        ("a lateral shift", RotaryFlowParams { lateral_shift: 1.0, ..base }, c, NONE),
        ("a spiral link style", RotaryFlowParams { link_style: RotaryLinkStyle::Spiral, ..base }, c, NONE),
    ];
    for (what, p, c, o) in cases {
        let e = refusal(&p, &c, o);
        assert!(e.contains(&format!("Rotary Flow with a flat end mill: {what}")) && e.contains("is not proved for a flat or bull-nose tool yet"), "{what}: {e}");
    }
    let e = refusal(&RotaryFlowParams { link_style: RotaryLinkStyle::SpiralLap, ..base }, &c, NONE);
    assert!(e.contains("a spiral link style"), "{e}");
    for (lead, lag) in [(5.0, 0.0), (0.0, 5.0)] {
        let e = refusal(&base, &AxisControl { lead_deg: lead, lag_deg: lag, ..c }, NONE);
        assert!(e.contains("Rotary Flow with a flat end mill: a lead or lag angle"), "{e}");
    }
}

fn feed(from: Point3, to: Point3, a: Point3) -> Move {
    let mut m = Move::new(MoveKind::Feed, from, to, Some(400.0));
    m.axis = Some([a.x, a.y, a.z]);
    m
}

/// A held chord's pieces are one chord again where they stand in one
/// line under one pose and the whole chord is proved; a piece that bends,
/// turns, or would carry the cutter into the part keeps its own move.
#[test]
fn the_pieces_of_a_held_chord_are_joined_only_where_the_whole_is_proved() {
    let ax = axis_x();
    let at = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let up = at(0.0, 0.0, 1.0);
    let slab = [Triangle::new(at(-9.0, -9.0, 10.0), at(9.0, -9.0, 10.0), at(9.0, 9.0, 10.0)), Triangle::new(at(-9.0, -9.0, 10.0), at(9.0, 9.0, 10.0), at(-9.0, 9.0, 10.0))];
    let cut = ShapedCutter { radius: 3.0, corner: 0.0, shank_radius: 3.0, flute_len: 20.0 };
    let d = ShapedDrop::new(&slab, &ax, &cut).expect("drop");
    let seat = Seat { drop: &d, ax: &ax, r: 3.0, budget: 0.01, cut: &cut, rho: part_rho(&slab, &ax), depth: 0.002, kind: KIND, law: None };
    let on = |x: f64| at(x, 0.0, 10.0);
    let run = |pts: &[Point3], a: &[Point3]| {
        let mut ms = vec![feed(at(-6.0, 0.0, 20.0), pts[0], a[0])];
        ms.extend(pts.windows(2).zip(&a[1..]).map(|(w, &p)| feed(w[0], w[1], p)));
        join_held(&seat, ms).expect("joined")
    };
    let held = run(&[on(-6.0), on(-3.0), on(0.0), on(3.0)], &[up, up, up, up]);
    assert_eq!(held.len(), 2, "one chord across the slab: {held:?}");
    assert_eq!((held[1].from, held[1].to), (on(-6.0), on(3.0)));
    let bent = run(&[on(-6.0), on(-3.0), at(0.0, 0.5, 10.0), on(3.0)], &[up, up, up, up]);
    assert_eq!(bent.len(), 4, "a bend keeps its joint: {bent:?}");
    let tilt = Point3::new(0.0, 0.01f64.sin(), 0.01f64.cos());
    let turned = run(&[on(-6.0), on(-3.0), on(0.0), on(3.0)], &[up, up, tilt, tilt]);
    assert_eq!(turned.len(), 4, "a turn starts a new chord, and the turned one is not joined to the one after it: {turned:?}");
    // In line and under one pose, but the joined chord would rest the
    // face 0.01 mm inside the slab: proved pieces only.
    let low = |x: f64| at(x, 0.0, 9.99);
    let deep = run(&[low(-6.0), low(-3.0), low(0.0)], &[up, up, up]);
    assert_eq!(deep.len(), 3, "an unproved chord keeps its pieces: {deep:?}");
}
