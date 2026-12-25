//! The tap cases of the #1631 suite (`stock_source_holes`): #5180 drills
//! each tapped hole ahead of the tap, as #992 does for a thread mill.
//!
//! Provenance: our own fixtures over `common::solid_part`; no vendor
//! material consulted.

use super::*;

/// #5180: a stock-source tap drill "S0" of the cut's diameter, its tip
/// 2 mm deeper than the cut (its point clears the tap's tip; the
/// modelled holes' floors stand 2 mm under the cuts that fit them),
/// generated ahead of the tap.
pub(super) fn tap_drill_ahead(world: &World, h: &mut History, cut: Cut) {
    let d = cut.r * 2.0;
    let tool = Tool { diameter: d, shank_d: d, flute_len: 30.0, ..catalog_tool(DRILL) };
    h.execute(world, AddTool::new(world, TAP_DRILL, tool).expect("tap drill"));
    let ahead = drill(Cut { floor: cut.floor - 2.0, ..cut }, CycleChoice::Drill);
    h.execute(world, CreateOperation::new(world, "S0", TAP_DRILL, SrcRef::Stock, ahead).expect("create drill"));
    h.execute(world, GenerateOperation::new(world, "S0").expect("generate drill"));
}

/// A stock-source Tap on a TURNED stock, after its tap drill: as #992
/// refuses a thread there, #5180's way-in law reads the program ahead on
/// the column grid, which cannot model the turn, so the tap is refused
/// by name at generation and the setup never posts. Returns the refusal.
pub fn tap_refused_on_a_turned_stock(world: &World, h: &mut History, cut: Cut) -> String {
    tap_drill_ahead(world, h, cut);
    h.execute(world, CreateOperation::new(world, "S1", TAP, SrcRef::Stock, drill(cut, CycleChoice::Tap)).expect("create"));
    super::regen_paired(world, h);
    match GenerateOperation::new(world, "S1") {
        Ok(_) => panic!("a tap off a turned stock generated"),
        Err(e) => format!("{e:?}"),
    }
}

/// The plate (Ø5 tap-drill hole to Z 8) with a 20 x 20 x 4 "lid" part
/// standing on its top over the hole, in a `2 HALF` square stock 24 mm
/// tall; then a part-source M6 Tap cycle on "part" from the lid's top
/// to Z 10 - through the lid, which models no hole, after a tap drill
/// (#5180). Its cached warnings, or the generate refusal's words.
pub fn tap_through_a_lid(rotated: bool) -> Result<Vec<Warning>, String> {
    let world = new_world();
    let mut h = History::default();
    tools(&world, &mut h);
    h.execute(&world, ImportModel::from_mesh("part", Model::hole(2.5, 8.0).mesh()));
    let lid = camcraft_app::geometry::cube(Point3::new(-10.0, -10.0, TOP), Point3::new(10.0, 10.0, TOP + 4.0));
    h.execute(&world, ImportModel::from_mesh("lid", Mesh::from_facets(lid.facets.to_vec())));
    let at = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: crate::pocket_support::stock_turn(rotated) };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 2.0 * HALF, dy: 2.0 * HALF, dz: TOP + 4.0 }, at).expect("stock"));
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 2.5, entry_z: TOP + 4.0, floor_z: 10.0, through: false, stepped: false };
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 14.0),
        retract_z: None,
        top_z: Height::fixed(TOP + 4.0),
        bottom_z: None,
        cycle: CycleChoice::Tap,
        peck: 0.0,
        dwell: 0.0,
        feed: 600.0,
        plunge_feed: 600.0,
        holes: vec![hole],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    };
    // #5180 (by design): the tap drill goes ahead, through the lid and
    // into the part's hole (a stock-source drill: the lid is stock-only
    // material to it), so the tap's own core law is what judges the lid.
    let tool = Tool { diameter: 5.0, shank_d: 5.0, flute_len: 30.0, ..catalog_tool(DRILL) };
    h.execute(&world, AddTool::new(&world, TAP_DRILL, tool).expect("tap drill"));
    let ahead = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 14.0),
        retract_z: None,
        top_z: Height::fixed(TOP + 4.0),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 130.0,
        plunge_feed: 100.0,
        holes: vec![Hole { floor_z: 7.0, ..hole }],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "S0", TAP_DRILL, SrcRef::Stock, ahead).expect("create drill"));
    h.execute(&world, GenerateOperation::new(&world, "S0").expect("generate drill"));
    h.execute(&world, CreateOperation::new(&world, "S1", TAP, SrcRef::Entity("part".into()), params).expect("create"));
    // #5180: on a turned stock the tap's way-in law cannot read the
    // program ahead, so the tap is refused by name there.
    let cmd = GenerateOperation::new(&world, "S1").map_err(|e| format!("{e:?}"))?;
    h.execute(&world, cmd);
    let e = model::find_by_name(&world, "S1").expect("op");
    Ok(model::toolpath_of(&world, &e).expect("cached path").warnings.clone())
}
