//! #8360: a later closed wire cut refuses by name when an earlier cut
//! splits a plate piece into multiple separate pieces (nothing states
//! which piece remains clamped). Provenance: our own fixtures.

use super::*;
use camcraft_app::geometry::feature;
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};

fn cutoff_chain(world: &World, model_name: &str, x: f64) -> (feature::ChainId, WireSide) {
    let e = model::find_by_name(world, model_name).expect("model");
    let f = model::features_of(world, &e).expect("features");
    let (chain, pts) = feature::chains(&f)
        .into_iter()
        .filter(|c| !c.closed)
        .find_map(|c| {
            let p = feature::chain_points(&f, &c);
            let on = p.len() >= 2 && p.iter().all(|q| (q[0] - x).abs() < 1e-9 && (q[2] - 12.0).abs() < 1e-9);
            on.then_some((c.id, p))
        })
        .expect("open top edge chain");
    let side = if pts[pts.len() - 1][1] > pts[0][1] { WireSide::Left } else { WireSide::Right };
    (chain, side)
}

fn bar_with_part_a_and_punch(punch_x: f64, punch_first: bool) -> World {
    let (mut h, w) = wire_iso_world();
    h.execute(&w, ImportModel::from_mesh("part_a", camcraft_app::geometry::cube(Point3::new(20.0, -25.0, 0.0), Point3::new(60.0, 25.0, 12.0))));
    let half_w = 5.0;
    h.execute(&w, ImportModel::from_mesh("punch", camcraft_app::geometry::cube(Point3::new(punch_x - half_w, -5.0, 0.0), Point3::new(punch_x + half_w, 5.0, 12.0))));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 120.0, dy: 50.0, dz: 12.0 }, Location::default()).expect("stock"));
    let (chain, side) = cutoff_chain(&w, "part_a", 20.0);
    let cutoff_src = SrcRef::Selection(vec![GeoSel { entity: "part_a".into(), feature: FeatureSel::Chain(chain) }]);
    let cutoff_op = ("Cutoff1", cutoff_src, wire_op(side, None, None));
    let punch_op = ("Punch1", SrcRef::Entity("punch".into()), wire_op(WireSide::Punch, Some([punch_x - 8.0, 0.0]), Some([punch_x, -5.0])));
    let order = if punch_first { [punch_op, cutoff_op] } else { [cutoff_op, punch_op] };
    for (name, src, op) in order {
        h.execute(&w, CreateOperation::new(&w, name, "EDM-W025", src, op).expect("op"));
        h.execute(&w, GenerateOperation::new(&w, name).expect("generates"));
    }
    w
}

/// #8360 (Probes 1, 2, 4): when an earlier open cut-off splits a bar
/// into two separate pieces, a later closed punch in EITHER piece (the
/// staying bar or the cut-off piece) refuses by name instead of guessing
/// which side is clamped. Running the punch first passes verify and posts.
#[test]
fn open_cutoff_split_refuses_later_closed_punch_on_either_side() {
    let cps = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    for (label, punch_x) in [("staying bar", -20.0), ("cut-off piece", 40.0)] {
        let w = bar_with_part_a_and_punch(punch_x, false);
        let p_e = model::find_by_name(&w, "Punch1").expect("p1");
        let err = camcraft_app::operation::wire_verify::wire_verdict(&w, &p_e)
            .expect("wire")
            .expect_err("split plate before closed cut must refuse");
        assert!(
            err.contains("Cutoff1") && err.contains("split the plate into 2 separate pieces"),
            "{label}: expected split-plate refusal, got {err}"
        );
        let problems = posting::verification_gate(&w);
        assert!(problems.iter().any(|p| p.starts_with("Punch1:") && p.contains("split the plate")), "{label}: {problems:?}");
        let out = std::env::temp_dir().join(format!("camcraft-8360-split-{}-{}.nc", punch_x, std::process::id()));
        assert!(posting::post_script(&w, &out, cps).is_err(), "{label}: must not post");
        let _ = std::fs::remove_file(&out);
    }

    // Punch first, then open cut-off: both verify and post cleanly.
    let ok = bar_with_part_a_and_punch(-20.0, true);
    assert!(posting::verification_gate(&ok).is_empty(), "{:?}", posting::verification_gate(&ok));
    let out = std::env::temp_dir().join(format!("camcraft-8360-punch-first-{}.nc", std::process::id()));
    let posted = posting::post_script(&ok, &out, cps).expect("punch first must post");
    let _ = std::fs::remove_file(&out);
    assert!(!posted.program.is_empty());
}

/// #8360 (Probe 3): when an earlier closed punch cuts across a narrow
/// strip and leaves two separate plate halves, a later closed punch in
/// either half refuses by name instead of reading as held.
#[test]
fn closed_punch_splitting_strip_refuses_later_closed_punch() {
    let (mut h, w) = wire_iso_world();
    h.execute(&w, ImportModel::from_mesh("p1", camcraft_app::geometry::cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 12.0))));
    h.execute(&w, ImportModel::from_mesh("p2", camcraft_app::geometry::cube(Point3::new(20.0, -4.0, 0.0), Point3::new(28.0, 4.0, 12.0))));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 120.0, dy: 10.2, dz: 12.0 }, Location::default()).expect("strip"));
    let mut op1 = wire_op(WireSide::Punch, Some([-8.0, 0.0]), None);
    if let OpParams::WireContour(ref mut wc) = op1 {
        wc.capture = true;
    }
    h.execute(&w, CreateOperation::new(&w, "Punch1", "EDM-W025", SrcRef::Entity("p1".into()), op1).expect("op1"));
    h.execute(&w, GenerateOperation::new(&w, "Punch1").expect("gen1"));
    let op2 = wire_op(WireSide::Punch, Some([16.0, 0.0]), Some([28.0, 0.0]));
    h.execute(&w, CreateOperation::new(&w, "Punch2", "EDM-W025", SrcRef::Entity("p2".into()), op2).expect("op2"));
    h.execute(&w, GenerateOperation::new(&w, "Punch2").expect("gen2"));
    let p2_e = model::find_by_name(&w, "Punch2").expect("p2");
    let err = camcraft_app::operation::wire_verify::wire_verdict(&w, &p2_e)
        .expect("wire")
        .expect_err("split strip before closed punch must refuse");
    assert!(
        err.contains("Punch1") && err.contains("split the plate into 2 separate pieces"),
        "expected split-plate refusal, got {err}"
    );
}
