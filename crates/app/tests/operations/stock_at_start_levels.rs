//! #6555 (S2): the 2D level arms read the stock at the start - a level at
//! Top that an earlier Face already cut goes, a ladder whose stock top is
//! also a motion height keeps the raw stock, and a stock that cannot be
//! proven keeps the raw stock with a named note.
//! Provenance: original synthetic blocks (the #5641 fixture of
//! `carried_stock_depths`).
//! Gate map: covers app::operation (generate, top_stock::level_stock,
//! drill_prior), sim::stock_sim (at_start_level), motion::machining2d
//! (levels, circular_levels).

use super::*;
use camcraft_app::geo2d::Point2;
use camcraft_app::machining2d::{AdaptiveMethod, AdaptiveTrochParams, PassStart};
use camcraft_app::stock_sim::STOCK_AT_START_NOTE;

#[path = "stock_at_start_lead.rs"]
mod lead;

fn block() -> Mesh {
    square(30.0)
}

fn square(half: f64) -> Mesh {
    cube(Point3::new(-half, -half, 0.0), Point3::new(half, half, 36.0))
}

fn offset() -> OpParams {
    OpParams::Offset2D {
        blend_radius: None,
        blend_turns: false,
        links: camcraft_app::links::Links::PLANAR,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: None,
        top_z: Height::fixed(36.5),
        bottom_z: Height::fixed(36.0),
        stepdown: 6.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        tilt: None,
        corner_relief: Default::default(),
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

fn adaptive(method: AdaptiveMethod) -> OpParams {
    OpParams::Adaptive2D {
        rest: None,
        blend_radius: None,
        blend_turns: false,
        links: camcraft_app::links::Links::PLANAR,
        tilt: None,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: Some(Height::fixed(52.0)),
        top_z: Height::fixed(36.5),
        bottom_z: Height::fixed(36.0),
        stepdown: 6.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        // A larger load than the default: fewer turns, the same levels.
        optimal_load: if method == AdaptiveMethod::Spiral { 0.45 } else { camcraft_app::load::DEFAULT_OPTIMAL_LOAD },
        method,
        troch: AdaptiveTrochParams::default(),
        corner_relief: Default::default(),
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

fn circular(pass_start: PassStart) -> OpParams {
    OpParams::Circular {
        pass_start,
        links: camcraft_app::links::Links::PLANAR,
        center: Point2::new(0.0, 0.0),
        radius: 10.0,
        vault: false,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: None,
        top_z: Height::fixed(36.5),
        bottom_z: Height::fixed(36.0),
        stepdown: 6.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        tilt: None,
        picks: Default::default(),
    }
}

fn rings() -> OpParams {
    let mut p = contour();
    if let OpParams::Contour { top_z, bottom_z, stepdown, .. } = &mut p {
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(36.5), Height::fixed(36.0), 6.0);
    }
    p
}

/// The levels of `params` on the block's top face, with a Face to Z36.5
/// ahead (`faced`) or with nothing ahead. An Adaptive clears a smaller
/// top: its run time grows with the area (the level law does not).
fn levels_of(name: &str, params: OpParams, faced_ahead: bool) -> (Vec<f64>, Vec<String>, bool) {
    let part = match &params {
        OpParams::Adaptive2D { method: AdaptiveMethod::Trochoidal, .. } => square(9.0),
        OpParams::Adaptive2D { .. } => square(14.0),
        _ => block(),
    };
    let (world, mut history) = prepared(part, faced_ahead.then_some(36.5));
    let source = match &params {
        OpParams::Circular { .. } => SrcRef::Entity("part".into()),
        _ => pocket_source(&world),
    };
    let path = run(&world, &mut history, name, source, params);
    let vertical = path.moves.iter().any(|m| m.arc.is_some_and(|a| !a.plane.is_xy()));
    (levels(&path), path.notes, vertical)
}

fn no_note(notes: &[String]) -> bool {
    notes.iter().all(|n| !n.starts_with(STOCK_AT_START_NOTE))
}

#[test]
fn each_level_arm_omits_the_top_level_an_earlier_face_cut() {
    let mut arc = rings();
    if let OpParams::Contour { entry, lead, side, picks, .. } = &mut arc {
        (*entry, *lead, *side) = (Entry3D::Arc, Lead::Linear { length: 8.0 }, Side::Outside);
        picks.start.push(camcraft_app::path_picks::PathPick::xy(Point2::new(0.0, 33.0)));
    }
    let arms = [
        ("Offset", offset()),
        ("Adaptive", adaptive(AdaptiveMethod::Spiral)),
        ("Circular", circular(PassStart::Auto)),
        ("Contour", rings()),
        ("Contour with Arc entry", arc),
    ];
    for (name, params) in arms {
        let (cold, notes, vertical) = levels_of(name, params.clone(), false);
        assert_eq!(cold, vec![36.5, 36.0], "{name}: with nothing ahead the raw stock keeps the level at Top");
        assert!(no_note(&notes), "{name}: {notes:?}");
        if name == "Contour with Arc entry" { assert!(vertical, "the first plan must contain a vertical arc: {notes:?}"); }
        let (faced, notes, vertical) = levels_of(name, params, true);
        assert_eq!(faced, vec![36.0], "{name}: the Face ahead already cut Z36.5");
        assert!(no_note(&notes), "{name}: a proven read has no note: {notes:?}");
        if name == "Contour with Arc entry" { assert!(vertical, "the replan still has a vertical arc: {notes:?}"); }
    }
}

/// Rev 2 item 1: the left-standing grid is no proof of air (a wall
/// thinner than one cell can stand between two cut centres). A stock top
/// that is also a motion height - a forced Circular's ring start and
/// retract filter, a Trochoidal Adaptive's plunge start - keeps the raw
/// stock, so it never lowers a rapid into such a wall.
#[test]
fn a_stock_top_that_is_also_a_motion_height_keeps_the_raw_stock() {
    for (name, params) in [("Circular", circular(PassStart::Inside)), ("Adaptive", adaptive(AdaptiveMethod::Trochoidal))] {
        let (cold, _, _) = levels_of(name, params.clone(), false);
        let (faced, notes, _) = levels_of(name, params, true);
        let loops = notes.iter().any(|n| n.contains(" loops a level") && !n.contains("(0 loops"));
        assert!(name != "Adaptive" || loops, "the stock top is also the plunge height of the loops: {notes:?}");
        assert_eq!(faced, cold, "{name}: the read never moves a motion height");
        assert!(faced.iter().any(|z| (*z - 36.5).abs() < 1e-6), "{name}: {faced:?}");
        assert!(no_note(&notes), "{name}: an exempt ladder has no note: {notes:?}");
    }
}

/// A stock made from a mesh has no analytic cover: the raw stock stands,
/// and the path says why.
#[test]
fn a_mesh_stock_keeps_the_raw_top_with_a_named_note() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", block()));
    let blank = cube(Point3::new(-32.0, -32.0, 0.0), Point3::new(32.0, 32.0, 47.0));
    history.execute(&world, ImportModel::from_mesh("blank", blank));
    let stock = camcraft_app::stock::StockShape::FromModel { source: "blank".into() };
    history.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(60.0),
        cut_z: Height::fixed(36.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    run(&world, &mut history, "Face", SrcRef::Stock, face);
    let source = pocket_source(&world);
    let path = run(&world, &mut history, "Offset", source, offset());
    assert_eq!(levels(&path), vec![36.5, 36.0], "unproven: the raw stock keeps the level at Top");
    let said: Vec<_> = path.notes.iter().filter(|n| n.starts_with(STOCK_AT_START_NOTE)).collect();
    assert_eq!(said.len(), 1, "{:?}", path.notes);
    assert!(said[0].contains("mesh"), "{said:?}");
}

/// The block's top rim along its north side (Y30) as an open chain.
fn north_rim(world: &World) -> FeatureSel {
    let e = model::find_by_name(world, "part").expect("model");
    let f = model::features_of(world, &e).expect("features");
    feature::chains(&f)
        .into_iter()
        .find(|c| {
            let p = feature::chain_points(&f, c);
            !c.closed && p.len() >= 2 && p.iter().all(|q| (q[2] - 36.0).abs() < 1e-9 && (q[1] - 30.0).abs() < 1e-9)
        })
        .map(|c| FeatureSel::Chain(c.id))
        .expect("the north rim is its own open chain")
}

/// What cuts ahead of the sketch and open-run arms.
#[derive(Clone, Copy, PartialEq)]
enum Ahead {
    Nothing,
    /// The whole top to the op's Top.
    Face,
    /// A part of the top only.
    Part,
}

fn prepared_with_cut(ahead: Ahead) -> (World, History) {
    let (world, mut history) = prepared(block(), (ahead == Ahead::Face).then_some(36.5));
    if ahead == Ahead::Part {
        let mut disc = circular(PassStart::Auto);
        if let OpParams::Circular { top_z, bottom_z, .. } = &mut disc {
            (*top_z, *bottom_z) = (Height::fixed(47.0), Height::fixed(36.5));
        }
        run(&world, &mut history, "Disc", SrcRef::Entity("part".into()), disc);
    }
    (world, history)
}

/// A Contour under an open boundary (the north rim, cut on its outside).
fn open_levels(ahead: Ahead) -> (Vec<f64>, Vec<String>) {
    use camcraft_app::operation::{AreaControls, ChainSide, OpenBoundary};
    let (world, mut history) = prepared_with_cut(ahead);
    let src = pocket_source(&world);
    let op = CreateOperation::new(&world, "Contour", TOOL, src.clone(), rings()).expect("operation");
    history.execute(&world, op);
    let picks = vec![GeoSel { entity: "part".into(), feature: north_rim(&world) }];
    let area = AreaControls { open: Some(OpenBoundary { picks, side: ChainSide::Outside }), ..Default::default() };
    let o = Operation {
        tool: TOOL.into(), src, params: rings(), stamp: None, setup: None, area,
        coolant: Default::default(), after: Default::default(), suppressed: false, spindle_rpm: None,
    };
    let (path, _) = operation::generate(&world, &o, "Contour").expect("the open run generates");
    (levels(&path), path.notes)
}

#[test]
fn an_open_run_reads_the_stock_over_the_box_it_sweeps() {
    let (cold, _) = open_levels(Ahead::Nothing);
    assert_eq!(cold, vec![36.5, 36.0], "with nothing ahead the raw stock keeps the level at Top");
    let (faced, notes) = open_levels(Ahead::Face);
    assert_eq!(faced, vec![36.0], "the Face ahead already cut Z36.5 along the run");
    assert!(no_note(&notes), "{notes:?}");
    let (part, _) = open_levels(Ahead::Part);
    assert_eq!(part, cold, "a disc cut at the centre leaves the run's stock: the level at Top stays");
}

/// A 120 x 80 rectangle (mm) on layer "cut".
const RECT_DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n0\n20\n0\n10\n120\n20\n0\n10\n120\n20\n80\n10\n0\n20\n80\n0\nENDSEC\n0\nEOF\n";

/// A Contour on a DXF sketch in a 10 mm sheet, Top 0.5 under the sheet's
/// top, with a Face to that height ahead, an inside ring (a part only)
/// ahead, or nothing ahead.
fn sketch_levels(ahead: Ahead) -> Vec<f64> {
    use camcraft_app::commands::{DxfOptions, ImportDxf};
    use camcraft_app::operation::HeightReference::TopOfStock;
    let world = new_world();
    let mut history = History::default();
    let sheet = StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 };
    history.execute(&world, SetStock::new(&world, sheet, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    // The sketch takes the file's name: "plate".
    let dir = std::env::temp_dir().join(format!("camcraft-6555-s2-{}-{}", std::process::id(), ahead as u8));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let dxf = dir.join("plate.dxf");
    std::fs::write(&dxf, RECT_DXF).expect("write dxf");
    history.execute(&world, ImportDxf::new(&world, None, &dxf, &DxfOptions::default()).expect("import dxf"));
    let _ = std::fs::remove_dir_all(&dir);
    let mut params = operation::seed_params(camcraft_app::operation::OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, lead, .. } = &mut params {
        (*clearance_z, *retract_z) = (Height::of(TopOfStock, 10.0), Height::of(TopOfStock, 5.0));
        (*top_z, *bottom_z, *stepdown) = (Height::of(TopOfStock, -0.5), Height::of(TopOfStock, -1.0), 6.0);
        *lead = Lead::None;
    }
    if ahead == Ahead::Part {
        let mut inside = params.clone();
        if let OpParams::Contour { side, top_z, bottom_z, .. } = &mut inside {
            (*side, *top_z, *bottom_z) = (Side::Inside, Height::of(TopOfStock, 0.0), Height::of(TopOfStock, -0.5));
        }
        run(&world, &mut history, "Inside", SrcRef::Entity("plate".into()), inside);
    }
    if ahead == Ahead::Face {
        let face = OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None,
            stepover: 4.0, clearance_z: Height::of(TopOfStock, 10.0), cut_z: Height::of(TopOfStock, -0.5),
            top_z: None, stepdown: None, feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
        };
        run(&world, &mut history, "Face", SrcRef::Stock, face);
    }
    levels(&run(&world, &mut history, "Cut", SrcRef::Entity("plate".into()), params))
}

#[test]
fn a_sketch_contour_reads_the_stock_over_its_planned_region() {
    let cold = sketch_levels(Ahead::Nothing);
    assert_eq!(cold.len(), 2, "with nothing ahead the raw stock keeps the level at Top: {cold:?}");
    let faced = sketch_levels(Ahead::Face);
    assert_eq!(faced, cold[1..].to_vec(), "the Face ahead already cut the level at Top");
    let part = sketch_levels(Ahead::Part);
    assert_eq!(part, cold, "an inside ring cuts a part only: the level at Top stays");
}

/// An earlier op that cut only a part of where this op goes proves
/// nothing for the rest. A disc of R10 cut to
/// Z36.5 at the centre of the block leaves the rim of the top at Z47, so
/// each arm keeps its level at Top.
#[test]
fn a_cut_ahead_over_a_part_of_the_sweep_keeps_the_top_level() {
    let mut wide = circular(PassStart::Auto);
    if let OpParams::Circular { radius, .. } = &mut wide {
        *radius = 15.0;
    }
    let arms = [("Offset", offset()), ("Adaptive", adaptive(AdaptiveMethod::Spiral)), ("Circular", wide), ("Contour", rings())];
    for (name, params) in arms {
        let (world, mut history) = prepared_with_cut(Ahead::Part);
        let source = match &params {
            OpParams::Circular { .. } => SrcRef::Entity("part".into()),
            _ => pocket_source(&world),
        };
        let path = run(&world, &mut history, name, source, params);
        assert_eq!(levels(&path), vec![36.5, 36.0], "{name}: the rim outside the disc still stands at Z47");
    }
}

/// The same for a ring with a stock to leave: a Face of the part
/// to Z36.5 and two earlier rings (leave 0 and 4) clear the top and the
/// band [0, 10] beside the wall; this ring (leave 8) sweeps [8, 14], and
/// [10, 14] stands at Z47. A read over a band one tool wide beside the
/// wall ([0, 6], padded into the faced top) would drop the level at Top;
/// the swept box keeps it.
#[test]
fn a_ring_with_a_stock_to_leave_keeps_the_top_level_beside_a_narrower_cut() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", block()));
    let wide = StockShape::Box { dx: 100.0, dy: 100.0, dz: 47.0 };
    history.execute(&world, SetStock::new(&world, wide, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    let source = pocket_source(&world);
    let ring = |leave: f64| {
        let mut p = rings();
        if let OpParams::Contour { stock_to_leave, .. } = &mut p {
            *stock_to_leave = leave;
        }
        p
    };
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None,
        stepover: 4.0, clearance_z: Height::fixed(60.0), cut_z: Height::fixed(36.5), top_z: None, stepdown: None,
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    run(&world, &mut history, "FacePart", SrcRef::Entity("part".into()), face);
    run(&world, &mut history, "Ring", source.clone(), ring(0.0));
    run(&world, &mut history, "Ring2", source.clone(), ring(4.0));
    let path = run(&world, &mut history, "Leave", source, ring(8.0));
    assert_eq!(levels(&path), vec![36.5, 36.0], "the band [10, 14] still stands at Z47");
}

#[test]
fn rings_with_an_open_run_read_the_stock_over_the_joined_path() {
    for (ahead, expected) in [(Ahead::Part, &[36.5, 36.0][..]), (Ahead::Face, &[36.0][..])] {
        let (world, mut history) = prepared_with_cut(ahead);
        let SrcRef::Selection(mut picks) = pocket_source(&world) else { panic!("a selection") };
        picks.push(GeoSel { entity: "part".into(), feature: north_rim(&world) });
        let path = run(&world, &mut history, "Contour", SrcRef::Selection(picks), rings());
        assert_eq!(levels(&path), expected, "Top stays when standing stock reaches the joined path");
    }
}
