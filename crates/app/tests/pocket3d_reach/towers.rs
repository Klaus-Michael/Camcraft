//! #5628: the towers beside a 3D Pocket's cut. The depth rule cannot prove the reach; a plain tool's path is judged
//! against the part, and a tool with a drawn body or neck keeps the depth rule.
//! Provenance: made-up 20 x 30 x 9 base between two 60 tall towers, `gap` from its ends (closed form by hand).

use super::*;
use camcraft_app::commands::{DeleteEntity, SetToolBody, SetToolCutter};
use camcraft_app::spun::SpunPoint;
use camcraft_app::verify::Warning;

/// A 20 x 30 x 9 base between two 10 x 30 x 60 towers, each `gap` from an end of the base: the material top is 50
/// over the cut's floor (Z10), but beside it, never over it.
fn towers(gap: f64) -> Mesh {
    let p = Point3::new;
    let mut facets = cube(p(-10.0, -15.0, 0.0), p(10.0, 15.0, 9.0)).facets.to_vec();
    facets.extend_from_slice(&cube(p(10.0 + gap, -15.0, 0.0), p(20.0 + gap, 15.0, 60.0)).facets);
    facets.extend_from_slice(&cube(p(-20.0 - gap, -15.0, 0.0), p(-10.0 - gap, 15.0, 60.0)).facets);
    Mesh::from_facets(facets)
}

/// The towers' blank: the same towers over a base 15 tall.
fn blank(gap: f64) -> Mesh {
    let p = Point3::new;
    let mut facets = cube(p(-10.0, -15.0, 0.0), p(10.0, 15.0, 15.0)).facets.to_vec();
    facets.extend_from_slice(&towers(gap).facets[12..]);
    Mesh::from_facets(facets)
}

/// A D6 whose shank is the cutter's width, under a D30 holder 25 above its tip.
fn holder_tool() -> Tool {
    Tool { diameter: 6.0, flute_len: 15.0, shank_d: 6.0, shank_len: 10.0, holder_d: 30.0, holder_len: 40.0, ..tool() }
}

/// A 3D Pocket that takes the stock over the base between the towers from Z15 down to Z10, 1 over the base.
fn between_towers(gap: f64) -> Result<(Toolpath, Vec<Warning>), String> {
    between_towers_with(gap, |_, _| {})
}

/// [`between_towers`] with the tool dressed by `dress` before the pocket is generated.
fn between_towers_with(gap: f64, dress: impl FnOnce(&World, &mut History)) -> Result<(Toolpath, Vec<Warning>), String> {
    let world = new_world();
    let mut history = History::default();
    // The blank holds the towers and 6 more over the base: the stock contains the part, and over the base it stops
    // at Z15, so nothing stands over the cut but the towers beside it.
    history.execute(&world, ImportModel::from_mesh("blank", blank(gap)));
    history.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
    history.execute(&world, DeleteEntity::new(&world, "blank").expect("the blank model"));
    history.execute(&world, ImportModel::from_mesh("towers", towers(gap)));
    history.execute(&world, AddTool::new(&world, NAME, holder_tool()).expect("tool"));
    dress(&world, &mut history);
    let params = OpParams::Pocket3D {
        pass_start: Default::default(),
        links: camcraft_app::links::Links::ROUGH3D,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(65.0),
        retract_z: None,
        top_z: Height::fixed(15.0),
        bottom_z: Height::fixed(10.0),
        stepdown: 2.5,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    };
    // Picked on the base's top face, as a window is picked on its faces: the region is the base, so the material over
    // it is the blank's Z15 and the towers stand beside it.
    let mut operation = op(sel("towers", top_face(&world, "towers", 9.0)), params, AreaControls::default());
    operation.tool = NAME.into();
    operation::generate(&world, &operation, "R1").map_err(|e| e.to_string())
}

/// The refusal of a pocket that must not generate.
fn refused(result: Result<(Toolpath, Vec<Warning>), String>, why: &str) -> String {
    result.map(|(path, warnings)| format!("{} moves and {} warnings", path.moves.len(), warnings.len())).expect_err(why)
}

#[test]
fn a_holder_clear_of_the_towers_beside_the_cut_generates() {
    // The depth rule refuses (the towers' tops are 50 over Z10, the holder starts 25 over the tip); the tool's centre
    // stays within 13 of the middle and the holder's judged 16 reaches 29, short of the towers at 35.
    let (path, warnings) = between_towers(25.0).expect("the holder never reaches the towers");
    assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed && (m.to.z - 10.0).abs() < 1e-6), "the cut reaches Z10");
    assert!(path.notes.iter().any(|n| n.contains("reach check judged")), "the note says the path was judged: {:?}", path.notes);
    // Verify judges the stock its own way (this blank reads as its box, so the bands stand in "stock" to Z60); what it
    // says of the PART is the judge's question, and it agrees: no gouge, no shank or holder in the part.
    let in_part = |w: &&Warning| matches!(w, Warning::ShankHit { part: true, .. } | Warning::Gouge { .. } | Warning::RapidInPart { .. });
    assert!(!warnings.iter().any(|w| in_part(&w)), "verify agrees on the part: {warnings:?}");
    // #5634 review: the stock the judge leaves to verify is judged there, and a hit in it blocks the post - here
    // the holder stands in the blank's box beside the cut.
    let in_stock = |w: &&Warning| matches!(w, Warning::ShankHit { part: false, .. });
    assert!(warnings.iter().filter(in_stock).any(|w| w.blocks_post()), "a holder in the stock blocks the post: {warnings:?}");
}

#[test]
fn a_holder_that_reaches_a_tower_beside_the_cut_is_refused_by_name() {
    // The towers 5 from the base's ends: at Z10 the holder (Z35 up) swings over a tower's inner face at 15.
    let error = refused(between_towers(5.0), "the holder meets a tower");
    assert!(error.contains("3D Pocket") && error.contains("holder") && error.contains("touches the part"), "name the band: {error}");
    assert!(error.contains("Bottom") && error.contains(NAME), "name the tool and remedy: {error}");
}

#[test]
fn the_holder_keeps_its_one_millimetre_margin_from_a_tower() {
    // By hand: the base ends at 10, so the D6's centre cuts out to 7 and the R15 holder's side reaches 22. The judge
    // keeps 1 mm round the holder: 23. A tower face at 22.5 is 0.5 clear of the holder and is refused; a face at 23.5
    // is 0.5 outside the margin and generates.
    let (path, _) = between_towers(13.5).expect("a tower 1.5 clear of the holder is outside the margin");
    let reach = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.x.abs()).fold(0.0, f64::max);
    assert!((reach - 7.0).abs() < 0.05, "the centre cuts out to 7, as the hand figures say: {reach}");
    let error = refused(between_towers(12.5), "a tower 0.5 clear of the holder is inside the margin");
    assert!(error.contains("holder") && error.contains("touches the part"), "the path judge refuses it: {error}");
}

#[test]
fn a_drawn_body_or_neck_keeps_the_depth_rule_beside_the_towers() {
    // Gap 25: the plain record of this tool is judged clear along its path (the first test). A tool with a drawn body
    // or neck is not sent to the path judge, which takes one shank and one holder cylinder: the depth rule answers.
    let p = SpunPoint::line;
    let depth_rule = |error: &str| error.contains("cannot prove holder clearance") && error.contains(NAME) && !error.contains("touches the part");

    // The body is R15 as the record from 25 to 35 above the tip, and R32 from there up. With the centre out to 7 it
    // reaches 39, into the towers at 35, which the record's R15 never does.
    let body = vec![p(25.0, 0.0), p(25.0, 15.0), p(35.0, 15.0), p(35.0, 32.0), p(65.0, 32.0), p(65.0, 0.0)];
    let bodied = between_towers_with(25.0, |world, history| {
        history.execute(world, SetToolBody::spun(world, NAME, Some(body)).expect("a drawn holder"));
    });
    let error = refused(bodied, "the drawn body is wider than the record");
    assert!(depth_rule(&error), "a tool with a body keeps the depth rule: {error}");

    // A D5 neck 5 long over the D6 flutes, then the stated shank.
    let neck = camcraft_app::cutter_fit::Neck { d: 5.0, len: 5.0 };
    let cutter = camcraft_app::cutter_fit::necked(&holder_tool(), neck).expect("a necked cutter");
    let necked = between_towers_with(25.0, |world, history| {
        history.execute(world, SetToolCutter::new(world, NAME, Some(cutter)).expect("a drawn cutter"));
    });
    let error = refused(necked, "a necked tool is not sent to the path judge");
    assert!(depth_rule(&error), "a tool with a neck keeps the depth rule: {error}");
}
