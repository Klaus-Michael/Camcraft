//! #5445: 3D Pocket Offset rings round a part with PassStart::Outside
//! build rings round the part, trimmed to the area, and link at depth
//! without splitting each ring into separate piece re-entries.
//!
//! Gate map: covers camcraft_motion::machining3d (hsm, ladder, level_side)
//! and camcraft_motion::machining2d (level_rings, level_order, ring_side,
//! ring_links).
//! Provenance: our own regression for #5445 (made-up plus-boss fixture);
//! no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Approach, Links};
use camcraft_motion::load::DEFAULT_OPTIMAL_LOAD;
use camcraft_motion::machining2d::{PassStart, PocketStrategy};
use camcraft_motion::machining3d::{OpenStock, Pocket3DParams, pocket3d_open_prev, stock_band};

fn rect(hx: f64, hy: f64) -> Region {
    let l = Loop::new(vec![Point2::new(-hx, -hy), Point2::new(hx, -hy), Point2::new(hx, hy), Point2::new(-hx, hy)]);
    Region::new(vec![l.expect("loop")]).expect("region")
}

fn rrect(w: f64, h: f64, r: f64) -> Region {
    let mut pts = Vec::new();
    let corners = [
        (w * 0.5 - r, h * 0.5 - r, 0.0_f64),
        (-w * 0.5 + r, h * 0.5 - r, 90.0),
        (-w * 0.5 + r, -h * 0.5 + r, 180.0),
        (w * 0.5 - r, -h * 0.5 + r, 270.0),
    ];
    let n = 30usize;
    for (cx, cy, a0) in corners {
        for k in 0..=n {
            let a = (a0 + 90.0 * (k as f64) / (n as f64)).to_radians();
            pts.push(Point2::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    Region::new(vec![Loop::new(pts).expect("rrect loop")]).expect("rrect region")
}

fn star_prism(loop_pts: &[Point2], z0: f64, z1: f64) -> Vec<Triangle> {
    let mut tris = Vec::new();
    let n = loop_pts.len();
    let c0 = Point3::new(0.0, 0.0, z0);
    let c1 = Point3::new(0.0, 0.0, z1);
    for i in 0..n {
        let a = loop_pts[i];
        let b = loop_pts[(i + 1) % n];
        // Bottom cap (-Z normal, assuming CCW loop)
        tris.push(Triangle::new(c0, Point3::new(b.x, b.y, z0), Point3::new(a.x, a.y, z0)));
        // Top cap (+Z normal)
        tris.push(Triangle::new(c1, Point3::new(a.x, a.y, z1), Point3::new(b.x, b.y, z1)));
        // Side wall (outward normal)
        let a0 = Point3::new(a.x, a.y, z0);
        let b0 = Point3::new(b.x, b.y, z0);
        let a1 = Point3::new(a.x, a.y, z1);
        let b1 = Point3::new(b.x, b.y, z1);
        tris.push(Triangle::new(a0, b0, b1));
        tris.push(Triangle::new(a0, b1, a1));
    }
    tris
}

fn plusboss_silhouette() -> Region {
    rrect(70.0, 120.0, 12.0).union(&rrect(50.0, 140.0, 6.0)).expect("union")
}

fn plusboss_model() -> Vec<Triangle> {
    let lower = plusboss_silhouette();
    let upper = rrect(66.0, 116.0, 10.0);
    let mut tris = star_prism(lower.loops()[0].points(), -20.0, -8.0);
    tris.extend(star_prism(upper.loops()[0].points(), -8.0, 0.0));
    tris
}

fn plusboss_stock() -> Region {
    // 81 x 141 box: tab ends 0.5 inside stock, sides 5.5 inside stock.
    rect(40.5, 70.5)
}

fn plusboss_footprint(r: f64, leave: f64, center_cutting: bool) -> Region {
    let sil = plusboss_silhouette();
    let stock = plusboss_stock();
    let air = !center_cutting;
    let band = stock_band(r, air) + if air { leave.max(0.0) + 1.0 } else { 0.0 };
    let mut fp = camcraft_motion::machining3d::open_sides(&sil, r, &Region::empty(), Some(&stock), band).expect("open_sides");
    // Match app's wall_reach (#6124)
    let reach = 2.0 * (r + leave) + 0.02;
    let ring = sil.offset(reach).expect("ring");
    let beside = stock.difference(&sil.offset(0.05).expect("sil")).expect("beside");
    if beside.area().abs() > 1e-4 {
        let grow = ring.intersect(&beside.offset(reach).expect("grow")).expect("int");
        fp = fp.union(&grow).expect("union");
    }
    fp
}

fn params_d10() -> Pocket3DParams {
    Pocket3DParams {
        links: Links {
            approach: Approach { center_cutting: true, ramp_angle: 3.0, ..Links::ROUGH3D.approach },
            ..Links::ROUGH3D
        },
        tool_diameter: 10.0,
        stepover: 6.0,
        stock_to_leave: 0.3,
        clearance_z: 25.0,
        top_z: 0.0,
        bottom_z: -19.7,
        stepdown: 5.0,
        feed: 2400.0,
        plunge_feed: 600.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Ramp,
        helix_radius: 1.5,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
        pass_start: PassStart::Outside,
    }
}

fn params_d50() -> Pocket3DParams {
    Pocket3DParams {
        links: Links {
            approach: Approach { center_cutting: false, ramp_angle: 3.0, ..Links::ROUGH3D.approach },
            ..Links::ROUGH3D
        },
        tool_diameter: 50.0,
        stepover: 25.0,
        stock_to_leave: 0.3,
        clearance_z: 25.0,
        top_z: 0.0,
        bottom_z: -19.7,
        stepdown: 5.0,
        feed: 2400.0,
        plunge_feed: 600.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Ramp,
        helix_radius: 1.5,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
        pass_start: PassStart::Outside,
    }
}

fn stats(path: &Toolpath) -> (usize, usize, usize, usize, f64) {
    let mut lifts = 0usize;
    let mut descents = 0usize;
    let mut plunges = 0usize;
    let mut feed_len = 0.0;
    for m in &path.moves {
        if m.kind == MoveKind::Rapid && m.to.z > m.from.z + 1e-6 && m.to.z >= 24.9 {
            lifts += 1;
        }
        if m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-6 {
            descents += 1;
            if m.kind == MoveKind::Plunge {
                plunges += 1;
            }
        }
        if m.kind == MoveKind::Feed {
            feed_len += ((m.to.x - m.from.x).powi(2) + (m.to.y - m.from.y).powi(2) + (m.to.z - m.from.z).powi(2)).sqrt();
        }
    }
    let crossings = camcraft_sim::verify::crossed_pairs(path, 0.01).len();
    (lifts, descents, plunges, crossings, feed_len)
}

#[test]
fn plusboss_d10_outside_rings_cut_around_the_part_without_extra_lifts_or_crossings() {
    let model = plusboss_model();
    let stock = plusboss_stock();
    let p = params_d10();
    let fp = plusboss_footprint(5.0, 0.3, true);
    let t0 = std::time::Instant::now();
    let path = pocket3d_open_prev(&model, &fp, Some(OpenStock::prism(&stock)), &p, None).expect("d10 path");
    eprintln!("D10 gen took {:?}, moves={}", t0.elapsed(), path.moves.len());
    let (lifts, descents, plunges, crossings, feed_len) = stats(&path);
    eprintln!("D10 stats: lifts={lifts} descents={descents} plunges={plunges} crossings={crossings} feed_len={feed_len:.1} moves={}", path.moves.len());
    eprintln!("D10 notes: {:?}", path.notes);
    assert_eq!(crossings, 0, "D10 path must have 0 crossing pairs, got {crossings}");
    assert!(lifts <= 15, "D10 path lifts={lifts} (should not lift between every C-piece around the upper boss)");
    assert!(!path.notes.iter().any(|n| n == camcraft_motion::machining3d::AIR_ENTRY), "center-cutting D10 must not emit AIR_ENTRY: {:?}", path.notes);
}

#[test]
fn plusboss_d10_waterline_cuts_around_the_part_without_extra_lifts_or_crossings() {
    let model = plusboss_model();
    let stock = plusboss_stock();
    let mut p = params_d10();
    p.strategy = PocketStrategy::Waterline;
    p.stepover = 5.0; // Waterline takes at most one tool radius (#8136)
    let fp = plusboss_footprint(5.0, 0.3, true);
    let path = pocket3d_open_prev(&model, &fp, Some(OpenStock::prism(&stock)), &p, None).expect("d10 waterline");
    let (lifts, _descents, _plunges, crossings, _feed_len) = stats(&path);
    assert_eq!(crossings, 0, "D10 waterline must have 0 crossing pairs, got {crossings}");
    assert!(lifts <= 15, "D10 waterline lifts={lifts}");
    assert!(!path.notes.iter().any(|n| n == camcraft_motion::machining3d::AIR_ENTRY), "center-cutting D10 waterline must not emit AIR_ENTRY: {:?}", path.notes);
}

#[test]
fn plusboss_d50_outside_rings_enter_in_air_with_no_crossings() {
    let model = plusboss_model();
    let stock = plusboss_stock();
    let p = params_d50();
    let fp = plusboss_footprint(25.0, 0.3, false);
    let path = pocket3d_open_prev(&model, &fp, Some(OpenStock::prism(&stock)), &p, None).expect("d50 path");
    let (lifts, descents, plunges, crossings, feed_len) = stats(&path);
    eprintln!("D50 stats: lifts={lifts} descents={descents} plunges={plunges} crossings={crossings} feed_len={feed_len:.1} moves={}", path.moves.len());
    eprintln!("D50 notes: {:?}", path.notes);
    assert_eq!(crossings, 0, "D50 path must have 0 crossing pairs, got {crossings}");
    assert!(lifts <= 15, "D50 path lifts={lifts}");
    assert!(path.notes.iter().any(|n| n == camcraft_motion::machining3d::AIR_ENTRY), "non-center-cutting D50 must emit AIR_ENTRY: {:?}", path.notes);
}
