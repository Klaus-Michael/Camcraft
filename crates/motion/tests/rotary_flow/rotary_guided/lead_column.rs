//! #7985: the tool column over a Rotary Guided tangential lead, end to
//! end. The program is generated, then every posted feed and plunge is
//! swept with the real tool's flute (its axis from the ball centre up
//! the flute, at each sample along the move, under the move's own held
//! pose) against a thin flange of the part: a written lead may not
//! carry the flute through it.
//!
//! The middle of a chord: a slim ball on a wide lead takes long chords;
//! a flange band narrower than one chord, over the lead's top, stands
//! clear of each chord end's column but not of the stretch the flute
//! sweeps between them. Each lead the column cannot prove keeps its
//! plunge and the notes say so; the same part with no flange writes its
//! leads.
//!
//! The upper tool (the issue's other gap) is pinned at the lead planner
//! (`rotary_flow_emit`'s `column_tests`): Rotary Guided holds the tool
//! on the radial and keeps the lateral shift under the part's radius,
//! so its column already climbs to the hop here.
//!
//! Legal leads stay written (#8018's review): a necked tool beside a
//! flange its shank clears, and a stub in a wide holder whose flat foot
//! stands over a bare bar. A stock to leave lowers each flat foot as
//! it widens the band (#8018's second review).
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_guided,
//! rotary_flow, rotary_lead, rotary_lead_column, rotary_leave's grown
//! tool, rotary_flow_emit's lead) on this suite's own parts.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{AxisControl, RotaryGuidedLinks, RotaryLead, rotary_flow, rotary_flow_ladder, rotary_flow_leave, rotary_guided_leave, Ladder};
use camcraft_motion::tools::Tool;

use super::parts::*;

/// An open tube of radius `rho` from station `v0` to `v1` about world Z.
fn tube(rho: f64, v0: f64, v1: f64) -> Vec<Triangle> {
    let n = 256;
    (0..n)
        .flat_map(|j| {
            let (a, b) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
            let (p, q, r, s) = (gp(rho, a, v0), gp(rho, b, v0), gp(rho, b, v1), gp(rho, a, v1));
            [Triangle::new(p, q, r), Triangle::new(p, r, s)]
        })
        .collect()
}

/// The distance of `q` from the tube surface `(rho, v0, v1)` about Z.
fn off_tube(q: Point3, (rho, v0, v1): (f64, f64, f64)) -> f64 {
    let dr = (q.x * q.x + q.y * q.y).sqrt() - rho;
    let dv = if q.z < v0 { v0 - q.z } else if q.z > v1 { q.z - v1 } else { 0.0 };
    (dr * dr + dv * dv).sqrt()
}

/// The least clearance, less the flute radius, between the flute of
/// `tool` (from the ball centre up to its flute top) and an obstacle
/// (`off`, a point's distance from it), over every posted feed and
/// plunge, sampled along each move under its own pose. Below 0: the
/// flute runs through it.
fn flute_clearance(path: &Toolpath, tool: &Tool, off: &dyn Fn(Point3) -> f64) -> f64 {
    let r = 0.5 * tool.diameter;
    band_clearance(path, r, (0.0, tool.flute_len - r, r), off)
}

/// The same for one band of the tool: from `lo` to `hi` over the ball
/// centre, of radius `rad`.
fn band_clearance(path: &Toolpath, r: f64, (lo, hi, rad): (f64, f64, f64), off: &dyn Fn(Point3) -> f64) -> f64 {
    let mut worst = f64::INFINITY;
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let Some(a) = m.axis else { continue };
        let up = p3(a[0], a[1], a[2]);
        for i in 0..=40 {
            let u = f64::from(i) / 40.0;
            let tip = at(m.from, m.to - m.from, u);
            let c = at(tip, up, r);
            for j in 0..=600 {
                let q = at(c, up, lo + (hi - lo) * f64::from(j) / 600.0);
                worst = worst.min(off(q) - rad);
            }
        }
    }
    worst
}

/// `a + d * s`.
fn at(a: Point3, d: Point3, s: f64) -> Point3 {
    p3(a.x + d.x * s, a.y + d.y * s, a.z + d.z * s)
}

fn lead_count(path: &Toolpath, radius: f64) -> usize {
    let key = format!("tangential leads of {radius:.3} mm radius - ");
    path.notes
        .iter()
        .find_map(|n| n.split(&key).nth(1)?.split(' ').next()?.parse().ok())
        .unwrap_or_else(|| panic!("the lead count: {:?}", path.notes))
}

fn program(tool: &Tool, facets: &[Triangle], lead: RotaryLead, (clear, step): (f64, f64)) -> Toolpath {
    let mut p = params(tool, Some(step));
    (p.pass_lead, p.links, p.clearance, p.window) = (lead, RotaryGuidedLinks::OneWay, clear, Some((0.0, 40.0)));
    plan(&[curve(10.0, |_| 0.0, 0.0, 40.0, 40)], facets, &p).expect("the program plans")
}

/// The middle of a chord (#7985, gap b): a 0.5 mm ball on a 6 mm lead
/// takes 0.69 mm chords at the 0.01 mm budget. A flange band 0.1 mm
/// wide at R 23, centred under the lead's first chord (0.3 mm off each
/// end's column, more than the 0.25 mm flute radius) and 0.5 mm over
/// the lead's top, is missed by the end reads, not by the flute that
/// sweeps the chord.
#[test]
fn a_flange_between_two_chord_ends_of_a_lead_keeps_the_plunge() {
    let tool = ball(0.5);
    let radius: f64 = 6.0;
    let half = (1.0 - 0.01 / radius).acos();
    let mid = -radius * (2.0 * half).sin() * 0.5;
    let t = (23.0, mid - 0.05, mid + 0.05);
    let mut facets = cylinder();
    facets.extend(tube(t.0, t.1, t.2));
    let lead = RotaryLead::Tangential { radius };
    let knobs = (24.0, 0.45);
    let off = program(&tool, &facets, RotaryLead::None, knobs);
    let before = flute_clearance(&off, &tool, &|q| off_tube(q, t));
    assert!(before > 0.0, "the lead-off program keeps the flute {before:.4} mm clear");
    let on = program(&tool, &facets, lead, knobs);
    let got = flute_clearance(&on, &tool, &|q| off_tube(q, t));
    assert!(got > 0.0, "the lead carries the flute {:.4} mm into the flange: {:?}", -got, on.notes);
    // Every lead-in stands under the flange: none is written, each pass
    // keeps its plunge and says why; the lead-outs at the far end are.
    assert!(on.notes.iter().any(|n| n.contains("pass 1 keeps its plunge") && n.contains("a face overhangs the lead")), "{:?}", on.notes);
    assert!(on.notes.iter().any(|n| n.contains("- 0 lead-ins and")), "{:?}", on.notes);
    let clean = program(&tool, &cylinder(), lead, knobs);
    assert!(lead_count(&clean, radius) > 0, "with no flange the leads are written: {:?}", clean.notes);
}

/// The same gap on a Rotary Flow lead (#7985): Flow's leads read no
/// tool column on `main` at all. A band between two guide lines along
/// the radius-10 cylinder, the same ball, lead and flanges at both ends
/// (the passes may run either way).
#[test]
fn a_flow_lead_reads_the_tool_column_over_the_middle_of_a_chord() {
    let tool = ball(0.5);
    let radius: f64 = 6.0;
    let half = (1.0 - 0.01 / radius).acos();
    let mid = -radius * (2.0 * half).sin() * 0.5;
    let (t0, t1) = ((23.0, mid - 0.05, mid + 0.05), (23.0, 40.0 - mid - 0.05, 40.0 - mid + 0.05));
    let mut facets = cylinder();
    facets.extend(tube(t0.0, t0.1, t0.2));
    facets.extend(tube(t1.0, t1.1, t1.2));
    let chains = vec![curve(10.0, |_| 0.0, 0.0, 40.0, 40), curve(10.0, |_| TAU / 8.0, 0.0, 40.0, 40)];
    let run = |facets: &[Triangle], lead: RotaryLead| {
        let mut q = crate::fixture::params(&tool, Some(0.45));
        (q.pass_lead, q.clearance) = (lead, 24.0);
        rotary_flow(&chains, facets, &stated_axis(), &q, &AxisControl::default()).expect("the program plans")
    };
    let near = |q: Point3| off_tube(q, t0).min(off_tube(q, t1));
    let off = run(&facets, RotaryLead::None);
    let before = flute_clearance(&off, &tool, &near);
    assert!(before > 0.0, "the lead-off program keeps the flute {before:.4} mm clear");
    let on = run(&facets, RotaryLead::Tangential { radius });
    let got = flute_clearance(&on, &tool, &near);
    assert!(got > 0.0, "the Flow lead carries the flute {:.4} mm into the flange: {:?}", -got, on.notes);
    assert!(on.notes.iter().any(|n| n.contains("pass 1 of band 1 keeps its") && n.contains("a face overhangs the lead")), "{:?}", on.notes);
    let clean = run(&cylinder(), RotaryLead::Tangential { radius });
    assert!(lead_count(&clean, radius) > 0, "with no flange the leads are written: {:?}", clean.notes);
}

/// A lead with nothing over it posts the program it posted before the
/// column was read whole (#7985): digests read off `main` be70ac568b,
/// one way on a straight guide and both ways on a twisting one.
#[test]
fn a_lead_on_a_part_with_no_obstacle_posts_the_program_it_did() {
    let tool = ball(4.0);
    let lead = RotaryLead::Tangential { radius: 1.5 };
    for (links, guide, want) in [
        (RotaryGuidedLinks::OneWay, curve(12.0, |_| 0.0, 0.0, 40.0, 40), 2953770694646549806),
        (RotaryGuidedLinks::BothWays, helix(12.0, 80.0, 0.0, 40.0), 4549866644319541379),
    ] {
        let mut p = params(&tool, Some(3.0));
        (p.pass_lead, p.links, p.window) = (lead, links, Some((0.0, 40.0)));
        let path = plan(&[guide], &cylinder(), &p).expect("the program plans");
        assert!(lead_count(&path, 1.5) > 0, "{links:?}: leads are written: {:?}", path.notes);
        assert_eq!(super::one_way::digest(&path), want, "{links:?}: the program moved");
    }
}

/// The stock to leave grows the shank as it grows the ball (#7985): a
/// 4 mm ball on an 8 mm shank above a 7 mm flute leaves 0.5 mm. Flanges
/// 4.25 mm from the shank over each lead's far side stand clear of the
/// shank's own 4 mm radius, not of the 4.5 mm it must keep.
#[test]
fn a_lead_with_stock_to_leave_reads_the_shank_grown_by_it() {
    let mut tool = ball(4.0);
    (tool.flute_len, tool.shank_d) = (7.0, 8.0);
    let mut facets = cylinder();
    facets.extend(tube(19.0, -7.25, -5.75));
    facets.extend(tube(19.0, 45.75, 47.25));
    let mut p = params(&tool, Some(3.0));
    (p.pass_lead, p.clearance, p.window) = (RotaryLead::Tangential { radius: 1.5 }, 22.0, Some((0.0, 40.0)));
    let leave = |facets: &[Triangle], s: f64| {
        rotary_guided_leave(&[curve(12.0, |_| 0.0, 0.0, 40.0, 40)], facets, &stated_axis(), &p, &AxisControl::default(), s)
            .expect("the program plans")
    };
    // With no allowance the bare 4 mm shank clears the flanges.
    let bare = leave(&facets, 0.0);
    assert!(lead_count(&bare, 1.5) > 0, "{:?}", bare.notes);
    let kept = leave(&facets, 0.5);
    assert!(kept.notes.iter().any(|n| n.contains("the shank above it") && n.contains("inside its 4.500 mm radius")), "{:?}", kept.notes);
    assert!(kept.notes.iter().any(|n| n.contains("- 0 lead-ins and 0 lead-outs written")), "{:?}", kept.notes);
    let clear = leave(&cylinder(), 0.5);
    assert!(lead_count(&clear, 1.5) > 0, "with no flange the leads are written: {:?}", clear.notes);
}

/// The part of an open tube of radius `rho` from station `v0` to `v1`
/// over the azimuths `-a..a`, as points on it (a grid fine enough that
/// the flat foot's least distance to it is read within 0.01 mm).
fn arc_tube(rho: f64, (v0, v1): (f64, f64), a: f64) -> (Vec<Triangle>, Vec<Point3>) {
    let n = 96;
    let tris = (0..n)
        .flat_map(|j| {
            let (t0, t1) = (-a + 2.0 * a * j as f64 / n as f64, -a + 2.0 * a * (j + 1) as f64 / n as f64);
            let (p, q, r, s) = (gp(rho, t0, v0), gp(rho, t1, v0), gp(rho, t1, v1), gp(rho, t0, v1));
            [Triangle::new(p, q, r), Triangle::new(p, r, s)]
        })
        .collect();
    let pts = (0..=240).flat_map(|i| (0..=48).map(move |k| gp(rho, -a + 2.0 * a * f64::from(i) / 240.0, v0 + (v1 - v0) * f64::from(k) / 48.0)));
    (tris, pts.collect())
}

/// The least distance between the points `pts` and the flat-ended
/// cylinder from `lo` to `hi` over the ball centre (radius `r`) along
/// each posted feed and plunge's own pose, of radius `rad`: the exact
/// solid, its foot flat. Only the moves that reach below station `v`.
fn flat_band_clearance(path: &Toolpath, r: f64, (lo, hi, rad): (f64, f64, f64), pts: &[Point3], v: f64) -> f64 {
    let mut worst = f64::INFINITY;
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.from.z.min(m.to.z) < v) {
        let Some(a) = m.axis else { continue };
        let up = p3(a[0], a[1], a[2]);
        for i in 0..=40 {
            let c = at(at(m.from, m.to - m.from, f64::from(i) / 40.0), up, r);
            for &q in pts {
                let d = q - c;
                let h = d.dot(up);
                let w = at(d, up, -h);
                let rho = w.dot(w).sqrt();
                let past = if h < lo { lo - h } else if h > hi { h - hi } else { 0.0 };
                let got = if past == 0.0 { rho - rad } else if rho <= rad { past } else { past.hypot(rho - rad) };
                worst = worst.min(got);
            }
        }
    }
    worst
}

/// The stock to leave lowers the flat foot of a band as it widens it
/// (#8018's second review): the grown tool is the real one's Minkowski
/// sum, so its shank's foot stands `s` under the real foot. A 4 mm ball
/// on a 4 mm flute under a 16 mm shank, a 1.5 mm lead; a tube at R 14.3
/// from station -11 to -8.6 beside the lead-ins stands under the real
/// shank's foot and inside its radius. With 0.5 mm to leave no written
/// move may bring the real shank nearer it than 0.5 mm: the lead-ins
/// that would keep 0.31 mm keep their plunges and say why. Rotary Flow's
/// leads, on a band over the same stations, read the same foot.
#[test]
fn a_lead_with_stock_to_leave_reads_the_shank_s_foot_lowered_by_it() {
    let mut tool = ball(4.0);
    (tool.flute_len, tool.shank_d, tool.shank_len, tool.holder_d, tool.holder_len) = (4.0, 16.0, 30.0, 20.0, 20.0);
    let (band, pts) = arc_tube(14.3, (-11.0, -8.6), 0.6);
    let mut facets = cylinder();
    facets.extend(band);
    let mut p = params(&tool, Some(3.0));
    (p.pass_lead, p.clearance, p.window, p.tolerance) = (RotaryLead::Tangential { radius: 1.5 }, 22.0, Some((0.0, 40.0)), 0.01);
    p.angular_band = Some((-8.0, 8.0));
    let s = 0.5;
    let path = rotary_guided_leave(&[curve(10.0, |_| 0.0, 0.0, 40.0, 40)], &facets, &stated_axis(), &p, &AxisControl::default(), s)
        .expect("the program plans");
    let shank = flat_band_clearance(&path, 2.0, (2.0, 32.0, 8.0), &pts, 2.0);
    assert!(shank >= s - 0.01, "the real shank comes {shank:.4} mm from the tube, inside the {s} mm to leave: {:?}", path.notes);
    assert!(
        path.notes.iter().any(|n| n.contains("keeps its plunge") && n.contains("the shank above it") && n.contains("8.500 mm radius")),
        "{:?}",
        path.notes
    );
    // Rotary Flow's leads, on a band between guides along the bar's
    // edges 11.25 degrees either side of the tube's middle.
    let chains = vec![curve(10.0, |_| -TAU / 32.0, 0.0, 40.0, 40), curve(10.0, |_| TAU / 32.0, 0.0, 40.0, 40)];
    let mut q = crate::fixture::params(&tool, Some(3.0));
    (q.pass_lead, q.clearance, q.tolerance) = (RotaryLead::Tangential { radius: 1.5 }, 22.0, 0.01);
    let flowed = rotary_flow_leave(&chains, &facets, &stated_axis(), &q, &AxisControl::default(), s).expect("the program plans");
    let shank = flat_band_clearance(&flowed, 2.0, (2.0, 32.0, 8.0), &pts, 2.0);
    assert!(shank >= s - 0.01, "Flow: the real shank comes {shank:.4} mm from the tube: {:?}", flowed.notes);
    assert!(flowed.notes.iter().any(|n| n.contains("the shank above it") && n.contains("8.500 mm radius")), "{:?}", flowed.notes);
    // The same guides cut in radial levels of 0.4 mm from a closed R11
    // stock: each level's lead reads the grown tool's foot too (#8018's
    // third review: the ladder's `(memo, s)`; with 0 passed the real shank
    // kept 0.32 mm of the 0.5).
    let stock: Vec<Triangle> = {
        let (lo, hi) = (-1.0, 41.0);
        let mut v = tube(11.0, lo, hi);
        for j in 0..256 {
            let (a, b) = (TAU * j as f64 / 256.0, TAU * (j + 1) as f64 / 256.0);
            v.push(Triangle::new(p3(0.0, 0.0, lo), gp(11.0, b, lo), gp(11.0, a, lo)));
            v.push(Triangle::new(p3(0.0, 0.0, hi), gp(11.0, a, hi), gp(11.0, b, hi)));
        }
        v
    };
    let l = Ladder { stepdown: 0.4, max_passes: None };
    let stepped = rotary_flow_ladder(&chains, &facets, Some(&stock), &stated_axis(), &q, &AxisControl::default(), s, &l)
        .expect("the program plans");
    let shank = flat_band_clearance(&stepped, 2.0, (2.0, 32.0, 8.0), &pts, 2.0);
    assert!(shank >= s - 0.01, "Flow stepdown: the real shank comes {shank:.4} mm from the tube: {:?}", stepped.notes);
    assert!(
        stepped.notes.iter().any(|n| n.contains("keeps its plunge") && n.contains("the shank above it") && n.contains("8.500 mm radius")),
        "{:?}",
        stepped.notes
    );
}

/// The Rotary Flow program over guides along the radius-10 cylinder,
/// the hop at `clear`.
fn flow(tool: &Tool, facets: &[Triangle], lead: RotaryLead, clear: f64) -> Toolpath {
    let chains = vec![curve(10.0, |_| 0.0, 0.0, 40.0, 40), curve(10.0, |_| TAU / 8.0, 0.0, 40.0, 40)];
    let mut q = crate::fixture::params(tool, Some(1.5));
    (q.pass_lead, q.clearance) = (lead, clear);
    rotary_flow(&chains, facets, &stated_axis(), &q, &AxisControl::default()).expect("the program plans")
}

fn refused(path: &Toolpath) -> bool {
    path.notes.iter().any(|n| n.contains("a face overhangs the lead"))
}

/// A necked tool (#8018's review): a 6 mm ball on a 10 mm flute under a
/// 4 mm shank. A flange at R 28, 2.5 mm past the leads' farthest
/// stations at each end, stands clear of the shank's 2 mm radius there;
/// the ball's 3 mm radius stops at the flute top, 8 mm below. Every
/// lead is written, as with no flange, and the shank clears it.
#[test]
fn a_necked_tool_writes_its_leads_beside_a_flange_its_shank_clears() {
    let mut tool = ball(6.0);
    (tool.flute_len, tool.shank_d, tool.shank_len) = (10.0, 4.0, 40.0);
    let lead = RotaryLead::Tangential { radius: 1.5 };
    let (t0, t1) = ((28.0, -9.5, -4.0), (28.0, 44.0, 49.5));
    let mut facets = cylinder();
    facets.extend(tube(t0.0, t0.1, t0.2));
    facets.extend(tube(t1.0, t1.1, t1.2));
    let near = |q: Point3| off_tube(q, t0).min(off_tube(q, t1));
    let guided = program(&tool, &facets, lead, (32.0, 3.0));
    let flowed = flow(&tool, &facets, lead, 32.0);
    for (kind, path) in [("Guided", &guided), ("Flow", &flowed)] {
        assert!(!refused(path), "{kind}: {:?}", path.notes);
        let shank = band_clearance(path, 3.0, (7.0, 47.0, 2.0), &near);
        assert!(shank > 0.4, "{kind}: the shank keeps {shank:.4} mm off the flange");
    }
    assert_eq!(lead_count(&guided, 1.5), lead_count(&program(&tool, &cylinder(), lead, (32.0, 3.0)), 1.5));
    assert_eq!(lead_count(&flowed, 1.5), lead_count(&flow(&tool, &cylinder(), lead, 32.0), 1.5));
}

/// A holder is a flat-ended cylinder (#8018's review): a stub tool (a
/// 6 mm ball, 15 mm flute, 15 mm shank) in a 63 mm holder whose foot
/// stands 30 mm over a bare bar. The holder's 31.5 mm radius reaches
/// past the bar beside the column, but only under its foot, where it
/// is not: every lead is written.
#[test]
fn a_stub_in_a_wide_holder_writes_its_leads_on_a_bare_bar() {
    let mut tool = ball(6.0);
    (tool.flute_len, tool.shank_len, tool.holder_d, tool.holder_len) = (15.0, 15.0, 63.0, 40.0);
    let lead = RotaryLead::Tangential { radius: 1.5 };
    let guided = program(&tool, &cylinder(), lead, (20.0, 3.0));
    let flowed = flow(&tool, &cylinder(), lead, 20.0);
    for (kind, path) in [("Guided", &guided), ("Flow", &flowed)] {
        assert!(!refused(path), "{kind}: {:?}", path.notes);
        assert!(lead_count(path, 1.5) > 0, "{kind}: {:?}", path.notes);
    }
}
