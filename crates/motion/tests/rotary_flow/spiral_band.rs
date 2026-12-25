//! The #5584 continuous spiral on FULL bands: the two selected edges
//! close the band, so the Spiral link machines it as ONE curve - one
//! stepover of the band's division per revolution, one circulation
//! direction, entry on the first edge's guide point, exit on the
//! second edge, no lap seam, no link move, no wrap the long way round.
//! The pins: the retraction count is the minimum (one plunge in, one
//! feed out, #6323 - no mid-pass retract), the azimuth never steps
//! backwards, a turn never advances past the stepover in station, the
//! revolution parts' helix rides fitted G2/G3 arcs (the lobed band
//! stays chords), and the covered band keeps no uncut sliver at the
//! seam - shape-mask style, every surface sample within the scallop
//! law's own reach of some cut sweep.
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_flow_spiral,
//! rotary_flow_helix) on this crate's own fixtures.
//!

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{AxisControl, rotary_flow};

use crate::fixture::*;

/// A cylinder's wall about the stated axis (world Z): `n` side quads
/// from z0 to z1. An open channel by design - the kernel reads facets
/// as the gouge oracle, never as a wrap.
fn cylinder(n: usize, r: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let mut t = Vec::with_capacity(2 * n);
    for j in 0..n {
        let (t0, t1) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
        let (a0, a1) = (gp(r, t0, z0), gp(r, t1, z0));
        let (b0, b1) = (gp(r, t0, z1), gp(r, t1, z1));
        t.push(Triangle::new(a0, a1, b1));
        t.push(Triangle::new(a0, b1, b0));
    }
    t
}

/// The picked circle edge WITHOUT its closing vertex: `n` points, the
/// span short by one tessellation step - the seam gap a mesher's
/// open loop leaves, `r * TAU / n` of arc.
fn circle_open(n: usize, r: f64, v: f64) -> Vec<Point3> {
    (0..n)
        .map(|k| gp(r, TAU * k as f64 / n as f64, v))
        .collect()
}

/// An oval (a x b ellipse) wall about world Z, `n` vertices round.
fn oval(n: usize, a: f64, b: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let pt = |k: usize, z: f64| {
        let th = TAU * k as f64 / n as f64;
        Point3::new(a * th.cos(), b * th.sin(), z)
    };
    let mut t = Vec::with_capacity(2 * n);
    for k in 0..n {
        let k1 = (k + 1) % n;
        let (a0, a1) = (pt(k, z0), pt(k1, z0));
        let (b0, b1) = (pt(k, z1), pt(k1, z1));
        t.push(Triangle::new(a0, a1, b1));
        t.push(Triangle::new(a0, b1, b0));
    }
    t
}

/// The oval's boundary loop with its closing vertex: exact mesh
/// vertices, so every point is on the model.
fn oval_loop(n: usize, a: f64, b: f64, z: f64) -> Vec<Point3> {
    (0..=n)
        .map(|k| {
            let th = TAU * (k % n) as f64 / n as f64;
            Point3::new(a * th.cos(), b * th.sin(), z)
        })
        .collect()
}

/// The unwound azimuth a run of cut centers covers, summed step by
/// step: positive for a forward wind, negative for a backwards one.
fn wind(path: &Toolpath, r: f64) -> f64 {
    let centers: Vec<Point3> = path
        .moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .filter_map(|m| center_of(m, r))
        .collect();
    wound(&centers)
}

/// The largest backwards step of the unwound azimuth over the cut
/// centers: a wrap the long way round, or a seam walked against the
/// cut, shows here. "Forward" is the climb spiral's own circulation:
/// on these bands (first guide below the second, +v) the cut-sense law
/// (#6288) winds the climb spiral -theta, so a backwards step is a
/// +theta one.
fn worst_backstep(path: &Toolpath, r: f64) -> f64 {
    let mut worst = 0.0f64;
    let mut prev: Option<f64> = None;
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let Some(c) = center_of(m, r) else { continue };
        let (th, _) = cyl(c);
        if let Some(pt) = prev {
            let d = th - pt;
            let d = if d.abs() > std::f64::consts::PI {
                d - d.signum() * TAU
            } else {
                d
            };
            worst = worst.min(-d);
        }
        prev = Some(th);
    }
    worst
}

/// The station advance from one revolution to the next at the same
/// unwound azimuth: each cut center reads the station gap against the
/// center whose unwound azimuth stands closest to one whole turn
/// earlier. A turn past the stepover shows.
fn stepover_gaps(path: &Toolpath, r: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut unwound: Vec<(f64, f64)> = Vec::new();
    // The last move is the exit's feed out to clearance (#6323), no cut.
    let cuts = &path.moves[..path.moves.len().saturating_sub(1)];
    for m in cuts.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let Some(c) = center_of(m, r) else { continue };
        let (th_raw, _) = cyl(c);
        let (_, v) = cyl(c);
        let th = match unwound.last() {
            Some(&(pt, _)) => {
                let d = (th_raw - (pt % TAU)).rem_euclid(TAU);
                let d = if d > std::f64::consts::PI { d - TAU } else { d };
                pt + d
            }
            None => th_raw,
        };
        unwound.push((th, v));
    }
    for i in 0..unwound.len() {
        let mut best: Option<(f64, usize)> = None;
        let mut j = i;
        while j > 0 {
            j -= 1;
            let err = (unwound[i].0 - unwound[j].0 - TAU).abs();
            if err > 0.3 && unwound[i].0 - unwound[j].0 > TAU + 0.3 {
                break;
            }
            if best.is_none_or(|(be, _)| err < be) {
                best = Some((err, j));
            }
        }
        if let Some((err, j)) = best
            && err < 0.3
        {
            out.push((unwound[i].1 - unwound[j].1).abs());
        }
    }
    out
}

/// The distance from `p` to the segment `a -> b` (the coverage read).
fn point_seg(p: Point3, a: Point3, b: Point3) -> f64 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    let t = if l2 > 0.0 {
        ((p - a).dot(ab) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let d = p - Point3::new(a.x + ab.x * t, a.y + ab.y * t, a.z + ab.z * t);
    d.dot(d).sqrt()
}

/// The coverage read: the farthest any surface sample stands from the
/// nearest cut sweep (every non-rapid move's own chord flattening at
/// the CL's chord tol). The band's own scallop law bounds what a
/// covered sample may read; an uncut sliver reads a ball radius and
/// more.
fn max_gap(path: &Toolpath, samples: &[Point3]) -> f64 {
    let sweeps: Vec<(Point3, Point3)> = path
        .moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .flat_map(|m| m.segments3(0.0025))
        .collect();
    samples
        .iter()
        .map(|p| {
            sweeps
                .iter()
                .map(|(a, b)| point_seg(*p, *a, *b))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0f64, f64::max)
}

/// The band surface samples of the cylinder fixture: the full
/// azimuth, the full station range, fine enough that a sliver the
/// width of the seam region cannot hide between them.
fn cylinder_samples(n_th: usize, n_v: usize, r: f64, v0: f64, v1: f64) -> Vec<Point3> {
    (0..n_th)
        .flat_map(|i| {
            (0..=n_v).map(move |j| {
                gp(
                    r,
                    TAU * i as f64 / n_th as f64,
                    v0 + (v1 - v0) * j as f64 / n_v as f64,
                )
            })
        })
        .collect()
}

/// The band surface samples of the oval fixture.
fn oval_samples(n_th: usize, n_v: usize, a: f64, b: f64, z0: f64, z1: f64) -> Vec<Point3> {
    (0..n_th)
        .flat_map(|i| {
            (0..=n_v).map(move |j| {
                let th = TAU * i as f64 / n_th as f64;
                Point3::new(
                    a * th.cos(),
                    b * th.sin(),
                    z0 + (z1 - z0) * j as f64 / n_v as f64,
                )
            })
        })
        .collect()
}

/// The scallop law's own reach: how far a covered surface sample may
/// stand from the nearest sweep when the turns are `step` apart and
/// the ball rides `r + chord` off the wall.
fn scallop_reach(r: f64, chord: f64, step: f64) -> f64 {
    ((r + chord).powi(2) + (step * 0.5).powi(2)).sqrt() + 0.03
}

const TOL_CHORD: f64 = 0.01; // min(ARC_FIT_TOL, the 0.05 tolerance)

#[test]
fn the_cylinder_seam_band_machines_as_one_continuous_spiral() {
    // The full band: two closed rings at one radius, stations 0 and
    // 20 - the whole cylinder wall between them. Spiral machines it
    // as one curve: 10 revolutions at the 2.0 mm stepover, one plunge
    // in, one feed out (#6323), no mid-pass retract, no link move.
    let facets = cylinder(180, 10.0, 0.0, 20.0);
    let chains = vec![ring(180, 10.0, 0.0), ring(180, 10.0, 20.0)];
    let tool = ball(6.0);
    let mut q = params(&tool, Some(2.0));
    q.clearance = 20.0;
    q.link_style = camcraft_motion::multiaxis::RotaryLinkStyle::Spiral;
    let path = rotary_flow(
        &chains,
        &facets,
        &stated_axis(),
        &q,
        &AxisControl::default(),
    )
    .unwrap();
    no_gouge(&path, &facets, 3.0);
    no_swept_gouge(&path, &facets, 3.0);
    let plunges = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge)
        .count();
    assert_eq!(
        plunges, 1,
        "the spiral re-entered the band: {:?}",
        path.notes
    );
    let rapids = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid)
        .count();
    assert_eq!(rapids, 1, "the spiral indexed mid-pass: {:?}", path.notes);
    assert!(
        path.notes
            .iter()
            .any(|n| n.contains("one continuous spiral of 10 revolutions")),
        "the notes do not state the spiral: {:?}",
        path.notes
    );
    // One circulation direction: ten revolutions forward and the two
    // edge rings (#7388), and no step of the wind runs backwards.
    let w = wind(&path, 3.0);
    assert!(
        (w + 12.0 * TAU).abs() < 0.3,
        "the spiral wound {w:.3} rad, not ten revolutions and two rings"
    );
    assert!(
        worst_backstep(&path, 3.0) > -1e-4,
        "the wind stepped backwards"
    );
    // Each revolution advances one stepover in station, never past.
    for gap in stepover_gaps(&path, 3.0) {
        assert!(
            gap <= 2.0 + 0.05,
            "a turn advanced {gap:.4} in station, past the stepover"
        );
    }
    // #6324: the radial pose turns with every station about the axis,
    // so the helix rides straight chords - an arc here would turn the
    // rotary, and the posts refuse a G2/G3 that turns it.
    let arcs = path.moves.iter().filter(|m| m.arc.is_some()).count();
    assert_eq!(
        arcs, 0,
        "the posed helix rode {arcs} arcs that turn the rotary: {:?}",
        path.notes
    );
    // No uncut sliver at the seam - or anywhere on the band: every
    // surface sample keeps within the scallop law's own reach of some
    // cut sweep.
    let samples = cylinder_samples(240, 80, 10.0, 0.0, 20.0);
    let got = max_gap(&path, &samples);
    let want = scallop_reach(3.0, TOL_CHORD, 2.0);
    assert!(
        got <= want,
        "a sample stands {got:.4} mm from every sweep - the sliver the lap+link left, at a \
         {want:.4} reach: {:?}",
        path.notes
    );
}

#[test]
fn the_second_band_cuts_from_its_shared_chain_no_start_sliver() {
    // Two stacked bands on one wall: stations 0-10 and 10-20, the
    // station-10 ring shared. The range law walks EVERY band's first
    // revolution, so the second band's coverage starts ON the shared
    // chain - the previous band's own exit spot. A law that opened a
    // later band at revolution 1 left the strip one stepover past the
    // chain uncut: the samples below stood over a stepover from every
    // sweep, and the wind read nine revolutions instead of ten.
    let facets = cylinder(180, 10.0, 0.0, 20.0);
    let chains = vec![
        ring(180, 10.0, 0.0),
        ring(180, 10.0, 10.0),
        ring(180, 10.0, 20.0),
    ];
    let tool = ball(6.0);
    let mut q = params(&tool, Some(2.0));
    q.clearance = 20.0;
    q.link_style = camcraft_motion::multiaxis::RotaryLinkStyle::Spiral;
    let path = rotary_flow(
        &chains,
        &facets,
        &stated_axis(),
        &q,
        &AxisControl::default(),
    )
    .unwrap();
    no_gouge(&path, &facets, 3.0);
    no_swept_gouge(&path, &facets, 3.0);
    // Ten revolutions of one-direction wind, five per band with the second
    // band's first turn, and three rings (#7388: band 0's two, band 1's exit).
    let w = wind(&path, 3.0);
    assert!(
        (w + 13.0 * TAU).abs() < 0.3,
        "the stacked spiral wound {w:.3} rad, not ten revolutions and three rings"
    );
    // Band 1's start strip - the stepover past the shared chain - is
    // cut like the rest of the wall: every sample within the scallop
    // law's own reach of some cut sweep.
    let samples = cylinder_samples(240, 20, 10.0, 10.0, 12.0);
    let got = max_gap(&path, &samples);
    let want = scallop_reach(3.0, TOL_CHORD, 2.0);
    assert!(
        got <= want,
        "a sample of the second band's start strip stands {got:.4} mm from every sweep - the \
         strip an omitted first turn leaves, at a {want:.4} reach: {:?}",
        path.notes
    );
}

#[test]
fn the_seam_gap_band_crosses_the_seam_and_cuts_it() {
    // The mesher's open loop: each picked edge misses its closing
    // vertex, so the band stands open by 0.35 mm of arc at the seam -
    // over the chain cleaner's dust, under the stepover. The spiral
    // still takes the band as full: the curve rides the surface
    // across the gap the short way forward, and the gap's ground is
    // cut.
    let facets = cylinder(180, 10.0, 0.0, 20.0);
    let chains = vec![circle_open(180, 10.0, 0.0), circle_open(180, 10.0, 20.0)];
    let tool = ball(6.0);
    let mut q = params(&tool, Some(2.0));
    q.clearance = 20.0;
    q.link_style = camcraft_motion::multiaxis::RotaryLinkStyle::Spiral;
    let path = rotary_flow(
        &chains,
        &facets,
        &stated_axis(),
        &q,
        &AxisControl::default(),
    )
    .unwrap();
    no_gouge(&path, &facets, 3.0);
    no_swept_gouge(&path, &facets, 3.0);
    let plunges = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge)
        .count();
    assert_eq!(plunges, 1, "the gapped spiral re-entered: {:?}", path.notes);
    let rapids = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid)
        .count();
    assert_eq!(
        rapids, 1,
        "the gapped spiral indexed mid-pass: {:?}",
        path.notes
    );
    let w = wind(&path, 3.0);
    assert!(
        (w + 12.0 * TAU).abs() < 0.3,
        "the gapped spiral wound {w:.3} rad, not ten revolutions and two edge rings (#7388)"
    );
    assert!(
        worst_backstep(&path, 3.0) > -1e-4,
        "the crossing stepped backwards"
    );
    for gap in stepover_gaps(&path, 3.0) {
        assert!(
            gap <= 2.0 + 0.05,
            "a turn advanced {gap:.4} in station, past the stepover"
        );
    }
    // The seam's own ground: the samples within 3 degrees of the seam
    // azimuth are covered like the rest - no sliver survives there.
    let seam: Vec<Point3> = (0..=80)
        .map(|j| gp(10.0, 0.0, 20.0 * j as f64 / 80.0))
        .chain((0..=80).map(|j| gp(10.0, TAU * 3.0 / 360.0, 20.0 * j as f64 / 80.0)))
        .chain((0..=80).map(|j| gp(10.0, -TAU * 3.0 / 360.0, 20.0 * j as f64 / 80.0)))
        .collect();
    let got = max_gap(&path, &seam);
    let want = scallop_reach(3.0, TOL_CHORD, 2.0);
    assert!(
        got <= want,
        "the seam stands {got:.4} mm from every sweep: {:?}",
        path.notes
    );
}

#[test]
fn the_lap_spiral_still_wraps_the_seam_the_long_way() {
    // The #5584 defect, kept honest: the lap+link ramp (now
    // `SpiralLap`) on the same seam-gap band walks each seam the LONG
    // way - the diagonal runs a whole revolution backwards, about one
    // extra revolution of feed per seam. The pin documents why the
    // continuous spiral is the default; the ramp stays selectable for
    // the shapes that serve it. (The wrap is invisible to a folded
    // azimuth read - atan2 folds the backwards lap onto a short step -
    // so the pin reads the feed the wrap spends.)
    let facets = cylinder(180, 10.0, 0.0, 20.0);
    let chains = vec![circle_open(180, 10.0, 0.0), circle_open(180, 10.0, 20.0)];
    let tool = ball(6.0);
    let cut_len = |p: &Toolpath| -> f64 {
        p.moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed)
            .flat_map(|m| m.segments3(0.01))
            .map(|(a, b)| {
                let d = b - a;
                d.dot(d).sqrt()
            })
            .sum()
    };
    let mut q = params(&tool, Some(2.0));
    q.clearance = 20.0;
    q.link_style = camcraft_motion::multiaxis::RotaryLinkStyle::SpiralLap;
    let lap = rotary_flow(
        &chains,
        &facets,
        &stated_axis(),
        &q,
        &AxisControl::default(),
    )
    .unwrap();
    no_gouge(&lap, &facets, 3.0);
    q.link_style = camcraft_motion::multiaxis::RotaryLinkStyle::Spiral;
    let one = rotary_flow(
        &chains,
        &facets,
        &stated_axis(),
        &q,
        &AxisControl::default(),
    )
    .unwrap();
    no_gouge(&one, &facets, 3.0);
    let (lap_len, one_len) = (cut_len(&lap), cut_len(&one));
    assert!(
        lap_len > 1.5 * one_len,
        "the lap+link's seams did not wrap the long way on the gapped band: {lap_len:.1} mm of \
         feed against the continuous spiral's {one_len:.1}"
    );
}

#[test]
fn the_lobed_band_machines_as_one_continuous_spiral_of_chords() {
    // The non-revolution band: an oval wall (the radius changes with
    // the azimuth), its two boundary loops the picked edges. The same
    // continuity laws hold on the developed band - and the helix fit
    // keeps every move a straight chord, the arc's own plane being
    // unable to carry a changing radius.
    let facets = oval(180, 10.0, 7.0, 0.0, 14.0);
    let chains = vec![
        oval_loop(180, 10.0, 7.0, 0.0),
        oval_loop(180, 10.0, 7.0, 14.0),
    ];
    let tool = ball(6.0);
    let mut q = params(&tool, Some(2.0));
    q.clearance = 20.0;
    q.link_style = camcraft_motion::multiaxis::RotaryLinkStyle::Spiral;
    let path = rotary_flow(
        &chains,
        &facets,
        &stated_axis(),
        &q,
        &AxisControl::default(),
    )
    .unwrap();
    no_gouge(&path, &facets, 3.0);
    no_swept_gouge(&path, &facets, 3.0);
    let plunges = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge)
        .count();
    assert_eq!(
        plunges, 1,
        "the oval spiral re-entered the band: {:?}",
        path.notes
    );
    let rapids = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid)
        .count();
    assert_eq!(
        rapids, 1,
        "the oval spiral indexed mid-pass: {:?}",
        path.notes
    );
    assert!(
        path.notes
            .iter()
            .any(|n| n.contains("one continuous spiral of 7 revolutions")),
        "the notes do not state the spiral: {:?}",
        path.notes
    );
    let w = wind(&path, 3.0);
    assert!(
        (w + 9.0 * TAU).abs() < 0.3,
        "the oval spiral wound {w:.3} rad, not seven revolutions and two edge rings (#7388)"
    );
    assert!(
        worst_backstep(&path, 3.0) > -1e-4,
        "the wind stepped backwards"
    );
    for gap in stepover_gaps(&path, 3.0) {
        assert!(
            gap <= 2.0 + 0.05,
            "a turn advanced {gap:.4} in station, past the stepover"
        );
    }
    // The helix fit keeps almost every move a straight chord: the
    // oval's radius changes with the azimuth, so only the flat spots
    // by the four vertices read a locally constant radius - a small
    // share of arcs, never the revolution part's own all-arc wind.
    let (cuts, arcs) = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .fold((0usize, 0usize), |(c, a), m| {
            (c + 1, a + usize::from(m.arc.is_some()))
        });
    assert!(
        cuts > 100,
        "the oval stated {cuts} cut moves: {:?}",
        path.notes
    );
    assert!(
        arcs * 10 <= cuts,
        "the lobed band rode {arcs} arcs of {cuts} moves - a revolution part's wind, not a \
         lobed band's chords: {:?}",
        path.notes
    );
    // No sliver on the lobed band's own surface.
    let samples = oval_samples(240, 80, 10.0, 7.0, 0.0, 14.0);
    let got = max_gap(&path, &samples);
    let want = scallop_reach(3.0, TOL_CHORD, 2.0);
    assert!(
        got <= want,
        "an oval sample stands {got:.4} mm from every sweep: {:?}",
        path.notes
    );
}
