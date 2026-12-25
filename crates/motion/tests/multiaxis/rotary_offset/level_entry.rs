//! #7479 slice B: Rotary Offset's level entry (Plunge as before, Ramp,
//! Helix) read at the level's radius, and the lead-out arc at the level
//! end. Read on the POSED program: a straight radial dive to a new depth
//! is the plunge into stock the option exists to avoid.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis::rotary_offset
//! with machining3d's developed_entry and level_exit, on this test
//! binary's own revolve fixtures. Lane shape: seconds.

use super::*;
use camcraft_motion::cl::Toolpath;
use camcraft_motion::multiaxis::rotary_offset_in;

/// A round bar of radius `r` over the stepped shaft's whole length.
fn stock_bar(r: f64) -> Vec<Triangle> {
    revolve(32, &[(0.0, -0.5), (r, -0.5), (r, 28.5), (0.0, 28.5)])
}

fn run(strategy: PocketStrategy, entry: Entry3D, exit_arc: bool) -> Toolpath {
    let mut p = params(28.0, 0.0);
    p.strategy = strategy;
    p.entry = entry;
    p.links.approach.level_exit_arc = exit_arc;
    rotary_offset_in(&lathe_bar(16), Some(&stock_bar(4.0)), &p, &control(0.0, 0.0, None))
        .expect("the stepped shaft roughs under its bar")
}

/// The steepest world descent of the posed program's non-radial cut
/// moves, read at the tool TIP: its radial drop over the run across it.
/// Also the tip radii those descents ran at.
fn steepest_tip_descent(path: &Toolpath) -> (f64, Vec<f64>) {
    let mut worst: f64 = 0.0;
    let mut radii = Vec::new();
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let (q0, q1) = (m.from, m.to);
        let (rho0, rho1) = (q0.x.hypot(q0.y), q1.x.hypot(q1.y));
        let drop = rho0 - rho1;
        let d = p3(q1.x - q0.x, q1.y - q0.y, q1.z - q0.z);
        let run = (d.dot(d) - drop * drop).max(0.0).sqrt();
        if drop > 1e-9 && run > 1e-6 {
            worst = worst.max(drop / run);
            radii.push(rho1);
        }
    }
    (worst, radii)
}

/// The ball centre of a posed move's end (tip plus one radius along the
/// pose), and its radius, azimuth and station about the standing Z axis.
fn centre(q: Point3, axis: Option<[f64; 3]>) -> (f64, f64, f64) {
    let a = axis.unwrap_or([0.0, 0.0, 1.0]);
    let c = p3(q.x + R * a[0], q.y + R * a[1], q.z + R * a[2]);
    (c.x.hypot(c.y), c.y.atan2(c.x), c.z)
}

/// Straight radial feeds whose centre goes deeper than any cut before:
/// the level-start plunges into stock.
fn dives_to_new_depth(path: &Toolpath) -> usize {
    let mut deepest = f64::INFINITY;
    let mut held = None;
    let mut n = 0;
    for m in &path.moves {
        let (a0, a1) = (held.or(m.axis), m.axis.or(held));
        held = a1;
        let (r0, t0, z0) = centre(m.from, a0);
        let (r1, t1, z1) = centre(m.to, a1);
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let radial = (t1 - t0).abs() < 1e-9 && (z1 - z0).abs() < 1e-9 && r1 < r0 - 1e-6;
        if radial && r1 < deepest - 1e-6 {
            n += 1;
        }
        deepest = deepest.min(r1);
    }
    n
}

#[test]
fn the_plunge_dives_radially_at_every_level_start() {
    // The detector's own pin, and today's program: one dive per level.
    let got = run(PocketStrategy::Zigzag, Entry3D::Plunge, false);
    assert!(dives_to_new_depth(&got) >= 2, "today's plunge is a radial dive into stock");
}

#[test]
fn no_level_start_plunges_into_stock_where_the_entry_fits() {
    for strategy in [PocketStrategy::Zigzag, PocketStrategy::OffsetRings, PocketStrategy::Waterline] {
        for entry in [Entry3D::Ramp, Entry3D::Helix] {
            let got = run(strategy, entry, false);
            assert_eq!(dives_to_new_depth(&got), 0, "{strategy:?}/{entry:?} plunged: {:?}", got.notes);
            assert!(
                !got.notes.iter().any(|n| n.contains("every level plunges")),
                "{strategy:?}/{entry:?}: the world proof refused the entries: {:?}",
                got.notes
            );
        }
    }
}

#[test]
fn an_entry_that_does_not_fit_is_left_out_with_a_note_naming_its_level() {
    // The arc's lead room is blocked on this bar's Zigzag levels: the
    // dive stands in, and each such level says so under its own radius.
    let got = run(PocketStrategy::Zigzag, Entry3D::Arc, false);
    let named: Vec<_> = got.notes.iter().filter(|n| n.starts_with("level R ") && n.contains(": entry: ")).collect();
    assert!(!named.is_empty(), "no level-named fallback: {:?}", got.notes);
    assert!(dives_to_new_depth(&got) >= 1, "the stand-in is the plunge");
}

#[test]
fn a_level_leaves_by_an_arc_where_it_fits_and_by_the_lift_named_where_not() {
    let got = run(PocketStrategy::OffsetRings, Entry3D::Helix, true);
    // A rise whose centre also travels (not a radial lift) is a lead-out.
    let mut held = None;
    let mut rises = 0;
    let mut clear = f64::NEG_INFINITY;
    for m in &got.moves {
        let a = m.axis.or(held);
        held = a;
        let (r0, t0, z0) = centre(m.from, a);
        let (r1, t1, z1) = centre(m.to, a);
        if m.kind == MoveKind::Rapid {
            clear = clear.max(r1);
        } else if r1 > r0 + 1e-6 && ((t1 - t0).abs() > 1e-9 || (z1 - z0).abs() > 1e-9) {
            rises += 1;
        }
    }
    let skipped = got.notes.iter().filter(|n| n.contains(": lead-out: ")).count();
    assert!(rises > 0 || skipped > 0, "no lead-out and no note: {:?}", got.notes);
    assert!(rises > 0, "the lead-out never fit on the shaft: {:?}", got.notes);
    assert!(got.notes.iter().filter(|n| n.contains(": lead-out: ")).all(|n| n.starts_with("level R ") && n.ends_with("a straight lift instead")));
    // At or under the clearance radius, every move.
    assert!(got.moves.iter().all(|m| centre(m.to, m.axis).0 <= clear + 1e-6));
    assert!(!got.notes.iter().any(|n| n.contains("every level plunges")), "{:?}", got.notes);
}

#[test]
fn off_reads_no_entry_angle() {
    // Off (the plunge, the straight lift) the mapped angles are never
    // read: a program with other stated angles is the same program.
    let base = run(PocketStrategy::Zigzag, Entry3D::Plunge, false);
    let mut p = params(28.0, 0.0);
    p.links.approach.ramp_angle = 7.0;
    p.links.approach.helix_angle = 9.0;
    let other = rotary_offset_in(&lathe_bar(16), Some(&stock_bar(4.0)), &p, &control(0.0, 0.0, None)).expect("off");
    assert_eq!(base, other);
    assert!(!base.notes.iter().any(|n| n.starts_with("level R ")));
}

#[test]
fn the_helix_and_lead_out_program_never_jumps_around_the_bar() {
    // The two-lap cover maps back continuously: no cut move jumps around
    // the bar (a seam artefact would be a chord through the work). On
    // this shaft the helices stand clear of the seam (the basis' +-pi
    // branch): a helix ON the seam is not placed here - the two-lap cover
    // carries it like any other cut.
    let got = run(PocketStrategy::Waterline, Entry3D::Helix, true);
    let mut held = None;
    for w in got.moves.windows(2) {
        assert_eq!(w[0].to, w[1].from, "the chain broke");
    }
    for m in &got.moves {
        let a = m.axis.or(held);
        held = a;
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let (_, t0, _) = centre(m.from, a);
        let (_, t1, _) = centre(m.to, a);
        let d = (t1 - t0 + std::f64::consts::PI).rem_euclid(TAU) - std::f64::consts::PI;
        assert!(d.abs() < 0.35, "a cut move turns {:.3} rad around the bar", d);
    }
}

#[test]
fn the_stated_angle_holds_in_the_world_at_the_tip_on_every_level() {
    // Two bars (k = z / rho_ref runs from 0.33 to 0.83 over their levels),
    // the ramp and the helix, two angles: no descent of the posed program
    // runs steeper at the tool tip than stated.
    for stock in [4.0, 6.0] {
        for entry in [Entry3D::Ramp, Entry3D::Helix] {
            for a in [3.0f64, 6.0] {
                let mut p = params(28.0, 0.0);
                p.entry = entry;
                p.links.ramp_angle = a;
                p.links.approach.ramp_angle = a;
                p.links.approach.helix_angle = a;
                let got = rotary_offset_in(&lathe_bar(16), Some(&stock_bar(stock)), &p, &control(0.0, 0.0, None))
                    .expect("the shaft roughs");
                let (worst, radii) = steepest_tip_descent(&got);
                assert!(!radii.is_empty(), "stock {stock} {entry:?} {a}: no descent read");
                assert!(worst <= a.to_radians().tan() * (1.0 + 1e-3), "stock {stock} {entry:?} {a}: {:.4} deg at the tip", worst.atan().to_degrees());
            }
        }
    }
}

#[test]
fn a_lead_or_a_lag_keeps_the_entries_and_the_lead_out() {
    // #7479 delta review X1: with the pose turning along each move (a
    // lead or a lag follows the bar), the column read at the ball must not
    // turn the ball's own floor touch into a refusal. Main posts these
    // programs; so does this one, with its entries kept. The real catalog
    // BN-0600 (6 mm ball, 8 mm shank, 44 mm holder) is read about the Z
    // axis the shaft stands on; the ball-wide column through the plain
    // entry. On a 4 mm and a 10 mm bar.
    use camcraft_motion::multiaxis::{axis, rotary_offset_stated_tool, RadialHeights, ToolColumn};
    let mut tool = camcraft_motion::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").expect("BN-0600").1;
    tool.diameter = 2.0 * R;
    tool.corner_r = R;
    let z = axis::Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(0.0, 0.0, 1.0) };
    for (stock, lead, lag) in [(4.0, 2.0, 0.0), (4.0, 0.0, 20.0), (10.0, 20.0, 0.0), (10.0, 0.0, 2.0)] {
        {
            for (entry, arc) in [(Entry3D::Ramp, false), (Entry3D::Helix, false), (Entry3D::Plunge, true)] {
                let mut p = params(28.0, 0.0);
                p.entry = entry;
                p.links.approach.level_exit_arc = arc;
                let c = control(lead, lag, Some(30.0));
                let what = format!("bar {stock}, lead {lead}, lag {lag}, {entry:?}, arc {arc}");
                for (name, got) in [
                    ("ball", rotary_offset_in(&lathe_bar(16), Some(&stock_bar(stock)), &p, &c)),
                    ("BN-0600", rotary_offset_stated_tool(&lathe_bar(16), Some(&stock_bar(stock)), z, &p, &c, RadialHeights::NONE, &ToolColumn::of(&tool))),
                ] {
                    let got = got.unwrap_or_else(|e| panic!("{what} ({name}): refused: {e}"));
                    assert!(!got.notes.iter().any(|n| n.contains("every level plunges")), "{what} ({name}): swapped: {:?}", got.notes);
                }
            }
        }
    }
}
