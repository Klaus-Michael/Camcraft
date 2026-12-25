//! #1449 (fourth slice): the planar Adaptive plan is seated on a hole the
//! caller has proved open to the last level - one straight plunge at the
//! hole centre on every level, no helix, the cut grown from the hole. A
//! hole that does not reach the last level, stands outside the
//! cutter-centre area, or meets a forced pass start leaves the plan and
//! its asked entry as they were, said by name, and is never plunged. A
//! tool that is not centre-cutting is seated the same way.
//!
//! Gate map (#1449): covers camcraft_motion::machining2d
//! (adaptive_predrilled, pocket, pocket_hsm, predrilled).

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{CornerRelief, PassStart, PocketParams, PocketStrategy, PreHole, pocket_entered, pocket_started};

/// Off the area's middle, so a plan seated here is not the plan's own pick.
const HOLE: Point2 = Point2 { x: 10.0, y: 9.0 };

/// A small pocket: the adaptive plan of a large one is slow in debug.
fn square() -> Region {
    let pts = vec![Point2::new(0.0, 0.0), Point2::new(30.0, 0.0), Point2::new(30.0, 22.0), Point2::new(0.0, 22.0)];
    match Loop::new(pts).and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

fn pp(predrilled: bool, center_cutting: bool) -> PocketParams {
    PocketParams {
        blend_radius: None,
        tool_diameter: 6.0,
        stepover: 2.5,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        top_z: 0.0,
        bottom_z: -8.0,
        stepdown: 4.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        retract_z: Some(15.0),
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        links: Links { approach: Approach { predrilled, center_cutting, ..Approach::DEFAULT }, ..Links::PLANAR },
    }
}

fn run(p: &PocketParams, holes: &[PreHole]) -> Toolpath {
    match pocket_entered(&square(), p, holes) {
        Ok(t) => t,
        Err(e) => panic!("adaptive: {e:?}"),
    }
}

/// Z of every straight axial plunge at `xy`.
fn plunges_at(t: &Toolpath, xy: Point2) -> Vec<f64> {
    t.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none())
        .filter(|m| m.from.x == xy.x && m.from.y == xy.y && m.to.x == xy.x && m.to.y == xy.y && m.to.z < m.from.z)
        .map(|m| m.to.z)
        .collect()
}

/// Every straight axial cutting descent, wherever it stands.
fn plunges(t: &Toolpath) -> usize {
    t.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none())
        .filter(|m| m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z)
        .count()
}

fn helix_moves(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.arc.is_some() && m.to.z < m.from.z - 1e-9).count()
}

fn noted(t: &Toolpath, s: &str) -> bool {
    t.notes.iter().any(|n| n.contains(s))
}

/// The asked plan of the centre-cutting tool: the same operation with
/// no hole handed over. Planned once for the file (a plan is slow in
/// debug); the flag alone changes nothing where no hole is in play.
fn asked() -> &'static Toolpath {
    static ASKED: std::sync::OnceLock<Toolpath> = std::sync::OnceLock::new();
    ASKED.get_or_init(|| run(&pp(true, true), &[]))
}

#[test]
fn a_hole_proved_to_the_last_level_seats_the_plan_and_is_plunged_on_every_level() {
    let t = run(&pp(true, true), &[PreHole { at: HOLE, floor: -8.5 }]);
    assert_eq!(plunges_at(&t, HOLE), vec![-4.0, -8.0], "one plunge per level down the hole: {:?}", t.notes);
    assert_eq!(plunges(&t), 2, "no plunge anywhere else: {:?}", t.notes);
    assert_eq!(helix_moves(&t), 0, "no helix where the hole serves: {:?}", t.notes);
    assert!(noted(&t, "down the pre-drilled hole at (10.000, 9.000)"), "{:?}", t.notes);
    assert!(!noted(&t, "pre-drilled entry not used"), "{:?}", t.notes);
    // The cut grows from the hole: the first sideways cutting move of
    // each level leaves the hole centre.
    for z in [-4.0, -8.0] {
        let first = t.moves.iter().find(|m| m.kind != MoveKind::Rapid && m.from.z == z && m.to.z == z);
        assert!(first.is_some_and(|m| m.from.x == HOLE.x && m.from.y == HOLE.y), "level {z}: {first:?}");
    }
    // The asked plan stands elsewhere, with its helix.
    let a = asked();
    assert!(helix_moves(a) > 0 && plunges_at(a, HOLE).is_empty());
}

#[test]
fn a_hole_short_of_the_last_level_leaves_the_asked_plan_and_says_the_numbers() {
    // Open only to Z -5: the Z -8 level would have no entry the plan
    // counted on, so no level is plunged - the pocket's per-level rule
    // does not carry to a plan with one entry spot.
    let p = pp(true, true);
    let t = run(&p, &[PreHole { at: HOLE, floor: -5.0 }]);
    assert_eq!(plunges(&t), 0, "{:?}", t.notes);
    assert!(helix_moves(&t) > 0);
    assert!(noted(&t, "open only to Z -5.000, above the last level at Z -8.000"), "{:?}", t.notes);
    assert!(noted(&t, "the asked entry stands"), "{:?}", t.notes);
    assert_eq!(t.moves, asked().moves, "the asked plan, move for move");
}

#[test]
fn a_hole_outside_the_cutter_area_is_never_plunged() {
    // 1 mm from the wall: the tool's centre cannot stand there.
    let p = pp(true, true);
    let at = Point2::new(1.0, 11.0);
    let t = run(&p, &[PreHole { at, floor: -9.0 }]);
    assert_eq!(plunges(&t), 0, "{:?}", t.notes);
    assert!(noted(&t, "no proved hole stands inside the area the tool centre can reach"), "{:?}", t.notes);
    assert_eq!(t.moves, asked().moves);
}

#[test]
fn a_tool_that_is_not_centre_cutting_is_seated_on_the_hole_too() {
    // #1449: the proof opens the tool's whole disc to the hole's floor, so
    // the plunge down it cuts nothing, centre or rim.
    let t = run(&pp(true, false), &[PreHole { at: HOLE, floor: -8.5 }]);
    assert_eq!(plunges_at(&t, HOLE), vec![-4.0, -8.0], "one plunge per level down the hole: {:?}", t.notes);
    assert_eq!(plunges(&t), 2, "no plunge anywhere else: {:?}", t.notes);
    assert_eq!(helix_moves(&t), 0, "{:?}", t.notes);
    assert!(!noted(&t, "not centre-cutting"), "{:?}", t.notes);
    assert!(!noted(&t, "pre-drilled entry not used"), "{:?}", t.notes);
}

#[test]
fn a_forced_pass_start_keeps_its_own_start() {
    let p = pp(true, true);
    let holes = [PreHole { at: HOLE, floor: -9.0 }];
    let go = |holes: &[PreHole]| match pocket_started(&square(), &p, holes, &CornerRelief::default(), PassStart::Inside) {
        Ok(t) => t,
        Err(e) => panic!("adaptive: {e:?}"),
    };
    let t = go(&holes);
    assert!(plunges_at(&t, HOLE).is_empty(), "{:?}", t.notes);
    assert!(noted(&t, "Pass starts at Inside keeps its own start"), "{:?}", t.notes);
    assert_eq!(t.moves, go(&[]).moves);
}

#[test]
fn with_the_flag_off_or_a_hole_that_is_not_finite_nothing_changes() {
    let good = PreHole { at: HOLE, floor: -9.0 };
    let bad = PreHole { at: Point2::new(f64::NAN, 9.0), floor: -9.0 };
    for (on, hole) in [(false, good), (true, bad)] {
        let t = run(&pp(on, true), &[hole]);
        assert_eq!(t.moves, asked().moves, "flag {on}");
        assert_eq!(t.notes, asked().notes, "flag {on}: no word of a hole that was never in play");
    }
}

#[test]
fn of_two_proved_holes_the_roomier_one_seats_the_plan() {
    let near_wall = PreHole { at: Point2::new(5.0, 11.0), floor: -9.0 };
    let roomy = PreHole { at: Point2::new(17.0, 10.0), floor: -9.0 };
    let t = run(&pp(true, true), &[near_wall, roomy]);
    assert_eq!(plunges_at(&t, roomy.at), vec![-4.0, -8.0], "{:?}", t.notes);
    assert!(plunges_at(&t, near_wall.at).is_empty());
}
