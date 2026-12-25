//! #2725 items B and E: a Drill or Thread op whose tool states no usable
//! feed is named in the post's not-judged line, not skipped; an inch
//! program's refusal is stated in in/min; a tapping cycle is not judged.
//!
//! Provenance: the parent suite's synthetic plate and catalog tools; no
//! vendor material consulted.

use std::path::PathBuf;

use camcraft_app::commands::{GenerateOperation, History};
use camcraft_app::schema::ToolDef;
use camcraft_app::tools::Tool;
use camcraft_app::{model, posting, project, world::new_world};
use serde_json::json;

use super::{setup, temp_dir, Client};

/// The issue's plate, saved by the MCP and loaded into a world of its own,
/// with both tools' running feed set to `feed` behind the command laws (a
/// file or a library written outside the app; `ChangeTool` refuses it).
fn loaded_with_tool_feed(tag: &str, feed: f64, tap: bool) -> (flecs_ecs::prelude::World, PathBuf) {
    loaded_with_tap_params(tag, feed, tap.then(|| json!({})))
}

/// [`loaded_with_tool_feed`], the tap op `TP` edited with `tap_params`
/// first (`None`: no tap).
fn loaded_with_tap_params(tag: &str, feed: f64, tap_params: Option<serde_json::Value>) -> (flecs_ecs::prelude::World, PathBuf) {
    let dir = temp_dir(tag);
    let mut c = setup(&dir);
    let tap = tap_params.is_some();
    if let Some(params) = tap_params {
        add_tap(&mut c);
        if params.as_object().is_some_and(|o| !o.is_empty()) {
            c.ok("edit_operation", json!({ "name": "TP", "params": params }));
        }
    }
    let file = dir.join("plate.camproj");
    c.ok("save_project", json!({ "path": file.display().to_string() }));
    let world = new_world();
    project::load(&world, &file).expect("the saved plate loads");
    // The program is generated (the gate reads only a generated program),
    // then the feeds are changed under it.
    let mut h = History::default();
    let (ops, tools): (&[&str], &[&str]) = if tap {
        (&["D", "T", "TP"], &["DR-0600", "TM-0600-P125", "TAP-M8"])
    } else {
        (&["D", "T"], &["DR-0600", "TM-0600-P125"])
    };
    for op in ops {
        h.execute(&world, GenerateOperation::new(&world, op).expect("generate"));
    }
    for name in tools {
        let e = model::find_by_name(&world, name).expect("tool entity");
        let tool = model::tool_of(&world, &e).expect("a tool");
        let number = model::tool_number_of(&world, &e);
        e.entity_view(&world).set(ToolDef { tool: Tool { feed, ..tool }, number });
    }
    (world, dir)
}

/// #2725 B: a tool whose feed is zero or not a number gives the Drill and
/// Thread check no rating. The op was dropped with no line; the gate's
/// not-judged line now names each op and its tool. It does not block:
/// no problem line is added, so the check is not made tighter or looser.
#[test]
fn a_tool_feed_of_zero_or_not_a_number_is_named_not_judged() {
    for (tag, feed) in [("zero", 0.0), ("nan", f64::NAN)] {
        let (world, dir) = loaded_with_tool_feed(tag, feed, false);
        let report = posting::verification_report(&world);
        let line = report.not_judged.clone().unwrap_or_default();
        for (op, tool) in [("D", "DR-0600"), ("T", "TM-0600-P125")] {
            assert!(
                line.contains(&format!("{op} (tool {tool} states no finite feed above zero)")),
                "tool feed {feed}: the not-judged line names {op} and {tool}: {line:?} (problems {:?})",
                report.problems
            );
        }
        assert!(
            !report.problems.iter().any(|p| p.contains("that tool")),
            "tool feed {feed}: no feed-check refusal is made up: {:?}",
            report.problems
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// #2725 E: in an inch document the refusal states the feeds in in/min
/// (300 and 115 mm/min are 11.81 and 4.53 in/min; 1200 and 400 are 47.24
/// and 15.75).
#[test]
fn an_inch_program_states_the_refusal_in_inches_per_minute() {
    let dir = temp_dir("inch");
    let mut c = setup(&dir);
    c.ok("edit_operation", json!({ "name": "D", "params": { "feed": 1200.0, "plunge_feed": 300.0 } }));
    c.ok("edit_operation", json!({ "name": "T", "params": { "feed": 1200.0 } }));
    c.ok("set_units", json!({ "unit": "inch" }));
    c.ok("generate", json!({}));
    let v = c.ok("verify", json!({}));
    assert_eq!(v["ok"], json!(false), "a feed above the tool's holds the post in inches too: {v}");
    let nc = dir.join("out.nc");
    let why = c.refused("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    assert!(why.contains("D: feeds 11.81 in/min, above the 4.53 in/min that tool DR-0600 states"), "{why}");
    assert!(why.contains("T: feeds 47.24 in/min, above the 15.75 in/min that tool TM-0600-P125 states"), "{why}");
    assert!(!why.contains("mm/min"), "no millimetre feed in an inch refusal: {why}");
    assert!(!nc.exists(), "nothing is written");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #2725 E: a tapping cycle feeds at the tap's pitch x rpm (TAP-M8: 1.25 x
/// 500 = 625 mm/min), not at the tool's running feed, so the check does not
/// judge it. The tap's running feed is set to 300 below that: a check that
/// read the tapping cycle would refuse 625 > 300. The Drill `D` on the same
/// program, fed above its tool, is still refused (the check ran).
#[test]
fn a_tapping_cycle_is_not_judged_against_the_tool_feed() {
    let dir = temp_dir("tap");
    let mut c = setup(&dir);
    add_tap(&mut c);
    // A Drill's cycle feeds at its plunge feed: both are raised.
    c.ok("edit_operation", json!({ "name": "D", "params": { "feed": 200.0, "plunge_feed": 200.0 } }));
    c.ok("generate", json!({}));
    let v = c.ok("verify", json!({}));
    let text = v.to_string();
    assert!(text.contains("D: feeds 200 mm/min, above the 115 mm/min"), "the drill is still judged: {v}");
    assert!(!text.contains("TP: feeds"), "the tapping cycle is not judged against the tool feed: {v}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A TAP-M8 Drill op `TP` on the hole, the tap's running feed at 300 below
/// its 1.25 x 500 = 625 mm/min tapping feed.
fn add_tap(c: &mut Client) {
    c.ok("add_tool", json!({ "catalog": "TAP-M8" }));
    c.ok("edit_tool", json!({ "name": "TAP-M8", "patch": { "feed": 300.0 } }));
    c.ok("add_operation", json!({ "kind": "drill", "tool": "TAP-M8", "source": "plate", "name": "TP" }));
    c.ok("detect_holes", json!({ "name": "TP" }));
}

/// #2725 B, the tap: a tapping cycle is never judged against its tool's
/// feed, so a tap with no usable feed is not named as not judged either.
/// The Drill and the Thread on the same program, whose tools have no usable
/// feed too, are named (the line is made).
#[test]
fn a_tapping_cycle_with_no_usable_tool_feed_is_not_named_not_judged() {
    let (world, dir) = loaded_with_tool_feed("tapzero", 0.0, true);
    let line = posting::verification_report(&world).not_judged.unwrap_or_default();
    assert!(line.contains("D (tool DR-0600") && line.contains("T (tool TM-0600-P125"), "the line is made: {line:?}");
    assert!(!line.contains("TP (") && !line.contains("TAP-M8"), "a tapping cycle is not named: {line:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #3482: a chip-break tap is a rigid tap that pecks; it feeds at the tap's
/// pitch x rpm like any tapping cycle, so with no usable tool feed it is not
/// named as not judged either. The Drill and the Thread still are.
#[test]
fn a_chip_break_tap_with_no_usable_tool_feed_is_not_named_not_judged() {
    let params = json!({ "cycle": "chip_break_tap", "peck": 1.0 });
    let (world, dir) = loaded_with_tap_params("chipbreakzero", 0.0, Some(params));
    let line = posting::verification_report(&world).not_judged.unwrap_or_default();
    assert!(line.contains("D (tool DR-0600") && line.contains("T (tool TM-0600-P125"), "the line is made: {line:?}");
    assert!(!line.contains("TP (") && !line.contains("TAP-M8"), "a chip-break tap is not named: {line:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
