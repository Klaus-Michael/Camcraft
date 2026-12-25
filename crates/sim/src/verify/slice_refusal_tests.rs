//! #7515: a section that slices but is too large for the island index to
//! number is still read as that section by every caller of the cache - the
//! column law, the islands and law (c)'s exact section - never as a failed
//! slice. The limit is lowered on the test's thread to reach it; our own
//! analytic fixture.
//!
//! Gate map (#7515): covers camcraft_sim::verify (slice_index, rest).

use super::rest::Rest;
use super::slice_index::LIMIT;
use super::types::{ToolGeom, VerifyContext};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle, cube};

/// A 20 mm boss (Z 0..10) on a 2 mm floor plate, in a 100 mm square.
fn boss() -> Vec<Triangle> {
    let mut f = cube(Point3::new(0.0, 0.0, -2.0), Point3::new(100.0, 100.0, 0.0))
        .facets
        .to_vec();
    f.extend(
        cube(Point3::new(40.0, 40.0, 0.0), Point3::new(60.0, 60.0, 10.0))
            .facets
            .iter()
            .cloned(),
    );
    f
}

/// Runs `check` on a rest over the boss whose only move is one feed at Z 5
/// straight across it, with the index's slot limit at `limit`.
fn with_rest(limit: usize, check: impl Fn(&Rest, &[Triangle])) {
    let pts = vec![
        Point2::new(0.0, 0.0),
        Point2::new(100.0, 0.0),
        Point2::new(100.0, 100.0),
        Point2::new(0.0, 100.0),
    ];
    let region = match Loop::new(pts).and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    };
    let tool = ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 5.0,
        shank_radius: 3.0,
        shank_len: 20.0,
        holder_radius: 15.0,
        holder_len: 30.0,
    };
    let model = boss();
    let cx = VerifyContext {
        region: &region,
        stock: Some(&region),
        model: Some(&model),
        tool: &tool,
        stock_top_z: 10.0,
        clearance_z: 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..Default::default()
    };
    let feed = Move::new(
        MoveKind::Feed,
        Point3::new(10.0, 50.0, 5.0),
        Point3::new(90.0, 50.0, 5.0),
        Some(500.0),
    );
    let path = Toolpath {
        moves: vec![feed],
        ..Toolpath::default()
    };
    LIMIT.with(|l| l.set(limit));
    check(&Rest::new(&path, &cx, cx.gouge_tol, &[]), &model);
    LIMIT.with(|l| l.set(u32::MAX as usize));
}

/// The reviewer's probe on #7539: the feed at Z 5 passes through the boss's
/// column, but the boss's section at Z 5 holds that column, so the column
/// still stands at the stock top (10 mm) after the feed - with the index
/// and without it. Read as a failed slice it fell to 5 mm.
#[test]
fn a_column_in_a_section_past_the_index_limit_still_stands() {
    let q = Point2::new(50.0, 50.0);
    for limit in [u32::MAX as usize, 0] {
        with_rest(limit, |rest, _| {
            let z = rest.surface_before(q, 1);
            assert_eq!(z, 10.0, "limit {limit}: the boss column reads {z} mm");
            // Beside the boss the feed did clear the column.
            assert_eq!(
                rest.surface_before(Point2::new(30.0, 50.0), 1),
                5.0,
                "limit {limit}"
            );
        });
    }
}

/// The islands (part flag, boundary samples, the gouge law's section, the
/// hidden stock) and law (c)'s exact section read the section itself.
#[test]
fn islands_and_reach_sections_past_the_index_limit_are_the_section() {
    let q = Point2::new(50.0, 50.0);
    with_rest(0, |rest, model| {
        let islands = rest.islands_at(model, 5.0, 0);
        assert!(
            islands
                .as_ref()
                .is_some_and(|s| s.contains(q) && !s.contains(Point2::new(30.0, 50.0))),
            "islands at Z 5: {islands:?}"
        );
        let reach = rest.reach_slice(model, 5.0, 0);
        assert!(
            reach
                .as_ref()
                .is_some_and(|s| s.region().contains(q) && s.contains(q)),
            "law (c)'s section at Z 5 is missing"
        );
    });
}
