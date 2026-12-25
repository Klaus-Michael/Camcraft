//! Gate map (#4718): covers camcraft_app::operation (heights and generation),
//! camcraft_app::commands (operation gates and undo), and camcraft_app::project.
//! Provenance: synthetic plates and the axial finishing allowance described in
//! P. Smid, CNC Programming Handbook, 3rd edition.

use camcraft_app::commands::{EditOperationParams, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::operation::{self, OpType};
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::*;

fn add_stock(world: &World, history: &mut History, dx: f64, dy: f64) {
    let shape = StockShape::Box { dx, dy, dz: 10.0 };
    let at = Location { pos: Point3::new(0.0, 0.0, -10.0), ..Default::default() };
    history.execute(world, SetStock::new(world, shape, at).expect("stock"));
}

fn tool_world() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let tool = catalog().into_iter().find(|(name, _)| *name == TOOL).expect("catalog tool").1;
    history.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    (world, history)
}

fn run(world: &World, history: &mut History, src: SrcRef, params: OpParams) -> (Toolpath, Vec<Warning>) {
    history.execute(world, CreateOperation::new(world, "Cut", TOOL, src, params).expect("create cut"));
    history.execute(world, GenerateOperation::new(world, "Cut").expect("generate cut"));
    let entity = model::find_by_name(world, "Cut").expect("operation");
    let cached = model::toolpath_of(world, &entity).expect("cached cut");
    (cached.path.clone(), cached.warnings.clone())
}

fn floor(path: &Toolpath) -> f64 {
    path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.z).fold(f64::INFINITY, f64::min)
}

fn assert_levels(path: &Toolpath, expected: &[f64]) {
    let mut actual = Vec::<f64>::new();
    for m in &path.moves {
        if m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9
            && !actual.iter().any(|&z| (m.to.z - z).abs() < 1e-8)
        {
            actual.push(m.to.z);
        }
    }
    assert_eq!(actual.len(), expected.len(), "expected {expected:?}, found {actual:?}");
    for (&seen, &want) in actual.iter().zip(expected) {
        assert!((seen - want).abs() < 1e-8, "expected {want}, found {seen}");
    }
}

fn floor_xy(path: &Toolpath) -> Vec<[f64; 4]> {
    let z = floor(path);
    let xy: Vec<_> = path.moves.iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - z).abs() < 1e-8 && (m.to.z - z).abs() < 1e-8)
        .map(|m| [m.from.x, m.from.y, m.to.x, m.to.y])
        .collect();
    assert!(!xy.is_empty(), "the last level has cutting moves");
    xy
}

fn floor_bounds(path: &Toolpath) -> [f64; 4] {
    let mut bounds = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for [x0, y0, x1, y1] in floor_xy(path) {
        bounds[0] = bounds[0].min(x0).min(x1);
        bounds[1] = bounds[1].min(y0).min(y1);
        bounds[2] = bounds[2].max(x0).max(x1);
        bounds[3] = bounds[3].max(y0).max(y1);
    }
    bounds
}

fn pocket_job(part_bottom: f64) -> (World, History, SrcRef) {
    let outer = rect(-30.0, -25.0, 30.0, 25.0);
    let inner = rect(-20.0, -15.0, 20.0, 15.0);
    let mut facets = Vec::new();
    plate(&outer, Some((&inner, -10.0)), part_bottom, 0.0, &mut facets);
    let (world, mut history) = world_with(facets);
    add_stock(&world, &mut history, 60.0, 50.0);
    let part = model::find_by_name(&world, "part").expect("part");
    let features = model::features_of(&world, &part).expect("features");
    let rim: Vec<_> = feature::chains(&features).into_iter().filter(|chain| {
        feature::chain_points(&features, chain).iter().all(|p| {
            p[2].abs() < 1e-8 && p[0].abs() <= 20.0 + 1e-8 && p[1].abs() <= 15.0 + 1e-8
        })
    }).map(|chain| GeoSel { entity: "part".into(), feature: FeatureSel::Chain(chain.id) }).collect();
    assert!(!rim.is_empty(), "the pocket rim is selectable");
    (world, history, SrcRef::Selection(rim))
}

fn pocket_params(allowance: f64, equal_steps: bool) -> OpParams {
    let mut params = operation::retype_params(&auto(), OpType::Pocket.ordinal());
    let OpParams::Pocket {
        floor_stock, top_z, bottom_z, clearance_z, retract_z, stepdown, strategy, entry,
        helix_radius, stepover, stock_to_leave, links, ..
    } = &mut params else { panic!("pocket seed") };
    *floor_stock = allowance;
    *top_z = Height::fixed(0.0);
    *bottom_z = Height::fixed(-10.0);
    *clearance_z = Height::fixed(5.0);
    *retract_z = None;
    *stepdown = 2.5;
    *strategy = PocketStrategy::Zigzag;
    *entry = Entry3D::Helix;
    *helix_radius = 2.0;
    *stepover = 2.0;
    *stock_to_leave = 0.2;
    links.approach.equal_steps = equal_steps;
    params
}

#[test]
fn stock_pocket_preview_keeps_the_island_reached_by_floor_stock() {
    use camcraft_app::geo2d::Point2;

    let mut facets = Vec::new();
    plate(&rect(-5.0, -5.0, 5.0, 5.0), None, -9.0, -4.0, &mut facets);
    let (world, mut history) = world_with(facets);
    add_stock(&world, &mut history, 60.0, 50.0);
    let params = |allowance| {
        let mut params = pocket_params(allowance, false);
        let OpParams::Pocket { top_z, bottom_z, .. } = &mut params else { panic!("pocket seed") };
        *top_z = Height::fixed(-1.0);
        *bottom_z = Height::fixed(-3.0);
        params
    };
    let create = CreateOperation::new(&world, "Cut", TOOL, SrcRef::Stock, params(0.0)).expect("create stock pocket");
    history.execute(&world, create);
    let entity = model::find_by_name(&world, "Cut").expect("operation");
    let preview = || {
        let op = model::operation_of(&world, &entity).expect("stored operation");
        operation::region_of(&world, &op).expect("cutting region")
    };
    let center = Point2::new(0.0, 0.0);
    let away = Point2::new(20.0, 0.0);
    let above = preview();
    assert!(above.contains(center) && above.contains(away), "Z -3 is above the part");

    let edit = EditOperationParams::new(&world, "Cut", params(-2.0)).expect("extend below the part top");
    history.execute(&world, edit);
    let around = preview();
    assert!(!around.contains(center) && around.contains(away), "Z -5 reaches the island");
    assert!((above.area() - around.area() - 100.0).abs() < 1e-6, "10 x 10 mm island");

    let reset = EditOperationParams::new(&world, "Cut", params(0.0)).expect("clear the allowance");
    history.execute(&world, reset);
    assert!(preview().contains(center), "the reset cuts above the part again");
}

#[test]
fn pocket_floor_stock_moves_exact_levels_and_keeps_the_radial_cut() {
    let (world, mut history, src) = pocket_job(-10.0);
    let (control, _) = run(&world, &mut history, src, pocket_params(0.0, false));
    let bounds = floor_bounds(&control);
    for (allowance, equal_steps, levels) in [
        (0.3, false, &[-2.5, -5.0, -7.5, -9.7][..]),
        (0.3, true, &[-2.425, -4.85, -7.275, -9.7][..]),
        (-0.2, false, &[-2.5, -5.0, -7.5, -10.0, -10.2][..]),
    ] {
        let (world, mut history, src) = pocket_job(-10.0);
        let (path, warnings) = run(&world, &mut history, src, pocket_params(allowance, equal_steps));
        assert_levels(&path, levels);
        assert_eq!(floor_bounds(&path), bounds, "radial allowance is unchanged");
        assert_eq!(gouges(&warnings), 0, "{warnings:?}");
        for &z in levels {
            assert!(path.moves.iter().any(|m| m.arc.is_some() && m.from.z > m.to.z && (m.to.z - z).abs() < 1e-8), "no helix to {z}");
        }
    }
}

#[test]
fn pocket_floor_stock_uses_the_cut_depth_for_the_blind_floor() {
    let (world, mut history, src) = pocket_job(-12.0);
    let create = CreateOperation::new(&world, "Blind pocket", TOOL, src, pocket_params(-0.2, false));
    let generate = create.and_then(|command| {
        history.execute(&world, command);
        GenerateOperation::new(&world, "Blind pocket")
    });
    let error = generate.err().expect("the blind floor blocks the cut").to_string();
    assert!(error.to_lowercase().contains("floor") && error.contains("-10.200"), "{error}");

    let (world, mut history, src) = pocket_job(-12.0);
    let mut above_floor = pocket_params(0.5, false);
    let OpParams::Pocket { bottom_z, .. } = &mut above_floor else { panic!("pocket seed") };
    *bottom_z = Height::fixed(-10.2);
    let (path, warnings) = run(&world, &mut history, src, above_floor);
    assert_levels(&path, &[-2.5, -5.0, -7.5, -9.7]);
    assert_eq!(gouges(&warnings), 0, "{warnings:?}");
}

fn contour_job() -> (World, History, SrcRef) {
    let mut facets = Vec::new();
    plate(&rect(-30.0, -20.0, 30.0, 20.0), None, -10.0, 0.0, &mut facets);
    let (world, history) = world_with(facets);
    let src = SrcRef::Selection(top_face(&world, 0.0));
    (world, history, src)
}

fn contour_params(allowance: f64) -> OpParams {
    let mut params = auto();
    let OpParams::Contour { floor_stock, stock_to_leave, .. } = &mut params else { panic!("contour seed") };
    *floor_stock = allowance;
    *stock_to_leave = 0.2;
    params
}

#[test]
fn contour_floor_stock_moves_the_auto_bottom_and_keeps_the_wall_positions() {
    let (world, mut history, src) = contour_job();
    let (control, _) = run(&world, &mut history, src, contour_params(0.0));
    let xy = floor_xy(&control);
    for allowance in [0.5, -0.5] {
        let (world, mut history, src) = contour_job();
        let (path, warnings) = run(&world, &mut history, src.clone(), contour_params(allowance));
        assert!((floor(&path) - (-10.0 + allowance)).abs() < 1e-8);
        assert_eq!(floor_xy(&path), xy, "radial allowance is unchanged");
        assert_eq!(gouges(&warnings), 0, "{warnings:?}");
        if allowance > 0.0 {
            let finish = CreateOperation::new(&world, "Finish", TOOL, src, contour_params(0.0)).expect("finish contour");
            history.execute(&world, finish);
            history.execute(&world, GenerateOperation::new(&world, "Finish").expect("generate finish contour"));
            let entity = model::find_by_name(&world, "Finish").expect("finish operation");
            let path = model::toolpath_of(&world, &entity).expect("finish path");
            assert_eq!(floor(&path.path), -10.0);
            assert_eq!(floor_xy(&path.path), xy);
        }
    }
}

fn face_params(allowance: f64) -> OpParams {
    let mut params = operation::seed_params(OpType::Face.ordinal());
    let OpParams::Face { floor_stock, cut_z, clearance_z, top_z, stepdown, stepover, .. } = &mut params else {
        panic!("face seed")
    };
    *floor_stock = allowance;
    *cut_z = Height::fixed(-5.0);
    *clearance_z = Height::fixed(5.0);
    *top_z = Some(Height::fixed(0.0));
    *stepdown = Some(2.5);
    *stepover = 3.0;
    params
}

#[test]
fn stepped_face_floor_stock_moves_the_last_step() {
    let mut control_xy = None;
    for (allowance, levels) in [(0.0, &[-2.5, -5.0][..]), (0.5, &[-2.5, -4.5][..]), (-0.5, &[-2.5, -5.0, -5.5][..])] {
        let (world, mut history) = tool_world();
        add_stock(&world, &mut history, 100.0, 80.0);
        let (path, warnings) = run(&world, &mut history, SrcRef::Stock, face_params(allowance));
        assert_levels(&path, levels);
        let bounds = floor_bounds(&path);
        assert_eq!(bounds, *control_xy.get_or_insert(bounds));
        assert_eq!(gouges(&warnings), 0, "{warnings:?}");
    }
}

#[test]
fn floor_stock_at_the_top_or_non_finite_is_named_at_create_and_edit() {
    let (world, mut history, pocket_src) = pocket_job(-10.0);
    let contour_src = SrcRef::Selection(top_face(&world, 0.0));
    for (name, src, valid, depth) in [
        ("Pocket", pocket_src, pocket_params(0.0, false), 10.0),
        ("Contour", contour_src, contour_params(0.0), 10.0),
        ("Face", SrcRef::Stock, face_params(0.0), 5.0),
    ] {
        let create = CreateOperation::new(&world, name, TOOL, src.clone(), valid.clone()).expect("valid cut");
        history.execute(&world, create);
        for allowance in [depth, depth + 1.0, f64::NAN, f64::INFINITY] {
            let mut params = valid.clone();
            match &mut params {
                OpParams::Pocket { floor_stock, .. }
                | OpParams::Contour { floor_stock, .. }
                | OpParams::Face { floor_stock, .. } => *floor_stock = allowance,
                _ => panic!("a kind with floor stock"),
            }
            let new = CreateOperation::new(&world, "Bad cut", TOOL, src.clone(), params.clone());
            let edit = EditOperationParams::new(&world, name, params);
            for refusal in [new.err(), edit.err()] {
                let text = refusal.expect("invalid floor stock is refused").to_string();
                let want = if allowance.is_finite() { "Floor stock puts the last cut at or above Top Z" } else { "Floor stock must be finite" };
                assert!(text.contains(want), "{name}: {text}");
            }
        }
    }
}

#[test]
fn floor_stock_zero_keeps_the_legacy_path_and_stamp() {
    const { assert!(operation::GENERATOR_OUTPUT_VERSION == 8) };
    let (world, mut history, src) = contour_job();
    let legacy = project::params_to_json(&contour_params(0.0));
    assert!(legacy["contour"].get("floor_stock").is_none());
    let old = project::params_from_stored_json(&legacy).expect("old operation parameters");
    let stamp = operation::current_stamp(&world, TOOL, &src, &old, "Cut", None);
    assert!(stamp.is_some());
    let (before, _) = run(&world, &mut history, src, old);

    for zero in [0.0, -0.0] {
        let (world, mut history, src) = contour_job();
        let mut wire = legacy.clone();
        wire["contour"]["floor_stock"] = zero.into();
        let zero = project::params_from_json(&wire).expect("explicit zero floor stock");
        assert_eq!(operation::current_stamp(&world, TOOL, &src, &zero, "Cut", None), stamp);
        let (after, _) = run(&world, &mut history, src, zero);
        assert_eq!(after, before);
    }
}

#[test]
fn floor_stock_edits_are_undoable_and_round_trip_with_the_nominal_height() {
    let (world, mut history) = tool_world();
    add_stock(&world, &mut history, 100.0, 80.0);
    let (zero_path, _) = run(&world, &mut history, SrcRef::Stock, face_params(0.0));
    let entity = model::find_by_name(&world, "Cut").expect("operation");
    let baseline_stamp = operation::current_stamp(&world, TOOL, &SrcRef::Stock, &face_params(0.0), "Cut", None);
    let dir = tempfile::tempdir().expect("temporary project folder");
    let legacy = dir.path().join("legacy.camproj");
    project::save(&world, &legacy).expect("save zero allowance");
    let text = std::fs::read_to_string(&legacy).expect("read the project");
    assert!(!text.contains("floor_stock"), "zero keeps the old file shape");
    let old = new_world();
    project::load(&old, &legacy).expect("reopen the project without the new field");
    let old_entity = model::find_by_name(&old, "Cut").expect("old operation");
    let before = model::operation_of(&old, &old_entity).expect("old parameters");
    assert!(matches!(before.params, OpParams::Face { floor_stock, .. } if floor_stock == 0.0));
    assert_eq!(operation::status_of(&old, &old_entity), OpStatus::Ok);
    assert_eq!(model::toolpath_of(&old, &old_entity).expect("old cached path").path, zero_path);

    history.execute(&world, EditOperationParams::new(&world, "Cut", face_params(0.5)).expect("edit allowance"));
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Stale);
    assert_ne!(operation::current_stamp(&world, TOOL, &SrcRef::Stock, &face_params(0.5), "Cut", None), baseline_stamp);
    let sheet = camcraft_app::setup_sheet::render(&world, None).expect("setup sheet");
    let row = sheet.lines().find(|line| line.split_whitespace().nth(1) == Some("Cut")).expect("Face row");
    assert_eq!(row.split_whitespace().last(), Some("-5.000"), "{row}");
    assert!(sheet.lines().any(|line| line.trim() == "Floor stock +0.500 mm"), "{sheet}");
    assert!(history.undo(&world));
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok);
    assert!(history.redo(&world));
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Stale);
    history.execute(&world, GenerateOperation::new(&world, "Cut").expect("regenerate cut"));

    let stated = dir.path().join("stated.camproj");
    project::save(&world, &stated).expect("save stated allowance");
    let reopened = new_world();
    project::load(&reopened, &stated).expect("reopen stated allowance");
    let saved_entity = model::find_by_name(&reopened, "Cut").expect("saved operation");
    let saved = model::operation_of(&reopened, &saved_entity).expect("saved parameters");
    let OpParams::Face { floor_stock, cut_z, .. } = saved.params else { panic!("saved face") };
    assert_eq!(floor_stock, 0.5);
    assert_eq!(cut_z, Height::fixed(-5.0));
    assert_eq!(operation::status_of(&reopened, &saved_entity), OpStatus::Ok);
    let path = model::toolpath_of(&reopened, &saved_entity).expect("reopened toolpath");
    assert_levels(&path.path, &[-2.5, -4.5]);
}
