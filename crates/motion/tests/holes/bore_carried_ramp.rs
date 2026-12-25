//! #2301: a bore-side contour (`Side::Inside`) cuts only its ring, never
//! the core inside it. A substituted axial dive on a later level that
//! lands off the cut path (along the first pass, a wall margin inward)
//! has its footprint over the uncut core, which stands at the top of the
//! material - not at the plane above. The rapid down to that dive must
//! stop the plunge height over the material's top there, never inside
//! the core (verify's RapidInStock).
//!
//! Gate map (#2301, #8444): covers camcraft_motion::machining2d (contour_bore,
//! contour_step, contour_peck, descent_dive), camcraft_motion::verify.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::Point3;
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

fn round(r: f64) -> Region {
    let pts = (0..256)
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / 256.0;
            Point2::new(r * t.cos(), r * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

pub(super) fn bore(entry: Entry3D, stepdown: f64, links: Links) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        retract_z: 15.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Linear { length: 2.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry,
        helix_radius: 1.5,
        blend_turns: false, blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn seg_dist(p: Point2, a: Point3, b: Point3) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

fn check(t: &Toolpath, region: &Region, stock_top_z: f64) -> Vec<Warning> {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 20.0, holder_len: 60.0 };
    let cx = VerifyContext {
        region,
        stock: None,
        model: None,
        tool: &tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z,
        clearance_z: 25.0,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    verify(t, &cx)
}

/// The issue's case: carried stock 5 mm over Top Z (#1559), a linear
/// lead and a Ramp entry whose chord is blocked on the later levels, for
/// the planar and the retract level link. #8368: those dives now land at
/// the lead-in's start, on the path, so this pins that verify finds no
/// fault and the first level stays at Top Z; the core-top branch itself
/// is pinned by `a_bore_dive_rapid_stops_over_the_material_at_its_point`.
#[test]
fn the_bore_dive_under_carried_stock_passes_verify() {
    const CARRIED: f64 = 5.0;
    let hole = round(10.0);
    let mut bad = Vec::new();
    for (ln, links) in [("planar", Links::PLANAR), ("retract", Links { level: Link::Retract, ..Links::PLANAR })] {
        let mut links = links;
        links.approach.material_top = Some(CARRIED);
        links.approach.stock_top = Some(CARRIED);
        let t = contour(&hole, &bore(Entry3D::Ramp, 2.0, links)).expect("bore contour");
        assert!(t.notes.iter().any(|n| n.contains("axial dive")), "{ln}: the case takes no substituted dive: {:?}", t.notes);
        let w = check(&t, &hole, CARRIED);
        if !w.is_empty() {
            bad.push(format!("{ln}: verify {w:?} notes {:?}", t.notes));
        }
        let first = t.moves.iter().find(|m| m.kind == MoveKind::Feed && (m.to.z - m.from.z).abs() <= 1e-9).map(|m| m.to.z);
        if first != Some(0.0) {
            bad.push(format!("{ln}: first level {first:?}, not Top Z 0"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The other half of the law: every level's dive starts the plunge height
/// over the plane above - no feed through the air an earlier dive left.
/// #8368: the dives land at the lead-in's start, where the carried band's
/// ramp ended at Z 0 (the room's point, 0.65 mm off it, reaches over the
/// core that no ring cut), so the plunges start at Z 2, Z 0 and Z -2.
#[test]
fn the_later_bore_dives_start_over_the_plane_above() {
    let hole = round(10.0);
    let mut links = Links::PLANAR;
    links.approach.material_top = Some(5.0);
    links.approach.stock_top = Some(5.0);
    let h = links.approach.plunge_height;
    let t = contour(&hole, &bore(Entry3D::Ramp, 2.0, links)).expect("bore contour");
    let starts: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.from.z).collect();
    assert_eq!(starts, vec![0.0 + h, -2.0 + h, -4.0 + h], "plunge starts; notes {:?}", t.notes);
}

/// #2301's start-Z law for the Plunge arm: a Ramp entry, a Plunge
/// transition and no lead. The first level cut only the ring, so since
/// #8444 the arm dives at the ring's start, not over the uncut core. A
/// dive's rapid stops the plunge height over the material standing at its
/// XY - the carried top where no earlier cut reached, else the floor the
/// deepest earlier cut there left - never inside it (Z 0 + h over the core
/// was #2301's fault), and verify finds no fault. This pins only where the
/// rapid stops. How deep the arm then cuts is pinned by
/// `plunge_transition_on_bore_with_carried_stock_never_cuts_deeper_than_one_stepdown`
/// (#8444).
#[test]
fn a_bore_dive_rapid_stops_over_the_material_at_its_point() {
    const CARRIED: f64 = 5.0;
    const R: f64 = 3.0;
    let hole = round(10.0);
    for (ln, level) in [("planar", Link::Clearance), ("retract", Link::Retract)] {
        let mut links = Links { level, transition: Some(Entry3D::Plunge), ..Links::PLANAR };
        links.approach.material_top = Some(CARRIED);
        links.approach.stock_top = Some(CARRIED);
        let h = links.approach.plunge_height;
        let mut p = bore(Entry3D::Ramp, 2.0, links);
        p.lead = Lead::None;
        let t = contour(&hole, &p).expect("bore contour");
        assert!(t.moves.iter().any(|m| m.kind == MoveKind::Plunge), "{ln}: the case takes no plunge; notes {:?}", t.notes);
        for (i, m) in t.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Plunge) {
            let xy = Point2::new(m.to.x, m.to.y);
            // The material top at the dive's XY: the carried top, lowered
            // to the lowest Z of any earlier cut whose chords pass within
            // the tool's radius (less a margin) of it.
            let top = t.moves[..i]
                .iter()
                .filter(|q| q.kind != MoveKind::Rapid)
                .filter(|q| q.segments3(0.01).iter().any(|(a, b)| seg_dist(xy, *a, *b) <= R - 0.05))
                .map(|q| q.from.z.min(q.to.z))
                .fold(CARRIED, f64::min);
            assert!(
                (m.from.z - (top + h)).abs() < 1e-9,
                "{ln}: the plunge at {xy:?} starts at Z {}, not {} over the material; notes {:?}",
                m.from.z,
                top + h,
                t.notes
            );
        }
        let w = check(&t, &hole, CARRIED);
        assert!(w.is_empty(), "{ln}: verify {w:?}");
    }
}

/// Worst axial bite (mm) on a 0.5 mm height grid initially at `stock_top`
/// for every cutting move after the first level's rapid lift above `first_z`.
fn max_lower_level_bite(t: &Toolpath, stock_top: f64, first_z: f64, tool_r: f64) -> (f64, usize, f64, MoveKind) {
    let mut saw_first = false;
    let mut from_move = usize::MAX;
    for (idx, m) in t.moves.iter().enumerate() {
        if m.kind != MoveKind::Rapid && (m.to.z - first_z).abs() <= 1e-6 {
            saw_first = true;
        } else if saw_first && m.kind == MoveKind::Rapid && m.to.z > first_z + 1e-6 {
            from_move = idx;
            break;
        }
    }
    max_bite_from(t, stock_top, from_move, tool_r)
}

/// Worst axial bite (mm) of the cutting moves from index `from_move` on,
/// over the material that every earlier move left.
pub(super) fn max_bite_from(t: &Toolpath, stock_top: f64, from_move: usize, tool_r: f64) -> (f64, usize, f64, MoveKind) {
    let cell = 0.5;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for m in &t.moves {
        for q in [m.from, m.to] {
            min_x = min_x.min(q.x);
            min_y = min_y.min(q.y);
            max_x = max_x.max(q.x);
            max_y = max_y.max(q.y);
        }
    }
    let pad = tool_r + 2.0;
    let x0 = (min_x - pad).floor();
    let y0 = (min_y - pad).floor();
    let w = (((max_x + pad).ceil() - x0) / cell).ceil().max(1.0) as usize;
    let h = (((max_y + pad).ceil() - y0) / cell).ceil().max(1.0) as usize;
    let mut z_buf = vec![stock_top; w * h];
    let r2 = tool_r * tool_r + 1e-12;
    let mut worst = (0.0_f64, 0_usize, stock_top, MoveKind::Feed);
    for (idx, m) in t.moves.iter().enumerate() {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        for (a, b) in m.segments3(0.01) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let px = a.x + u * (b.x - a.x);
                let py = a.y + u * (b.y - a.y);
                let pz = a.z + u * (b.z - a.z);
                let ix0 = (((px - tool_r - x0) / cell - 0.5).floor().max(0.0) as usize).min(w - 1);
                let ix1 = (((px + tool_r - x0) / cell - 0.5).ceil().max(0.0) as usize).min(w - 1);
                let iy0 = (((py - tool_r - y0) / cell - 0.5).floor().max(0.0) as usize).min(h - 1);
                let iy1 = (((py + tool_r - y0) / cell - 0.5).ceil().max(0.0) as usize).min(h - 1);
                let mut bite = 0.0_f64;
                for iy in iy0..=iy1 {
                    let cy = y0 + (iy as f64 + 0.5) * cell;
                    for ix in ix0..=ix1 {
                        let cx = x0 + (ix as f64 + 0.5) * cell;
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r2 {
                            let ci = iy * w + ix;
                            if pz < z_buf[ci] {
                                bite = bite.max(z_buf[ci] - pz);
                                z_buf[ci] = pz;
                            }
                        }
                    }
                }
                if idx >= from_move && bite > worst.0 {
                    worst = (bite, idx, pz, m.kind);
                }
            }
        }
    }
    worst
}

/// #8444: on a 20 mm bore with `Lead::None` and `Plunge` level transition
/// (after `Ramp`, `Helix`, or `Arc` on the first level), both with and
/// without carried stock, no lower-level plunge or link feed removes more
/// than one stepdown of material. Meanwhile `Entry3D::Plunge` still opens
/// and reuses the bounded room (M8.2 A) within one stepdown per lower level.
#[test]
fn plunge_transition_on_bore_with_carried_stock_never_cuts_deeper_than_one_stepdown() {
    let hole = round(10.0);
    for (label, entry, lead) in [
        ("Ramp+None", Entry3D::Ramp, Lead::None),
        ("Helix+None", Entry3D::Helix, Lead::None),
        ("Arc+ShortLinear", Entry3D::Arc, Lead::Linear { length: 0.1 }),
        ("Plunge+None", Entry3D::Plunge, Lead::None),
    ] {
        for level in [Link::Clearance, Link::Retract] {
            for (carried, stepdown) in [(0.0, 2.0), (5.0, 2.0), (9.0, 3.0)] {
                let mut links = Links { level, transition: Some(Entry3D::Plunge), ..Links::PLANAR };
                if carried > 0.0 {
                    links.approach.material_top = Some(carried);
                    links.approach.stock_top = Some(carried);
                }
                let mut p = bore(entry, stepdown, links);
                p.lead = lead;
                let t = contour(&hole, &p).expect("bore contour");
                assert!(t.is_chained() && t.all_finite(), "{label} {level:?}: chained");
                let w = check(&t, &hole, carried);
                assert!(w.is_empty(), "{label} {level:?}: verify {w:?}");
                let first_z = if carried > 0.0 { 0.0 } else { -stepdown };
                let (bite, idx, pz, kind) = max_lower_level_bite(&t, carried, first_z, 3.0);
                assert!(
                    bite <= stepdown + 1e-3,
                    "{label} {level:?} carried={carried} sd={stepdown}: move {idx} ({kind:?} to Z {pz:.3}) bit {bite:.3} mm (> {stepdown}); notes {:?}",
                    t.notes
                );
                // After a ring-only first entry, lower plunges stay on the ring start (no cross-core link).
                if entry != Entry3D::Plunge {
                    let lower_plunges: Vec<_> = t
                        .moves
                        .iter()
                        .filter(|m| m.kind == MoveKind::Plunge && m.to.z < first_z - 1e-6)
                        .collect();
                    assert!(!lower_plunges.is_empty(), "{label} {level:?}: expected lower plunges");
                    for m in lower_plunges {
                        let r = m.to.x.hypot(m.to.y);
                        assert!(
                            (r - 7.0).abs() <= 0.2,
                            "{label} {level:?}: lower plunge landed at r={r:.3} ({:?}), off the ring",
                            m.to
                        );
                    }
                }
            }
        }
    }
}
