//! #6125: a paired tap drill's `RapidInPart` is re-read at its narrowed
//! diameter only on a hole's own axis; a rapid between holes keeps the
//! full verdict.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::drilling::{CycleChoice, Hole};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::operation::Height;

fn hole(x: f64) -> Hole {
    Hole { xy: Point2::new(x, 0.0), radius: 3.3235, entry_z: 20.0, floor_z: 4.0, through: false, stepped: false }
}

fn drill() -> (Tool, OpParams) {
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![hole(0.0), hole(20.0)],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    (Tool { diameter: 6.8, ..tool }, params)
}

#[test]
fn only_a_rapid_on_a_paired_holes_axis_is_re_read() {
    let p = |x: f64, z: f64| Point3::new(x, 0.0, z);
    let path = Toolpath {
        moves: vec![
            Move::new(MoveKind::Feed, p(0.0, 21.0), p(0.0, 4.0), Some(120.0)),
            // 1: the retract up the first hole's own axis.
            Move::new(MoveKind::Rapid, p(0.0, 4.0), p(0.0, 21.0), None),
            // 2: the rapid across to the second hole.
            Move::new(MoveKind::Rapid, p(0.0, 21.0), p(20.0, 21.0), None),
        ],
        ..Toolpath::default()
    };
    let (tool, params) = drill();
    let mut warns = vec![Warning::RapidInPart { at: 1 }, Warning::RapidInPart { at: 2 }];
    // The narrowed judge finds nothing: only the on-axis rapid may go.
    acquit(&mut warns, &tool, &params, Some((0.265, &path)), |_| Vec::new());
    assert_eq!(warns, vec![Warning::RapidInPart { at: 2 }], "the rapid between holes keeps its verdict");
}

/// #266, #3482: a tap in each tapping cycle (the chip-break tap too) is
/// read at its thread's core; forced into a Drill cycle it keeps its full
/// diameter.
#[test]
fn a_tap_in_each_tapping_cycle_is_read_at_its_core() {
    let tap = crate::tools::catalog().into_iter().find(|(n, _)| *n == "TAP-M6").map(|(_, t)| t).expect("catalog tap");
    let with = |cycle: CycleChoice| {
        let (_, mut params) = drill();
        if let OpParams::Drill { cycle: c, .. } = &mut params {
            *c = cycle;
        }
        core_tool(&tap, &params, None).map(|t| t.diameter)
    };
    for cycle in [CycleChoice::Tap, CycleChoice::FloatingTap, CycleChoice::ChipBreakTap, CycleChoice::Auto] {
        let core = with(cycle).unwrap_or_else(|| panic!("{cycle:?}: a tapping cycle has a core"));
        assert!((core - 4.917).abs() < 1e-3, "{cycle:?}: M6 x 1 core, got {core}");
    }
    assert_eq!(with(CycleChoice::Drill), None, "a tap in a Drill cycle keeps its full verdict");
}
