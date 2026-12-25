//! 2D Contour dive clearance against `stock_footprint` (#5438): a tool
//! that is not centre-cutting may still dive at a lead-in or between
//! levels when its entire tool disc (`tool_diameter * 0.5`) stays clear
//! of known stock, while any disc overlap or missing footprint refuses
//! by name (`CENTER_CUT_REFUSAL`).
//!
//! Provenance: general machining practice for non-centre-cutting tools;
//! this project's own stock-clearance law and original fixtures.

use camcraft_motion::approach::{Approach, CENTER_CUT_REFUSAL};
use camcraft_motion::cl::MoveKind;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_along_chain};

fn box_region(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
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

fn non_cc_params(entry: Entry3D, lead: Lead, stock_footprint: Option<Region>) -> ContourParams {
    ContourParams {
        tool_diameter: 50.0,
        stock_to_leave: 0.0,
        clearance_z: 30.0,
        retract_z: 15.0,
        top_z: 0.0,
        bottom_z: -5.0,
        stepdown: 2.5,
        feed: 1000.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Outside,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            approach: Approach {
                center_cutting: false,
                ..Approach::DEFAULT
            },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint,
        stock_solid: None,
    }
}

fn first_plunge_xy(path: &camcraft_motion::cl::Toolpath) -> Point2 {
    let m = path
        .moves
        .iter()
        .find(|m| m.kind == MoveKind::Plunge)
        .expect("plunge move");
    Point2::new(m.to.x, m.to.y)
}

#[test]
fn non_centre_cutting_plunge_and_arc_outside_stock_succeed() {
    let boss = box_region(-40.0, -40.0, 40.0, 40.0);
    // Tool radius = 25 mm. With Perpendicular lead = 35 mm on the outside
    // offset at +/-65 mm, the dive sits ~100 mm from origin (> 40 + 25 = 65).
    let lead = Lead::Perpendicular { length: 35.0 };
    for entry in [Entry3D::Plunge, Entry3D::Arc] {
        let p = non_cc_params(entry, lead, Some(boss.clone()));
        let path = contour(&boss, &p)
            .unwrap_or_else(|e| panic!("{entry:?} outside stock must succeed: {e}"));
        let xy = first_plunge_xy(&path);
        assert!(
            xy.x.abs() > 65.0 || xy.y.abs() > 65.0,
            "{entry:?} dive {xy:?} should lie outside boss + tool_r"
        );
    }
}

#[test]
fn partial_rim_overlap_and_missing_stock_still_refuse() {
    let boss = box_region(-40.0, -40.0, 40.0, 40.0);
    let lead = Lead::Perpendicular { length: 35.0 };

    // Missing footprint ("unseen stock is solid") refuses both Plunge and Arc.
    for entry in [Entry3D::Plunge, Entry3D::Arc] {
        let err = contour(&boss, &non_cc_params(entry, lead, None))
            .expect_err("missing stock_footprint must refuse")
            .to_string();
        assert!(err.contains(CENTER_CUT_REFUSAL), "{entry:?}: {err}");
    }

    // Find the actual dive point from the passing run, then place stock so
    // the outer rim of the 25 mm radius disc clips the stock by ~5 mm.
    let pass = contour(&boss, &non_cc_params(Entry3D::Plunge, lead, Some(boss.clone())))
        .expect("passing baseline");
    let dive = first_plunge_xy(&pass);
    let clipping_stock = box_region(dive.x - 30.0, dive.y - 30.0, dive.x - 20.0, dive.y + 30.0);
    let interior_stock = box_region(dive.x - 5.0, dive.y - 5.0, dive.x + 5.0, dive.y + 5.0);

    for (label, stock) in [("rim_overlap", clipping_stock), ("interior", interior_stock)] {
        for entry in [Entry3D::Plunge, Entry3D::Arc] {
            let err = contour(&boss, &non_cc_params(entry, lead, Some(stock.clone())))
                .expect_err("overlapping stock must refuse")
                .to_string();
            assert!(err.contains(CENTER_CUT_REFUSAL), "{label} {entry:?}: {err}");
        }
    }

    // Tabbed keep-down retract/dive path via contour_link::guard respects stock too.
    let mut tabbed = non_cc_params(Entry3D::Plunge, lead, Some(boss.clone()));
    tabbed.tab_count = 2;
    tabbed.tab_width = 10.0;
    tabbed.tab_height = 2.0;
    tabbed.links.level = Link::KeepDown;
    assert!(contour(&boss, &tabbed).is_ok(), "tabbed dive outside stock passes");
    tabbed.stock_footprint = None;
    let err = contour(&boss, &tabbed)
        .expect_err("tabbed dive without stock refuses")
        .to_string();
    assert!(err.contains(CENTER_CUT_REFUSAL), "tabbed no stock: {err}");
}

#[test]
fn open_chain_dive_outside_stock_succeeds_and_overlap_refuses() {
    let run = [Point2::new(80.0, -40.0), Point2::new(80.0, 40.0)];
    let far_stock = box_region(-40.0, -40.0, 40.0, 40.0);
    let near_stock = box_region(40.0, -40.0, 60.0, 40.0);

    let pass = non_cc_params(Entry3D::Plunge, Lead::None, Some(far_stock));
    assert!(
        contour_along_chain(&run, &pass).is_ok(),
        "open chain dive clear of stock succeeds"
    );

    let clip = non_cc_params(Entry3D::Plunge, Lead::None, Some(near_stock));
    let err = contour_along_chain(&run, &clip)
        .expect_err("open chain dive whose 25mm disc clips x=60 must refuse")
        .to_string();
    assert!(err.contains(CENTER_CUT_REFUSAL), "{err}");

    let missing = non_cc_params(Entry3D::Plunge, Lead::None, None);
    let err = contour_along_chain(&run, &missing)
        .expect_err("open chain without stock_footprint must refuse")
        .to_string();
    assert!(err.contains(CENTER_CUT_REFUSAL), "{err}");
}
