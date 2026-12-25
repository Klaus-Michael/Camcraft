//! A tap's cycle (#7453): a tap cuts only a thread form, in step with the
//! spindle, so a Drill operation that gives a tap a cycle that is not a
//! tapping cycle (Bore, Ream, Drill, Peck, ...) is refused at generate by
//! the tool and the cycle - it never posts a G86 feed of a tap, and with no
//! path cached it gives no later drill credit for an opening it never cut.
//! A tap in Tap, Floating tap or Auto still taps a drilled hole.
//!
//! Provenance: public handbook tapping (a tap feeds one pitch for each
//! spindle turn in a tapping cycle; a boring cycle has no thread sync);
//! our own fixtures (the #5180 disc, M8 x 1.25).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::posting;
use camcraft_app::tools::Tool;

use crate::thread_support::*;

const TAP: &str = "TAP-M8";

fn tap_world() -> (World, History) {
    let tap = Tool { diameter: 8.0, shank_d: 8.0, pitch: 1.25, flute_len: 25.0, ..catalog_tool("TAP-M6") };
    bare_world(R_M8, &[(TAP, tap)])
}

/// Make the operation `name` with `tool` and `params` on the disc and
/// generate it: the refusal's words, or empty when it generated.
fn make(world: &World, history: &mut History, name: &str, tool: &str, params: OpParams) -> String {
    let op = CreateOperation::new(world, name, tool, SrcRef::Entity("disc".into()), params);
    history.execute(world, op.expect("a valid operation to make"));
    regen_paired(world, history, "Drill1");
    match GenerateOperation::new(world, name) {
        Ok(cmd) => {
            history.execute(world, cmd);
            String::new()
        }
        Err(e) => e.to_string(),
    }
}

fn with_cycle(mut p: OpParams, cycle: CycleChoice) -> OpParams {
    if let OpParams::Drill { cycle: c, .. } = &mut p {
        *c = cycle;
    }
    p
}

fn status(world: &World, name: &str) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, name).expect("op"))
}

#[test]
fn a_tap_in_a_cycle_that_does_not_tap_is_refused_by_the_tool_and_the_cycle() {
    let cycles = [
        (CycleChoice::Bore, "Bore"),
        (CycleChoice::BackBore, "BackBore"),
        (CycleChoice::Ream, "Ream"),
        (CycleChoice::Drill, "Drill"),
        (CycleChoice::Peck, "Peck"),
        (CycleChoice::Deep, "Deep"),
    ];
    for (cycle, word) in cycles {
        // The hole is drilled ahead, open to the tap: only the cycle is wrong.
        let (world, mut history) = tap_world();
        drill_ahead(&world, &mut history, tap_drill_for(R_M8), DRILL_FLOOR);
        let msg = make(&world, &mut history, "Tap1", TAP, with_cycle(drill(4.0, FLOOR), cycle));
        assert!(msg.contains("Tap1") && msg.contains("a tap only taps"), "{cycle:?}: {msg}");
        assert!(msg.contains(&format!("not a {word} cycle")), "{cycle:?}: the cycle is named: {msg}");
        assert_eq!(status(&world, "Tap1"), OpStatus::Never, "{cycle:?}: no path is cached for a refused tap");
        assert!(!posting::verification_gate(&world).is_empty(), "{cycle:?}: nothing posts");
    }
}

#[test]
fn a_tap_in_a_tapping_cycle_still_taps_a_drilled_hole() {
    for cycle in [CycleChoice::Tap, CycleChoice::FloatingTap, CycleChoice::Auto] {
        let (world, mut history) = tap_world();
        drill_ahead(&world, &mut history, tap_drill_for(R_M8), DRILL_FLOOR);
        assert_eq!(make(&world, &mut history, "Tap1", TAP, with_cycle(drill(4.0, FLOOR), cycle)), "", "{cycle:?}");
        assert_eq!(status(&world, "Tap1"), OpStatus::Ok, "{cycle:?}");
        assert_eq!(posting::verification_gate(&world), Vec::<String>::new(), "{cycle:?}: the post gate");
    }
}

/// The issue's second row: a small drill after the tap, its R plane 5 mm
/// inside the uncut stock. A refused tap cut nothing, so the drill gets no
/// opening from it and is refused as with nothing ahead.
#[test]
fn a_drill_after_a_refused_tap_gets_no_opening_from_it() {
    let (world, mut history) = tap_world();
    let msg = make(&world, &mut history, "Tap1", TAP, with_cycle(drill(5.0, FLOOR), CycleChoice::Bore));
    assert!(msg.contains("a tap only taps"), "{msg}");
    history.execute(&world, AddTool::new(&world, "D1", tap_drill(1.0)).expect("drill"));
    let mut small = with_cycle(drill(0.5, 9.0), CycleChoice::Auto);
    if let OpParams::Drill { top_z, .. } = &mut small {
        *top_z = Height::fixed(TOP - 5.0);
    }
    let msg = make(&world, &mut history, "Drill2", "D1", small);
    assert!(msg.contains("Drill2") && msg.contains("R plane Z 15.000 is below the stock top Z 20.000"), "the rapid to R crosses uncut stock: {msg}");
    assert_eq!(status(&world, "Drill2"), OpStatus::Never, "{msg}");
}

/// #8143: a tap's feed is the pitch times the speed that its operation runs,
/// which is the speed of the tool's row for the material in force on the
/// operation's setup - not the tool's stored speed. The stamp follows, so a
/// path made under the old speed reads out of date.
#[test]
fn a_taps_feed_is_the_pitch_times_the_speed_of_its_setups_row() {
    use camcraft_app::commands::SetStockMaterial;
    use camcraft_app::tool_cutting_rows::CuttingRow;
    use camcraft_app::tools::WorkMaterial;
    let steel_row = CuttingRow::plain(Some(WorkMaterial::MildSteel), 400.0, 500.0);
    let tap = Tool { diameter: 8.0, shank_d: 8.0, pitch: 1.25, flute_len: 25.0, cutting: vec![steel_row], ..catalog_tool("TAP-M6") };
    let own = tap.rpm;
    let (world, mut history) = bare_world(R_M8, &[(TAP, tap)]);
    drill_ahead(&world, &mut history, tap_drill_for(R_M8), DRILL_FLOOR);
    assert_eq!(make(&world, &mut history, "Tap1", TAP, with_cycle(drill(4.0, FLOOR), CycleChoice::Tap)), "");
    let tap_feeds = |world: &World| -> Vec<f64> {
        let e = model::find_by_name(world, "Tap1").expect("op");
        let cache = model::toolpath_of(world, &e).expect("a path");
        cache.path.moves.iter().filter_map(|m| m.feed).filter(|f| f.is_finite()).collect()
    };
    let before = tap_feeds(&world);
    eprintln!("no material: tool rpm {own}, tap feeds {before:?}");
    assert!(before.iter().any(|f| (f - 1.25 * own).abs() < 1e-6), "the Unknown row runs the tool's speed: {before:?}");
    assert_eq!(status(&world, "Tap1"), OpStatus::Ok);

    history.execute(&world, SetStockMaterial::new(&world, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    eprintln!("stock mild steel: tool rpm {}", model::find_by_name(&world, TAP).and_then(|e| model::tool_of(&world, &e)).expect("tool").rpm);
    assert_eq!(status(&world, "Tap1"), OpStatus::Stale, "the speed of the row in force is in the stamp");
    regen_paired(&world, &mut history, "Tap1");
    history.execute(&world, GenerateOperation::new(&world, "Tap1").expect("regenerate"));
    let after = tap_feeds(&world);
    assert!(after.iter().any(|f| (f - 1.25 * 400.0).abs() < 1e-6), "F = pitch x the steel row's speed: {after:?}");
    assert!(!after.iter().any(|f| (f - 1.25 * own).abs() < 1e-6), "not the tool's stored speed: {after:?}");
}
