//! #7236: a rest-rough 3D Pocket in a setup whose stock is carried from an
//! earlier setup. A carried stock has no sure grid, so law (d3)'s feed
//! plunge finding was never re-read against the program ahead: the rest
//! pass's plunge through the pocket that the rough of the same setup had
//! cleared was named "too deep". The plunge law now reads what the ops
//! ahead in the setup surely cut over the stock that entered it uncut.
//! The rest entry through stock the rough left is a helix whose half-turns
//! drop at most one stepdown, and the plunge to the old station takes at
//! most one stepdown below the floor that helix left (#8610). A hand-made
//! plunge that still bites more than one stepdown is still named.
//!
//! Gate map (#7236): covers app::rest (simulate_setup_sure),
//! app::operation (prior_reread::acquit_dives, drill_prior::PriorCell),
//! sim::stock_sim (at_start), sim::verify (prior, plunge_depth).
//! Provenance: our own fixture (rest_across_setups.rs's plate with a
//! pocket) over the shop rule that a plunge into uncut stock takes at
//! most one stepdown; no vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupRelative, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

/// Every op's stepdown: the plunge law's limit.
const STEP: f64 = 1.27;
const BIG: &str = "EM-1200-2FL";
const SMALL: &str = "EM-0600-4FL";

/// A 40x40x20 plate with a 20x20 pocket sunk to z=10.
fn plate_with_pocket() -> Mesh {
    let mut facets = Vec::new();
    let outer = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0));
    facets.extend(outer.facets[0..2].iter().cloned());
    facets.extend(outer.facets[4..12].iter().cloned());
    let inner = cube(Point3::new(-10.0, -10.0, 10.0), Point3::new(10.0, 10.0, 20.0));
    facets.extend(inner.facets[0..2].iter().cloned());
    facets.extend(inner.facets[4..12].iter().cloned());
    let o = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)].map(|(x, y)| Point3::new(x, y, 20.0));
    let i = [(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)].map(|(x, y)| Point3::new(x, y, 20.0));
    for k in 0..4 {
        let (a, b, c, d) = (o[k], o[(k + 1) % 4], i[(k + 1) % 4], i[k]);
        facets.push(Triangle::new(a, b, c));
        facets.push(Triangle::new(a, c, d));
    }
    Mesh::from_facets(facets)
}

/// The issue's 3D Pocket: offset rings, plunge entry, stepdown 1.27.
fn pocket(top_z: f64, bottom_z: f64, leave: f64, rest_rough: bool) -> OpParams {
    OpParams::Pocket3D {
        pass_start: Default::default(),
        links: camcraft_app::links::Links::ROUGH3D,
        stepover: 3.0,
        stock_to_leave: leave,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(top_z),
        bottom_z: Height::fixed(bottom_z),
        stepdown: STEP,
        feed: 1500.0,
        plunge_feed: 400.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        rest_rough,
        optimal_load: camcraft_app::load::load_of_degrees(60.0),
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

fn add(world: &World, h: &mut History, name: &str, tool: &str, params: OpParams) {
    let cmd = CreateOperation::new(world, name, tool, SrcRef::Entity("part".into()), params);
    h.execute(world, cmd.expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// Setup1 cuts the pocket's first level; Setup2 ("Same as" Setup1, so it
/// carries the body) holds the rough down to `rough_bottom` with the
/// 12 mm tool, then the 6 mm rest rough from `rest_top` down to Z 10.
/// Returns the rest op's path and warnings.
fn rest_in_carried_setup(rough_bottom: f64, rest_top: f64) -> (Vec<Move>, Vec<Warning>) {
    rest_on_stock(None, Some(rough_bottom), rest_top).1
}

/// As [`rest_in_carried_setup`], on `stock_mesh` as the stock when given
/// (a stock from model), else the 40x40x20 box; without `rough_bottom`
/// Setup2 holds the rest pass alone. Also returns the world.
fn rest_on_stock(stock_mesh: Option<Mesh>, rough_bottom: Option<f64>, rest_top: f64) -> (World, (Vec<Move>, Vec<Warning>)) {
    let world = new_world();
    let mut h = History::default();
    for t in [BIG, SMALL] {
        let tool = catalog().into_iter().find(|(n, _)| *n == t).map(|(_, t)| t).expect("catalog entry");
        h.execute(&world, AddTool::new(&world, t, tool).expect("catalog tool"));
    }
    h.execute(&world, ImportModel::from_mesh("part", plate_with_pocket()));
    let shape = match stock_mesh {
        Some(mesh) => {
            h.execute(&world, ImportModel::from_mesh("stockbody", mesh));
            StockShape::FromModel { source: "stockbody".into() }
        }
        None => StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 },
    };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    add(&world, &mut h, "Top", BIG, pocket(20.0, 20.0 - STEP, 0.254, false));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("same as"));
    if let Some(bottom) = rough_bottom {
        add(&world, &mut h, "Rough", BIG, pocket(20.0, bottom, 0.254, false));
    }
    add(&world, &mut h, "Rest", SMALL, pocket(rest_top, 10.0, 0.15, true));
    let op = model::find_by_name(&world, "Rest").and_then(|e| model::operation_of(&world, &e)).expect("rest op");
    assert_eq!(op.setup.as_deref(), Some("Setup2"), "the rest op is in the carried setup");
    let tp = model::find_by_name(&world, "Rest").and_then(|e| model::toolpath_of(&world, &e)).expect("cached rest");
    (world, (tp.path.moves, tp.warnings))
}

/// Review of #7435 (BLOCKER): a stock from model, a 40x40 slab to Z 12
/// with a 0.1 mm rib to Z 20 along Y at X `RIB_X` - between two sample
/// centres of the stock grid, so the carried columns never see it.
fn slab_with_rib() -> Mesh {
    let mut facets = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 12.0)).facets.to_vec();
    facets.extend(cube(Point3::new(RIB_X, -20.0, 12.0), Point3::new(RIB_X + 0.1, 20.0, 20.0)).facets.iter().cloned());
    Mesh::from_facets(facets)
}

const RIB_X: f64 = 0.15;

/// Review of #7435 (M2): the pocket is cleared to Z 10 in an EARLIER
/// setup. Setup1 cuts the first level, Setup2 ("Same as" Setup1) roughs
/// the pocket to Z 10, Setup3 ("Same as" Setup2) holds only the rest
/// pass. Three setups, so the clearing rough sits in a carried segment of
/// the plan and not only in its first one. Returns the rest op's path and
/// warnings.
fn rest_after_an_earlier_setup_cleared() -> (Vec<Move>, Vec<Warning>) {
    let world = new_world();
    let mut h = History::default();
    for t in [BIG, SMALL] {
        let tool = catalog().into_iter().find(|(n, _)| *n == t).map(|(_, t)| t).expect("catalog entry");
        h.execute(&world, AddTool::new(&world, t, tool).expect("catalog tool"));
    }
    h.execute(&world, ImportModel::from_mesh("part", plate_with_pocket()));
    let stock = SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default());
    h.execute(&world, stock.expect("box stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    add(&world, &mut h, "Top", BIG, pocket(20.0, 20.0 - STEP, 0.254, false));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("same as"));
    add(&world, &mut h, "Rough", BIG, pocket(20.0, 10.0, 0.254, false));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
    h.execute(&world, SetSetupRelative::link(&world, "Setup3", "Setup2", [0.0; 3]).expect("same as"));
    add(&world, &mut h, "Rest", SMALL, pocket(20.0, 10.0, 0.15, true));
    let op = model::find_by_name(&world, "Rest").and_then(|e| model::operation_of(&world, &e)).expect("rest op");
    assert_eq!(op.setup.as_deref(), Some("Setup3"), "the rest op is in the last carried setup");
    let tp = model::find_by_name(&world, "Rest").and_then(|e| model::toolpath_of(&world, &e)).expect("cached rest");
    (tp.path.moves, tp.warnings)
}

fn plunge_findings(warns: &[Warning]) -> Vec<(usize, f64, f64)> {
    warns
        .iter()
        .filter_map(|w| match w {
            Warning::PlungeTooDeep { at, mm, limit_mm } => Some((*at, *mm, *limit_mm)),
            _ => None,
        })
        .collect()
}

/// Axial feed plunges: no XY change, descending.
fn axial_plunges(moves: &[Move]) -> Vec<usize> {
    (0..moves.len())
        .filter(|&i| {
            let m = &moves[i];
            m.kind == MoveKind::Plunge
                && (m.to.x - m.from.x).abs() < 1e-9
                && (m.to.y - m.from.y).abs() < 1e-9
                && m.from.z - m.to.z > 1e-6
        })
        .collect()
}

/// The floor under `(x, y)` before move `i`. Stock the rough left stands
/// at `rough_bottom` until an earlier feed whose 6 mm disc covers the point.
fn floor_before(moves: &[Move], i: usize, x: f64, y: f64, rough_bottom: f64) -> f64 {
    const R: f64 = 3.0;
    let mut floor = rough_bottom;
    for p in &moves[..i] {
        if p.kind == MoveKind::Rapid {
            continue;
        }
        if (p.from.x - x).hypot(p.from.y - y) <= R {
            floor = floor.min(p.from.z);
        }
        if (p.to.x - x).hypot(p.to.y - y) <= R {
            floor = floor.min(p.to.z);
        }
    }
    floor
}

/// Stock top Z 0. One axial feed from Z 5 down to one stepdown plus 1 mm
/// below that top. The generated rest path no longer posts a plunge that
/// deep (#8610), so the pin feeds this one to `verify` itself.
fn hand_made_plunge_deeper_than_one_stepdown() -> Vec<Warning> {
    use camcraft_app::cl::Toolpath;
    use camcraft_app::geo2d::{Loop, Point2, Region};
    use camcraft_app::verify::{Mode, ToolGeom, VerifyContext, verify};
    let region = {
        let l = Loop::new(vec![
            Point2::new(-40.0, -40.0),
            Point2::new(40.0, -40.0),
            Point2::new(40.0, 40.0),
            Point2::new(-40.0, 40.0),
        ])
        .expect("square");
        Region::new(vec![l]).expect("stock")
    };
    let tool = ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: 3.0,
        shank_len: 20.0,
        holder_radius: 3.0,
        holder_len: 1.0,
    };
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 25.0), Point3::new(0.0, 0.0, 5.0), None),
        Move::new(MoveKind::Plunge, Point3::new(0.0, 0.0, 5.0), Point3::new(0.0, 0.0, -(STEP + 1.0)), Some(400.0)),
    ]);
    let cx = VerifyContext {
        region: &region,
        stock: Some(&region),
        tool: &tool,
        mode: Mode::Boundary,
        stock_top_z: 0.0,
        clearance_z: 12.0,
        gouge_tol: 0.01,
        z_tol: 0.05,
        plunge_stepdown: Some(STEP),
        ..Default::default()
    };
    verify(&path, &cx)
}

/// The feed plunges of `moves` that descend more than one stepdown.
fn deep_plunges(moves: &[Move]) -> Vec<usize> {
    (0..moves.len())
        .filter(|&i| {
            let m = &moves[i];
            m.kind == MoveKind::Plunge
                && (m.to.x - m.from.x).abs() < 1e-9
                && (m.to.y - m.from.y).abs() < 1e-9
                && m.from.z - m.to.z > STEP + 1e-6
        })
        .collect()
}

#[test]
fn a_rest_rough_plunge_through_the_pocket_the_setups_rough_cleared_is_not_named() {
    // The rough of Setup2 clears the pocket to Z 10; the rest pass then
    // comes down through that air from Z 22 to its deepest rest level.
    let (moves, warns) = rest_in_carried_setup(10.0, 20.0);
    let through_air: Vec<usize> = deep_plunges(&moves)
        .into_iter()
        .filter(|&i| moves[i].to.z < 12.0 && moves[i].to.x.abs() < 4.0 && moves[i].to.y.abs() < 4.0)
        .collect();
    assert!(!through_air.is_empty(), "the rest pass plunges deep through the cleared pocket middle");
    let named = plunge_findings(&warns);
    assert!(named.is_empty(), "a plunge through air the rough cleared is not named: {named:?} (plunges {through_air:?})");
}

#[test]
fn a_plunge_through_air_only_an_earlier_setup_cleared_is_still_named() {
    // The earlier setups' cuts are read at the cell centre on the carried
    // lattice, so they are no proof of air: the plunge law does not credit
    // them (docs/decisions/7236-plunge-carried-setup.md, "Cost to change
    // later"). The rest pass's deep plunge into the pocket that Setup2
    // cleared stays named in Setup3.
    let (moves, warns) = rest_after_an_earlier_setup_cleared();
    let through_air: Vec<usize> = deep_plunges(&moves)
        .into_iter()
        .filter(|&i| moves[i].to.z < 12.0 && moves[i].to.x.abs() < 4.0 && moves[i].to.y.abs() < 4.0)
        .collect();
    assert!(!through_air.is_empty(), "the rest pass plunges deep through the pocket middle Setup2 cleared");
    // The first such plunge comes before any other cut of the rest pass
    // at that place; the pin reads that one.
    let first = through_air[0];
    let named: Vec<usize> = plunge_findings(&warns).into_iter().map(|(at, _, _)| at).collect();
    assert!(named.contains(&first), "the plunge at move {first} through air only Setup2 cleared stays named: {named:?} (plunges {through_air:?})");
}

#[test]
fn a_rest_rough_plunge_into_stock_the_setups_rough_left_is_still_named() {
    // The rough of Setup2 stops at Z 17.46. The rest pass's first level
    // still ends at Z 13.73 (rest top 15 less one stepdown). Before #8610
    // one axial feed went there and bit 3.73 mm of the stock the rough
    // left. On this head that entry is a helix, half a turn at a time,
    // and the plunge that still ends at Z 13.73 takes one stepdown below
    // the floor the helix left. Verify stays tested on a hand-made plunge
    // that is still deeper than one stepdown: emptying the finding on the
    // generated path would only hide the law.
    let rough_bottom = 20.0 - 2.0 * STEP;
    let old_station = 15.0 - STEP;
    let (world, (moves, _warns)) = rest_on_stock(None, Some(rough_bottom), 15.0);
    let notes = model::find_by_name(&world, "Rest")
        .and_then(|e| model::toolpath_of(&world, &e))
        .expect("cached rest")
        .path
        .notes;
    assert!(notes.iter().any(|n| n.contains("helix entry instead")), "the rest entry through standing stock is a helix: {notes:?}");
    let helix: Vec<usize> = moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.arc.is_some() && m.kind != MoveKind::Rapid && m.from.z - m.to.z > 1e-6)
        .map(|(i, _)| i)
        .collect();
    assert!(!helix.is_empty(), "the helix is posted");
    for &i in &helix {
        let dz = moves[i].from.z - moves[i].to.z;
        assert!(dz <= STEP + 1e-4, "helix half-turn {i} drops {dz} mm, past one stepdown {STEP}");
    }
    assert!(
        helix.iter().any(|&i| moves[i].from.z > rough_bottom) && helix.iter().any(|&i| moves[i].to.z <= rough_bottom),
        "the helix crosses the floor the rough left at Z {rough_bottom}"
    );
    let axial = axial_plunges(&moves);
    let station: Vec<usize> = axial.iter().copied().filter(|&i| (moves[i].to.z - old_station).abs() < 0.05).collect();
    assert!(!station.is_empty(), "a plunge still ends at the old station Z {old_station}");
    let at = station[0];
    let raw = moves[at].from.z - moves[at].to.z;
    assert!(raw > 2.0 * STEP, "the plunge to Z {old_station} is still the long move on the page: {raw} mm");
    for &i in &axial {
        let m = &moves[i];
        let floor = floor_before(&moves, i, m.to.x, m.to.y, rough_bottom);
        let bite = (m.from.z.min(floor) - m.to.z).max(0.0);
        assert!(
            bite <= STEP + 1e-3,
            "plunge {i} from Z {} to Z {} bites {bite} mm below the floor {floor} the cuts before it left, past one stepdown {STEP}",
            m.from.z,
            m.to.z
        );
    }

    let named = plunge_findings(&hand_made_plunge_deeper_than_one_stepdown());
    assert!(!named.is_empty(), "a hand-made plunge deeper than one stepdown into uncut stock is still named: {named:?}");
    for (at, mm, limit_mm) in named {
        assert_eq!(at, 1, "the finding names the hand-made plunge, not move {at}");
        assert!(mm > limit_mm, "the named depth {mm} passes the stepdown {limit_mm}");
        assert!((limit_mm - STEP).abs() < 1e-12, "the op's stepdown is the limit, not {limit_mm}");
        assert!(!Warning::PlungeTooDeep { at, mm, limit_mm }.blocks_post(), "a tool-load note does not hold the post");
    }
}

#[test]
fn a_plunge_across_a_rib_between_the_grid_centres_is_still_named() {
    // Setup1 cuts the pocket's first level, so the rib stands to Z 18.73
    // in it; Setup2 holds the rest pass alone (the reviewer's probe).
    let (world, (moves, warns)) = rest_on_stock(Some(slab_with_rib()), None, 15.0);
    // The fixture's premise: the stock grid misses the rib.
    let grid = camcraft_app::stock_sim::stock_grid(&world, Some("Setup1"), 3.0).expect("stock grid");
    let seen = (0..grid.nx * grid.ny).map(|k| grid.top_at(k)).filter(|z| z.is_finite()).fold(f64::NEG_INFINITY, f64::max);
    assert!(seen < 13.0, "the rib stands between the sample centres (cell {}, x0 {}): the grid reads Z {seen}", grid.cell, grid.x0);
    // A 6 mm tool plunging within 3 mm of the rib crosses it.
    let deep = deep_plunges(&moves);
    let across: Vec<usize> = deep
        .iter()
        .copied()
        .filter(|&i| (moves[i].to.x - (RIB_X + 0.05)).abs() < 3.0 && moves[i].to.y.abs() < 8.0 && moves[i].to.z < 20.0 - 2.0 * STEP)
        .collect();
    let ends: Vec<Point3> = deep.iter().map(|&i| moves[i].to).collect();
    assert!(!across.is_empty(), "the rest pass plunges across the rib: {ends:?}");
    // The first such plunge comes before any other cut of the rest pass
    // there; a later one comes down where the pass's own level has cut.
    let first = across[0];
    let named: Vec<(usize, f64, f64)> = plunge_findings(&warns);
    assert!(named.iter().any(|(at, _, _)| *at == first), "the plunge at move {first} to {:?} crosses the rib and stays named: {named:?}", moves[first].to);
}
