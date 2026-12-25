//! The flat-face pose law of Rotary Flow (#7169, Route A slice 1): on a
//! stadium bar - two half-cylinders on offset centres joined by two
//! flats, the shape of the #7169 reporter's oval - a flow pass crosses
//! each flat in ONE straight chord under ONE pose (the flat's own
//! normal, so A holds still), the ball leaves no more stock on the flat
//! than the tolerance, and no move gouges. A round bar keeps its
//! program bit for bit (the digest).
//!
//! Every reading here is this file's own: the flat is the fixture's
//! own plane, the ball centre the move's tip backed off along its own
//! pose (the controller's blend between two poses), the clearance the
//! sim's exact segment-to-triangle law - never the planner's stations
//! or its oracle.
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_flow_flat,
//! rotary_flow_frame, rotary_flow_emit) on this crate's own fixtures.

use camcraft_motion::cl::{lattice, MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{AxisControl, RotaryFlowParams, rotary_flow};

use crate::fixture::*;

/// The stadium's half-cylinder radius.
pub(crate) const R_END: f64 = 19.0;
/// Half the flat's length: the half-cylinder centres stand at +-C on X.
pub(crate) const C: f64 = 25.7;
/// The stadium's centre stands this far off the rotary axis on Y, so
/// the two flats stand at different heights (the reporter's part).
pub(crate) const Y0: f64 = 0.3;
/// ... and 8.1 mm along the flats: the axis stands off the flats'
/// middles, so each flat spans about 96 degrees of A, unevenly about
/// its own normal (the reporter's part, read from its facets).
const X0: f64 = 8.1;
/// Facets on each half-cylinder.
pub(crate) const N_ARC: usize = 48;
/// The ball: 1/4 in.
pub(crate) const D: f64 = 6.35;

/// The stadium section, counter-clockwise from azimuth 0 (the middle of
/// the +X half-cylinder): no point repeated.
fn section(n_arc: usize) -> Vec<(f64, f64)> {
    let half = std::f64::consts::PI;
    let arc = |cx: f64, t0: f64, k: usize| {
        let t = t0 + half * k as f64 / n_arc as f64;
        (X0 + cx + R_END * t.cos(), Y0 + R_END * t.sin())
    };
    let mut s = Vec::with_capacity(2 * n_arc + 2);
    s.extend((0..=n_arc / 2).map(|k| arc(C, 0.0, k)));
    s.extend((0..=n_arc).map(|k| arc(-C, 0.5 * half, k)));
    s.extend((0..n_arc / 2).map(|k| arc(C, -0.5 * half, k)));
    s
}

/// The stadium's wall about world Z, from z0 to z1.
pub(crate) fn stadium(z0: f64, z1: f64, n_arc: usize) -> Vec<Triangle> {
    let s = section(n_arc);
    let mut t = Vec::with_capacity(2 * s.len());
    for k in 0..s.len() {
        let (a, b) = (s[k], s[(k + 1) % s.len()]);
        let (a0, b0) = (p3(a.0, a.1, z0), p3(b.0, b.1, z0));
        let (a1, b1) = (p3(a.0, a.1, z1), p3(b.0, b.1, z1));
        t.push(Triangle::new(a0, b0, b1));
        t.push(Triangle::new(a0, b1, a1));
    }
    t
}

/// The stadium's section loop at `z`, closed: a picked edge loop.
pub(crate) fn stadium_loop(z: f64, n_arc: usize) -> Vec<Point3> {
    let s = section(n_arc);
    (0..=s.len()).map(|k| p3(s[k % s.len()].0, s[k % s.len()].1, z)).collect()
}

pub(crate) fn flat_params(t: &camcraft_motion::tools::Tool) -> RotaryFlowParams<'_> {
    let mut p = params(t, Some(2.0));
    p.clearance = 65.0;
    p
}

fn stadium_path_of(n_arc: usize) -> (Toolpath, Vec<Triangle>) {
    let facets = stadium(0.0, 30.0, n_arc);
    let t = ball(D);
    let chains = vec![stadium_loop(8.0, n_arc), stadium_loop(22.0, n_arc)];
    let path = rotary_flow(&chains, &facets, &stated_axis(), &flat_params(&t), &AxisControl::default())
        .expect("the stadium band plans and the guard proves it");
    (path, facets)
}

fn stadium_path() -> (Toolpath, Vec<Triangle>) {
    stadium_path_of(N_ARC)
}

/// The flat a ball centre stands over, read off the fixture's own
/// section: `Some(+1)` the top flat, `Some(-1)` the bottom flat.
fn over_flat(c: Point3) -> Option<i32> {
    ((c.x - X0).abs() <= C + 1e-9).then_some(if c.y > Y0 { 1 } else { -1 })
}

/// The ball centre at fraction `u` of a straight move from pose `a0`
/// to `a1`: the tip straight, the pose the normalized linear blend
/// (the controller's TCP emulation the shipped posts write).
pub(crate) fn blended(from: Point3, to: Point3, a0: [f64; 3], a1: [f64; 3], u: f64, r: f64) -> Point3 {
    let l = [0, 1, 2].map(|k| a0[k] + (a1[k] - a0[k]) * u);
    let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
    p3(
        from.x + (to.x - from.x) * u + r * l[0] / n,
        from.y + (to.y - from.y) * u + r * l[1] / n,
        from.z + (to.z - from.z) * u + r * l[2] / n,
    )
}

/// Every feed move whose two ball centres stand over the same flat:
/// (flat, move index, its start pose, its end pose).
pub(crate) fn flat_moves(path: &Toolpath, r: f64) -> Vec<(i32, usize, [f64; 3], [f64; 3])> {
    let mut out = Vec::new();
    let mut prev: Option<[f64; 3]> = None;
    for (i, m) in path.moves.iter().enumerate() {
        let a1 = m.axis.or(prev).unwrap_or([0.0, 0.0, 1.0]);
        let a0 = prev.unwrap_or(a1);
        prev = Some(a1);
        if m.kind != MoveKind::Feed {
            continue;
        }
        let (c0, c1) = (blended(m.from, m.to, a0, a1, 0.0, r), blended(m.from, m.to, a0, a1, 1.0, r));
        let (Some(f0), Some(f1)) = (over_flat(c0), over_flat(c1)) else { continue };
        // A centre over the flat's span AND on its offset line: the
        // ball touches the flat there (not a link above it).
        let line = |c: Point3, f: i32| (f as f64 * (c.y - Y0) - (R_END + r)).abs() < 0.05;
        if f0 == f1 && line(c0, f0) && line(c1, f1) {
            out.push((f0, i, a0, a1));
        }
    }
    out
}

#[test]
fn a_flow_pass_crosses_each_flat_in_one_chord_under_one_held_pose() {
    let (path, _) = stadium_path();
    let r = 0.5 * D;
    let moves = flat_moves(&path, r);
    // Each ring pass crosses each flat: the passes are the plunges.
    let passes = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    assert!(passes >= 5, "the band holds {passes} passes");
    for flat in [1, -1] {
        let on: Vec<_> = moves.iter().filter(|m| m.0 == flat).collect();
        assert_eq!(on.len(), passes, "flat {flat}: {} chords over {passes} passes", on.len());
        for (_, i, a0, a1) in on {
            assert_eq!(a0, a1, "move {i} turns the pose over flat {flat}");
            // The pose is the flat's own normal: +-Y, no A turn.
            assert!(a1[0].abs() < 1e-9 && a1[2].abs() < 1e-9, "move {i} pose {a1:?}");
            assert!((a1[1] - flat as f64).abs() < 1e-9, "move {i} pose {a1:?}");
            // It spans the flat to within the walk's last halving at
            // each end: the rest of the flat's ends rides the blend's
            // first short chords (the stock pin reads them).
            let m = &path.moves[*i];
            let len = (m.to - m.from).dot(m.to - m.from).sqrt();
            assert!(len > 0.95 * 2.0 * C, "move {i} crosses {len:.3} mm of the {} mm flat", 2.0 * C);
        }
    }
}

#[test]
fn the_ball_leaves_no_more_than_the_tolerance_on_a_flat() {
    let (path, _) = stadium_path();
    let r = 0.5 * D;
    let tol = flat_params(&ball(D)).tolerance;
    let mut worst = f64::NEG_INFINITY;
    let mut prev: Option<[f64; 3]> = None;
    for m in &path.moves {
        let a1 = m.axis.or(prev).unwrap_or([0.0, 0.0, 1.0]);
        let a0 = prev.unwrap_or(a1);
        prev = Some(a1);
        if m.kind != MoveKind::Feed {
            continue;
        }
        for k in 0..=64 {
            let c = blended(m.from, m.to, a0, a1, k as f64 / 64.0, r);
            let Some(f) = over_flat(c) else { continue };
            // The stock the ball leaves on the flat under this centre:
            // its height over the fixture's own plane, less the ball.
            let lift = f as f64 * (c.y - Y0) - R_END - r;
            if lift < 0.5 {
                worst = worst.max(lift);
            }
        }
    }
    assert!(worst.is_finite(), "no move rode over a flat");
    assert!(worst <= tol, "the ball rides {worst:.4} mm over a flat, past the {tol} mm tolerance");
    assert!(worst >= -1e-6, "the ball dips {worst:.6} mm into a flat");
}

#[test]
fn the_stadium_program_never_gouges() {
    let (path, facets) = stadium_path();
    no_gouge(&path, &facets, 0.5 * D);
    no_swept_gouge(&path, &facets, 0.5 * D);
}

/// FNV-1a over the program on the CL's micron lattice: every move's
/// kind, ends, feed and pose, then the notes.
fn digest(path: &Toolpath) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |s: String| {
        for b in s.bytes().chain(*b"|") {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    for m in &path.moves {
        eat(format!("{:?}", m.kind));
        for q in [m.from, m.to] {
            eat(format!("{:.6}|{:.6}|{:.6}", lattice(q.x), lattice(q.y), lattice(q.z)));
        }
        eat(format!("{:?}", m.feed.map(lattice)));
        eat(format!("{:?}", m.axis.map(|a| a.map(lattice))));
    }
    for n in &path.notes {
        eat(n.clone());
    }
    h
}

#[test]
fn a_round_bar_keeps_its_program_bit_for_bit() {
    // A 72-sided Ø20 bar, 1/8 in ball: no face of it is a flat the
    // pose law freezes, so every pose stays the station radial and the
    // program is the one the kernel rode before the law.
    let facets = prism(72, 10.0, 0.0, 30.0);
    let t = ball(3.175);
    let mut p = params(&t, Some(1.0));
    p.clearance = 20.0;
    let chains = vec![ring(72, 10.0, 8.0), ring(72, 10.0, 22.0)];
    let path = rotary_flow(&chains, &facets, &stated_axis(), &p, &AxisControl::default()).unwrap();
    let d = digest(&path);
    assert_eq!(d, 0x5ca3ef9330f83887, "the round bar's program moved: {d:#x}");
}



/// A round bar of radius 15 along Z (z 0 to 30) with a D-flat y = 11
/// cut only over z 10 to 20, its two step faces fanned: a flat shorter
/// than the bar (the #7380 review's probe).
fn partial_d() -> (Vec<Triangle>, Vec<(f64, f64)>) {
    let rnd: Vec<(f64, f64)> = (0..240)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / 240.0;
            (15.0 * t.cos(), 15.0 * t.sin())
        })
        .collect();
    let xc = (15.0f64 * 15.0 - 121.0).sqrt();
    let mut dd: Vec<(f64, f64)> = rnd.iter().map(|&(x, y)| (x.clamp(-xc, xc), y.min(11.0))).collect();
    dd.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 1e-9);
    let wall = |s: &[(f64, f64)], z0: f64, z1: f64, f: &mut Vec<Triangle>| {
        for k in 0..s.len() {
            let (a, b) = (s[k], s[(k + 1) % s.len()]);
            f.push(Triangle::new(p3(a.0, a.1, z0), p3(b.0, b.1, z0), p3(b.0, b.1, z1)));
            f.push(Triangle::new(p3(a.0, a.1, z0), p3(b.0, b.1, z1), p3(a.0, a.1, z1)));
        }
    };
    let mut f = Vec::new();
    wall(&rnd, 0.0, 10.0, &mut f);
    wall(&dd, 10.0, 20.0, &mut f);
    wall(&rnd, 20.0, 30.0, &mut f);
    let mut cap = vec![(xc, 11.0)];
    cap.extend(rnd.iter().copied().filter(|p| p.1 >= 11.0));
    cap.push((-xc, 11.0));
    for z in [10.0, 20.0] {
        for w in cap.windows(2) {
            f.push(Triangle::new(p3(0.0, 11.0, z), p3(w[0].0, w[0].1, z), p3(w[1].0, w[1].1, z)));
        }
    }
    (f, rnd)
}

#[test]
fn a_flat_shorter_than_the_bar_holds_its_pose_only_over_its_own_length() {
    // Past the flat's ends the stock is round, and the radial pose was
    // clear there by construction: every feed whose ball ends outside
    // z 10 to 20 poses on the radial. Over the flat, the pose holds.
    let (facets, rnd) = partial_d();
    let ring = |z: f64| (0..=rnd.len()).map(|k| p3(rnd[k % rnd.len()].0, rnd[k % rnd.len()].1, z)).collect::<Vec<_>>();
    let t = ball(D);
    let mut p = params(&t, Some(2.0));
    p.tolerance = 0.05;
    p.clearance = 30.0;
    let path = rotary_flow(&[ring(2.0), ring(28.0)], &facets, &stated_axis(), &p, &AxisControl::default()).expect("the partial D plans and the guard proves it");
    let r = 0.5 * D;
    let (mut held, mut off) = (0, 0);
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        let a = m.axis.expect("a 4-axis pose");
        let c = p3(m.to.x + r * a[0], m.to.y + r * a[1], m.to.z + r * a[2]);
        let l = c.x.hypot(c.y);
        // The pose's turn off the radial, by its sine (no acos rounding).
        let dev = (c.x * a[1] - c.y * a[0]).abs() / l;
        if !(10.0..=20.0).contains(&c.z) && (dev > 1e-9 || c.x * a[0] + c.y * a[1] < 0.0) {
            off += 1;
        }
        if (12.0..=18.0).contains(&c.z) && (a[1] - 1.0).abs() < 1e-12 && c.x.abs() > 1.0 {
            held += 1;
        }
    }
    assert_eq!(off, 0, "feeds past the flat's ends pose off the radial");
    assert!(held > 0, "no feed over the flat holds the flat's pose");
    no_gouge(&path, &facets, r);
    no_swept_gouge(&path, &facets, r);
}
