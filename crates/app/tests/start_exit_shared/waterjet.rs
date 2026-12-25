//! #3983: the Waterjet Profile takes a start pick and an exit pick, by
//! the plasma's rules (#3334). The lead-in of the picked contour lands on
//! the projection of the start pick on the profile, so the pierce stands
//! in the scrap beside it. The cut runs all the way round, then on to the
//! projection of the exit pick, and the lead-out and the jet off are
//! there. A pick that a law cannot hold is refused by name, never moved;
//! a pick does not move or remove a tab. The picks ride
//! `EditOperationParams` (undo, redo). A waterjet cut without a pick is
//! byte-identical (`waterjet_holed_plate_no_pick.cl`, recorded before the
//! change, and `golden_cl::waterjet_tabbed_plate_with_holes_matches_golden`).
//!
//! Gate map (#3983): covers app::operation (waterjet_op, pick_kinds,
//! types::waterjet, types::sane), app::commands (EditOperationParams,
//! GenerateOperation), camcraft_motion::waterjet (emit, seat, plan),
//! camcraft_motion::sheet (picks).
//! Provenance: our own tests over our own fixtures; the waterjet rules
//! they pin are cited in `crates/motion/src/waterjet/mod.rs`.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine;
use camcraft_app::model;
use camcraft_app::operation::{Height, JetLead, JetSide, JetTabsOp, OpParams, OpType, PickCapability, SrcRef, WaterjetOp};
use camcraft_app::path_picks::{PathPick, PathPicks, PickRole};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::waterjet_tools::waterjet_tool;
use camcraft_app::world::new_world;

use crate::common::{gen_to_cltext, write_golden};

const NOZZLE: &str = "Nozzle";
/// Half the 0.8 mm kerf: the jet centre stands this far off the part.
const R: f64 = 0.4;
/// The sheet top, where the jet cuts.
const TOP: f64 = 5.0;

const WATERJET: &str = r#"{"general":{"model":"Waterjet test","kind":"waterjet"},"kinematics":{"default":{"parts":[{"name":"X","type":"linear","travel":{"min":-100,"max":360}},{"name":"Y","type":"linear","travel":{"min":-150,"max":150}},{"name":"Z","type":"linear","travel":{"min":-20,"max":60}},{"name":"nozzle","type":"head"}]}},"controller":{"synced_configuration":{"parts":{"X":{"coordinate":0,"max_normal_speed":1000},"Y":{"coordinate":1,"max_normal_speed":700},"Z":{"coordinate":2,"max_normal_speed":500}}}}}"#;

/// A 40 x 40 x 5 mm plate with a 10 x 10 mm through hole, centred on the
/// origin.
fn holed_plate() -> Mesh {
    let ring = |h: f64, z: f64| [Point3::new(-h, -h, z), Point3::new(h, -h, z), Point3::new(h, h, z), Point3::new(-h, h, z)];
    let quad = |a, b, c, d| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let mut facets = Vec::new();
    for (z, up) in [(TOP, true), (0.0, false)] {
        let (outer, inner) = (ring(20.0, z), ring(5.0, z));
        for i in 0..4 {
            let j = (i + 1) % 4;
            facets.extend(if up { quad(outer[i], outer[j], inner[j], inner[i]) } else { quad(outer[i], inner[i], inner[j], outer[j]) });
        }
    }
    for (radius, outward) in [(20.0, true), (5.0, false)] {
        let (lo, hi) = (ring(radius, 0.0), ring(radius, TOP));
        for i in 0..4 {
            let j = (i + 1) % 4;
            facets.extend(if outward { quad(lo[i], lo[j], hi[j], hi[i]) } else { quad(lo[i], hi[i], hi[j], lo[j]) });
        }
    }
    Mesh::from_facets(facets)
}

fn picks(start: Option<(f64, f64)>, exit: Option<(f64, f64)>) -> PathPicks {
    let one = |p: Option<(f64, f64)>| p.map(|(x, y)| PathPick::xy(Point2::new(x, y))).into_iter().collect();
    PathPicks { start: one(start), exit: one(exit), tabs: Vec::new() }
}

fn jet_op(picks: PathPicks) -> WaterjetOp {
    WaterjetOp {
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(0.0),
        kerf: None,
        control_comp: false,
        reversed: false,
        lead: JetLead::Arc,
        lead_in: 3.0,
        lead_out: 2.0,
        open_side: JetSide::Center,
        tabs: None,
        feed: 250.0,
        pierce_time: 1.5,
        abrasive_delay: 0.5,
        use_recipe: false,
        linearize: None,
        picks,
        finish: Default::default(),
        leads: Default::default(),
        rules: Default::default(),
    }
}

/// A waterjet document: the waterjet mounted, the 0.8 mm nozzle, the
/// holed plate on a 60 x 60 sheet.
fn jet_doc() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let m = machine::parse_mch(WATERJET).expect("valid waterjet");
    h.execute(&world, LoadMachine::new(&world, "wj.mch".into(), Some(m)).expect("mounts"));
    h.execute(&world, AddTool::new(&world, NOZZLE, waterjet_tool(0.8)).expect("nozzle"));
    h.execute(&world, ImportModel::from_mesh("plate", holed_plate()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: TOP }, Location::default()).expect("stock"));
    (world, h)
}

fn create(world: &World, h: &mut History, op: WaterjetOp) -> Result<(), String> {
    let cmd = CreateOperation::new(world, "Jet1", NOZZLE, SrcRef::Entity("plate".into()), OpParams::WaterjetProfile(op));
    h.execute(world, cmd.map_err(|e| format!("{e:?}"))?);
    Ok(())
}

fn generate(world: &World, h: &mut History) -> Result<Toolpath, String> {
    let cmd = GenerateOperation::new(world, "Jet1").map_err(|e| format!("{e:?}"))?;
    h.execute(world, cmd);
    Ok(path(world))
}

fn path(world: &World) -> Toolpath {
    let e = model::find_by_name(world, "Jet1").expect("op");
    model::toolpath_of(world, &e).expect("generated").path
}

/// The path of the holed plate cut with `op`, or the refusal.
fn cut(op: WaterjetOp) -> Result<Toolpath, String> {
    let (world, mut h) = jet_doc();
    create(&world, &mut h, op)?;
    generate(&world, &mut h)
}

fn near(p: Point3, x: f64, y: f64) -> bool {
    (p.x - x).abs() < 1e-6 && (p.y - y).abs() < 1e-6
}

/// The lit runs (first, last move) of each pierce, in cut order: from the
/// move after the descent to the cut plane to the last move on it.
fn strikes(t: &Toolpath) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut on: Option<usize> = None;
    for (i, m) in t.moves.iter().enumerate() {
        let lit = m.kind != MoveKind::Rapid;
        match (on, lit) {
            (None, true) => on = Some(i),
            (Some(a), false) => {
                out.push((a, i - 1));
                on = None;
            }
            _ => {}
        }
    }
    if let Some(a) = on {
        out.push((a, t.moves.len() - 1));
    }
    out
}

#[test]
fn the_waterjet_profile_takes_a_start_pick_and_an_exit_pick() {
    let cap = OpType::WaterjetProfile.info().pick();
    assert_eq!(cap, PickCapability::Ring, "a point on a closed contour");
    assert!(cap.takes(PickRole::Start) && cap.takes(PickRole::Exit));
}

/// The cut with no pick: recorded before #3983 and byte-identical after.
#[test]
fn the_waterjet_cut_without_a_pick_is_unchanged() {
    let auto = cut(jet_op(PathPicks::default())).expect("no pick");
    write_golden("waterjet_holed_plate_no_pick.cl", &gen_to_cltext(&auto));
}

/// The hole is cut first; the outline is cut clockwise, so the jet runs
/// down the right edge (x = 20, the jet centre at x = 20.4).
#[test]
fn the_pierce_is_at_the_start_pick_and_the_jet_goes_off_at_the_exit_pick() {
    let auto = cut(jet_op(PathPicks::default())).expect("no pick");
    let both = cut(jet_op(picks(Some((20.0, -8.0)), Some((20.0, -14.0))))).expect("both picks");
    let (s_auto, s_both) = (strikes(&auto), strikes(&both));
    assert_eq!((s_auto.len(), s_both.len()), (2, 2), "the hole and the outline, one pierce each");
    let (on, off) = s_both[1];
    // The lead-in lands on the projection of the start pick, and the
    // pierce (where the lead-in starts) stands in the scrap beside it.
    let landing = both.moves[on..=off].iter().position(|m| near(m.to, 20.0 + R, -8.0)).expect("the cut reaches the start pick");
    let pierce = both.moves[on].from;
    assert!(pierce.x > 20.0 + R + 0.5, "the pierce is in the scrap outside the outline: {pierce:?}");
    assert!(near(both.moves[on - 1].to, pierce.x, pierce.y) && both.moves[on - 1].to.z == TOP, "the jet descends on the pierce");
    assert!(both.moves[on..on + landing].iter().all(|m| m.to.x > 20.0 + R - 1e-9), "the lead-in stays in the scrap");
    // The cut passes the start two times: after the lead-in and after the full lap.
    let laps = both.moves[on..=off].iter().filter(|m| near(m.to, 20.0 + R, -8.0)).count();
    assert_eq!(laps, 2, "the outline is cut all the way round before the cut runs on");
    // The lead-out leaves from the projection of the exit pick, and the jet goes off at its end, in the scrap.
    let out = both.moves[on..=off].iter().rposition(|m| near(m.to, 20.0 + R, -14.0)).expect("the cut reaches the exit pick") + on;
    assert!(out < off, "a lead-out follows the exit");
    assert!(both.moves[out + 1..=off].iter().all(|m| m.to.x > 20.0 + R - 1e-9), "the lead-out stays in the scrap");
    assert!(both.moves[off].to.x > 20.0 + R + 0.5, "the jet goes off in the scrap: {:?}", both.moves[off].to);
    assert!(both.notes.iter().any(|n| n.contains("start point (20.000, -8.000)")), "{:?}", both.notes);
    assert!(both.notes.iter().any(|n| n.contains("exit point (20.000, -14.000)") && n.contains("jet off")), "{:?}", both.notes);
    // The automatic seam is elsewhere, and the hole (no pick is near it) is not changed.
    let (a_on, a_off) = s_auto[1];
    assert!(!near(auto.moves[a_on].to, 20.0 + R, -8.0) && !near(auto.moves[a_on + 1].to, 20.0 + R, -8.0), "the pick moved the seam");
    let hole = |t: &Toolpath, (on, off): (usize, usize)| t.moves[on - 1..=off].iter().map(|m| (m.from, m.to, m.feed)).collect::<Vec<_>>();
    assert_eq!(hole(&auto, s_auto[0]), hole(&both, s_both[0]), "the hole keeps its automatic cut");
    assert!(a_off - a_on < off - on, "the picked exit adds the run past the start");
    write_golden("waterjet_start_exit_picks.cl", &gen_to_cltext(&both));
}

/// The 10 x 10 hole is cut counter-clockwise with arc leads. A pick at
/// its corner leaves the lead no room in the slug.
#[test]
fn a_pick_whose_pierce_falls_on_the_part_is_refused_by_name() {
    // A start pick in the middle of the hole's right wall is held.
    let mid = cut(jet_op(picks(Some((5.0, 0.0)), None))).expect("a pick with room");
    let (on, off) = strikes(&mid)[0];
    assert!(mid.moves[on..=off].iter().any(|m| near(m.to, 5.0 - R, 0.0)), "the cut reaches the start pick");
    let pierce = mid.moves[on].from;
    assert!(pierce.x.abs() < 5.0 - R && pierce.y.abs() < 5.0 - R, "the pierce is in the slug: {pierce:?}");
    // A start pick at the hole's corner: the lead-in would start in the part.
    let why = cut(jet_op(picks(Some((5.0, 4.9)), None))).expect_err("refused");
    assert!(why.contains("waterjet profile") && why.contains("start point (5.000, 4.900)"), "{why}");
    assert!(why.contains("the pierce would fall on the part"), "{why}");
    // An exit pick there: the lead-out would end in the part.
    let why = cut(jet_op(picks(None, Some((5.0, 4.9))))).expect_err("refused");
    assert!(why.contains("exit point (5.000, 4.900)"), "{why}");
    assert!(why.contains("lead-out") && why.contains("the jet would go off over the part"), "{why}");
}

#[test]
fn a_pick_that_is_far_from_each_profile_is_refused_by_name() {
    for (p, what) in [(picks(Some((60.0, 0.0)), None), "start point"), (picks(None, Some((60.0, 0.0))), "exit point")] {
        let why = cut(jet_op(p)).expect_err("refused");
        assert!(why.contains(&format!("{what} (60.000, 0.000)")), "{why}");
        assert!(why.contains("from the nearest closed profile"), "{why}");
    }
}

/// A pick does not move or remove a tab: on a contour that tabs hold it
/// is refused by name, and the tabbed cut without it keeps its gaps.
#[test]
fn a_pick_on_a_tabbed_contour_is_refused_and_the_tabs_stand() {
    let tabbed = |p: PathPicks| WaterjetOp {
        tabs: Some(JetTabsOp { count: 1, width: 2.0, at: vec![[20.0, 0.0]], ..Default::default() }),
        ..jet_op(p)
    };
    let plain = cut(tabbed(PathPicks::default())).expect("the tabbed cut");
    assert_eq!(strikes(&plain).len(), 2, "the hole, and the outline as one stretch beside its tab");
    for (p, what) in [(picks(Some((20.0, -8.0)), None), "start point (20.000, -8.000)"), (picks(None, Some((20.0, -8.0))), "exit point (20.000, -8.000)")] {
        let why = cut(tabbed(p)).expect_err("refused");
        assert!(why.contains(what) && why.contains("is held by tabs"), "{why}");
    }
    // The hole has no tab: a pick on it is held, and the outline keeps its tab gap.
    let hole = cut(tabbed(picks(Some((5.0, 0.0)), None))).expect("a pick on the untabbed hole");
    let (s_plain, s_hole) = (strikes(&plain), strikes(&hole));
    let outline = |t: &Toolpath, (on, off): (usize, usize)| t.moves[on - 1..=off].iter().map(|m| (m.from, m.to)).collect::<Vec<_>>();
    assert_eq!(outline(&plain, s_plain[1]), outline(&hole, s_hole[1]), "the tabbed outline is not changed");
}

#[test]
fn an_exit_pick_inside_the_overcut_is_refused_by_name() {
    let overcut = |p: PathPicks| {
        let mut op = jet_op(p);
        op.finish.overcut = 3.0;
        op
    };
    let why = cut(overcut(picks(Some((20.0, -8.0)), Some((20.0, -9.0))))).expect_err("refused");
    assert!(why.contains("exit point (20.000, -9.000)") && why.contains("inside its 3.000 mm overcut"), "{why}");
    // Past the overcut the exit is held.
    let held = cut(overcut(picks(Some((20.0, -8.0)), Some((20.0, -14.0))))).expect("an exit past the overcut");
    assert!(held.notes.iter().any(|n| n.contains("exit point (20.000, -14.000)")), "{:?}", held.notes);
}

#[test]
fn an_exit_pick_under_control_compensation_is_refused_at_the_door() {
    let (world, mut h) = jet_doc();
    let op = WaterjetOp { control_comp: true, ..jet_op(picks(None, Some((20.0, -14.0)))) };
    let why = create(&world, &mut h, op).expect_err("refused at the door");
    assert!(why.contains("Waterjet Profile") && why.contains("exit point") && why.contains("G41/G42"), "{why}");
    // The start pick is held under control compensation: the span chains onto the cut.
    let op = WaterjetOp { control_comp: true, ..jet_op(picks(Some((20.0, -8.0)), None)) };
    let t = cut(op).expect("a start pick under G41/G42");
    let (on, _) = strikes(&t)[1];
    assert!(t.moves[on..].iter().any(|m| near(m.to, 20.0 + R, -8.0)), "the cut reaches the start pick");
    assert!(t.comps.iter().any(|c| c.first == on && c.is_sane(&t.moves)), "the G41/G42 span starts at the picked lead-in");
}

#[test]
fn undo_and_redo_restore_the_picks_and_the_path() {
    let (world, mut h) = jet_doc();
    let p0 = jet_op(PathPicks::default());
    let p1 = jet_op(picks(Some((20.0, -8.0)), Some((20.0, -14.0))));
    create(&world, &mut h, p0.clone()).expect("the operation is taken");
    let auto = generate(&world, &mut h).expect("no pick");
    h.execute(&world, EditOperationParams::new(&world, "Jet1", OpParams::WaterjetProfile(p1.clone())).expect("the picks are taken"));
    let picked = generate(&world, &mut h).expect("both picks");
    assert_ne!(auto.moves, picked.moves, "the picks change the path");
    let params = |w: &World| model::find_by_name(w, "Jet1").and_then(|e| model::operation_of(w, &e)).map(|o| o.params);
    // Undo the generation and the edit: the automatic path and no pick.
    assert!(h.undo(&world) && h.undo(&world));
    assert_eq!(params(&world), Some(OpParams::WaterjetProfile(p0)));
    assert_eq!(path(&world).moves, auto.moves, "undo restores the previous path");
    // Redo the two: the picks and the picked path.
    assert!(h.redo(&world) && h.redo(&world));
    assert_eq!(params(&world), Some(OpParams::WaterjetProfile(p1)));
    assert_eq!(path(&world).moves, picked.moves, "redo restores the picked path");
}
