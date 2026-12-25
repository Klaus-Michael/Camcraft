//! #8136: Waterline in 3D Pocket, Rotary Offset and Multi-Axis Rough
//! refuses a stepover that leaves posts between the rings, and nothing
//! posts. The limit is half the flat at the tip: half the diameter of a
//! square end mill, less for a bull-nose or a mill with a lead angle. A
//! ball has no flat: its ridge is held to a tenth of its diameter. #8407:
//! the rows of Zigzag and Auto take two times the limit of the rings.
//!
//! Provenance: the issue's own repro; no vendor material.
//!
//! Gate map (#8136): covers app::operation::generate (the 3D Pocket, Rotary
//! Offset and Multi-Axis Rough arms), app::operation::waterline_reach, motion::machining3d::params, app::posting.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

fn rough(kind: OpType, how: PocketStrategy, step: f64) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    if let OpParams::Pocket3D { strategy, stepover, clearance_z, top_z, bottom_z, .. }
    | OpParams::RotaryOffset { strategy, stepover, clearance_z, top_z, bottom_z, .. }
    | OpParams::MultiAxisRough { strategy, stepover, clearance_z, top_z, bottom_z, .. } = &mut p
    {
        (*strategy, *stepover) = (how, step);
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(14.0), Height::fixed(10.0));
    }
    p
}

fn part() -> SrcRef {
    SrcRef::Entity("part".into())
}

/// A round bar along X, 20 mm across, on Z 0: Rotary Offset needs a shape
/// of revolution.
fn bar() -> Mesh {
    let n = 48;
    let at = |x: f64, i: usize| {
        let (s, c) = (std::f64::consts::TAU * i as f64 / n as f64).sin_cos();
        Point3::new(x, 10.0 * c, 10.0 + 10.0 * s)
    };
    let (l, r) = (-20.0, 20.0);
    let mut f = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        f.push(Triangle::new(at(l, i), at(l, j), at(r, j)));
        f.push(Triangle::new(at(l, i), at(r, j), at(r, i)));
        f.push(Triangle::new(Point3::new(r, 0.0, 10.0), at(r, i), at(r, j)));
        f.push(Triangle::new(Point3::new(l, 0.0, 10.0), at(l, j), at(l, i)));
    }
    Mesh::from_facets(f)
}

fn job(tool: &str, stock_dz: f64, source: SrcRef, params: OpParams) -> (World, History) {
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    job_with(tool, t, stock_dz, source, params)
}

fn job_with(name: &str, t: Tool, stock_dz: f64, source: SrcRef, params: OpParams) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let part = match params {
        OpParams::RotaryOffset { .. } => bar(),
        _ => cube(Point3::new(-20.0, -15.0, 0.0), Point3::new(20.0, 15.0, 10.0)),
    };
    h.execute(&world, ImportModel::from_mesh("part", part));
    let stock = StockShape::Box { dx: 40.0, dy: 30.0, dz: stock_dz };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "O", name, source, params).expect("created; generate judges it"));
    (world, h)
}

fn refusal(world: &World) -> String {
    GenerateOperation::new(world, "O").err().map(|e| e.to_string()).expect("the operation is refused")
}

/// Nothing posts and no file is written.
fn holds_the_post(world: &World, tag: &str) {
    let out = std::env::temp_dir().join(format!("camcraft-8136-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    assert!(posting::post_setup(world, &out).is_err(), "{tag}: nothing posts");
    assert!(!out.exists(), "{tag}: no file is written");
}

fn regenerates(world: &World, h: &mut History, params: OpParams) {
    h.execute(world, EditOperationParams::new(world, "O", params).expect("edit"));
    h.execute(world, GenerateOperation::new(world, "O").expect("the named limit generates"));
    let e = model::find_by_name(world, "O").expect("op");
    assert!(model::toolpath_of(world, &e).is_some(), "a path is cached");
}

/// Kind, tool and its Waterline limit, mm.
const LIMITS: [(OpType, &str, f64); 5] = [
    (OpType::Pocket3D, "EM-0600-4FL", 3.0),
    (OpType::Pocket3D, "BB-0600-R1", 2.0),
    (OpType::Pocket3D, "BN-0600", 1.8),
    (OpType::RotaryOffset, "BN-0600", 1.8),
    (OpType::MultiAxisRough, "BN-0600", 1.8),
];

#[test]
fn a_wide_waterline_stepover_is_refused_and_does_not_post() {
    for (kind, tool, most) in LIMITS {
        for step in [most + 0.1, 3.1, 6.0] {
            let (world, _h) = job(tool, 24.0, part(), rough(kind, PocketStrategy::Waterline, step));
            let why = refusal(&world);
            let want = format!("stepover {step:.3} mm leaves bands the tool cannot reach (at most {most:.3} mm for the Waterline strategy");
            assert!(why.contains(&want), "{kind:?} {tool}: {why}");
            holds_the_post(&world, &format!("{kind:?}-{tool}-{step}"));
        }
        // At the limit, and for rows up to two times it, the stepover is
        // not what stops an operation.
        for (how, step) in [(PocketStrategy::Waterline, most), (PocketStrategy::Zigzag, 2.0 * most), (PocketStrategy::Auto, 2.0 * most)] {
            let (world, _h) = job(tool, 24.0, part(), rough(kind, how, step));
            let why = GenerateOperation::new(&world, "O").err().map(|e| e.to_string()).unwrap_or_default();
            assert!(!why.contains("stepover"), "{kind:?} {tool} {how:?} at {step}: {why}");
        }
    }
}

/// The highest point (mm) that the 6 mm tool with corner radius `r` leaves
/// on the floor of a slab `w` mm wide, read from the cutting moves at the
/// floor and the shape of the tip.
fn ridge(how: PocketStrategy, w: f64, step: f64, r: f64) -> f64 {
    let (world, _h) = {
        let world = camcraft_app::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -w * 0.5, 0.0), Point3::new(20.0, w * 0.5, 10.0))));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: w, dz: 14.0 }, Location::default()).expect("stock"));
        // The square end mill lays the same passes and takes each step up to
        // its own limit, so the path at a step that the shaped tool refuses is read too.
        let t = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "T", t).expect("tool"));
        h.execute(&world, CreateOperation::new(&world, "O", "T", part(), rough(OpType::Pocket3D, how, step)).expect("op"));
        h.execute(&world, GenerateOperation::new(&world, "O").expect("generates"));
        (world, h)
    };
    let e = model::find_by_name(&world, "O").expect("op");
    let path = model::toolpath_of(&world, &e).expect("a path");
    let on = |z: f64| (z - 10.0).abs() < 1e-6;
    let cuts: Vec<_> = path.path.moves.iter().filter(|m| on(m.from.z) && on(m.to.z)).map(|m| (m.from, m.to)).collect();
    assert!(!cuts.is_empty(), "the floor is cut");
    let mut worst = 0.0_f64;
    for i in 0..=160 {
        for j in 0..=120 {
            let (x, y) = (-20.0 + 0.25 * f64::from(i), w * (f64::from(j) / 120.0 - 0.5));
            let near = cuts.iter().map(|(a, b)| {
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let t = (((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
                (x - a.x - t * dx).hypot(y - a.y - t * dy)
            });
            let out = (near.fold(f64::INFINITY, f64::min) - (3.0 - r)).max(0.0);
            worst = worst.max(if out >= r { if out > r + 1e-6 { 4.0 } else { r } } else { r - (r * r - out * out).sqrt() });
        }
    }
    worst
}

#[test]
fn the_limit_leaves_no_post_and_half_the_diameter_does() {
    let widths = [27.0, 28.0, 29.3, 30.0, 31.1, 32.0];
    let most = |step: f64, r: f64| widths.iter().map(|w| ridge(PocketStrategy::Waterline, *w, step, r)).fold(0.0, f64::max);
    // A 6 mm ball: half the diameter leaves a post near its whole radius.
    assert!(most(3.0, 3.0) > 1.5, "{}", most(3.0, 3.0));
    assert!(most(1.8, 3.0) <= 0.6 + 1e-6, "{}", most(1.8, 3.0));
    // A 6 mm bull-nose with a 1 mm corner radius: nothing stands at 2 mm.
    assert!(most(3.0, 1.0) > 0.3, "{}", most(3.0, 1.0));
    assert!(most(2.0, 1.0) <= 1e-6, "{}", most(2.0, 1.0));
}

/// #8445: a bull-nose with a large corner radius does not drop below the
/// ball's limit (no jump at the full radius), and leaves no post at 1.8 mm.
#[test]
fn a_bull_nose_with_a_large_corner_radius_shares_the_ball_limit_without_a_jump() {
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    let widths = [27.0, 28.0, 29.3, 30.0, 31.1, 32.0];
    let worst = |step: f64, r: f64| widths.iter().map(|w| ridge(PocketStrategy::Waterline, *w, step, r)).fold(0.0, f64::max);

    for (tag, corner_r) in [("r2.5", 2.5), ("r2.999", 2.999)] {
        let tool = Tool { corner_r, ..base.clone() };
        // Over 1.8 mm is refused with the continuous ball limit (not 0.500 or 0.001 mm).
        let (world, _h) = job_with(tag, tool.clone(), 24.0, part(), rough(OpType::Pocket3D, PocketStrategy::Waterline, 1.9));
        let why = refusal(&world);
        assert!(why.contains("at most 1.800 mm"), "{tag}: {why}");
        holds_the_post(&world, &format!("bull-nose-{tag}"));

        // At 1.8 mm the stepover is accepted and keeps the ridge under the ball's 0.6 mm.
        let (world, _h) = job_with(tag, tool, 24.0, part(), rough(OpType::Pocket3D, PocketStrategy::Waterline, 1.8));
        let why = GenerateOperation::new(&world, "O").err().map(|e| e.to_string()).unwrap_or_default();
        assert!(!why.contains("stepover"), "{tag} at 1.8 mm: {why}");
        let h = worst(1.8, corner_r);
        assert!(h <= 0.6 + 1e-6, "{tag} ridge at 1.8 mm: {h}");
        // Still strictly below the full corner radius (no post stands).
        assert!(h < corner_r * 0.5, "{tag} leaves no post at 1.8 mm: {h}");
    }
}

#[test]
fn a_waterline_at_the_named_limit_generates() {
    let (world, mut h) = job("EM-0600-4FL", 14.0, part(), rough(OpType::Pocket3D, PocketStrategy::Waterline, 4.0));
    assert!(refusal(&world).contains("at most 3.000 mm"));
    regenerates(&world, &mut h, rough(OpType::Pocket3D, PocketStrategy::Waterline, 3.0));
}

/// The #8140 blocker law: on an indexable mill below 89 degrees the
/// Waterline limit reads the cutting diameter at the tip less two nose
/// radii, not the swept diameter. The 45-degree face mill (DC 50,
/// Tool.diameter 60, insert r 0.8) is limited to (50 - 1.6) / 2 = 24.2 mm,
/// where half the swept diameter would still say 30 mm and leave posts of
/// the full depth between the rings.
#[test]
fn a_waterline_stepover_over_the_tip_width_is_refused_on_a_face_mill() {
    // The facts mirror the derived starter body of the indexable catalog
    // (FaceMill45, four seats). The catalog pane itself lists no face
    // mill, so the tool is built over a catalog base, the pattern of the
    // rotary-flow tests.
    let facts = camcraft_tools::milling_cutter::IndexableFacts {
        nominal_diameter: 50.0,
        max_diameter: 60.0,
        diameter_basis: camcraft_tools::milling_cutter::DiameterBasis::Max,
        lead_angle_deg: Some(45.0),
        apmx: 3.0,
        max_ramp_angle_deg: None,
        insert_grade: None,
        body_material: None,
        occupied_seats: 4,
        engaged_edges_per_insert: 1,
    };
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    let mill = Tool { indexable: Some(facts), diameter: 60.0, corner_r: 0.8, ..base };
    let (world, _h) = job_with("FM-0500-SEHT", mill.clone(), 24.0, part(), rough(OpType::Pocket3D, PocketStrategy::Waterline, 28.0));
    let why = refusal(&world);
    assert!(why.contains("at most 24.200 mm"), "the tip-width limit is named: {why}");
    assert!(why.contains("half the 48.400 mm flat"), "the flat is named: {why}");
    holds_the_post(&world, "face-mill-tip-width");
    // Under the tip-width limit the stepover is not what stops the op.
    let (world, _h) = job_with("FM-0500-SEHT", mill.clone(), 24.0, part(), rough(OpType::Pocket3D, PocketStrategy::Waterline, 24.0));
    let why = GenerateOperation::new(&world, "O").err().map(|e| e.to_string()).unwrap_or_default();
    assert!(!why.contains("stepover"), "24 mm is under the tip-width limit: {why}");
}

#[test]
fn rows_wider_than_the_tip_clears_are_refused_and_do_not_post() {
    for (kind, tool, rings) in LIMITS.into_iter().filter(|(_, tool, _)| *tool != "EM-0600-4FL") {
        let most = 2.0 * rings;
        for (how, name) in [(PocketStrategy::Zigzag, "Zigzag"), (PocketStrategy::Auto, "Auto")] {
            for step in [most + 0.1, 6.0] {
                let (world, _h) = job(tool, 24.0, part(), rough(kind, how, step));
                let why = refusal(&world);
                let want = format!("stepover {step:.3} mm leaves bands the tool cannot reach (at most {most:.3} mm for the {name} strategy");
                assert!(why.contains(&want), "{kind:?} {tool}: {why}");
                holds_the_post(&world, &format!("{kind:?}-{tool}-{name}-{step}"));
            }
        }
    }
    // Rows of a square end mill clear the floor up to the diameter.
    let (world, _h) = job("EM-0600-4FL", 14.0, part(), rough(OpType::Pocket3D, PocketStrategy::Zigzag, 6.0));
    GenerateOperation::new(&world, "O").expect("one diameter is in the limit of a square end mill");
}

/// #8445 with #8407: the rows of a bull-nose with a narrow flat take two
/// times the ball limit, not the narrow flat, and the text gives that reason.
#[test]
fn rows_of_a_bull_nose_with_a_large_corner_radius_share_the_ball_limit() {
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    for (tag, corner_r) in [("r2.5", 2.5), ("r2.999", 2.999)] {
        let tool = Tool { corner_r, ..base.clone() };
        let (world, mut h) = job_with(tag, tool, 14.0, part(), rough(OpType::Pocket3D, PocketStrategy::Zigzag, 3.7));
        let why = refusal(&world);
        assert!(why.contains("at most 3.600 mm for the Zigzag strategy") && why.contains("ridges under 0.600 mm"), "{tag}: {why}");
        holds_the_post(&world, &format!("bull-nose-rows-{tag}"));
        regenerates(&world, &mut h, rough(OpType::Pocket3D, PocketStrategy::Zigzag, 3.6));
        let left = [27.0, 29.3, 31.1].iter().map(|w| ridge(PocketStrategy::Zigzag, *w, 3.6, corner_r)).fold(0.0, f64::max);
        assert!(left <= 0.6 + 1e-6, "{tag}: a ridge of {left} mm at 3.6 mm");
    }
}

#[test]
fn the_row_limit_leaves_no_ridge_and_the_diameter_does() {
    let most = |step: f64, r: f64| [27.0, 29.3, 31.1].iter().map(|w| ridge(PocketStrategy::Zigzag, *w, step, r)).fold(0.0, f64::max);
    // A 6 mm bull-nose with a 1 mm corner radius: nothing stands at 4 mm.
    assert!(most(6.0, 1.0) > 0.7, "{}", most(6.0, 1.0));
    assert!(most(4.0, 1.0) <= 1e-6, "{}", most(4.0, 1.0));
    // A 6 mm ball: at 3.6 mm the ridge is a tenth of the diameter.
    assert!(most(6.0, 3.0) > 1.5, "{}", most(6.0, 3.0));
    assert!(most(3.6, 3.0) <= 0.6 + 1e-6, "{}", most(3.6, 3.0));
}

/// The cutting moves of `tool` over a round plate, 28 mm across.
fn round_moves(tool: &str, how: PocketStrategy, step: f64) -> Vec<(Point3, Point3)> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", camcraft_app::geometry::cylinder(28.0, 10.0, 96)));
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 28.0, height: 14.0 }, Location::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "O", tool, part(), rough(OpType::Pocket3D, how, step)).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "O").expect("generates"));
    let e = model::find_by_name(&world, "O").expect("op");
    model::toolpath_of(&world, &e).expect("a path").path.moves.iter().map(|m| (m.from, m.to)).collect()
}

#[test]
fn auto_lays_the_rows_of_zigzag_on_a_round_outline_too() {
    use PocketStrategy::{Auto, Waterline, Zigzag};
    // Thus Auto has the limit of the rows, not the limit of the rings.
    for (tool, step) in [("EM-0600-4FL", 2.5), ("BN-0600", 1.8), ("BN-0600", 2.5)] {
        assert_eq!(round_moves(tool, Auto, step), round_moves(tool, Zigzag, step), "{tool} at {step}");
    }
    assert_ne!(round_moves("EM-0600-4FL", Auto, 2.5), round_moves("EM-0600-4FL", Waterline, 2.5));
}
