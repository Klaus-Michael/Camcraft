//! #8182: each lead of 2D Contour on the roughed round pocket, on both
//! planners. The Perpendicular and the Tangential lead plan on v2 without a
//! gouge; no lead and the Linear lead start on the wall (in the leave, or
//! out of the lap area along a round wall), so v2 refuses each by name and
//! gives no path. Provenance: our own tests, specced from the issue's
//! acceptance checks.

use super::{FACETS, FLOOR, OP, POCKET_R, TOOL, floor_cuts, pocket_block, pocket_job, to_segment, wall_point};
use camcraft_app::machining2d::Lead;
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, OpParams};

#[test]
fn each_lead_plans_on_v1_and_on_v2_plans_without_a_gouge_or_is_refused_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, _h) = pocket_job(Some(TOOL), pocket_block());
    let e = model::find_by_name(&world, OP).expect("op");
    let base = model::operation_of(&world, &e).expect("operation");
    let cases: [(Lead, Option<&str>); 4] = [
        (Lead::Perpendicular { length: 3.0 }, None),
        (Lead::Tangential { radius: 3.0 }, None),
        (Lead::None, Some("cannot enter by no lead")),
        (Lead::Linear { length: 3.0 }, Some("no straight lead of the length asked")),
    ];
    let wall = |i: usize| (wall_point(POCKET_R, i, FLOOR), wall_point(POCKET_R, i + 1, FLOOR));
    for (lead, refusal) in cases {
        let mut op = base.clone();
        if let OpParams::Contour { lead: l, .. } = &mut op.params {
            *l = lead;
        }
        set_planner_choice(&world, false);
        let v1 = operation::generate(&world, &op, OP);
        assert!(v1.is_ok(), "{lead:?}: the old planner plans it: {:?}", v1.err());
        set_planner_choice(&world, true);
        match (operation::generate(&world, &op, OP), refusal) {
            (Ok((path, _)), None) => {
                assert!(path.notes.iter().any(|n| n.contains("DEBUGGING V2 PATHS")), "{lead:?}: a V2 path");
                let nearest = floor_cuts(&path)
                    .iter()
                    .map(|&p| (0..FACETS).map(|i| to_segment(p, wall(i).0, wall(i).1)).fold(f64::INFINITY, f64::min))
                    .fold(f64::INFINITY, f64::min);
                assert!(nearest >= 3.0 - 0.005, "{lead:?}: gouge: {nearest}");
            }
            (Err(why), Some(name)) => {
                let why = why.to_string();
                assert!(why.contains(name) && why.contains("DEBUGGING V2 PATHS"), "{lead:?}: {why}");
            }
            (got, _) => panic!("{lead:?}: {:?}", got.map(|(p, _)| p.moves.len()).map_err(|e| e.to_string())),
        }
    }
}
