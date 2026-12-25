//! #8537: 2D Contour on the bore side with entry `Arc` (or `transition: Arc`)
//! steps lower-level descents down from the opened arc so the second-level
//! arc never cuts deeper than one stepdown on the 0.25 mm height grid.
//!
//! Provenance: our own axial engagement check on a 0.25 mm Z-buffer grid;
//! no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::entry_arc, camcraft_motion::machining2d (contour_entry, contour_entry_arc, contour, contour_bore, contour_step).

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ])
        .unwrap(),
    ])
    .unwrap()
}

fn contour_params(entry: Entry3D, level: Link, transition: Option<Entry3D>) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 15.0,
        retract_z: 5.0,
        top_z: 0.0,
        bottom_z: -8.0,
        stepdown: 4.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Arc { radius: 2.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 4.0,
        tab_height: 1.5,
        entry,
        helix_radius: 1.5,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level,
            transition,
            approach: Approach { center_cutting: true, plunge_height: 1.0, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn assert_whole_move_grid_within_stepdown(label: &str, t: &Toolpath, top_z: f64, tool_r: f64, stepdown: f64) {
    assert!(t.is_chained() && t.all_finite(), "{label}: path must chain cleanly");
    let cell = 0.25_f64;
    let reach = tool_r - 0.05;
    let half = 25.0_f64;
    let n = ((2.0 * half) / cell) as usize;
    let mut h = vec![top_z; n * n];
    let at = |i: usize| -half + (i as f64 + 0.5) * cell;
    for (mi, m) in t.moves.iter().enumerate() {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let mut m_worst = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let mut updates = Vec::new();
        for (a, b) in m.segments3(0.01) {
            // A descent is sampled along its 3D length: the arc starts almost
            // vertical, and a step in XY alone reads up to 1.7 mm of Z at once.
            let dz = b.z - a.z;
            let step = if dz.abs() > 1e-9 { 0.05 } else { cell };
            let steps = ((b.x - a.x).hypot(b.y - a.y).hypot(dz) / step).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let px = a.x + u * (b.x - a.x);
                let py = a.y + u * (b.y - a.y);
                let pz = a.z + u * (b.z - a.z);
                let ix0 = (((px - reach + half) / cell).floor().max(0.0) as usize).min(n - 1);
                let ix1 = (((px + reach + half) / cell).ceil().max(0.0) as usize).min(n - 1);
                let iy0 = (((py - reach + half) / cell).floor().max(0.0) as usize).min(n - 1);
                let iy1 = (((py + reach + half) / cell).ceil().max(0.0) as usize).min(n - 1);
                for iy in iy0..=iy1 {
                    let cy = at(iy);
                    for ix in ix0..=ix1 {
                        let cx = at(ix);
                        if (cx - px).hypot(cy - py) <= reach {
                            let ci = iy * n + ix;
                            let d = h[ci] - pz;
                            if d > m_worst.0 {
                                m_worst = (d, cx, cy, pz);
                            }
                            updates.push((ci, pz));
                        }
                    }
                }
            }
        }
        for (ci, pz) in updates {
            h[ci] = h[ci].min(pz);
        }
        assert!(
            m_worst.0 <= stepdown + 1e-6,
            "{label}: move {mi} ({:?}) ({:.3},{:.3},{:.3})->({:.3},{:.3},{:.3}) cuts {:.3} mm at ({:.3}, {:.3}) z={:.3} (> stepdown {stepdown})",
            m.kind,
            m.from.x,
            m.from.y,
            m.from.z,
            m.to.x,
            m.to.y,
            m.to.z,
            m_worst.0,
            m_worst.1,
            m_worst.2,
            m_worst.3,
        );
    }
}

#[test]
fn inside_arc_entry_second_level_never_cuts_deeper_than_one_stepdown() {
    // #8537: 40 x 40 mm sharp-cornered bore centred at (0, 0), D6 flat
    // centre-cutting, Inside, climb, Top Z 0, Bottom Z -8 (-12, -6),
    // stepdown 4, clearance 15, retract 5, plunge_height 1, tol 0.01,
    // Lead::Arc(2), Entry3D::Arc / Plunge / Ramp / Helix -> Arc,
    // Link::Clearance and Link::Retract.
    let bore = square(-20.0, -20.0, 20.0, 20.0);
    for entry in [Entry3D::Arc, Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix] {
        for level in [Link::Clearance, Link::Retract] {
            for bottom_z in [-6.0, -8.0, -12.0] {
                for plunge_height in [0.0, 1.0, 2.0] {
                    let mut p = contour_params(entry, level, Some(Entry3D::Arc));
                    p.bottom_z = bottom_z;
                    p.links.approach.plunge_height = plunge_height;
                    let t = contour(&bore, &p).expect("inside contour");
                    assert_whole_move_grid_within_stepdown(
                        &format!("inside {entry:?}->Arc {level:?} bot={bottom_z} ph={plunge_height}"),
                        &t,
                        p.top_z,
                        p.tool_diameter * 0.5,
                        p.stepdown,
                    );
                    if entry == Entry3D::Arc && bottom_z == -8.0 && plunge_height == 1.0 {
                        let vertical_arcs: Vec<_> = t.moves.iter().filter(|m| m.arc.is_some_and(|a| !a.plane.is_xy())).collect();
                        assert_eq!(vertical_arcs.len(), 2, "expected 1 arc per level (no duplicate pre-step): {vertical_arcs:?}");
                        assert!(
                            (vertical_arcs[0].from.x - vertical_arcs[1].from.x).abs() <= 1e-6
                                && (vertical_arcs[0].from.y - vertical_arcs[1].from.y).abs() <= 1e-6,
                            "second-level arc must start at the first-level arc XY: {:?} vs {:?}",
                            vertical_arcs[0].from,
                            vertical_arcs[1].from,
                        );
                    }
                }
            }
        }
    }
}
