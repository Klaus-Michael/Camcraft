//! #8267: a 2D Contour whose first level enters by Plunge (or Ramp/Helix)
//! and whose level transition is Arc never cuts deeper than one stepdown
//! along the wall-arc or bore-arc entry lane.
//!
//! Provenance: our own axial engagement check on a 0.5 mm Z-buffer grid;
//! no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::entry_arc, camcraft_motion::machining2d (contour_entry, contour_entry_arc, contour, contour_avoid_emit, contour_bore, contour_step, entry_warn).

use camcraft_motion::approach::{Approach, CENTER_CUT_REFUSAL};
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
use camcraft_motion::path_picks::{PathPick, PathPicks};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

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
        clearance_z: 46.5,
        retract_z: 41.5,
        top_z: 36.5,
        bottom_z: 26.0,
        stepdown: 4.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 5.0 },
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
            approach: Approach { center_cutting: true, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// Measure the worst axial engagement (mm) of any cutting move (`Feed` or `Plunge`)
/// on a `cell` mm Z-buffer height grid initialized at `top_z`, optionally
/// recording `worst` only starting at move index `from_move` (so prior moves
/// still update `z_buf`).
fn max_axial_engagement_from(t: &Toolpath, top_z: f64, tool_r: f64, cell: f64, from_move: usize) -> (f64, usize, f64, MoveKind) {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for m in &t.moves {
        for p in [m.from, m.to] {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }
    }
    let pad = tool_r + 2.0;
    let x0 = (min_x - pad).floor();
    let y0 = (min_y - pad).floor();
    let w = (((max_x + pad).ceil() - x0) / cell).ceil().max(1.0) as usize;
    let h = (((max_y + pad).ceil() - y0) / cell).ceil().max(1.0) as usize;
    let mut z_buf = vec![top_z; w * h];
    let r2 = tool_r * tool_r + 1e-12;
    let mut worst = (0.0_f64, 0_usize, top_z, MoveKind::Feed);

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
                            let cell_idx = iy * w + ix;
                            let prev = z_buf[cell_idx];
                            if pz < prev {
                                bite = bite.max(prev - pz);
                                z_buf[cell_idx] = pz;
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

fn first_level_end(t: &Toolpath, first_z: f64) -> usize {
    let mut saw_first = false;
    for (idx, m) in t.moves.iter().enumerate() {
        if m.kind != MoveKind::Rapid && (m.to.z - first_z).abs() <= 1e-6 {
            saw_first = true;
        } else if saw_first && m.kind == MoveKind::Rapid && m.to.z > first_z + 1e-6 {
            return idx;
        }
    }
    0
}

fn assert_within_stepdown_after_first_level(label: &str, t: &Toolpath, top_z: f64, p: &ContourParams) {
    assert!(t.is_chained() && t.all_finite(), "{label}: path must chain cleanly");
    let first_z = p.top_z - p.stepdown;
    let from_move = first_level_end(t, first_z);
    assert!(from_move > 0, "{label}: expected a lift after first level");
    let (bite, idx, pz, kind) = max_axial_engagement_from(t, top_z, p.tool_diameter * 0.5, 0.5, from_move);
    assert!(
        bite <= p.stepdown + 1e-3,
        "{label}: move {idx} ({kind:?} to Z {pz:.3}) cut {bite:.3} mm deep (> stepdown {}); notes: {:?}",
        p.stepdown,
        t.notes
    );
}

fn assert_within_stepdown(label: &str, t: &Toolpath, p: &ContourParams) {
    assert!(t.is_chained() && t.all_finite(), "{label}: path must chain cleanly");
    let (bite, idx, pz, kind) = max_axial_engagement_from(t, p.top_z, p.tool_diameter * 0.5, 0.5, 0);
    assert!(
        bite <= p.stepdown + 1e-3,
        "{label}: move {idx} ({kind:?} to Z {pz:.3}) cut {bite:.3} mm deep (> stepdown {}); notes: {:?}",
        p.stepdown,
        t.notes
    );
}

#[test]
fn plunge_entry_with_arc_transition_never_cuts_deeper_than_one_stepdown() {
    let part = square(0.0, 0.0, 60.0, 60.0);
    for entry in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc] {
        for level in [Link::Clearance, Link::Retract, Link::Auto] {
            let p = contour_params(entry, level, Some(Entry3D::Arc));
            let t = contour(&part, &p).expect("contour");
            assert_within_stepdown(&format!("outside {entry:?} {level:?}"), &t, &p);
        }
    }
    // Unpromoted Auto (with overlap) also stays within one stepdown.
    let mut auto_unpromoted = contour_params(Entry3D::Plunge, Link::Auto, Some(Entry3D::Arc));
    auto_unpromoted.links.approach.overlap = 0.5;
    let t = contour(&part, &auto_unpromoted).expect("unpromoted auto contour");
    assert_within_stepdown("outside Plunge Auto (overlap)", &t, &auto_unpromoted);
}

#[test]
fn avoid_contour_with_plunge_entry_and_arc_transition_stays_within_stepdown() {
    let part = square(0.0, 0.0, 60.0, 60.0);
    let v = |i: usize| Point3::new([10.0, 20.0][i & 1], [10.0, 20.0][(i >> 1) & 1], [20.0, 42.0][(i >> 2) & 1]);
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    let tris = [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)].concat();
    let avoid = AvoidSpec {
        items: vec![AvoidItem { label: "island".into(), tris, edges: vec![] }],
        cutter: Cutter::flat(&ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 25.0,
            shank_radius: 3.0,
            shank_len: 20.0,
            holder_radius: 10.0,
            holder_len: 20.0,
        }),
        clearance: 1.0,
    };
    let p = contour_params(Entry3D::Plunge, Link::Clearance, Some(Entry3D::Arc));
    let t = contour_avoid(&part, &p, &avoid).expect("avoid contour");
    assert_within_stepdown("avoid Plunge Clearance", &t, &p);
}

#[test]
fn inside_plunge_entry_with_arc_transition_never_cuts_deeper_than_one_stepdown() {
    let bore = square(0.0, 0.0, 100.0, 100.0);
    for entry in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc] {
        for level in [Link::Clearance, Link::Retract, Link::Auto] {
            for stepdown in [2.0, 3.0, 4.0, 5.0] {
                for arc_sweep in [0.0, 30.0, 60.0] {
                    for arc_radius in [0.0, 3.0, 10.0] {
                        for plunge_height in [0.0, 2.0] {
                            let mut p = contour_params(entry, level, Some(Entry3D::Arc));
                            p.side = Side::Inside;
                            p.lead = Lead::Arc { radius: 3.0 };
                            p.stepdown = stepdown;
                            p.bottom_z = 21.5;
                            p.links.approach.arc_sweep = arc_sweep;
                            p.links.approach.arc_radius = arc_radius;
                            p.links.approach.plunge_height = plunge_height;
                            let t = contour(&bore, &p).expect("inside contour");
                            assert_within_stepdown(
                                &format!("inside {entry:?} {level:?} sd={stepdown} sw={arc_sweep} ar={arc_radius} ph={plunge_height}"),
                                &t,
                                &p,
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn outside_arc_transition_sweep_and_stepdown_matrix_stays_within_stepdown() {
    let part = square(0.0, 0.0, 60.0, 60.0);
    for entry in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc] {
        for level in [Link::Clearance, Link::Retract, Link::Auto] {
            for stepdown in [2.0, 4.0, 5.0] {
                for arc_sweep in [0.0, 30.0, 60.0] {
                    for arc_radius in [0.0, 3.0, 10.0] {
                        let mut p = contour_params(entry, level, Some(Entry3D::Arc));
                        p.stepdown = stepdown;
                        p.bottom_z = 21.5;
                        p.links.approach.arc_sweep = arc_sweep;
                        p.links.approach.arc_radius = arc_radius;
                        let t = contour(&part, &p).expect("outside contour");
                        assert_within_stepdown(
                            &format!("outside {entry:?} {level:?} sd={stepdown} sw={arc_sweep} ar={arc_radius}"),
                            &t,
                            &p,
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn non_centre_cutting_ramp_with_arc_transition_refuses_by_name() {
    let part = square(0.0, 0.0, 60.0, 60.0);
    let mut p = contour_params(Entry3D::Ramp, Link::Clearance, Some(Entry3D::Arc));
    p.links.approach.center_cutting = false;
    let err = contour(&part, &p).expect_err("non-centre-cutting plunge at arc start must refuse").to_string();
    assert!(err.contains(CENTER_CUT_REFUSAL), "{err}");
}

#[test]
fn wall_arc_pre_steps_at_most_one_stepdown_through_carried_stock() {
    let part = square(0.0, 0.0, 60.0, 60.0);
    let mut p = contour_params(Entry3D::Plunge, Link::Clearance, Some(Entry3D::Arc));
    p.links.approach.material_top = Some(46.5);
    p.clearance_z = 56.5;
    p.retract_z = 51.5;
    let t = contour(&part, &p).expect("carried stock wall contour");
    assert_within_stepdown_after_first_level("wall carried stock", &t, p.links.approach.entry_top(p.top_z), &p);
}

#[test]
fn bore_arc_pre_steps_at_most_one_stepdown_through_carried_stock() {
    let bore = square(0.0, 0.0, 100.0, 100.0);
    let mut p = contour_params(Entry3D::Plunge, Link::Clearance, Some(Entry3D::Arc));
    p.side = Side::Inside;
    p.lead = Lead::Arc { radius: 3.0 };
    p.links.approach.material_top = Some(46.5);
    p.clearance_z = 56.5;
    p.retract_z = 51.5;
    let t = contour(&bore, &p).expect("carried stock bore contour");
    assert_within_stepdown_after_first_level("bore carried stock", &t, p.links.approach.entry_top(p.top_z), &p);
}

#[test]
fn wall_arc_keeps_shorter_lower_level_lane_open_without_extra_pre_steps() {
    let part = square(0.0, 0.0, 60.0, 60.0);
    // Start at (30, 0) with perpendicular lead length 5 -> e2 = (30, -8)
    // heading +Y. Island blocks Y <= -12.2 behind e2 (4.2 mm lead room):
    // level 1 (h=4.0) halves nominal R=6.0 to R=4.0 (lead 4.0); level 2
    // (h=1.0) fits R=6.0 with shorter lead 3.317 < 4.0, so no pre-step is
    // emitted on level 2.
    let v = |i: usize| Point3::new([20.0, 40.0][i & 1], [-25.0, -15.25][(i >> 1) & 1], [20.0, 42.0][(i >> 2) & 1]);
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    let tris = [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)].concat();
    let avoid = AvoidSpec {
        items: vec![AvoidItem { label: "island".into(), tris, edges: vec![] }],
        cutter: Cutter::flat(&ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 25.0,
            shank_radius: 3.0,
            shank_len: 20.0,
            holder_radius: 10.0,
            holder_len: 20.0,
        }),
        clearance: 0.0,
    };
    let mut p = contour_params(Entry3D::Arc, Link::Clearance, Some(Entry3D::Arc));
    p.lead = Lead::Perpendicular { length: 5.0 };
    p.bottom_z = 27.5; // levels 32.5, 28.5, 27.5 (h2 = 1.0)
    p.links.approach.arc_radius = 6.0;
    p.picks = PathPicks { start: vec![PathPick::xy(Point2::new(30.0, 0.0))], ..Default::default() };
    let t = contour_avoid(&part, &p, &avoid).expect("avoid contour with shorter lower arc");
    assert_within_stepdown("shorter lower wall arc", &t, &p);
    assert!(
        !t.notes.iter().any(|n| n.contains("trimmed blocked") || n.contains("no arc fits")),
        "expected unclipped ring and fitted wall arcs: notes={:?}",
        t.notes
    );
    let plunge_zs: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to.z).collect();
    assert_eq!(
        plunge_zs,
        vec![36.5, 32.5, 28.5],
        "expected only 1 plunge per level (no extra pre-step): plunge_zs={plunge_zs:?}, notes={:?}",
        t.notes
    );
}
