//! Fail-closed pins for bundle #4666 (members #3517 and #3518):
//! - an empty normalized exterior hull never skips section checks;
//! - whole-model, inside/part, avoid, and picked 2D Contour paths refuse
//!   unreadable sections by name and never emit "the part is solid below it".
//!
//! Gate map: covers camcraft_motion::machining2d (contour_depth, contour_exterior,
//! contour_whole, contour_whole_reach, contour_region, contour_avoid).
//!
//! Provenance: synthetic minimal box meshes with one open triangle; no vendor
//! material consulted.

use std::ops::Range;

use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle, cube};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{
    ContourParams, GenError, Lead, Side, contour_on_bodies, contour_on_bodies_avoid,
    contour_on_picked, contour_whole_bodies, contour_whole_bodies_with_avoid,
};
use camcraft_motion::machining3d::Entry3D;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter, ToolGeom};

fn rect_region(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ])
        .expect("loop"),
    ])
    .expect("region")
}

fn contour_params(side: Side, top_z: f64, bottom_z: f64, stepdown: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 35.0,
        retract_z: 25.0,
        top_z,
        bottom_z,
        stepdown,
        feed: 1200.0,
        plunge_feed: 400.0,
        climb: true,
        side,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// Four wall blocks around a 20 x 20 bore plus one open vertical triangle spanning `[sliver_lo, sliver_hi]`.
fn bore_with_open_sliver(sliver_lo: f64, sliver_hi: f64) -> (Vec<Triangle>, Vec<Range<usize>>) {
    let mut facets = Vec::new();
    let mut bodies = Vec::new();
    for (lo, hi) in [
        ([-15.0, 10.0, 0.0], [15.0, 15.0, 15.0]),
        ([-15.0, -15.0, 0.0], [15.0, -10.0, 15.0]),
        ([10.0, -10.0, 0.0], [15.0, 10.0, 15.0]),
        ([-15.0, -10.0, 0.0], [-10.0, 10.0, 15.0]),
    ] {
        let start = facets.len();
        let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
        facets.extend(cube(p(lo), p(hi)).facets.iter().copied());
        bodies.push(start..facets.len());
    }
    let start = facets.len();
    facets.push(Triangle::new(
        Point3::new(0.0, 0.0, sliver_lo),
        Point3::new(2.0, 0.0, sliver_lo),
        Point3::new(1.0, 0.0, sliver_hi),
    ));
    bodies.push(start..facets.len());
    (facets, bodies)
}

fn far_avoid_spec() -> AvoidSpec {
    let block = cube(Point3::new(80.0, 80.0, 0.0), Point3::new(90.0, 90.0, 15.0)).facets.to_vec();
    AvoidSpec {
        items: vec![AvoidItem {
            label: "distant fixture".into(),
            tris: block,
            edges: vec![],
        }],
        cutter: Cutter::flat(&ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 20.0,
            shank_radius: 3.0,
            shank_len: 10.0,
            holder_radius: 10.0,
            holder_len: 20.0,
        }),
        clearance: 1.0,
    }
}

fn assert_unreadable_refusal(err: &GenError, expected_z: &str) {
    assert!(
        matches!(err, GenError::Model(_)),
        "open-mesh section failure must report GenError::Model, got {err:?}"
    );
    let msg = err.to_string();
    assert!(
        msg.contains("cannot section") || msg.contains("cannot be sectioned"),
        "refusal must state section failure: {msg}"
    );
    assert!(
        msg.contains(expected_z),
        "refusal must name skipped level {expected_z}: {msg}"
    );
    assert!(
        !msg.contains("solid below")
            && !msg.contains("meets the part")
            && !msg.contains("cuts into the part"),
        "refusal must never claim solid material when a section is unreadable: {msg}"
    );
}

#[test]
fn whole_model_unreadable_section_refuses_without_solid_below_note() {
    let mut facets = cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 15.0)).facets.to_vec();
    let first_end = facets.len();
    facets.push(Triangle::new(
        Point3::new(0.0, 0.0, 7.5),
        Point3::new(2.0, 0.0, 7.5),
        Point3::new(1.0, 0.0, 8.5),
    ));
    let bodies = [0..first_end, first_end..facets.len()];
    let top = rect_region(-15.0, -15.0, 15.0, 15.0);
    let p = contour_params(Side::Outside, 15.0, 0.0, 3.0);

    let err = contour_whole_bodies(&top, &facets, &bodies, &p)
        .expect_err("unreadable deeper section must refuse");
    assert_unreadable_refusal(&err, "6.000");
}

#[test]
fn whole_model_inside_and_part_contour_unreadable_section_refuses() {
    // Deeper-level unread after clear upper levels (12.0, 9.0 clear; 6.0 hits sliver at 2..6.5).
    let (facets_deep, bodies_deep) = bore_with_open_sliver(2.0, 6.5);
    let bore = rect_region(-10.0, -10.0, 10.0, 10.0);
    let p = contour_params(Side::Inside, 15.0, 0.0, 3.0);

    let err_whole = contour_whole_bodies(&bore, &facets_deep, &bodies_deep, &p)
        .expect_err("whole-model Side::Inside must refuse unreadable deeper section");
    assert_unreadable_refusal(&err_whole, "6.000");

    let err_part = contour_on_bodies(&bore, &facets_deep, &bodies_deep, &p)
        .expect_err("contour_on_bodies must refuse unreadable deeper section");
    assert_unreadable_refusal(&err_part, "6.000");

    // First-level unread (sliver spans first cut level Z 12.0): must name section failure,
    // never "cuts into the part at its first level".
    let (facets_first, bodies_first) = bore_with_open_sliver(11.5, 12.5);
    let err_first = contour_on_bodies(&bore, &facets_first, &bodies_first, &p)
        .expect_err("unreadable first level must refuse by section error");
    assert_unreadable_refusal(&err_first, "12.000");
}

#[test]
fn whole_model_avoid_inside_unreadable_section_refuses() {
    let (facets, bodies) = bore_with_open_sliver(2.0, 6.5);
    let bore = rect_region(-10.0, -10.0, 10.0, 10.0);
    let p = contour_params(Side::Inside, 15.0, 0.0, 3.0);
    let avoid = far_avoid_spec();

    let err_whole = contour_whole_bodies_with_avoid(&bore, &facets, &bodies, &p, &avoid, &mut Ok)
        .expect_err("avoid whole-model Side::Inside must refuse unreadable deeper section");
    assert_unreadable_refusal(&err_whole, "6.000");

    let err_part = contour_on_bodies_avoid(&bore, &facets, &bodies, &p, &avoid)
        .expect_err("contour_on_bodies_avoid must refuse unreadable deeper section");
    assert_unreadable_refusal(&err_part, "6.000");
}

#[test]
fn picked_contour_over_thin_empty_hull_with_unreadable_section_refuses() {
    // Razor-thin open triangle whose XY hull passes derive_extruded_from_facets
    // (area 2e-5 >= 1e-6) but normalizes to an empty Region on the 1e6 grid.
    // A picked ring far outside (where local_top is None) must still run section
    // checks and refuse because bound() returns None and picked_law checks unread first.
    let thin = vec![Triangle::new(
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(100.0, 0.0, 0.0),
        Point3::new(50.0, 4e-7, 10.0),
    )];
    let far_ring = rect_region(-40.0, -40.0, 140.0, 40.0);
    let p = contour_params(Side::Outside, 10.0, 0.0, 3.0);

    let err = contour_on_picked(&far_ring, &thin, &[], &p)
        .expect_err("empty normalized hull must not skip section checks");
    assert_unreadable_refusal(&err, "7.000");
}
