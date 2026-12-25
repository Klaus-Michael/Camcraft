//! #897: a spot drill ahead in the program leaves its point's cone standing, as a twist drill's point
//! does - the rest grid must sweep the cone, not a full disc. Provenance: our own test over cone trigonometry.

use super::*;
use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use crate::drilling::{CycleChoice, Hole};
use crate::geo2d::Point2;
use crate::operation::{Height, OpParams, SrcRef};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::tools::{ToolKind, catalog};
use crate::world::new_world;

fn spot_op() -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(35.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: None,
        cycle: CycleChoice::spot_to(4.0).expect("a mouth"),
        peck: 0.0,
        dwell: 0.0,
        feed: 100.0,
        plunge_feed: 50.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 20.0, floor_z: 10.0, through: false, stepped: false }],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    }
}

fn ahead_of_second(kind: ToolKind) -> Vec<Ahead> {
    let world = new_world();
    let mut h = History::default();
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    tool.kind = kind;
    tool.tip_angle = 90.0;
    tool.flute_len = 12.0;
    h.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    for name in ["S1", "S2"] {
        h.execute(&world, CreateOperation::new(&world, name, "T", SrcRef::Stock, spot_op()).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    all_ahead(&world, "S2", false)
}

#[test]
fn a_spot_drill_ahead_sweeps_its_cone_like_a_drill() {
    for kind in [ToolKind::SpotDrill, ToolKind::Drill] {
        let a = ahead_of_second(kind);
        assert_eq!(a.len(), 1, "{kind:?}");
        assert!(a[0].cut, "{kind:?} cut");
        let cone = a[0].cone.unwrap_or_else(|| panic!("{kind:?} reads a cone"));
        assert!((cone - 1.0).abs() < 1e-12, "{kind:?}: cot(45) = 1, got {cone}");
        assert!(a[0].drill, "{kind:?} is a pointed drill");
    }
}

/// #3371: the rest digest and the generation stamp of the program ahead
/// change with a taper's tip form and tip diameter - the atom the rest
/// grid sweeps - and a flat or ball tip ahead sweeps its tip, not the
/// pointed cone.
#[test]
fn a_taper_tip_form_or_diameter_changes_the_rest_digest_and_the_stamp() {
    use crate::tools::{TaperTip, Tool};
    let world = new_world();
    let mut h = History::default();
    let drill = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    h.execute(&world, AddTool::new(&world, "T", Tool { kind: ToolKind::SpotDrill, tip_angle: 90.0, flute_len: 12.0, ..drill }).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    for name in ["S1", "S2"] {
        h.execute(&world, CreateOperation::new(&world, name, "T", SrcRef::Stock, spot_op()).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    let sharp = catalog().into_iter().find(|(n, _)| *n == "CM-0600-90").map(|(_, t)| t).expect("catalog chamfer mill");
    let flat = |td: f64| Tool { tip_form: TaperTip::Flat, tip_diameter: td, ..sharp.clone() };
    let ball = |td: f64| Tool { tip_form: TaperTip::Ball, tip_diameter: td, corner_r: 0.5, ..sharp.clone() };
    let mut seen: Vec<(u64, crate::operation::GenStamp)> = Vec::new();
    for (i, tool) in [sharp.clone(), flat(1.0), flat(2.0), ball(0.0), ball(1.0)].into_iter().enumerate() {
        let e = crate::model::find_by_name(&world, "T").expect("the tool");
        e.entity_view(&world).set(crate::schema::ToolDef { tool, number: Some(1) });
        let ahead = all_ahead(&world, "S2", false);
        let a = &ahead[0];
        let want = [(false, None), (false, Some(0.5)), (false, Some(1.0)), (true, Some(0.5)), (true, Some(0.5))][i];
        assert_eq!((a.ball, a.corner), want, "tool {i}: the atom ahead");
        let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "S1").expect("S1")).expect("op");
        let stamp = crate::operation::current_stamp(&world, "T", &op.src, &op.params, "S1", None).expect("a stamp");
        for (j, (d, s)) in seen.iter().enumerate() {
            assert_ne!(*d, digest_of(&ahead), "tools {j} and {i} share a rest digest");
            assert_ne!(*s, stamp, "tools {j} and {i} share a stamp");
        }
        seen.push((digest_of(&ahead), stamp));
    }
}

/// #3371 beside #7659: the meridian reader takes `corner` as a boring bar's nose. A tapered tip states its
/// face or its ball there, so it keeps its pointed cone and its own moves: the two tools here have a face
/// steeper than the cone and a ball larger than the tool.
#[test]
fn a_taper_tip_ahead_is_no_nose_to_the_meridian_reader() {
    use crate::tools::{TaperTip, Tool};
    let world = new_world();
    let mut h = History::default();
    let drill = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    h.execute(&world, AddTool::new(&world, "T", Tool { kind: ToolKind::SpotDrill, tip_angle: 90.0, flute_len: 12.0, ..drill }).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    for name in ["S1", "S2"] {
        h.execute(&world, CreateOperation::new(&world, name, "T", SrcRef::Stock, spot_op()).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    let sharp = catalog().into_iter().find(|(n, _)| *n == "CM-0600-90").map(|(_, t)| t).expect("catalog chamfer mill");
    let sharp = Tool { tip_angle: 120.0, ..sharp };
    let flat = Tool { tip_form: TaperTip::Flat, tip_diameter: 5.4, ..sharp.clone() };
    let ball = Tool { tip_form: TaperTip::Ball, corner_r: 4.0, ..sharp };
    let cot = 1.0 / 60f64.to_radians().tan();
    for (tool, corner) in [(flat, 2.7), (ball, 4.0)] {
        let e = crate::model::find_by_name(&world, "T").expect("the tool");
        e.entity_view(&world).set(crate::schema::ToolDef { tool, number: Some(1) });
        let ahead = all_ahead(&world, "S2", true);
        assert!(ahead[0].corner.is_some_and(|c| (c - corner).abs() < 1e-12), "the tip rides `corner`: {:?}", ahead[0].corner);
        let read = crate::rest::drills_ahead(&world, "S2", None);
        assert_eq!(read.len(), 1);
        assert!(read[0].cone.is_some_and(|c| (c - cot).abs() < 1e-12), "corner {corner}: the pointed cone, got {:?}", read[0].cone);
        assert!(read[0].moves == ahead[0].moves, "corner {corner}: the moves are not raised");
    }
}
