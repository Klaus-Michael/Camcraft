//! #7523 slice 2: Rotary Flow takes a flat end mill and a bull nose.
//!
//! The ball plans the flow passes; each point is seated for the real
//! cutter on the pose the kind gives it (the radial, or a flat's own
//! normal and the blends beside it). Every program here is read by the
//! suite's own oracle (`flat_tool_oracle`: the cutter's signed depth over
//! the facets, none of the kernel's code) on a round bar, an oval bar, a
//! flatted bar and a turned bar with a taper and a shoulder: no cut goes
//! deeper than the seat's proof allows, no rapid touches the part, and
//! the cuts rest on it. The same ball program read as the flat tool
//! gouges where the part is not a cylinder: the seat is what keeps it
//! out. Over a flat the cutter crosses in one chord under one pose.
//!
//! Lane shape: the chord law runs by default; the oracle reads ride the
//! heavy lane (release, about two minutes on 32 threads).
//!
//! Provenance: our own fixtures (bars of round, elliptical, stadium and
//! stepped section).
//! Gate map (#7523): covers camcraft_motion::multiaxis
//! (rotary_flow_shaped, rotary_flow_letters, rotary_parallel_shaped,
//! rotary_shaped_drop).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{rotary_flow, rotary_flow_shaped, AxisControl, ShapedCutter, ShapedOptions};
use camcraft_motion::tools::{Tool, ToolKind};

use crate::fixture::*;
use crate::flat_tool_oracle::{read, Cut, Reading, STANDOFF};

/// The deepest a proved cut may go (the seat's depth and its tenth of a
/// micron narrower cutter), and the oracle's own slack: a sample's split
/// and the furthest a cutter point moves between samples.
const PROVED: f64 = 0.002 + 1.01e-4;
const STEP: f64 = 0.01;
const NONE: ShapedOptions = ShapedOptions { wrap: false, leave: 0.0, avoid: false, stepdown: false, pass_lead: false };

/// A 3 mm cutter: a flat end mill (`corner` 0) or a bull nose, its shank
/// `shank` wide from `flute` up.
fn tool(corner: f64, shank: f64, flute: f64) -> Tool {
    let mut t = ball(3.0);
    (t.kind, t.corner_r, t.shank_d, t.flute_len) = (if corner > 0.0 { ToolKind::BullNose } else { ToolKind::EndMill }, corner, shank, flute);
    t
}

/// A bar about world Z from `z0` to `z1` whose section at `z` is
/// `at(z, k)` for `k` in `0..n` (closed), and its section loop at `z`.
fn bar(n: usize, zs: &[f64], at: &dyn Fn(f64, usize) -> Point3) -> Vec<Triangle> {
    let mut t = Vec::new();
    for w in zs.windows(2) {
        for k in 0..n {
            let (a0, b0, a1, b1) = (at(w[0], k), at(w[0], (k + 1) % n), at(w[1], k), at(w[1], (k + 1) % n));
            t.push(Triangle::new(a0, b0, b1));
            t.push(Triangle::new(a0, b1, a1));
        }
    }
    t
}

fn loop_at(n: usize, z: f64, at: &dyn Fn(f64, usize) -> Point3) -> Vec<Point3> {
    (0..=n).map(|k| at(z, k % n)).collect()
}

/// An ellipse of half axes 7 and 5.
fn oval(z: f64, k: usize) -> Point3 {
    let t = TAU * k as f64 / 96.0;
    p3(7.0 * t.cos(), 5.0 * t.sin(), z)
}

fn round(z: f64, k: usize) -> Point3 {
    gp(6.0, TAU * k as f64 / 96.0, z)
}

/// A stadium: two half circles of radius 6 on centres 8 mm either side
/// of the axis, joined by two flats.
const ARC: usize = 24;
fn stadium(z: f64, k: usize) -> Point3 {
    let (half, j) = (k / (ARC + 1), k % (ARC + 1));
    let (cx, a0) = if half == 0 { (8.0, -0.25 * TAU) } else { (-8.0, 0.25 * TAU) };
    let a = a0 + 0.5 * TAU * j as f64 / ARC as f64;
    p3(cx + 6.0 * a.cos(), 6.0 * a.sin(), z)
}

/// The turned bar's radius at `z`: R 6, a taper to R 5, then a shoulder
/// down to R 4.
fn turned_r(z: f64) -> f64 {
    match z {
        z if z <= 4.0 => 6.0,
        z if z <= 6.0 => 6.0 - 0.5 * (z - 4.0),
        z if z < 8.0 => 5.0,
        _ => 4.0,
    }
}

/// The turned bar: its rings, with the shoulder's face at z 8.
fn turned() -> Vec<Triangle> {
    let ring = |r: f64, z: f64, k: usize| gp(r, TAU * k as f64 / 96.0, z);
    let mut t = Vec::new();
    for (z0, r0, z1, r1) in [(0.0, 6.0, 4.0, 6.0), (4.0, 6.0, 6.0, 5.0), (6.0, 5.0, 8.0, 5.0), (8.0, 5.0, 8.0, 4.0), (8.0, 4.0, 12.0, 4.0)] {
        for k in 0..96 {
            let (a0, b0, a1, b1) = (ring(r0, z0, k), ring(r0, z0, k + 1), ring(r1, z1, k), ring(r1, z1, k + 1));
            t.push(Triangle::new(a0, b0, b1));
            t.push(Triangle::new(a0, b1, a1));
        }
    }
    t
}

fn turned_loop(z: f64) -> Vec<Point3> {
    ring(96, turned_r(z), z)
}

fn shaped(t: &Tool) -> (ShapedCutter, Cut) {
    let cut = ShapedCutter::of("Rotary Flow", t).expect("a flat or bull-nose cutter");
    (cut, Cut { r: cut.radius, corner: cut.corner, shank_r: 0.5 * t.shank_d, flute: t.flute_len })
}

/// The seated program of `t` over the band between `chains`.
fn flow_with(t: &Tool, chains: &[Vec<Point3>], facets: &[Triangle]) -> Toolpath {
    let mut p = params(t, Some(1.0));
    p.clearance = 16.0;
    let (cut, _) = shaped(t);
    rotary_flow_shaped(chains, facets, &stated_axis(), &p, &AxisControl::default(), (&cut, NONE)).unwrap_or_else(|e| panic!("the band plans and the seat proves it: {e}"))
}

/// The ball program of the same diameter, posed the same way.
fn ball_flow(chains: &[Vec<Point3>], facets: &[Triangle]) -> Toolpath {
    let t = ball(3.0);
    let mut p = params(&t, Some(1.0));
    p.clearance = 16.0;
    rotary_flow(chains, facets, &stated_axis(), &p, &AxisControl::default()).expect("the ball's band")
}

/// The program is within the proof, its rapids clear, and its cuts rest
/// on the part.
fn proved(name: &str, r: Reading) {
    assert!(r.cut <= PROVED, "{name}: move {} goes {:.5} mm into the part", r.at, r.cut);
    assert!(r.rapid <= 0.0, "{name}: a rapid goes {:.5} mm into the part", r.rapid);
    assert!(r.touching > 50, "{name}: only {} cutting moves touch the part", r.touching);
}

fn every_tool(name: &str, chains: &[Vec<Point3>], facets: &[Triangle]) {
    for (what, t) in [("flat", tool(0.0, 3.0, 30.0)), ("bull nose", tool(0.5, 3.0, 30.0))] {
        let path = flow_with(&t, chains, facets);
        let (_, cut) = shaped(&t);
        proved(&format!("{name}, {what}"), read(&path, facets, &cut, STEP));
        assert!(path.notes.iter().any(|n| n.contains("Rotary Flow: cut with")), "{:?}", path.notes);
    }
}

#[test]
#[ignore = "heavy lane: release --ignored (the gouge oracle reads every move of the program against every facet near it, minutes in debug)"]
fn a_flat_end_mill_and_a_bull_nose_flow_the_round_bar_within_the_proof() {
    let at: &dyn Fn(f64, usize) -> Point3 = &round;
    every_tool("round bar", &[loop_at(96, 3.0, at), loop_at(96, 9.0, at)], &bar(96, &[0.0, 3.0, 9.0, 12.0], at));
}

#[test]
#[ignore = "heavy lane: release --ignored (the gouge oracle reads every move of the program against every facet near it, minutes in debug)"]
fn a_flat_end_mill_and_a_bull_nose_flow_the_oval_bar_within_the_proof() {
    let at: &dyn Fn(f64, usize) -> Point3 = &oval;
    every_tool("oval bar", &[loop_at(96, 3.0, at), loop_at(96, 9.0, at)], &bar(96, &[0.0, 3.0, 9.0, 12.0], at));
}

#[test]
#[ignore = "heavy lane: release --ignored (the gouge oracle reads every move of the program against every facet near it, minutes in debug)"]
fn a_flat_end_mill_and_a_bull_nose_flow_the_flatted_bar_within_the_proof() {
    let at: &dyn Fn(f64, usize) -> Point3 = &stadium;
    let n = 2 * (ARC + 1);
    every_tool("flatted bar", &[loop_at(n, 3.0, at), loop_at(n, 9.0, at)], &bar(n, &[0.0, 3.0, 9.0, 12.0], at));
}

/// The band runs down a taper and over a shoulder's wall: the rim rests
/// on the high side and the cutter lifts over the edge.
#[test]
#[ignore = "heavy lane: release --ignored (the gouge oracle reads every move of the program against every facet near it, minutes in debug)"]
fn a_flat_end_mill_and_a_bull_nose_flow_down_the_taper_and_the_shoulder_within_the_proof() {
    every_tool("turned bar", &[turned_loop(1.0), turned_loop(11.0)], &turned());
}

/// A shank wider than a short flute reaches the shoulder before the
/// flute does.
#[test]
#[ignore = "heavy lane: release --ignored (the gouge oracle reads every move of the program against every facet near it, minutes in debug)"]
fn a_wider_shank_is_kept_off_the_shoulder() {
    let t = tool(0.5, 4.8, 2.5);
    let facets = turned();
    let path = flow_with(&t, &[turned_loop(1.0), turned_loop(11.0)], &facets);
    let (_, cut) = shaped(&t);
    proved("wider shank", read(&path, &facets, &cut, STEP));
}

/// The oracle sees what the seat keeps out: the ball's own program, read
/// as the flat tool, puts the face into the taper and the shoulder. (On
/// the round and flatted bars the ball's tip is where the face rests,
/// so the seat moves little there.)
#[test]
#[ignore = "heavy lane: release --ignored (the gouge oracle reads every move of the program against every facet near it, minutes in debug)"]
fn the_ball_program_read_as_a_flat_tool_gouges_where_the_seat_lifts_it() {
    for (what, t) in [("flat", tool(0.0, 3.0, 30.0)), ("bull nose", tool(0.5, 3.0, 30.0))] {
        let (_, cut) = shaped(&t);
        let facets = turned();
        let r = read(&ball_flow(&[turned_loop(1.0), turned_loop(11.0)], &facets), &facets, &cut, 0.05);
        assert!(r.cut > 0.05, "{what}: the ball's tips read as this tool go only {:.4} mm in", r.cut);
    }
}

/// Over a flat the flat end mill crosses in ONE chord under the flat's
/// own normal, as the ball does (#7169 Route A): the seat's pieces are
/// joined again.
#[test]
fn a_flat_end_mill_crosses_each_flat_in_one_chord_under_one_held_pose() {
    let st: &dyn Fn(f64, usize) -> Point3 = &stadium;
    let n = 2 * (ARC + 1);
    let path = flow_with(&tool(0.0, 3.0, 30.0), &[loop_at(n, 3.0, st), loop_at(n, 9.0, st)], &bar(n, &[0.0, 3.0, 9.0, 12.0], st));
    // A pass opens with one plunge, which the seat may state in pieces.
    let plunges = path.moves.windows(2).filter(|w| w[0].kind != MoveKind::Plunge && w[1].kind == MoveKind::Plunge).count();
    assert!(plunges >= 5, "the band holds {plunges} passes");
    let mut prev: Option<[f64; 3]> = None;
    let mut crossings = 0;
    for m in &path.moves {
        let (a0, a1) = (prev.or(m.axis), m.axis.expect("posed"));
        prev = Some(a1);
        // A chord on a flat: the tip over the flat's plane (y = +-6, the
        // ball's push-out standing it at most STANDOFF off) at both ends,
        // level, the pose its normal (+-Y).
        let on = |q: Point3| (0.0..=STANDOFF).contains(&(q.y.abs() - 6.0));
        if m.kind != MoveKind::Feed || !(on(m.from) && on(m.to)) || (m.from.y - m.to.y).abs() > 1e-9 || m.from == m.to {
            continue;
        }
        let Some(a0) = a0 else { continue };
        assert!(a1[0].abs() < 1e-9 && a1[2].abs() < 1e-9 && (a1[1] - m.to.y.signum()).abs() < 1e-9, "the pose over a flat is its normal: {a1:?}");
        // The flat's normal is the letters' pole here: the turn onto it
        // stops 1e-8 rad short (`rotary_flow_letters`, #8554), no more.
        let (a, b) = (p3(a0[0], a0[1], a0[2]), p3(a1[0], a1[1], a1[2]));
        let turn = a.cross(b).dot(a.cross(b)).sqrt().atan2(a.dot(b));
        assert!(turn < 1.1e-8,"a chord over a flat turns no pose: {a0:?} -> {a1:?}");
        let length = ((m.to.x - m.from.x).powi(2) + (m.to.y - m.from.y).powi(2) + (m.to.z - m.from.z).powi(2)).sqrt();
        assert!(length > 0.9 * 16.0, "a chord over a flat crosses {length:.3} mm of the 16 mm flat");
        crossings += 1;
    }
    assert_eq!(crossings, 2 * plunges, "each pass crosses each flat once: {crossings} chords over {plunges} passes");
}

/// Each turn cut at the letters' pole on a real program: the flip (a
/// move that turns 2e-8 rad across the pole and does not travel) stands
/// on the line of the turn it cuts at the same share of that turn as its
/// pose stands on the arc. The stadium turned 3 degrees puts the pole
/// inside its arcs' turns, off their middles (on its flats the pole is
/// at a turn's end).
#[test]
fn each_pole_flip_stands_where_its_pose_does_on_the_turn() {
    let (s, c) = 3f64.to_radians().sin_cos();
    let turned = |z: f64, k: usize| {
        let q = stadium(z, k);
        p3(c * q.x - s * q.y, s * q.x + c * q.y, z)
    };
    let st: &dyn Fn(f64, usize) -> Point3 = &turned;
    let n = 2 * (ARC + 1);
    for t in [tool(0.0, 3.0, 30.0), tool(0.5, 3.0, 30.0)] {
        let path = flow_with(&t, &[loop_at(n, 3.0, st), loop_at(n, 9.0, st)], &bar(n, &[0.0, 3.0, 9.0, 12.0], st));
        let ang = |a: Point3, b: Point3| a.cross(b).dot(a.cross(b)).sqrt().atan2(a.dot(b));
        let pose = |m: &camcraft_motion::cl::Move| m.axis.map(|a| p3(a[0], a[1], a[2])).expect("posed");
        let mut off_middle = 0;
        for (k, w) in path.moves.windows(4).enumerate() {
            let (before, first, flip, last) = (&w[0], &w[1], &w[2], &w[3]);
            // The flip: 2e-8 rad of turn across the pole (+-Y here).
            let flips = (1.9e-8..2.1e-8).contains(&ang(pose(first), pose(flip))) && pose(flip).y.abs() > 1.0 - 1e-9;
            // Cut inside the turn: both sides of the flip turn (a turn that
            // ends or starts on the pole is not cut there).
            let both = ang(pose(before), pose(first)) > 1e-9 && ang(pose(flip), pose(last)) > 1e-9;
            if flip.from != flip.to || !flips || !both || first.to != flip.from || last.from != flip.to || first.from == first.to {
                continue;
            }
            let (a, b) = (pose(before), pose(last));
            let line = last.to - first.from;
            let tip = (flip.to - first.from).dot(line) / line.dot(line);
            let share = ang(a, pose(flip)) / ang(a, b);
            assert!((tip - share).abs() < 1e-6, "move {}: the flip stands at {tip:.6} of its turn, its pose at {share:.6}", k + 2);
            off_middle += usize::from((share - 0.5).abs() > 0.05);
        }
        assert!(off_middle > 0, "the stadium cuts some turn at the pole off its middle");
    }
}
