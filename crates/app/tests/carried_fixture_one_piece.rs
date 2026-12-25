//! #8503: a one-piece jaw at one side of an open-mesh carried stock.
//! The surrounding-nest pins always hold column centres in their box.
//! A single block on the +X face does not, until the wall reaches a
//! column centre (about 0.2 mm on this grid).
//!
//! Gate map (#8503): covers app::fixture_carried (carried_fixture_problems,
//! fixture_depth's one-cell neighbour on open stock).
//! Provenance: our own fixture over the hat of `carried_fixture_shape`;
//! no vendor material consulted.

use camcraft_app::fixture_carried::{FIXTURE_HOLD_NOT_JUDGED, FIXTURE_IN_CARRIED};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::posting;

use super::f0_carried_fixture_shape::{add_jaws, assert_open_carried, open_mesh_hat};

#[test]
fn a_one_piece_jaw_0_15_mm_into_open_mesh_stock_is_not_silent() {
    // One closed block, X (25 - 0.15)..40, Y -20..20, Z 0..5: 0.15 mm
    // into the section face. The post must not stay empty.
    let (world, mut h) = open_mesh_hat();
    assert_open_carried(&world);
    add_jaws(
        &world,
        &mut h,
        cube(
            Point3::new(25.0 - 0.15, -20.0, 0.0),
            Point3::new(40.0, 20.0, 5.0),
        ),
    );
    let lines: Vec<String> = posting::verification_gate(&world)
        .into_iter()
        .filter(|l| l.contains("fixture 'Soft jaws'"))
        .collect();
    assert!(
        lines.iter().any(|l| {
            l.contains(FIXTURE_HOLD_NOT_JUDGED)
                || (l.contains(FIXTURE_IN_CARRIED) && l.contains("mm deep"))
        }),
        "a one-piece jaw 0.15 mm into open-mesh stock must be refused or named not judged: {lines:?}"
    );
}

#[test]
fn a_one_piece_jaw_two_millimetres_clear_of_open_mesh_stock_still_posts() {
    // Two millimetres clear is more than one cell. Naming the unread
    // wall must not hold a jaw that does not meet the stock.
    let (world, mut h) = open_mesh_hat();
    assert_open_carried(&world);
    add_jaws(
        &world,
        &mut h,
        cube(Point3::new(27.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
    );
    let lines: Vec<String> = posting::verification_gate(&world)
        .into_iter()
        .filter(|l| l.contains("fixture 'Soft jaws'"))
        .collect();
    assert!(
        lines.is_empty(),
        "a jaw 2 mm clear of open-mesh stock must post: {lines:?}"
    );
}
