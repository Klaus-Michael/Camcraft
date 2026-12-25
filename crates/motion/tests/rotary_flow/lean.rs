//! The lean's poses at a pass's ends (#7342). With a lead, the tool
//! takes the pass's first cut pose in the air and plunges under it, so
//! the first cut chord turns only by the station step: a lead of 10 or
//! 20 degrees generates where the whole lean, turned inside the first
//! feed move, was refused by the swept-ball guard. On a machine with one
//! rotary the lead turns the tool about the part axis only, and a lag
//! cannot be framed. A program with no lean is the same, bit for bit
//! (its digest is pinned from main).
//!
//! Provenance: our own fixtures; nothing of vendor binaries.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::multiaxis::{rotary_flow, AxisControl, RotaryLead, RotaryLinkStyle};

use crate::fixture::*;
use crate::lobes::{oval_arcs, oval_strip};

fn lead(deg: f64) -> AxisControl {
    AxisControl { lead_deg: deg, lag_deg: 0.0, max_tilt_deg: Some(60.0) }
}

/// The angle between two poses, degrees.
fn turn(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos().to_degrees()
}

/// The largest turn of the pose over one feed move that touches the
/// part (not a plunge, a retract or a rapid).
fn max_cut_turn(path: &Toolpath) -> f64 {
    let mut worst = 0.0f64;
    for w in path.moves.windows(2) {
        if let (MoveKind::Feed, Some(a), Some(b)) = (w[1].kind, w[0].axis, w[1].axis)
            && (w[0].kind == MoveKind::Plunge || w[0].kind == MoveKind::Feed)
        {
            worst = worst.max(turn(a, b));
        }
    }
    worst
}

/// Every plunge arrives under a pose the tool already held on the
/// cylinder above: the move before it states the same pose.
fn plunges_turn_in_the_air(path: &Toolpath) {
    for (i, w) in path.moves.windows(2).enumerate() {
        if w[1].kind == MoveKind::Plunge {
            assert_eq!(w[0].axis, w[1].axis, "move {} plunges turning the axis", i + 1);
        }
    }
}

#[test]
fn a_lead_of_10_and_20_degrees_generates_on_the_oval() {
    let (facets, chains) = (oval_strip(), oval_arcs());
    let tool = ball(1.5);
    for deg in [10.0, 20.0, -10.0] {
        let q = params(&tool, Some(1.0));
        let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &lead(deg)).unwrap_or_else(|e| panic!("lead {deg}: {e}"));
        no_gouge(&path, &facets, 0.75);
        no_swept_gouge(&path, &facets, 0.75);
        plunges_turn_in_the_air(&path);
        let worst = max_cut_turn(&path);
        assert!(worst < deg.abs() * 0.5, "lead {deg}: a cut move turns {worst:.2} deg");
    }
    // The open pair's Spiral ramps across the band in the cut, and the
    // ramp's travel turns the lean with it: the swept-ball guard is the
    // real limit there. At 10 deg it refuses the ramp's feed move 35 by
    // name (0.760 mm off the part, inside the 0.750 ball) - past the
    // first pass, not at its first chord (main refused at move 3).
    let mut q = params(&tool, Some(1.0));
    q.link_style = RotaryLinkStyle::Spiral;
    let e = rotary_flow(&chains, &facets, &stated_axis(), &q, &lead(10.0)).expect_err("the Spiral ramp at 10 deg");
    let e = e.to_string();
    assert!(e.contains("move 35 (a feed move) sweeps the ball 0.7600 mm off the part") && e.contains("no clear path is proved"), "{e}");
}

#[test]
fn a_lead_of_10_and_20_degrees_generates_on_a_round_prism() {
    let facets = prism(720, 20.0, 0.0, 20.0);
    // Two arcs round the prism on its own vertices, 120 degrees long.
    let ring = |z: f64| (0..=240).step_by(40).map(|k| gp(20.0, k as f64 * TAU / 720.0, z)).collect::<Vec<_>>();
    let chains = vec![ring(4.0), ring(8.0)];
    let tool = ball(3.175);
    for deg in [10.0, 20.0] {
        let mut q = params(&tool, Some(1.0));
        q.clearance = 30.0;
        let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &lead(deg))
            .unwrap_or_else(|e| panic!("lead {deg}: {e}"));
        no_swept_gouge(&path, &facets, 3.175 * 0.5);
        plunges_turn_in_the_air(&path);
        assert!(max_cut_turn(&path) < deg * 0.5, "lead {deg}");
    }
}

#[test]
fn a_one_rotary_lead_turns_about_the_axis_only_and_a_lag_is_refused() {
    let (facets, chains) = (oval_strip(), oval_arcs());
    let tool = ball(1.5);
    let mut q = params(&tool, Some(1.0));
    q.lean_about_axis = true;
    let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &lead(15.0)).expect("a 4-axis lead");
    no_swept_gouge(&path, &facets, 0.75);
    let (mut leaned, mut prev) = (0, None);
    for (i, m) in path.moves.iter().enumerate() {
        let a = m.axis.expect("every move states a pose");
        // The stated axis is +Z: a turn about it keeps the pose square to Z.
        assert!(a[2].abs() < 1e-9, "move {i} tilts off the turn plane: {a:?}");
        let c = center_of(m, 0.75).expect("pose");
        let rho = (c.x * c.x + c.y * c.y).sqrt();
        let n = [c.x / rho, c.y / rho, 0.0];
        let off = turn(a, n);
        if m.kind == MoveKind::Feed && (off - 15.0).abs() < 1e-6 {
            leaned += 1;
            // The lead leans with the feed: the pose turns off the radial
            // about +Z the way the travel turns about it.
            if let Some(p) = prev {
                let t = c - p;
                let (lean, feed) = (n[0] * a[1] - n[1] * a[0], n[0] * t.y - n[1] * t.x);
                assert!(feed.abs() < 1e-9 || lean.signum() == feed.signum(), "move {i} leans against the feed: {lean} vs {feed}");
            }
        }
        prev = Some(c);
    }
    assert!(leaned > 20, "the cut moves lean 15 deg off the radial: {leaned}");
    let lag = AxisControl { lead_deg: 0.0, lag_deg: 5.0, max_tilt_deg: Some(60.0) };
    let e = rotary_flow(&chains, &facets, &stated_axis(), &q, &lag).expect_err("a 4-axis lag");
    assert!(e.to_string().contains("lean law cannot frame a pose"), "{e}");
}

/// FNV-1a over every move's Debug text (f64 prints round-trip exact):
/// kind, ends, feed, arc, pose.
fn digest(path: &Toolpath) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for m in &path.moves {
        for b in format!("{m:?}").bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

#[test]
fn a_program_with_no_lean_is_the_same_bit_for_bit() {
    // Digests read on main ffb3b69a85 (the kernel before #7342).
    let (facets, chains) = (oval_strip(), oval_arcs());
    let tool = ball(1.5);
    let mut got = Vec::new();
    for (style, shift) in [(RotaryLinkStyle::Lift, 0.0), (RotaryLinkStyle::Lift, 0.5), (RotaryLinkStyle::Spiral, 0.5)] {
        let mut q = params(&tool, Some(1.0));
        (q.link_style, q.lateral_shift) = (style, shift);
        let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).expect("no lean");
        got.push(digest(&path));
    }
    assert_eq!(got, MAIN, "digests {got:x?}");
}

const MAIN: [u64; 3] = [1694869716605045928, 8506854082361305914, 16045465501257728410];

/// A one-rotary lead on the round prism over the two guide `chains`:
/// the refusal, or "generated".
fn one_rotary_on_prism(chains: &[Vec<camcraft_motion::geometry::Point3>]) -> String {
    let facets = prism(720, 20.0, 0.0, 20.0);
    let tool = ball(3.175);
    let mut q = params(&tool, Some(1.0));
    (q.clearance, q.lean_about_axis) = (30.0, true);
    match rotary_flow(chains, &facets, &stated_axis(), &q, &lead(10.0)) {
        Ok(_) => "generated".into(),
        Err(e) => e.to_string(),
    }
}

/// A point on the 720-sided prism's skin at azimuth `th`, height `z`.
fn on_prism(th: f64, z: f64) -> camcraft_motion::geometry::Point3 {
    let half = TAU / 1440.0;
    let mid = ((th - half) / (2.0 * half)).round() * 2.0 * half + half;
    gp(20.0 * half.cos() / (th - mid).cos(), th, z)
}

#[test]
fn a_one_rotary_lead_reads_the_pass_turn_once_and_refuses_none_or_both() {
    // Two passes that run along the axis, wobbling a hair about it: no
    // turn to lead with - refused by name, never leaned to the side the
    // float noise of each chord picks.
    let side = 40.0 * TAU / 720.0;
    let axial = |th0: f64| (0..=12).map(|k| on_prism(th0 + 1e-7 * f64::from(k % 2), 4.0 + f64::from(k) * 0.5)).collect::<Vec<_>>();
    let got = one_rotary_on_prism(&[axial(0.0), axial(side)]);
    assert!(got.contains("runs along the part axis, with no turn about it to lead with"), "{got}");
    // An S-curve: the passes turn one way about the axis, then back.
    let s = |th0: f64| (0..=24).map(|k| on_prism(th0 + 0.3 * (f64::from(k) * TAU / 24.0).sin(), 4.0 + f64::from(k) * 0.25)).collect::<Vec<_>>();
    let got = one_rotary_on_prism(&[s(0.0), s(side)]);
    assert!(got.contains("turns both ways about the part axis"), "{got}");
    // A helix that turns one way leans on that side and generates.
    let h = |th0: f64| (0..=24).map(|k| on_prism(th0 + 0.05 * f64::from(k), 4.0 + f64::from(k) * 0.25)).collect::<Vec<_>>();
    assert_eq!(one_rotary_on_prism(&[h(0.0), h(side)]), "generated");
}

#[test]
fn a_one_rotary_lead_rides_a_full_band_lap_spiral_through_its_seam_ramps() {
    // The SpiralLap's seam ramps run nearly along the axis between two
    // ring passes: they keep the turn of the pass they join, never read
    // their own (which would refuse every ring band with "runs along the
    // part axis").
    let facets = prism(720, 20.0, 0.0, 20.0);
    let chains = vec![ring(720, 20.0, 4.0), ring(720, 20.0, 8.0)];
    let tool = ball(3.175);
    let mut q = params(&tool, Some(1.0));
    (q.clearance, q.lean_about_axis, q.link_style) = (30.0, true, RotaryLinkStyle::SpiralLap);
    let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &lead(4.0)).unwrap_or_else(|e| panic!("lead 4 on the lap spiral: {e}"));
    no_swept_gouge(&path, &facets, 3.175 * 0.5);
    assert!(path.moves.iter().all(|m| m.axis.is_some_and(|a| a[2].abs() < 1e-9)), "a pose tilts off the turn plane");
}

/// #7385 review follow-up: with a tangential lead on as well, the
/// lead-in's plunge arrives under the leaned pose the tool took in the
/// air, on one rotary and on two, and the lead's proof reads that turn.
#[test]
fn a_tangential_lead_in_turns_to_the_lean_in_the_air() {
    let (facets, chains) = (oval_strip(), oval_arcs());
    let tool = ball(1.5);
    for (about, radius, deg) in [(false, 0.4, 20.0), (true, 0.4, 20.0), (true, 1.0, 45.0)] {
        let mut q = params(&tool, Some(1.0));
        (q.lean_about_axis, q.pass_lead) = (about, RotaryLead::Tangential { radius });
        let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &lead(deg)).unwrap_or_else(|e| panic!("{about} {radius} {deg}: {e}"));
        no_swept_gouge(&path, &facets, 0.75);
        let leads = path.moves.windows(2).filter(|w| w[0].kind == MoveKind::Plunge && w[1].kind == MoveKind::Feed && w[0].axis == w[1].axis).count();
        assert!(leads > 0 && !path.notes.iter().any(|n| n.contains(" - 0 lead-ins")), "{about} {radius} {deg}: no lead-in written: {:?}", path.notes);
        plunges_turn_in_the_air(&path);
        // The turn before a plunge is about the ball centre, on the
        // cylinder: it keeps the centre of the rapid before it.
        for (i, w) in path.moves.windows(3).enumerate() {
            if w[2].kind == MoveKind::Plunge && w[1].kind == MoveKind::Rapid && w[0].axis != w[1].axis {
                let (a, b) = (center_of(&w[0], 0.75).expect("pose"), center_of(&w[1], 0.75).expect("pose"));
                assert!((a - b).dot(a - b).sqrt() < 1e-9, "move {}: the turn moves the ball centre", i + 2);
            }
        }
    }
}
