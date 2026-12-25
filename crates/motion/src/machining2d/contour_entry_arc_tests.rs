use super::*;
use crate::approach::Approach;
use crate::geo2d::Loop;
use crate::links::{Link, Links};
use crate::machining2d::contour_params::{Lead, Side};
use crate::machining2d::fillet::Legal;
use crate::machining2d::levels::{Cert, Motion};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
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

fn test_params(side: Side, arc_radius: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 46.5,
        retract_z: 41.5,
        top_z: 36.5,
        bottom_z: 24.5,
        stepdown: 4.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side,
        lead: Lead::Linear { length: 5.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 4.0,
        tab_height: 1.5,
        entry: Entry3D::Arc,
        helix_radius: 1.5,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level: Link::Clearance,
            transition: Some(Entry3D::Arc),
            approach: Approach { center_cutting: true, arc_radius, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

#[test]
fn wall_covers_filter_pre_steps_when_opened_lane_is_narrower_or_shifted() {
    let p = test_params(Side::Outside, 4.0);
    let reg = rect(0.0, 0.0, 60.0, 60.0);
    let cert = Cert::Region(&reg);
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed);
    let legal = Legal { region: &reg, inside: false, air_left: Some(true) };
    let eng = Engage { p: &p, center: &reg, cert: &cert, plan: &[], m: &m, legal: &legal, prior: &[] };
    let e2 = Point2::new(-10.0, 30.0);
    let first = Seg::Line(vec![Point2::new(-3.0, 30.0)]);

    // Case 1: earlier level opened a narrower lane (radius 2.0, start 2.0 behind e2).
    let mut b1 = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    let mut opened = Some(OpenedArc { e2, start: Point2::new(-12.0, 30.0), radius: 2.0, top: 32.5, z: 28.5 });
    wall_arc_to(&mut b1, &eng, &mut opened, e2, 24.5, 28.5, 2, p.retract_z, Some(&first)).expect("wall_arc_to");
    let plunges1 = b1.moves().iter().filter(|mv| mv.kind == MoveKind::Plunge).count();
    assert_eq!(plunges1, 3, "narrower opened lane must pre-step 36.5->32.5->28.5 before 28.5->24.5");

    // Case 2: earlier level opened at a shifted e2.
    let mut b2 = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    let mut shifted = Some(OpenedArc { e2: Point2::new(-10.0, 20.0), start: Point2::new(-14.0, 20.0), radius: 4.0, top: 32.5, z: 28.5 });
    wall_arc_to(&mut b2, &eng, &mut shifted, e2, 24.5, 28.5, 2, p.retract_z, Some(&first)).expect("wall_arc_to");
    let plunges2 = b2.moves().iter().filter(|mv| mv.kind == MoveKind::Plunge).count();
    assert_eq!(plunges2, 3, "shifted e2 must pre-step 36.5->32.5->28.5 before 28.5->24.5");
}

#[test]
fn bore_covers_filter_pre_steps_when_opened_lane_has_smaller_radius() {
    let p = test_params(Side::Inside, 14.0);
    let center = rect(0.0, 0.0, 100.0, 100.0);
    let e2 = Point2::new(50.0, 50.0);
    let first = Seg::Line(vec![Point2::new(60.0, 50.0)]);
    // Earlier level opened a narrower lane (radius 3.0 < step 4.0, so bore_arc_entry picks arc_radius 14.0).
    let opened = Some(OpenedArc { e2, start: Point2::new(47.0, 50.0), radius: 3.0, top: 38.5, z: 28.5 });
    let mut b = PathBuilder::new(Point3::new(50.0, 50.0, p.clearance_z));
    bore_arc_entry(&mut b, &p, &center, opened, e2, 24.5, 28.5, p.clearance_z, 38.5, 36.5, false, 2, Some(&first))
        .expect("bore_arc_entry");
    let retract_rapids = b.moves().iter().filter(|mv| mv.kind == MoveKind::Rapid && (mv.to.z - p.clearance_z).abs() < 1e-6 && mv.from.z < mv.to.z).count();
    assert_eq!(retract_rapids, 2, "larger bore arc (R=14 > 3) must emit 2 pre-step arcs before 38.5->24.5");
}

#[test]
fn covers_bore_keeps_shorter_uncapped_lower_arc_open() {
    let e2 = Point2::new(50.0, 50.0);
    let opened = OpenedArc { e2, start: Point2::new(45.0, 50.0), radius: 4.0, top: 32.5, z: 28.5 };
    let shorter_uncapped = ArcLead { start: Point2::new(46.0, 50.0), radius: 5.0, fan: vec![], top: 28.5 };
    assert!(opened.covers_bore(e2, &shorter_uncapped, 36.5, 27.5, 4.0));
    let shorter_capped = ArcLead { start: Point2::new(46.0, 50.0), radius: 5.0, fan: vec![], top: 28.0 };
    assert!(!opened.covers_bore(e2, &shorter_capped, 36.5, 27.5, 4.0));
}
