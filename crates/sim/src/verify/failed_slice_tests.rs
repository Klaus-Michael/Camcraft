//! #7677: a plane whose model section fails never reads as "no island"
//! or as cleared stock; `Rest` records the first failure and each reader
//! refuses to treat `None` as air. Provenance: self-made box fixtures.

use super::rest::Rest;
use super::types::{ToolGeom, VerifyContext, Warning};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle, cube};

fn open_boss_model(open: bool) -> Vec<Triangle> {
    let mut f = cube(Point3::new(0.0, 0.0, -2.0), Point3::new(100.0, 100.0, 0.0))
        .facets
        .to_vec();
    let mut b = cube(Point3::new(40.0, 40.0, 0.0), Point3::new(60.0, 60.0, 10.0))
        .facets
        .to_vec();
    if open {
        let Some(k) = b.iter().position(|t| t.normal().z.abs() < 0.5) else {
            panic!("no side facet");
        };
        b.remove(k);
    }
    f.extend(b);
    f
}

fn pocket_region() -> Region {
    let pts = vec![
        Point2::new(0.0, 0.0),
        Point2::new(100.0, 0.0),
        Point2::new(100.0, 100.0),
        Point2::new(0.0, 100.0),
    ];
    match Loop::new(pts).and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

fn tool() -> ToolGeom {
    ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 5.0,
        shank_radius: 3.0,
        shank_len: 20.0,
        holder_radius: 15.0,
        holder_len: 30.0,
    }
}

#[test]
fn failed_slice_never_clears_column_or_drops_refusal() {
    let region = pocket_region();
    let tool = tool();
    let q = Point2::new(50.0, 50.0);
    let moves = vec![
        Move::new(MoveKind::Feed, Point3::new(10.0, 50.0, 5.0), Point3::new(90.0, 50.0, 5.0), Some(500.0)),
        Move::new(MoveKind::Rapid, Point3::new(90.0, 50.0, 6.0), Point3::new(10.0, 50.0, 6.0), None),
    ];
    let path = Toolpath { moves, ..Toolpath::default() };

    let closed = open_boss_model(false);
    let cx_closed = VerifyContext {
        region: &region,
        stock: Some(&region),
        model: Some(&closed),
        tool: &tool,
        stock_top_z: 10.0,
        clearance_z: 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..Default::default()
    };
    let rest_closed = Rest::new(&path, &cx_closed, cx_closed.gouge_tol, &[]);
    assert_eq!(rest_closed.surface_before(q, 1), 10.0);
    assert_eq!(rest_closed.surface_steps(q).before(1), 10.0);
    assert!(rest_closed.island_holds(&closed, 5.0, q, 0));
    assert!(rest_closed.islands_at(&closed, 5.0, 0).is_some_and(|r| r.contains(q)));
    assert!(rest_closed.reach_slice(&closed, 5.0, 0).is_some());
    assert_eq!(rest_closed.failed_slice(), None);
    assert_eq!(
        super::engine::verify(&path, &cx_closed),
        vec![
            Warning::Gouge { at: 0 },
            Warning::RapidInPart { at: 1 },
            Warning::RapidInStock { at: 1 },
        ]
    );

    let open = open_boss_model(true);
    let cx_open = VerifyContext {
        model: Some(&open),
        ..cx_closed
    };
    let rest_open = Rest::new(&path, &cx_open, cx_open.gouge_tol, &[]);
    assert_eq!(rest_open.surface_before(q, 1), 10.0, "failed slice must not clear column");
    assert_eq!(rest_open.surface_steps(q).before(1), 10.0, "failed slice must not clear step column");
    assert!(rest_open.island_holds(&open, 5.0, q, 0), "None means fail-closed holds");
    assert!(rest_open.islands_at(&open, 5.0, 0).is_none());
    assert!(rest_open.reach_slice(&open, 5.0, 0).is_none());
    assert_eq!(rest_open.failed_slice(), Some((0, 5.0)));

    let warns = super::engine::verify(&path, &cx_open);
    assert!(warns.contains(&Warning::SectionUnjudged { at: 0, z_mm: 5.0 }), "{warns:?}");
    assert!(
        !warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. })),
        "rest rapid law stands down once its plane fails: {warns:?}"
    );
    // Solid laws stay independent and still catch direct facet hits.
    assert!(warns.contains(&Warning::Gouge { at: 0 }), "{warns:?}");
    assert!(warns.contains(&Warning::RapidInPart { at: 1 }), "{warns:?}");
}

#[test]
fn failed_overhead_slice_records_failure() {
    let region = pocket_region();
    let tool = tool();
    let open = open_boss_model(true);
    let path = Toolpath::default();
    let cx = VerifyContext {
        region: &region,
        stock: Some(&region),
        model: Some(&open),
        tool: &tool,
        stock_top_z: 10.0,
        clearance_z: 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..Default::default()
    };
    let rest = Rest::new(&path, &cx, cx.gouge_tol, &[]);
    assert_eq!(rest.part_over(Point2::new(50.0, 50.0), 5.0, 3), None);
    assert!(rest.law_failed());
    assert_eq!(rest.failed_slice(), Some((3, 5.0)));
}
