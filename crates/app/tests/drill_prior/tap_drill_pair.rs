//! A tap drill paired with its thread (#6125, option A of the maintainer's
//! decision): CAD models a tapped hole at the thread's minor diameter, and
//! the tap drill (Ø6.8 for M8 x 1.25, minor Ø6.647) is wider than that
//! wall. When a Tap or Thread operation of the setup threads the same
//! axis, the drill may cut the wall inside the thread's minor-diameter
//! band (ISO 965-1 6H, M8 x 1.25: Ø6.647 to Ø6.912): no gouge and no rapid
//! in the part. Without the pair, with a drill larger than the band
//! (named on its path), or with the drill off the thread's axis, the full
//! verdict stands; the drill's cache stamp follows the pair.
//!
//! Provenance: ISO 724 thread sizes (M8 x 1.25: minor Ø6.647, major Ø8),
//! ISO 965-1 TD1; public handbook tap-drill sizes; our own fixtures.
//!
//! It reads the drill ahead of a thread, so it joins this suite.

use flecs_ecs::prelude::World;

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{AddTool, CreateOperation, DeleteOperation, EditOperationParams, GenerateOperation, History};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geo2d::Point2;
use camcraft_app::model;
use camcraft_app::operation::tap_pair::{TapPair, pair_of};
use camcraft_app::operation::{self, OpParams, OpStatus, SrcRef};
use camcraft_app::tools::{Tool, ToolKind};

use crate::thread_support::*;

/// The blocking warnings of the generated op `name`.
fn blocking_of(world: &World, name: &str) -> Vec<String> {
    let e = model::find_by_name(world, name).expect("op");
    let cache = model::toolpath_of(world, &e).expect("cached path");
    cache.warnings.iter().filter(|w| w.blocks_post()).map(ToString::to_string).collect()
}

fn status(world: &World, name: &str) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, name).expect("op"))
}

fn regenerate(world: &World, history: &mut History, name: &str) {
    history.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// A disc with the M8 hole at its minor wall, the thread mill mounted,
/// and "Drill1": a drill of `diameter` at `xy`, its point to
/// `DRILL_FLOOR`, generated (no thread op yet).
fn drilled(diameter: f64, xy: Point2) -> (World, History) {
    let (world, mut history) = bare_world(R_M8, &[(MULTI, catalog_tool(MULTI))]);
    history.execute(&world, AddTool::new(&world, DRILL, tap_drill(diameter)).expect("drill"));
    let mut params = drill(diameter * 0.5, DRILL_FLOOR);
    if let OpParams::Drill { holes, .. } = &mut params {
        holes[0].xy = xy;
    }
    let op = CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Entity("disc".into()), params).expect("create drill");
    history.execute(&world, op);
    regenerate(&world, &mut history, "Drill1");
    (world, history)
}

fn gouges(warns: &[String]) -> bool {
    warns.iter().any(|w| w.contains("cuts past the finish surface"))
}

/// The M8 x 1.25 thread "Thread1" at the origin, created (not generated).
fn add_thread(world: &World, history: &mut History) {
    let op = CreateOperation::new(world, "Thread1", MULTI, SrcRef::Entity("disc".into()), thread(R_M8, None, ThreadHand::Right, true));
    history.execute(world, op.expect("create thread"));
}

#[test]
fn a_tap_drill_paired_with_its_thread_mill_cuts_no_gouge_and_unpairs_on_delete() {
    // Unpaired: the Ø6.8 drill in the Ø6.647 wall is a gouge and a rapid
    // in the part - the full verdict (the #6125 report: 12 + 12 findings).
    let (world, mut history) = drilled(6.8, Point2::new(0.0, 0.0));
    let before = blocking_of(&world, "Drill1");
    assert!(gouges(&before) && before.iter().any(|w| w.contains("rapid")), "unpaired: {before:?}");
    // The thread op on the same axis pairs the drill: its stamp moves.
    add_thread(&world, &mut history);
    assert_eq!(status(&world, "Drill1"), OpStatus::Stale, "the pair is an input of the drill's stamp");
    regenerate(&world, &mut history, "Drill1");
    assert_eq!(blocking_of(&world, "Drill1"), Vec::<String>::new(), "a paired tap drill in the minor band");
    regenerate(&world, &mut history, "Thread1");
    // The whole program: both verdicts, the post gate and the sim.
    assert_clean(&world);
    // The pair removed: the drill reads Stale, and the gouge is back.
    history.execute(&world, DeleteOperation::new(&world, "Thread1").expect("delete"));
    assert_eq!(status(&world, "Drill1"), OpStatus::Stale, "removing the pair moves the drill's stamp");
    regenerate(&world, &mut history, "Drill1");
    assert!(gouges(&blocking_of(&world, "Drill1")), "unpaired again: the full verdict");
}

#[test]
fn a_tap_drill_paired_with_a_tap_cuts_no_gouge() {
    let (world, mut history) = drilled(6.8, Point2::new(0.0, 0.0));
    let tap = Tool { kind: ToolKind::Tap, diameter: 8.0, shank_d: 6.0, pitch: 1.25, flute_len: 20.0, ..catalog_tool("DR-0600") };
    history.execute(&world, AddTool::new(&world, "TAP-M8", tap).expect("tap"));
    let mut params = drill(R_M8, FLOOR);
    if let OpParams::Drill { cycle, .. } = &mut params {
        *cycle = CycleChoice::Tap;
    }
    let op = CreateOperation::new(&world, "Tap1", "TAP-M8", SrcRef::Entity("disc".into()), params);
    history.execute(&world, op.expect("create tap"));
    regenerate(&world, &mut history, "Drill1");
    assert_eq!(blocking_of(&world, "Drill1"), Vec::<String>::new(), "paired with the M8 tap");
}

/// The sentences on the generated op `name`'s path.
fn notes_of(world: &World, name: &str) -> Vec<String> {
    let e = model::find_by_name(world, name).expect("op");
    model::toolpath_of(world, &e).expect("cached path").path.notes
}

#[test]
fn a_drill_larger_than_the_tap_drill_band_stays_a_gouge_by_name() {
    // Ø6.95 just over the 6H band's Ø6.912, and a major-size Ø8: no thread
    // would be left. The full verdict stands and the path names why.
    for d in [6.95, 8.0] {
        let (world, mut history) = drilled(d, Point2::new(0.0, 0.0));
        add_thread(&world, &mut history);
        regenerate(&world, &mut history, "Drill1");
        assert!(gouges(&blocking_of(&world, "Drill1")), "a Ø{d} drill is a gouge");
        let notes = notes_of(&world, "Drill1");
        let named = format!("the {d:.3} mm drill at (0.000, 0.000) is larger than the tap drill band of M8 x 1.25");
        assert!(notes.iter().any(|n| n.contains(&named) && n.contains("Ø6.647 to Ø6.912, ISO 965-1 6H")), "named: {notes:?}");
    }
}

#[test]
fn a_drill_off_the_threads_axis_stays_a_gouge() {
    // 0.3 mm off the thread's axis: judged at its full Ø6.8 it reaches
    // 3.7 mm from the hole's axis, past the Ø6.647 wall. (Paired by
    // mistake it would read at Ø5.45 and pass - the test tells the two
    // apart.)
    let (world, mut history) = drilled(6.8, Point2::new(0.3, 0.0));
    add_thread(&world, &mut history);
    regenerate(&world, &mut history, "Drill1");
    assert!(gouges(&blocking_of(&world, "Drill1")), "an off-axis drill is a gouge");
}

/// The pair Drill1's own params make in its world, as its stamp reads it.
fn pair(world: &World) -> Option<TapPair> {
    let op = model::find_by_name(world, "Drill1").and_then(|e| model::operation_of(world, &e)).expect("Drill1");
    pair_of(world, "Drill1", DRILL, &op.params, op.setup.as_deref())
}

/// A Tap-kind tool `name` of `diameter` and `pitch` and a tapping op
/// "Tap1" in `cycle` at the origin (created, not generated).
fn add_tap(world: &World, history: &mut History, diameter: f64, pitch: f64, cycle: CycleChoice) {
    let tap = Tool { kind: ToolKind::Tap, diameter, shank_d: diameter.min(6.0), pitch, flute_len: 20.0, ..catalog_tool("DR-0600") };
    history.execute(world, AddTool::new(world, "TAP", tap).expect("tap"));
    let mut params = drill(R_M8, FLOOR);
    if let OpParams::Drill { cycle: c, .. } = &mut params {
        *c = cycle;
    }
    history.execute(world, CreateOperation::new(world, "Tap1", "TAP", SrcRef::Entity("disc".into()), params).expect("create tap"));
}

#[test]
fn a_suppressed_thread_pairs_nothing() {
    // Suppressed, the thread is not posted: the Ø6.8 drill would cut past
    // the Ø6.647 wall with no thread after it. Suppression moves the
    // drill's stamp, and the regenerated drill is a gouge again.
    let (world, mut history) = drilled(6.8, Point2::new(0.0, 0.0));
    add_thread(&world, &mut history);
    regenerate(&world, &mut history, "Drill1");
    assert_eq!(blocking_of(&world, "Drill1"), Vec::<String>::new(), "paired");
    history.execute(&world, EditOperationParams::with_suppressed(&world, "Thread1", true).expect("suppress"));
    assert_eq!(status(&world, "Drill1"), OpStatus::Stale, "suppressing the pair moves the drill's stamp");
    regenerate(&world, &mut history, "Drill1");
    assert!(gouges(&blocking_of(&world, "Drill1")), "no posted thread: the full verdict");
}

#[test]
fn a_drill_under_the_threads_minor_is_not_paired_and_keeps_its_stamp() {
    // Ø6.6 under the M8's Ø6.647 minor needs no grant and gets none, so
    // the thread op beside it does not move the drill's stamp.
    let (world, mut history) = drilled(6.6, Point2::new(0.0, 0.0));
    add_thread(&world, &mut history);
    assert_eq!(pair(&world), None);
    assert_eq!(status(&world, "Drill1"), OpStatus::Ok);
}

#[test]
fn one_unthreaded_hole_keeps_the_whole_op_at_its_full_verdict() {
    let (world, mut history) = drilled(6.8, Point2::new(0.0, 0.0));
    add_thread(&world, &mut history);
    assert!(matches!(pair(&world), Some(TapPair::Band { .. })), "one threaded hole: paired");
    let op = model::find_by_name(&world, "Drill1").and_then(|e| model::operation_of(&world, &e)).expect("Drill1");
    let mut two = op.params;
    if let OpParams::Drill { holes, .. } = &mut two {
        let mut other = holes[0];
        other.xy = Point2::new(10.0, 0.0);
        holes.push(other);
    }
    assert_eq!(pair_of(&world, "Drill1", DRILL, &two, None), None, "a hole with no thread: no pair for any hole");
}

#[test]
fn a_thread_of_another_size_on_the_axis_pairs_nothing_or_names_the_drill() {
    // M12 x 1.75 (minor Ø10.106): the Ø6.8 drill is under it - no pair.
    let (world, mut history) = drilled(6.8, Point2::new(0.0, 0.0));
    add_tap(&world, &mut history, 12.0, 1.75, CycleChoice::Tap);
    assert_eq!(pair(&world), None);
    // M6 x 1 (band Ø4.917 to Ø5.153): the Ø6.8 drill is over it - named.
    let (world, mut history) = drilled(6.8, Point2::new(0.0, 0.0));
    add_tap(&world, &mut history, 6.0, 1.0, CycleChoice::Tap);
    assert!(matches!(pair(&world), Some(TapPair::Over(ref s)) if s.contains("tap drill band of M6 x 1")), "{:?}", pair(&world));
}

#[test]
fn a_pitch_under_the_iso_table_is_named_never_granted() {
    // 0.15 mm pitch: under ISO 965-1's finest row, so no band is known.
    let (world, mut history) = drilled(7.9, Point2::new(0.0, 0.0));
    add_tap(&world, &mut history, 8.0, 0.15, CycleChoice::Tap);
    assert!(matches!(pair(&world), Some(TapPair::Over(ref s)) if s.contains("none in ISO 965-1 for this pitch")), "{:?}", pair(&world));
}

#[test]
fn the_auto_and_floating_tap_cycles_pair_too() {
    // #3482: and the chip-break tap. It is a tap of the same thread.
    for cycle in [CycleChoice::Auto, CycleChoice::FloatingTap, CycleChoice::ChipBreakTap] {
        let (world, mut history) = drilled(6.8, Point2::new(0.0, 0.0));
        add_tap(&world, &mut history, 8.0, 1.25, cycle);
        assert!(matches!(pair(&world), Some(TapPair::Band { .. })), "{cycle:?}: {:?}", pair(&world));
    }
}

#[test]
fn a_re_pitched_thread_moves_the_drills_stamp() {
    let (world, mut history) = drilled(6.8, Point2::new(0.0, 0.0));
    history.execute(&world, AddTool::new(&world, SINGLE, catalog_tool(SINGLE)).expect("single-form mill"));
    let op = CreateOperation::new(&world, "Thread1", SINGLE, SrcRef::Entity("disc".into()), thread(R_M8, Some(1.25), ThreadHand::Right, true));
    history.execute(&world, op.expect("create thread"));
    regenerate(&world, &mut history, "Drill1");
    assert_eq!(status(&world, "Drill1"), OpStatus::Ok);
    let edit = EditOperationParams::new(&world, "Thread1", thread(R_M8, Some(1.0), ThreadHand::Right, true));
    history.execute(&world, edit.expect("re-pitch"));
    assert_eq!(status(&world, "Drill1"), OpStatus::Stale, "the band follows the pitch: TD1 0.265 -> 0.236");
}

#[test]
fn a_thread_in_another_setup_pairs_nothing() {
    let (world, mut history) = drilled(6.8, Point2::new(0.0, 0.0));
    add_thread(&world, &mut history);
    let op = model::find_by_name(&world, "Drill1").and_then(|e| model::operation_of(&world, &e)).expect("Drill1");
    assert_eq!(pair_of(&world, "Drill1", DRILL, &op.params, Some("Another setup")), None);
}

#[test]
fn the_hole_work_example_keeps_its_stamps() {
    // Its "Tap drill" (Ø6.6) is under the M8 "Thread"'s minor: no pair,
    // so the committed stamp still reads fresh.
    let world = camcraft_app::world::new_world();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/catalog/2d/hole-work/hole-work.camproj");
    camcraft_app::project::load_noted(&world, &path).expect("hole-work loads");
    assert_eq!(status(&world, "Tap drill"), OpStatus::Ok);
}
