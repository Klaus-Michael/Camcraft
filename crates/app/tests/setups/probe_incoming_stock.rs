//! #8755: the probe of "Probe work offset" touches the stock that its setup
//! stands on. A setup that takes what the setup before it leaves kept its own
//! old copy of the block as the target, and the post corrected the work offset
//! to that height, with no message.
//! Gate map: covers app::commands::setup_probe and app::operation::job.
//! Provenance: our own block, our own numbers.

use super::super::{CreateOperation, CreateSetup, GenerateOperation, Height, HeightReference, History, OpParams, OpStatus, SrcRef, add_tool, box_stock, catalog_tool, model, new_world};
use camcraft_app::commands::{ActivateSetup, AddTool, AlignPartToSetup, ImportModel, SetSetupProbeWorkOffset, SetSetupStockSource, SetSetupWorkOffset, SetStock};
use camcraft_app::posting::{self, builtin_post_text};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

/// Setup1 on a block of 60 x 60 x 20, with a Face to `face`, and Setup2 with
/// its probe on the stock of `source`.
fn two(face: Option<f64>, source: StockSource) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "PRB-0400", catalog_tool("PRB-0400")).expect("probe tool"));
    add_tool(&world, &mut h, "EM-0400-2FL");
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    box_stock(&world, &mut h, 60.0, 60.0, 20.0);
    if let Some(z) = face {
        let params = OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
            clearance_z: Height::of(HeightReference::TopOfStock, 25.0), cut_z: Height::fixed(z), top_z: None, stepdown: None,
            feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
        };
        h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, params).expect("face"));
        h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate the face"));
    }
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if camcraft_app::setup_stock::effective(&world, "Setup2") != Some(source) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", source).expect("the stock source"));
    }
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(1)).expect("G55"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("the probe"));
    (world, h)
}

fn stock_of_setup1(world: &World, h: &mut History, dz: f64) {
    h.execute(world, ActivateSetup::new(world, Some("Setup1")).expect("Setup1"));
    box_stock(world, h, 60.0, 60.0, dz);
}

/// The height that the post corrects the work offset to.
fn expects(world: &World, h: &mut History) -> Result<f64, String> {
    h.execute(world, GenerateOperation::new(world, "ProbeWCS1").map_err(|e| e.to_string())?);
    posted(world)
}

fn post_of(world: &World) -> Result<String, String> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!("camcraft-8755-{}-{n}.nc", std::process::id()));
    let out = posting::post_script(world, &file, builtin_post_text("Fanuc").expect("fanuc")).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&file);
    out.map(|p| p.program)
}

fn posted(world: &World) -> Result<f64, String> {
    let text = post_of(world)?;
    let z = text.split("#190=#102-").nth(1).expect("the probe corrects Z").lines().next().unwrap_or_default().trim();
    Ok(z.parse().unwrap_or_else(|e| panic!("{z}: {e}")))
}

#[test]
fn the_probe_touches_the_changed_stock_of_the_setup_before_it() {
    let mut bad = Vec::new();
    for dz in [19.6, 10.0, 40.0] {
        let (world, mut h) = two(None, StockSource::FromPrevious);
        assert_eq!(expects(&world, &mut h), Ok(20.0));
        stock_of_setup1(&world, &mut h, dz);
        let e = model::find_by_name(&world, "ProbeWCS1").expect("the probe");
        assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Stale, "{dz}");
        let got = expects(&world, &mut h);
        if got != Ok(dz) {
            bad.push(format!("stock of {dz}: {got:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The stock comes through a setup that cuts nothing, and the command that
/// makes the probe reads the same stock as the generation.
#[test]
fn the_probe_reads_the_stock_through_a_setup_with_no_operation() {
    let (world, mut h) = two(None, StockSource::FromPrevious);
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), false).expect("off"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::FromPrevious).expect("the stock source"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup3", Some(2)).expect("G56"));
    stock_of_setup1(&world, &mut h, 19.6);
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("the probe"));
    let e = model::find_by_name(&world, "ProbeWCS1").expect("the probe");
    let OpParams::Probe { target, .. } = model::operation_of(&world, &e).expect("op").params else { panic!("a probe") };
    assert!((target[2] - 19.6).abs() < 1e-9, "the command: {target:?}");
    assert_eq!(expects(&world, &mut h), Ok(19.6));
}

/// An operation in the setup between makes the program carry the stock. The
/// carry starts on the real block, not on the old copy of the setup between.
#[test]
fn the_probe_reads_the_stock_through_a_setup_with_an_operation() {
    let mut bad = Vec::new();
    for (drill, dz) in [(false, 19.6), (false, 10.0), (false, 40.0), (true, 19.6), (true, 10.0)] {
        let (world, mut h) = two(None, StockSource::FromPrevious);
        if drill {
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), false).expect("off"));
            add_tool(&world, &mut h, "DR-0400");
            h.execute(&world, CreateOperation::new(&world, "Drill2", "DR-0400", SrcRef::Stock, one_hole()).expect("drill"));
        }
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::FromPrevious).expect("the stock source"));
        h.execute(&world, SetSetupWorkOffset::new(&world, "Setup3", Some(2)).expect("G56"));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("the probe"));
        stock_of_setup1(&world, &mut h, dz);
        let probe = if drill { "ProbeWCS1" } else { "ProbeWCS2" };
        for name in [if drill { "Drill2" } else { "ProbeWCS1" }, probe] {
            h.execute(&world, GenerateOperation::new(&world, name).expect("generates"));
        }
        let got = post_of(&world).map(|text| text.rsplit("#190=#102-").next().map(|z| z.lines().next().unwrap_or_default().trim().to_owned()));
        if !matches!(&got, Ok(Some(z)) if z.parse() == Ok(dz)) {
            bad.push(format!("drill={drill} stock of {dz}: {got:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Beside the centre, so the touch is on uncut stock.
fn one_hole() -> OpParams {
    let hole = Hole { xy: Point2::new(-15.0, 0.0), radius: 2.0, entry_z: 10.0, floor_z: 8.0, through: false, stepped: false };
    OpParams::Drill {
        break_through: None, break_through_from: Default::default(), clearance_z: Height::of(HeightReference::TopOfStock, 10.0),
        retract_z: Some(Height::of(HeightReference::TopOfStock, 4.0)), top_z: Height::of(HeightReference::TopOfStock, 0.0), bottom_z: None,
        cycle: CycleChoice::Peck, peck: 2.0, dwell: 0.0, feed: 180.0, plunge_feed: 180.0, holes: vec![hole], cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    }
}

/// What the cuts of Setup1 leave is still the target, and a stock that cannot
/// be carried is refused by its reason.
#[test]
fn the_cuts_of_the_setup_before_it_and_a_refused_carry_are_read() {
    let (world, mut h) = two(Some(19.5), StockSource::FromPrevious);
    assert_eq!(expects(&world, &mut h), Ok(19.5));

    let (world, mut h) = two(None, StockSource::FromPrevious);
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), false).expect("off"));
    h.execute(&world, camcraft_app::commands::SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("a different machine"));
    let why = SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect_err("no carry").to_string();
    assert!(why.contains("Setup1") && !why.contains("no stock"), "{why}");
}

/// Setup1 on `first`, then on `then`; Setup2 takes it, tilted by `tilt`, with
/// its probe or a Face in steps to Z5.
fn job(first: &StockShape, then: Option<&StockShape>, tilt: f64, face: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "PRB-0400", catalog_tool("PRB-0400")).expect("probe tool"));
    add_tool(&world, &mut h, "EM-0400-2FL");
    let part = camcraft_app::geometry::cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 19.6));
    h.execute(&world, ImportModel::from_mesh("part", part));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, first.clone(), Default::default()).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if tilt != 0.0 {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [tilt, 0.0, 0.0]).expect("tilt"));
    }
    if camcraft_app::setup_stock::effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("the stock source"));
    }
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(1)).expect("G55"));
    if let Some(shape) = then {
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, shape.clone(), Default::default()).expect("the changed stock"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
    }
    if face {
        let params = OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
            clearance_z: Height::of(HeightReference::TopOfStock, 25.0), cut_z: Height::fixed(5.0), top_z: None, stepdown: Some(2.0),
            feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
        };
        h.execute(&world, CreateOperation::new(&world, "Cut", "EM-0400-2FL", SrcRef::Stock, params).expect("face"));
        h.execute(&world, GenerateOperation::new(&world, "Cut").expect("generates"));
    } else {
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("the probe"));
        h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("generates"));
    }
    (world, h)
}

fn moves(world: &World, name: &str) -> Vec<camcraft_app::cl::Move> {
    model::toolpath_of(world, &model::find_by_name(world, name).expect("the operation")).expect("a path").path.moves.clone()
}

/// A changed stock gives the path of a document that had this stock from the
/// start: for a bar, for a stock made from a model, and in a tilted setup.
#[test]
fn a_changed_stock_gives_the_path_of_a_document_that_always_had_it() {
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    let bar = |height: f64| StockShape::Cylinder { diameter: 60.0, height };
    let model = StockShape::FromModel { source: "part".into() };
    let low = StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 };
    let high = StockShape::Box { dx: 60.0, dy: 60.0, dz: 28.0 };
    let rows = [
        ("bar", bar(20.0), bar(19.6), 0.0, false),
        ("bar for a block", block.clone(), bar(19.6), 0.0, false),
        ("model", block.clone(), model.clone(), 0.0, false),
        ("tilted block", block.clone(), low.clone(), 30.0, false),
        ("tilted model", block.clone(), model, 30.0, false),
        ("a cut in a lower block", block.clone(), low, 0.0, true),
        ("a cut in a higher block", block, high, 0.0, true),
    ];
    let mut bad = Vec::new();
    for (what, first, then, tilt, face) in rows {
        let name = if face { "Cut" } else { "ProbeWCS1" };
        let (changed, always) = (job(&first, Some(&then), tilt, face).0, job(&then, None, tilt, face).0);
        let (a, b) = (moves(&changed, name), moves(&always, name));
        if face {
            // The block that a cut is judged with: the changed one, from Setup1.
            let (from, (_, hi)) = camcraft_app::rest::carried_stock_block(&changed, name, Some("Setup2")).expect("carried").expect("from Setup1");
            let StockShape::Box { dz, .. } = then else { panic!("a block") };
            assert!(from == "Setup1" && (hi.z - dz).abs() < 1e-9, "{what}: {from} {hi:?}");
        }
        if a != b {
            let low = |m: &[camcraft_app::cl::Move]| m.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
            bad.push(format!("{what}: {} moves, lowest {}; always {} moves, lowest {}", a.len(), low(&a), b.len(), low(&b)));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// In a leaned setup the probe touches the real face of the block, not the
/// nearest cell of a grid, also when no stock changed.
#[test]
fn the_probe_of_a_leaned_setup_touches_the_real_face() {
    let block = |dz: f64| StockShape::Box { dx: 60.0, dy: 60.0, dz };
    let mut bad = Vec::new();
    for tilt in [3.0, 30.0, 45.0] {
        for then in [None, Some(block(19.6))] {
            let world = job(&block(20.0), then.as_ref(), tilt, false).0;
            let facets = camcraft_app::setup_stock::effective_stock_facets(&world, Some("Setup2")).expect("the stock");
            let path = moves(&world, "ProbeWCS1");
            let at = path.last().expect("moves").to;
            let (_, top) = camcraft_app::pick::soup_hit(&facets, [at.x, at.y, 500.0], [0.0, 0.0, -1.0]).expect("the block is under the probe");
            let off = path.iter().map(|m| m.to.z - top[2]).min_by(|a, b| a.abs().total_cmp(&b.abs())).expect("moves");
            if off.abs() > 1e-6 {
                bad.push(format!("{tilt} degrees, changed {}: {off:+.4}", then.is_some()));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[path = "probe_standing_stock.rs"]
mod standing;
