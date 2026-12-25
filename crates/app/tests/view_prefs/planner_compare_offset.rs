//! #4884: 2D Offset on the V2 path planner, on the round pocket of the 2D
//! Pocket laws: no gouge, no uncut floor, no rapid in the stock; the post is
//! held; what V2 does not plan is refused in the name of 2D Offset; the stamp
//! follows the planner. Provenance: our own tests, specced from the issue.
//!
//! Gate map (#4884): covers app::operation (generate/v2, generate/v2/pocket,
//! planner_choice), motion::machining2d (offset_v2).

use super::*;
use camcraft_app::operation::OpStatus;

/// The picked round pocket as a 2D Offset, after `edit`.
fn offset_job(island: f64, stock_top: f64, edit: impl FnOnce(&mut OpParams)) -> (World, History) {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    job(island, stock_top, |p| {
        *p = operation::retype_params(p, OpType::Offset2D.ordinal());
        assert_eq!(p.kind(), OpType::Offset2D);
        edit(p);
    })
}

macro_rules! set {
    ($field:ident, $value:expr) => {
        |p: &mut OpParams| {
            if let OpParams::Offset2D { $field, .. } = p {
                *$field = $value;
            }
        }
    };
}

#[test]
fn v2_offset_of_a_round_area_neither_gouges_nor_leaves_stock_and_is_held() {
    let (world, mut h) = offset_job(0.0, TOP, |_| {});
    let path = v2(&world, &mut h).expect("v2 generates");
    check_cut(&path, &[5.5, FLOOR]);
    assert!(path.notes.iter().any(|n| n.contains("the path kernel planned this 2D Offset")), "{:?}", path.notes);
    let held = verification_gate(&world);
    assert!(held.iter().any(|p| p.contains("experimental (DEBUGGING V2 PATHS)") && p.contains(OP)), "{held:?}");
    let blocking: Vec<_> = held.iter().filter(|p| !p.contains("experimental")).collect();
    assert!(blocking.is_empty(), "the existing checks pass the V2 path: {blocking:?}");

    // The old planner does not change, and both cut the wall the same way round.
    v1(&world, &mut h);
    let old = cached(&world).expect("the old path");
    assert!(old.notes.iter().all(|n| !n.contains("experimental")), "{:?}", old.notes);
    assert_ne!(old, path);
    let (a, b) = (wall_turn(&old), wall_turn(&path));
    assert!(a.abs() > 3.0 && b.abs() > 3.0 && a.signum() == b.signum(), "climb: old {a}, v2 {b}");
}

/// The rings start at the true stock top, as those of the 2D Pocket (#7793).
#[test]
fn v2_offset_plans_its_levels_from_the_true_stock_top() {
    let (world, mut h) = offset_job(0.0, TOP + 2.0, |_| {});
    let path = v2(&world, &mut h).expect("v2 generates");
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z) {
        assert!(m.to.z >= TOP + 2.0 - 1e-9, "a rapid into the stock over Top of Part: {m:?}");
    }
    let mut cut: Vec<f64> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - m.from.z).abs() < 1e-9).map(|m| m.to.z).collect();
    cut.sort_by(|a, b| b.total_cmp(a));
    cut.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    assert!(cut.first().is_some_and(|z| *z >= TOP + 2.0 - 2.5 - 1e-9), "the first level is one stepdown under the stock: {cut:?}");
    assert!(cut.windows(2).all(|w| w[0] - w[1] <= 2.5 + 1e-9), "{cut:?}");
    assert!(cut.last().is_some_and(|z| (z - FLOOR).abs() < 1e-9), "{cut:?}");
}

#[test]
fn v2_offset_leaves_the_stock_to_leave_on_the_wall() {
    let (world, mut h) = offset_job(0.0, TOP, set!(stock_to_leave, 0.5));
    let path = v2(&world, &mut h).expect("v2 generates");
    let feeds = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(sampled);
    let reach = feeds.filter(|p| p.z < TOP).map(|p| p.x.hypot(p.y)).fold(0.0_f64, f64::max);
    assert!(reach <= POCKET_R - R - 0.5 + 0.005 && reach > POCKET_R - R - 0.55, "{reach}");
}

#[test]
fn v2_offset_refuses_each_feature_it_does_not_plan_by_name() {
    type Edit = fn(&mut OpParams);
    let cases: [(Edit, &str); 7] = [
        (set!(entry, Entry3D::Plunge), "enters by a helix only"),
        (set!(entry, Entry3D::Ramp), "enters by a helix only"),
        (set!(climb, false), "conventional milling"),
        (set!(blend_turns, true), "turning-point blends"),
        (set!(pass_start, PassStart::Inside), "pass start"),
        (set!(pass_start, PassStart::Outside), "pass start"),
        (
            |p| {
                if let OpParams::Offset2D { links, .. } = p {
                    links.approach.compensation = Compensation::Control;
                }
            },
            "cutter compensation",
        ),
    ];
    for (edit, want) in cases {
        let (world, mut h) = offset_job(0.0, TOP, edit);
        let e = v2(&world, &mut h).expect_err(want);
        assert!(e.contains("V2 2D Offset") && e.contains(want) && !e.contains("V2 pocket"), "{want}: {e}");
        assert!(!planned(&world), "{want}: the stamp does not wait for a V2 path");
    }
}

#[test]
fn v2_offset_refuses_the_area_inputs_it_does_not_plan_by_name() {
    refuses_boundary_settings(|| offset_job(0.0, TOP, |_| {}), "V2 2D Offset");
    let (world, _h) = offset_job(0.0, TOP, |_| {});
    let e = model::find_by_name(&world, OP).expect("op");
    refuses_a_dxf_sketch_source(model::operation_of(&world, &e).expect("operation").params, "V2 2D Offset");
}

/// #8181 for the 2D Offset: a path of one planner is Stale under the other.
#[test]
fn an_offset_of_one_planner_reads_stale_under_the_other() {
    let status = |w: &World| operation::status_of(w, &model::find_by_name(w, OP).expect("op"));
    for start_v2 in [false, true] {
        let (world, mut h) = offset_job(0.0, TOP, |_| {});
        if start_v2 {
            v2(&world, &mut h).expect("the V2 path");
        } else {
            v1(&world, &mut h);
        }
        assert_eq!(status(&world), OpStatus::Ok, "v2 = {start_v2}");
        set_planner_choice(&world, !start_v2);
        assert_eq!(status(&world), OpStatus::Stale, "v2 = {start_v2}");
    }
}
