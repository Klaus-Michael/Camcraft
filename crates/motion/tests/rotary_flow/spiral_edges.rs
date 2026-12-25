//! #7388: the Spiral link reaches BOTH guides of a full band. The wind
//! alone climbs one stepover over its first revolution and stands one
//! stepover short over its last, so its first and last half turns
//! left a wedge of stock up to one stepover wide on each edge. The
//! kernel now closes each edge with a ring along its guide, joined to
//! the wind without a retract.
//!
//! The pins, on a stadium wall (two flats, two round ends - the
//! reporter's oval section) with its two closed boundary loops picked:
//! - every 5 degree azimuth bin holds a cut within half a stepover of
//!   EACH guide, the swept-ball and station gouge reads hold, and the
//!   band is still one plunge in and one feed out;
//! - the Lap link (SpiralLap) on the same full band, and the Spiral
//!   link on an open band (half rings, the pass family), are the programs the
//!   kernel wrote before the rings: digests read off that kernel.
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_flow_spiral's
//! edge rings) on this crate's own fixtures.

use camcraft_motion::cl::{MoveKind, Toolpath, lattice};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{AxisControl, RotaryLinkStyle, rotary_flow};

use crate::fixture::*;

/// The stadium: round ends of radius `R` centred at x = +-`A`, joined
/// by two flats, each flat ONE edge (as the real part's).
const R: f64 = 6.0;
const A: f64 = 8.0;
const ARC_N: usize = 24;
const Z1: f64 = 16.0;
const STEP: f64 = 2.0;

/// The stadium section, counterclockwise from the right end's bottom.
fn section() -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for (cx, a0) in [(A, -TAU / 4.0), (-A, TAU / 4.0)] {
        for i in 0..=ARC_N {
            let a = a0 + std::f64::consts::PI * i as f64 / ARC_N as f64;
            out.push((cx + R * a.cos(), R * a.sin()));
        }
    }
    out
}

/// The stadium wall about world Z from 0 to `Z1`: an open channel, as
/// the suite's other walls (the facets are the gouge oracle).
fn wall() -> Vec<Triangle> {
    let s = section();
    let m = s.len();
    let at = |j: usize, z: f64| p3(s[j % m].0, s[j % m].1, z);
    let mut t = Vec::with_capacity(2 * m);
    for j in 0..m {
        t.push(Triangle::new(at(j, 0.0), at(j + 1, 0.0), at(j + 1, Z1)));
        t.push(Triangle::new(at(j, 0.0), at(j + 1, Z1), at(j, Z1)));
    }
    t
}

/// The wall's boundary loop at `z`, its closing vertex repeated (a
/// picked closed loop as the resolver hands it over, #7381).
fn rim(z: f64) -> Vec<Point3> {
    let s = section();
    (0..=s.len()).map(|j| p3(s[j % s.len()].0, s[j % s.len()].1, z)).collect()
}

fn run(chains: &[Vec<Point3>], style: RotaryLinkStyle) -> Toolpath {
    run_on(chains, &wall(), style)
}

fn run_on(chains: &[Vec<Point3>], facets: &[Triangle], style: RotaryLinkStyle) -> Toolpath {
    let tool = ball(6.0);
    let mut q = params(&tool, Some(STEP));
    q.clearance = 30.0;
    q.link_style = style;
    rotary_flow(chains, facets, &stated_axis(), &q, &AxisControl::default()).unwrap()
}

/// Per 5 degree azimuth bin, the axial distance from the guide at `z`
/// to the nearest cut: every cutting move (the exit's feed out and the
/// plunge excluded) sampled every 0.25 mm. The pose is radial, so the
/// tip's station is the ball center's.
fn reach(path: &Toolpath, z: f64) -> Vec<f64> {
    let mut best = vec![f64::INFINITY; 72];
    let cuts = &path.moves[..path.moves.len().saturating_sub(1)];
    for m in cuts.iter().filter(|m| m.kind == MoveKind::Feed) {
        let d = m.to - m.from;
        let n = (d.dot(d).sqrt() / 0.25).ceil().max(1.0) as usize;
        for i in 0..=n {
            let f = i as f64 / n as f64;
            let q = p3(m.from.x + d.x * f, m.from.y + d.y * f, m.from.z + d.z * f);
            let bin = ((q.y.atan2(q.x).rem_euclid(TAU) / TAU * 72.0) as usize).min(71);
            best[bin] = best[bin].min((q.z - z).abs());
        }
    }
    best
}

/// FNV-1a over the program on the CL's micron lattice: every move's
/// kind, ends, feed and pose, then the notes.
fn digest(path: &Toolpath) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |s: String| {
        for b in s.bytes().chain(*b"|") {
            h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    };
    for m in &path.moves {
        let p = |q: Point3| format!("{:.6},{:.6},{:.6}", lattice(q.x), lattice(q.y), lattice(q.z));
        eat(format!("{:?}", m.kind));
        eat(p(m.from));
        eat(p(m.to));
        eat(format!("{:?}", m.feed.map(lattice)));
        eat(format!("{:?}", m.axis.map(|a| a.map(lattice))));
        eat(format!("{:?}", m.rotary.map(lattice)));
    }
    for n in &path.notes {
        eat(n.clone());
    }
    h
}

#[test]
fn a_full_band_spiral_reaches_both_guides() {
    let path = run(&[rim(0.0), rim(Z1)], RotaryLinkStyle::Spiral);
    no_gouge(&path, &wall(), 3.0);
    no_swept_gouge(&path, &wall(), 3.0);
    let count = |k: MoveKind| path.moves.iter().filter(|m| m.kind == k).count();
    assert_eq!(count(MoveKind::Plunge), 1, "the band re-entered: {:?}", path.notes);
    assert_eq!(count(MoveKind::Rapid), 1, "the band indexed mid-pass: {:?}", path.notes);
    assert!(
        path.notes.iter().any(|n| n.contains("one continuous spiral of 8 revolutions")
            && n.ends_with(", closed by a ring on each edge")),
        "the full band did not take the spiral: {:?}",
        path.notes
    );
    // Before #7388 the entry guide read up to a stepover over half the
    // azimuth bins (the first turn climbing off it), the exit guide the
    // mirror.
    for (edge, z) in [("entry", 0.0), ("exit", Z1)] {
        let far: Vec<String> = reach(&path, z)
            .iter()
            .enumerate()
            .filter(|(_, d)| **d > 0.5 * STEP)
            .map(|(i, d)| format!("{} deg: {d:.2}", i * 5))
            .collect();
        assert!(far.is_empty(), "the {edge} guide stands off the cut: {far:?}");
    }
}

#[test]
fn the_lap_link_and_open_bands_are_the_programs_before_the_rings() {
    // The Lap link on the same full band never reaches the spiral.
    let lap = run(&[rim(0.0), rim(Z1)], RotaryLinkStyle::SpiralLap);
    // Its program is the flat-face law's since #7344 (one chord a flat
    // of the stadium), so the gouge reads stand beside the digest.
    no_gouge(&lap, &wall(), 3.0);
    no_swept_gouge(&lap, &wall(), 3.0);
    let lap = digest(&lap);
    // An open band - half rings on a round wall - takes the pass family
    // under the Spiral link.
    let half = |z: f64| ring(180, 10.0, z)[..=90].to_vec();
    let open = run_on(&[half(0.0), half(Z1)], &prism(180, 10.0, 0.0, Z1), RotaryLinkStyle::Spiral);
    assert!(!open.notes.iter().any(|n| n.contains("continuous spiral")), "{:?}", open.notes);
    let open = digest(&open);
    // Read off the kernel without the rings (main 7a30cf27a; the Lap value
    // moved with #7278's pose-turn chord split, the open one did not).
    // The Lap value moved again with #7344's flat-face law, and with
    // nothing else: with the law off (`Basis::flats` none) this tree
    // still reads 0xc5065c8dd012cced, the value of main 83aab041c. The
    // open band is a round wall - no flat, the same program.
    assert_eq!((lap, open), (0xf02ca7f3fc906eb7, 0xda6dab59cdc16899), "a program moved: {lap:#x} {open:#x}");
}
