//! #8825: a Face with its Cut Z under the stock bottom is refused by name,
//! and nothing posts. #8826: a face mill typed at its nominal size goes down
//! as far beside the stock as its edges sweep.
//!
//! Provenance: the two issues' own set-ups; expected heights and distances
//! are hand math. No vendor material.
//!
//! Gate map (#8825): covers app::operation (face_job, job, generate's Face
//! arm), tools::milling_cutter_facts, app::posting.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{
    ActivateSetup, AddTool, CreateIndexableMill, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History,
    ImportModel, SetOperationDoNotTouch, SetSetupRelative, SetSetupStockSource, SetStock, SetUnits, TagFixture,
};
use camcraft_app::component_library::builtins;
use camcraft_app::fixture_clearance::{self, ClearanceStatus};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::avoid::live_avoid_problems;
use camcraft_app::operation::{
    DoNotTouch, FeatureSel, GeoSel, Height, HeightReference, OpParams, OpType, SrcRef, Tilt, resolve_height, seed_params,
};
use camcraft_app::schema::{Location, PatternKind, PatternOrder};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::units::Unit;
use camcraft_app::{fixture_struck, model, posting};
use flecs_ecs::prelude::World;

const UNDER: &str = "below the stock bottom";

fn face(step: f64, cut: Height, clearance: f64) -> OpParams {
    let mut p = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { stepover, cut_z, clearance_z, top_z, stepdown, .. } = &mut p {
        (*stepover, *cut_z, *clearance_z) = (step, cut, Height::fixed(clearance));
        (*top_z, *stepdown) = (None, None);
    }
    p
}

/// The issue's plate: 80 x 50 x 2 mm, Z 0 to 2, and an 8 mm end mill.
fn plate() -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 2.0 }, Location::default()).expect("stock"));
    add_mill(&world, &mut h);
    (world, h)
}

fn add_mill(world: &World, h: &mut History) {
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(world, AddTool::new(world, "T", mill).expect("tool"));
}

/// Create `F` and generate it: its path, or the refusal.
fn cut(world: &World, h: &mut History, params: OpParams) -> Result<Toolpath, String> {
    h.execute(world, CreateOperation::new(world, "F", "T", SrcRef::Stock, params).expect("a Face is created; generate judges it"));
    let cmd = GenerateOperation::new(world, "F").map_err(|e| e.to_string())?;
    h.execute(world, cmd);
    let e = model::find_by_name(world, "F").expect("op");
    Ok(model::toolpath_of(world, &e).expect("a path").path.clone())
}

fn lowest(path: &Toolpath) -> f64 {
    path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min)
}

fn posts(world: &World, tag: &str) -> bool {
    let out = std::env::temp_dir().join(format!("camcraft-8825-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let ok = posting::post_setup(world, &out).is_ok();
    assert_eq!(ok, out.exists(), "{tag}: a file is written exactly when the post is Ok");
    let _ = std::fs::remove_file(&out);
    ok
}

#[test]
fn a_face_stops_at_the_stock_bottom_in_one_level_and_in_several() {
    for levels in [1, 4] {
        for (z, legal) in [(0.01, true), (0.0, true), (-0.01, false), (-1.0, false)] {
            let (world, mut h) = plate();
            let mut p = face(4.0, Height::fixed(z), 12.0);
            if let OpParams::Face { top_z, stepdown, .. } = &mut p
                && levels > 1
            {
                (*top_z, *stepdown) = (Some(Height::fixed(1.5)), Some(0.5));
            }
            let tag = format!("{levels}-{z}");
            match cut(&world, &mut h, p) {
                Ok(path) => {
                    assert!(legal, "{tag}: generates under the stock, tip at {}", lowest(&path));
                    assert!((lowest(&path) - z).abs() < 1e-9, "{tag}: the tip reaches Cut Z");
                    assert!(posts(&world, &tag), "{tag}: a legal Face posts");
                }
                Err(why) => {
                    assert!(!legal && why.contains(UNDER), "{tag}: {why}");
                    assert!(why.contains(&format!("Cut Z {z:.3}")) && why.contains("stock bottom Z 0.000"), "both numbers: {why}");
                    assert!(!posts(&world, &tag), "{tag}: nothing posts");
                }
            }
        }
    }
}

#[test]
fn an_inch_document_names_inches() {
    let (world, mut h) = plate();
    h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("inch"));
    let why = cut(&world, &mut h, face(4.0, Height::fixed(-0.508), 12.0)).expect_err("0.02 in under the stock");
    assert!(why.contains("0.02000 in below the stock bottom"), "{why}");
    let (world, mut h) = plate();
    h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("inch"));
    cut(&world, &mut h, face(4.0, Height::fixed(0.0), 12.0)).expect("at the bottom");
}

#[test]
fn a_plate_modelled_under_the_stock_does_not_permit_the_cut() {
    let (world, mut h) = plate();
    h.execute(&world, ImportModel::from_mesh("board", cube(Point3::new(-60.0, -60.0, -20.0), Point3::new(60.0, 60.0, 0.0))));
    h.execute(&world, TagFixture::new(&world, "board", None).expect("tag"));
    let why = cut(&world, &mut h, face(4.0, Height::fixed(-1.0), 12.0)).expect_err("into the board");
    assert!(why.contains(UNDER), "{why}");
}

/// Setup1 faces the 60 x 60 x 26 block (Z -2 to 24) down to Z 20. Setup2
/// takes what is left, turned upside down when `turned`.
fn second_setup(turned: bool) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 26.0 }, at).expect("stock"));
    add_mill(&world, &mut h);
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Top", "T", SrcRef::Stock, face(4.0, Height::fixed(20.0), 40.0)).expect("Top"));
    h.execute(&world, GenerateOperation::new(&world, "Top").expect("Top generates"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    if turned {
        h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [180.0, 0.0, 0.0]).expect("turned over"));
    }
    (world, h)
}

/// A Face tilted 45 degrees in Setup1, after `Top`. The column grid does not
/// model a tilted cut, so the body that Setup1 leaves cannot be read.
fn tilted_in_setup1(world: &World, h: &mut History) {
    h.execute(world, ActivateSetup::new(world, Some("Setup1")).expect("activate"));
    let mut p = face(4.0, Height::fixed(35.0), 60.0);
    if let OpParams::Face { tilt, .. } = &mut p {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    h.execute(world, CreateOperation::new(world, "Tilted", "T", SrcRef::Stock, p).expect("Tilted"));
    h.execute(world, GenerateOperation::new(world, "Tilted").expect("Tilted generates"));
    h.execute(world, ActivateSetup::new(world, Some("Setup2")).expect("activate"));
}

#[test]
fn a_face_after_a_tilted_cut_says_that_the_stock_bottom_was_not_read() {
    const UNREAD: &str = "cannot be read, so Cut Z was checked only against the bottom of the uncut stock";
    let said = |p: &Toolpath| p.notes.iter().any(|n| n.contains(UNREAD));
    for (turned, uncut) in [(false, -2.0), (true, -8.0)] {
        // Turned over, the rows at +0 and +3.9 are under the face that Setup1
        // made: the uncut block cannot refuse them, so the path must say so.
        for (off, legal) in [(20.0, true), (3.9, true), (0.0, true), (-0.01, false)] {
            let (world, mut h) = second_setup(turned);
            tilted_in_setup1(&world, &mut h);
            match cut(&world, &mut h, face(4.0, Height::fixed(uncut + off), uncut + 60.0)) {
                Ok(path) => assert!(legal && said(&path), "turned {turned}, {off}: {:?}", path.notes),
                Err(why) => assert!(!legal && why.contains(UNDER), "turned {turned}, {off}: {why}"),
            }
        }
        // The control: with no tilted cut the body is read, and nothing is said.
        let (world, mut h) = second_setup(turned);
        let path = cut(&world, &mut h, face(4.0, Height::fixed(uncut + 20.0), uncut + 60.0)).expect("legal");
        assert!(!said(&path), "turned {turned}: {:?}", path.notes);
    }
}

#[test]
fn a_face_on_the_stock_of_an_earlier_setup_reads_what_that_setup_left() {
    for turned in [false, true] {
        let uncut = {
            let (world, _h) = second_setup(turned);
            resolve_height(&world, Some("Setup2"), Some(&SrcRef::Stock), Height::of(HeightReference::BottomOfStock, 0.0)).expect("a bottom")
        };
        // Upright the block stands on Z -2, which nothing cut. Turned over it
        // stands on the face that Setup1 made, 4 mm above the uncut block.
        assert!((uncut - if turned { -8.0 } else { -2.0 }).abs() < 1e-6, "turned {turned}: uncut bottom {uncut}");
        let low = if turned { uncut + 4.0 } else { uncut };
        for (off, legal) in [(0.5, true), (0.0, true), (-0.01, false), (-3.9, false), (-4.5, false)] {
            let (world, mut h) = second_setup(turned);
            let got = cut(&world, &mut h, face(4.0, Height::fixed(low + off), low + 60.0));
            match got {
                Ok(_) => assert!(legal, "turned {turned}, {off}: generates under the stock"),
                Err(why) => assert!(!legal && why.contains(UNDER), "turned {turned}, {off}: {why}"),
            }
        }
    }
}

#[test]
fn a_tilted_face_is_judged_along_its_own_axis() {
    // 45 degrees about X from the origin: the block Y -25..25, Z 0..20 has
    // its lowest local corner at -25 / sqrt(2) = -17.678.
    // An origin at height Z lowers it by Z / sqrt(2) along the tool axis, and
    // the typed height counts from the same Z.
    let rows = [[0.0; 3], [0.0, 0.0, 5.0], [7.0, 0.0, 30.0]].into_iter().flat_map(|o| [(o, 0.05, true), (o, -0.05, false)]);
    for (origin, off, legal) in rows {
        let low = origin[2] - (25.0 + origin[2]) * 0.5_f64.sqrt();
        let world = camcraft_app::world::new_world();
        let mut h = History::default();
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 20.0 }, Location::default()).expect("stock"));
        add_mill(&world, &mut h);
        let mut p = face(4.0, Height::fixed(low + off), 60.0);
        if let OpParams::Face { tilt, .. } = &mut p {
            *tilt = Some(Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin });
        }
        match cut(&world, &mut h, p) {
            Ok(_) => assert!(legal, "{origin:?} {off}: generates under the tilted stock"),
            Err(why) => assert!(!legal && why.contains(UNDER), "{origin:?} {off}: {why}"),
        }
    }
}

/// #8826's set-up: an 80 x 47 x 10 block, the shipped 45 degree body with
/// its diameter typed as `d`, one level down to Z 5.
fn face_milled(d: f64) -> (Toolpath, World) {
    let part = |id: &str| builtins().into_iter().find(|c| c.component.id() == id).expect("built-in component");
    let (body, insert) = (part("builtin:body:face-mill-50-se1204"), part("builtin:insert:SEHT120408"));
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 47.0, dz: 10.0 }, Location::default()).expect("stock"));
    h.execute(&world, CreateIndexableMill::new(&world, "Body", &body, Some(&insert), 4, &[]).expect("mill"));
    let made: Tool = model::find_by_name(&world, "Body").and_then(|e| model::tool_of(&world, &e)).expect("tool");
    let facts = made.indexable.as_ref().expect("facts");
    assert_eq!((facts.nominal_diameter, facts.max_diameter.round()), (50.0, 60.0), "the issue's cutter");
    h.execute(&world, AddTool::new(&world, "T", Tool { diameter: d.min(facts.max_diameter), ..made }).expect("in the body's range"));
    let path = cut(&world, &mut h, face(24.0, Height::fixed(5.0), 20.0)).expect("generates");
    (path, world)
}

#[test]
fn a_face_mill_typed_at_its_nominal_size_goes_down_beside_the_stock() {
    let widest = face_milled(60.0).0;
    for d in [50.0, 55.0, 60.0] {
        let (path, world) = face_milled(d);
        let mut descents = 0;
        for m in path.moves.iter().filter(|m| m.to.z < m.from.z - 1e-9 && m.to.z < 10.0) {
            assert!(m.kind != MoveKind::Feed || m.from.x == m.to.x, "{d}: a descent is straight down");
            // How far the axis stands outside the 80 x 47 block; the edges
            // reach 30 mm from it at the top of the cut.
            let out = |v: f64, half: f64| (v.abs() - half).max(0.0);
            let gap = out(m.to.x, 40.0).hypot(out(m.to.y, 23.5));
            assert!(gap >= 30.0 - 0.01, "{d}: an edge goes down {:.3} mm inside the stock at {:?}", 30.0 - gap, m.to);
            descents += 1;
        }
        assert!(descents > 0, "{d}: the row starts with a descent");
        assert_eq!(path.moves, widest.moves, "{d}: the typed size does not move the path");
        assert!(posts(&world, &format!("d{d}")), "{d}: posts");
    }
}

/// A jaw 20 x 10 mm from Z 5.5 to `top`, beside the cutting edges only (the
/// body starts at Z 10). The row runs on Y 0 and the edges reach 30 mm from
/// it, the typed size 25 mm.
fn jaw(world: &World, near_y: f64, top: f64) {
    let mut h = History::default();
    h.execute(world, ImportModel::from_mesh("jaw", cube(Point3::new(-10.0, near_y, 5.5), Point3::new(10.0, near_y + 10.0, top))));
    h.execute(world, TagFixture::new(world, "jaw", None).expect("tag"));
}

fn refusal(world: &World) -> Option<String> {
    posting::post_setup_unwritten(world).err()
}

#[test]
fn a_jaw_placed_after_a_face_is_judged_with_the_widest_sweep() {
    for d in [50.0, 55.0, 60.0] {
        for (near, hit) in [(27.0, true), (29.5, true), (31.0, false)] {
            let world = face_milled(d).1;
            jaw(&world, near, 9.5);
            let said = refusal(&world);
            let struck = said.as_ref().is_some_and(|w| w.contains("strikes a fixture (jaw)"));
            assert_eq!((said.is_some(), struck), (hit, hit), "{d}, jaw at {near}: {said:?}");
            let status = fixture_clearance::for_setup(&world, None).status;
            assert_eq!(status == ClearanceStatus::Collision, hit, "{d}, jaw at {near}: the report says {status:?}");
        }
    }
}

#[test]
fn a_jaw_there_before_the_face_is_named_and_blocks_a_pattern_copy() {
    for d in [50.0, 60.0] {
        let world = face_milled(d).1;
        jaw(&world, 27.0, 9.5);
        let mut h = History::default();
        h.execute(&world, GenerateOperation::new(&world, "F").expect("generates with a warning"));
        let struck = fixture_struck::struck_by(&world, "F").expect("a verdict");
        assert_eq!(struck.fixtures, ["jaw"], "{d}: {struck:?}");
        assert!(struck.unresolved.is_empty(), "{d}: {struck:?}");

        // Copy 1 is clear of a jaw at 127, copy 2 stands 100 mm along Y.
        for (near, hit) in [(127.0, true), (131.0, false)] {
            let world = face_milled(d).1;
            let kind = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: 100.0 };
            let folder = CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &["F".to_owned()]).expect("folder");
            h.execute(&world, folder);
            jaw(&world, near, 9.5);
            let said = refusal(&world);
            let struck = said.as_ref().is_some_and(|w| w.contains("F copy 2") && w.contains("strikes a fixture (jaw)"));
            assert_eq!((said.is_some(), struck), (hit, hit), "{d}, jaw at {near}: {said:?}");
        }
    }
}

#[test]
fn do_not_touch_reads_the_widest_sweep_of_a_face() {
    for d in [50.0, 60.0] {
        for (near, hit) in [(27.0, true), (31.0, false)] {
            let world = face_milled(d).1;
            jaw(&world, near, 7.5);
            let e = model::find_by_name(&world, "jaw").expect("jaw");
            let face = |id| GeoSel { entity: "jaw".into(), feature: FeatureSel::Face(id) };
            let picks = model::features_of(&world, &e).expect("faces").faces.iter().map(|f| face(f.id)).collect();
            let dnt = DoNotTouch { clearance: 0.5, picks };
            History::default().execute(&world, SetOperationDoNotTouch::new(&world, "F", dnt).expect("protect the jaw"));
            let said = live_avoid_problems(&world);
            assert_eq!(!said.is_empty(), hit, "{d}, jaw at {near}: {said:?}");
        }
    }
}
