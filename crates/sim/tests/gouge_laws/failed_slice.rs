//! Pinning tests for #7677: a model plane whose section fails produces one
//! post-blocking refusal naming the plane and move, and section-dependent
//! laws stand down for the path rather than reading a failed plane as empty
//! or as air.
//!
//! Provenance: self-made box fixtures.
//! Gate map (#7677): covers camcraft_sim::verify (engine, rest, section,
//! sample_batch, hidden, rapids, rapids_posed, kerf_reach, plunge_depth,
//! thin_stock, prior, kerf_stock_top, warning, warning_text, warning_fold).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::verify::{
    Mode, ToolGeom, VerifyContext, Warning, first_move, fold_warnings_located, moves_named, verify,
};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let l = Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

fn boss_model(open: bool) -> Vec<Triangle> {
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

fn shank_tool() -> ToolGeom {
    ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 5.0,
        shank_radius: 5.0,
        shank_len: 20.0,
        holder_radius: 15.0,
        holder_len: 30.0,
    }
}

fn ctx<'a>(region: &'a Region, model: &'a [Triangle], tool: &'a ToolGeom, mode: Mode) -> VerifyContext<'a> {
    VerifyContext {
        region,
        stock: Some(region),
        model: Some(model),
        tool,
        mode,
        stock_top_z: 10.0,
        clearance_z: 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..Default::default()
    }
}

#[test]
fn non_gouging_pass_at_failed_plane_emits_one_refusal_instead_of_fake_gouge() {
    let region = rect(0.0, 0.0, 100.0, 100.0);
    let tool = shank_tool();
    // Pass at Y=20 clears the boss (40..60) completely, on Z=5 where the open boss fails to slice.
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Feed, Point3::new(10.0, 20.0, 5.0), Point3::new(90.0, 20.0, 5.0), Some(500.0)),
        Move::new(MoveKind::Feed, Point3::new(10.0, 25.0, 4.0), Point3::new(90.0, 25.0, 4.0), Some(500.0)),
    ]);

    let closed = boss_model(false);
    assert_eq!(verify(&path, &ctx(&region, &closed, &tool, Mode::Area)), Vec::new());

    let open = boss_model(true);
    let warns = verify(&path, &ctx(&region, &open, &tool, Mode::Area));
    assert_eq!(warns, vec![Warning::SectionUnjudged { at: 0, z_mm: 5.0 }]);
    assert!(warns[0].blocks_post());
    assert_eq!(moves_named(&warns[0]), [Some(0), None]);
    assert_eq!(first_move(&warns[0]), Some(0));

    let msg = warns[0].to_string();
    assert!(msg.contains("5.000") && msg.contains("move 0"), "{msg}");
    let folded = fold_warnings_located(&warns);
    assert_eq!(folded.len(), 1);
    assert_eq!(folded[0].1, Some(0));
}

#[test]
fn envelope_mode_with_failed_deepest_plane_refuses_instead_of_missing_shank_hit() {
    let region = rect(0.0, 0.0, 100.0, 100.0);
    let tool = shank_tool();
    // Y=36 is 4 mm off the boss [40, 60]: the 3 mm cutter clears it, while the
    // 5 mm shank (starting at Z=8 under boss top Z=10) hits the boss.
    // Closed mesh catches ShankHit; open mesh cannot read deepest_island or
    // boundary samples, so Mode::Envelope (which skips section::tangency) must
    // refuse via SectionUnjudged, never fail open.
    let path = Toolpath::new(vec![Move::new(
        MoveKind::Feed,
        Point3::new(10.0, 36.0, 3.0),
        Point3::new(90.0, 36.0, 3.0),
        Some(500.0),
    )]);

    let closed = boss_model(false);
    let mut cx_closed = ctx(&region, &closed, &tool, Mode::Envelope);
    cx_closed.finish_tol = Some(0.05);
    let closed_warns = verify(&path, &cx_closed);
    assert!(
        closed_warns.iter().any(|w| matches!(w, Warning::ShankHit { at: 0, part: true, .. })),
        "closed model proves shank hit against boss: {closed_warns:?}"
    );

    let open = boss_model(true);
    let cx_open = VerifyContext {
        model: Some(&open),
        ..cx_closed
    };
    let open_warns = verify(&path, &cx_open);
    let unjudged: Vec<_> = open_warns
        .iter()
        .filter(|w| matches!(w, Warning::SectionUnjudged { .. }))
        .collect();
    assert_eq!(unjudged, vec![&Warning::SectionUnjudged { at: 0, z_mm: 3.0 }], "{open_warns:?}");
    assert!(
        !open_warns.iter().any(|w| matches!(w, Warning::ShankHit { .. })),
        "reach law stands down when plane slice fails: {open_warns:?}"
    );
}

#[test]
fn rapid_only_path_with_closed_or_open_model_does_not_slice_infinity() {
    let region = rect(0.0, 0.0, 100.0, 100.0);
    let tool = shank_tool();
    // Above stock top Z=10, no cutting moves -> z_deepest is infinity and must not be sliced.
    let path = Toolpath::new(vec![Move::new(
        MoveKind::Rapid,
        Point3::new(10.0, 10.0, 20.0),
        Point3::new(90.0, 10.0, 20.0),
        None,
    )]);

    let open = boss_model(true);
    let warns = verify(&path, &ctx(&region, &open, &tool, Mode::Area));
    assert_eq!(warns, Vec::new(), "high rapid above open model reads no slice: {warns:?}");
}
