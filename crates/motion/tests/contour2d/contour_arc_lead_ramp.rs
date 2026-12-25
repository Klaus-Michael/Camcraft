//! #5439: 2D Contour ramp entry over a lead-in uses the lead's air
//! before stepping onto the wall, and flies arc leads (and wall arcs)
//! as helical `G2`/`G3` moves instead of 0.05 mm `G1` chords.
//!
//! Provenance: our own tests over RS-274 / ISO 6983 helical circular
//! interpolation and standard zig-zag ramp entry; no vendor material
//! consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour, contour_wall_ramp, contour_bore).

use std::f64::consts::{FRAC_PI_2, PI};

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

fn rounded_rect(hx: f64, hy: f64, r: f64) -> Region {
    let mut pts = Vec::new();
    let corners = [
        (hx - r, hy - r, 0.0),
        (-(hx - r), hy - r, FRAC_PI_2),
        (-(hx - r), -(hy - r), PI),
        (hx - r, -(hy - r), 3.0 * FRAC_PI_2),
    ];
    for (cx, cy, a0) in corners {
        for i in 0..=16 {
            let a = a0 + FRAC_PI_2 * (i as f64 / 16.0);
            pts.push(Point2::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    Region::new(vec![Loop::new(pts).expect("rounded rect loop")]).expect("rounded rect")
}

fn square(h: f64) -> Region {
    let pts = vec![
        Point2::new(-h, -h),
        Point2::new(h, -h),
        Point2::new(h, h),
        Point2::new(-h, h),
    ];
    Region::new(vec![Loop::new(pts).expect("square loop")]).expect("square")
}

fn ramp_params(lead: Lead, side: Side, tool_d: f64, top_z: f64, bottom_z: f64, stepdown: f64) -> ContourParams {
    let mut links = Links::PLANAR;
    links.pass = Link::Clearance;
    links.approach.ramp_angle = 3.0;
    links.approach.plunge_height = 2.0;
    ContourParams {
        tool_diameter: tool_d,
        stock_to_leave: 0.3,
        clearance_z: top_z + 10.0,
        retract_z: top_z + 5.0,
        top_z,
        bottom_z,
        stepdown,
        feed: 1500.0,
        plunge_feed: 500.0,
        climb: true,
        side,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Ramp,
        helix_radius: 2.0,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn xy_len(m: &Move) -> f64 {
    match m.arc {
        None => (m.to.x - m.from.x).hypot(m.to.y - m.from.y),
        Some(a) => {
            let ang = |p: camcraft_motion::geometry::Point3| (p.y - a.center.y).atan2(p.x - a.center.x);
            let mut d = if a.ccw { ang(m.to) - ang(m.from) } else { ang(m.from) - ang(m.to) };
            d = d.rem_euclid(2.0 * PI);
            if d <= 0.0 {
                d = 2.0 * PI;
            }
            (m.from.x - a.center.x).hypot(m.from.y - a.center.y) * d
        }
    }
}

fn descent_stats(t: &Toolpath) -> (f64, usize, Vec<&Move>) {
    let mut worst = 0.0f64;
    let mut axial = 0usize;
    let mut ramps = Vec::new();
    for m in &t.moves {
        let dz = m.from.z - m.to.z;
        if m.kind == MoveKind::Rapid || dz <= 1e-9 {
            continue;
        }
        let len = xy_len(m);
        if len <= 1e-9 {
            axial += 1;
        } else {
            worst = worst.max((dz / len).atan().to_degrees());
            ramps.push(m);
        }
    }
    (worst, axial, ramps)
}

#[test]
fn wall_side_arc_lead_ramp_stays_in_lead_air_and_posts_helical_arcs() {
    let part = rounded_rect(40.0, 66.5, 10.0);
    let p = ramp_params(Lead::Arc { radius: 20.0 }, Side::Outside, 50.0, -4.575, -18.3, 4.575);
    let mut p_plunge = p.clone();
    p_plunge.entry = Entry3D::Plunge;
    let baseline = contour(&part, &p_plunge).expect("baseline plunge contour");
    let lead_arc = baseline
        .moves
        .iter()
        .find(|m| m.kind == MoveKind::Feed && m.arc.is_some())
        .expect("baseline has an arc lead");
    let lead_center = lead_arc.arc.expect("arc").center;
    let lead_start = Point2::new(lead_arc.from.x, lead_arc.from.y);
    let lead_seam = Point2::new(lead_arc.to.x, lead_arc.to.y);

    let t = contour(&part, &p).expect("ramped arc contour");
    assert!(t.is_chained() && t.all_finite());
    let (worst, axial, ramps) = descent_stats(&t);
    assert_eq!(axial, 0, "no axial dives: {:?}", t.notes);
    assert!(worst > 1.0 && worst <= 3.0 + 1e-3, "ramp angle {worst} <= 3 deg");
    assert!(!ramps.is_empty(), "ramp moves must exist");
    assert!(
        ramps.iter().all(|m| m.arc.is_some()),
        "every arc-lead ramp move must be a helical arc, not linear chords: {ramps:?}"
    );
    // Every ramp endpoint lies on the R20 arc lead circle between lead_start and lead_seam.
    let a_start = (lead_start.y - lead_center.y).atan2(lead_start.x - lead_center.x);
    let a_seam = (lead_seam.y - lead_center.y).atan2(lead_seam.x - lead_center.x);
    let ccw = lead_arc.arc.expect("arc").ccw;
    let lead_sweep = if ccw { a_seam - a_start } else { a_start - a_seam }.rem_euclid(2.0 * PI);
    for m in &ramps {
        let a = m.arc.expect("helical arc");
        assert!(
            (a.center.x - lead_center.x).hypot(a.center.y - lead_center.y) < 1e-6,
            "ramp arc center {:?} differs from lead center {lead_center:?}",
            a.center
        );
        let r = (m.to.x - lead_center.x).hypot(m.to.y - lead_center.y);
        assert!((r - 20.0).abs() < 1e-4, "ramp endpoint radius {r} != 20");
        let ang = (m.to.y - lead_center.y).atan2(m.to.x - lead_center.x);
        let sw = if ccw { ang - a_start } else { a_start - ang }.rem_euclid(2.0 * PI);
        assert!(
            sw <= lead_sweep + 1e-4 || (2.0 * PI - sw) <= 1e-4,
            "ramp walked past the lead seam onto the wall: sweep {sw} > {lead_sweep}"
        );
    }
}

#[test]
fn wall_side_tangential_and_linear_lead_ramps_use_lead_air_before_wall() {
    let part = rounded_rect(40.0, 66.5, 10.0);

    // Tangential semicircle R15 (47.12 mm arc length >= 38.16 mm run for 2 mm stepdown).
    let p_tan = ramp_params(Lead::Tangential { radius: 15.0 }, Side::Outside, 50.0, 0.0, -4.0, 2.0);
    let mut p_tan_base = p_tan.clone();
    p_tan_base.entry = Entry3D::Plunge;
    let base_tan = contour(&part, &p_tan_base).expect("tan baseline");
    let tan_arc = base_tan.moves.iter().find(|m| m.kind == MoveKind::Feed && m.arc.is_some()).expect("tan arc");
    let tan_center = tan_arc.arc.expect("arc").center;

    let t_tan = contour(&part, &p_tan).expect("tan ramp");
    let (worst, axial, ramps) = descent_stats(&t_tan);
    assert_eq!(axial, 0);
    assert!(worst <= 3.0 + 1e-3);
    assert!(!ramps.is_empty());
    assert!(ramps.iter().all(|m| {
        m.arc.is_some_and(|a| (a.center.x - tan_center.x).hypot(a.center.y - tan_center.y) < 1e-6)
    }));

    // Linear 30 mm lead: 4.575 mm stepdown needs 87.3 mm run -> 2 legs of 21.82 mm <= 30 mm.
    let p_lin = ramp_params(Lead::Linear { length: 30.0 }, Side::Outside, 50.0, -4.575, -13.725, 4.575);
    let mut p_lin_base = p_lin.clone();
    p_lin_base.entry = Entry3D::Plunge;
    let base_lin = contour(&part, &p_lin_base).expect("lin baseline");
    let lin_lead = base_lin.moves.iter().find(|m| m.kind == MoveKind::Feed).expect("lin lead");
    let l0 = Point2::new(lin_lead.from.x, lin_lead.from.y);
    let l1 = Point2::new(lin_lead.to.x, lin_lead.to.y);
    let t_lin = contour(&part, &p_lin).expect("lin ramp");
    let (worst_lin, axial_lin, ramps_lin) = descent_stats(&t_lin);
    assert_eq!(axial_lin, 0);
    assert!(worst_lin <= 3.0 + 1e-3);
    assert!(!ramps_lin.is_empty());
    for m in &ramps_lin {
        let on_lead = [m.from, m.to].into_iter().all(|q| {
            let dx = l1.x - l0.x;
            let dy = l1.y - l0.y;
            let u = ((q.x - l0.x) * dx + (q.y - l0.y) * dy) / (dx * dx + dy * dy);
            let px = l0.x + u * dx;
            let py = l0.y + u * dy;
            (-1e-6..=1.0 + 1e-6).contains(&u) && (q.x - px).hypot(q.y - py) < 1e-5
        });
        assert!(on_lead, "linear-lead ramp stepped onto the wall: {m:?} outside {l0:?} -> {l1:?}");
    }
}

#[test]
fn wall_side_short_arc_lead_falls_back_to_wall_keeping_arcs() {
    let part = rounded_rect(40.0, 66.5, 10.0);
    let p = ramp_params(Lead::Arc { radius: 0.2 }, Side::Outside, 50.0, -4.575, -9.15, 4.575);
    let t = contour(&part, &p).expect("short arc lead falls back to [lead, walk]");
    let (worst, axial, ramps) = descent_stats(&t);
    assert_eq!(axial, 0, "no axial dive: {:?}", t.notes);
    assert!(worst <= 3.0 + 1e-3, "ramp angle {worst} <= 3 deg");
    assert!(
        ramps.iter().any(|m| m.arc.is_some()),
        "arc lead piece in combined fallback keeps helical arcs: {ramps:?}"
    );
}

#[test]
fn bore_side_arc_lead_ramp_uses_lead_air_and_helical_arcs() {
    let hole = square(25.0);
    let p = ramp_params(Lead::Arc { radius: 10.0 }, Side::Inside, 6.0, 0.0, -4.0, 2.0);
    let mut p_base = p.clone();
    p_base.entry = Entry3D::Plunge;
    let base = contour(&hole, &p_base).expect("bore baseline");
    let lead_arc = base.moves.iter().find(|m| m.kind == MoveKind::Feed && m.arc.is_some()).expect("bore arc lead");
    let center = lead_arc.arc.expect("arc").center;

    let t = contour(&hole, &p).expect("bore arc ramp");
    let (worst, axial, ramps) = descent_stats(&t);
    assert_eq!(axial, 0, "no axial dives: {:?}", t.notes);
    assert!(worst <= 3.0 + 1e-3, "ramp angle {worst} <= 3 deg");
    assert!(!ramps.is_empty());
    assert!(ramps.iter().all(|m| {
        m.arc.is_some_and(|a| (a.center.x - center.x).hypot(a.center.y - center.y) < 1e-6)
    }));
}
