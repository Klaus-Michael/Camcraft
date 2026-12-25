//! #5776: a chamfer mill with a sharp point spots a hole - on Spot and
//! on Auto, Z and cross - and every other cycle with it is refused by
//! name at the hole, as are a flat or ball tip and a dimple deeper than
//! the cone.

use super::tests::drill_tool;
use super::*;
use crate::cl::{CycleKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::tools::{TaperTip, Tool, ToolKind};

/// The #897 head: a 90 degree D10 chamfer mill, its cone 5 mm long.
fn head() -> Tool {
    Tool { kind: ToolKind::Taper, diameter: 10.0, tip_angle: 90.0, flute_len: 5.0, shank_d: 10.0, ..drill_tool(10.0) }
}

fn hole() -> [Hole; 1] {
    [Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 30.0, floor_z: 20.0, through: false, stepped: false }]
}

fn params<'a>(tool: &'a Tool, holes: &'a [Hole], cycle: CycleChoice) -> CycleParams<'a> {
    CycleParams {
        material_top: &[],
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
        clearance_z: 60.0,
        r_z: 33.0,
        hop_z: None,
        bottom_z: None,
        cycle,
        peck: 0.0,
        dwell: 0.0,
        feed: 250.0,
        plunge_feed: 250.0,
        tool,
        holes, deep: None,
    }
}

fn one_cycle(t: &Toolpath) -> (CycleKind, f64) {
    assert_eq!(t.cycles.len(), 1, "one hole, one cycle");
    (t.cycles[0].kind, t.cycles[0].bottom_z)
}

#[test]
fn a_chamfer_mill_spots_on_spot_and_on_auto() {
    let tool = head();
    let hs = hole();
    for choice in [CycleChoice::Spot, CycleChoice::Auto] {
        let t = drill(&params(&tool, &hs, choice)).unwrap_or_else(|e| panic!("{choice:?}: {e}"));
        // The dimple hangs SPOT_DEPTH below the mouth, never at the floor.
        assert_eq!(one_cycle(&t), (CycleKind::Spot, 30.0 - SPOT_DEPTH), "{choice:?}");
    }
    assert_eq!(auto_kind(ToolKind::Taper, 10.0, 10.0), CycleKind::Spot);
    // A drill never spots on Auto.
    assert_eq!(auto_kind(ToolKind::Drill, 2.0, 10.0), CycleKind::Drill);
    assert!(spots(CycleChoice::Auto, ToolKind::Taper) && !spots(CycleChoice::Auto, ToolKind::Drill));
}

#[test]
fn every_other_cycle_with_a_chamfer_mill_is_refused_at_the_hole() {
    // A pitch and speed, so the tap cycles reach the hole law.
    let tool = Tool { pitch: 1.0, ..head() };
    let hs = hole();
    let others = [
        (CycleChoice::Drill, "Drill"),
        (CycleChoice::Peck, "Peck"),
        (CycleChoice::Deep, "Deep"),
        (CycleChoice::Tap, "Tap"),
        (CycleChoice::FloatingTap, "FloatingTap"),
        (CycleChoice::Bore, "Bore"),
        (CycleChoice::BackBore, "BackBore"),
        (CycleChoice::Ream, "Ream"),
        (CycleChoice::FineBore { shift_x_um: 100, shift_y_um: 0 }, "FineBore"),
    ];
    for (choice, word) in others {
        let p = CycleParams { bottom_z: Some(28.0), ..params(&tool, &hs, choice) };
        let Err(e) = drill(&p) else { panic!("{choice:?} ran with a chamfer mill") };
        let msg = e.to_string();
        assert!(msg.contains(&format!("a chamfer mill only spots: a {word} cycle at (0, 0)")), "{choice:?}: {msg}");
    }
}

#[test]
fn a_flat_or_ball_tip_and_a_dimple_past_the_cone_are_refused() {
    let hs = hole();
    let flat = Tool { tip_form: TaperTip::Flat, tip_diameter: 2.0, ..head() };
    let ball = Tool { tip_form: TaperTip::Ball, corner_r: 1.0, ..head() };
    for (tool, form) in [(flat, "flat"), (ball, "ball")] {
        let Err(e) = drill(&params(&tool, &hs, CycleChoice::Spot)) else { panic!("a {form} tip spotted") };
        assert!(e.to_string().contains(&format!("a chamfer mill with a {form} tip cannot spot the hole at (0, 0)")), "{e}");
    }
    let tool = head();
    let at_cone = CycleParams { bottom_z: Some(25.0), ..params(&tool, &hs, CycleChoice::Spot) };
    assert_eq!(one_cycle(&drill(&at_cone).expect("a dimple the cone's length")).1, 25.0);
    let deep = CycleParams { bottom_z: Some(24.0), ..params(&tool, &hs, CycleChoice::Spot) };
    let Err(e) = drill(&deep) else { panic!("a dimple past the cone ran") };
    assert!(e.to_string().contains("is 6 mm deep and the chamfer mill's cone is 5 mm long"), "{e}");
}

#[test]
fn a_cross_hole_spots_with_a_chamfer_mill_on_auto() {
    let tool = head();
    let hs = [CrossHole {
        origin: Point3::new(15.0, 0.0, 10.0),
        dir: Point3::new(-1.0, 0.0, 0.0),
        radius: 3.0,
        entry_d: 0.0,
        floor_d: -10.0,
        through: false,
    }];
    let p = CrossParams {
        clearance_d: 2.0,
        r_d: 1.0,
        hop_d: None,
        bottom_d: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 500.0,
        plunge_feed: 100.0,
        stock_r: 15.0,
        stock_z_max: None,
        tool: &tool,
        holes: &hs,
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
    };
    let t = cross_drill(&p).expect("a cross spot");
    let deepest = t.moves.iter().map(|m| m.to.x.min(m.from.x)).fold(f64::INFINITY, f64::min);
    assert_eq!(deepest, 15.0 - SPOT_DEPTH, "the dimple, not the hole's floor");
    let Err(e) = cross_drill(&CrossParams { cycle: CycleChoice::Peck, ..p }) else { panic!("a cross peck ran") };
    assert!(e.to_string().contains("a chamfer mill only spots: a Peck cycle"), "{e}");
}
