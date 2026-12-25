//! #7144: LinuxCNC post declares `manualLoadTools = true` so a tool marked
//! "manual load" (e.g., a wired touch probe) never goes through the tool
//! changer: no `Tn M6` for it, a `(MSG, LOAD ...)` + `M0` stop before its
//! first operation, and a `(MSG, REMOVE ...)` + `M0` stop after its last.
//! Provenance: issue #7144, LinuxCNC G-code reference ("Messages", "M0"),
//! and our recorded probe stream fixture.
//! Gate map: covers assets/posts/linuxcnc.cps, camcraft_post::post::engine.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::json;

const POST: &str = include_str!("../../../../assets/posts/linuxcnc.cps");
const MACHINE: &str = include_str!("../../../../assets/machines/3axis-vmc.mch");
const PROBE: &str = include_str!("../recorded/inputs/probe_t99_bore_none.cnc");
const DRILL: &str = "PARAM SpindleSpeed 1500\nTOOL 4 DRILL\nPARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\nSECTION\nRapid 20000 10000 2000\nENDSECTION\n";

fn post(stream: &str) -> String {
    post_with(stream, &json!({ "retractMode": "g28" }))
}

fn post_with(stream: &str, options: &serde_json::Value) -> String {
    let mch = parse_mch(MACHINE).expect("machine");
    let out = engine::run_with(POST, &machine::mirror(&mch), stream, options).expect("post");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

/// The recorded probe op, its tool marked manual load.
fn manual_probe() -> String {
    PROBE.replace("TOOL 99 PROBE-4", "PARAM ToolManualLoad 1\nTOOL 99 PROBE-4")
}

fn count(program: &str, line: &str) -> usize {
    program.lines().filter(|l| *l == line).count()
}

fn at(program: &str, line: &str) -> usize {
    program.lines().position(|l| l == line).unwrap_or_else(|| panic!("{line} missing:\n{program}"))
}

const LOAD: &str = "(MSG, LOAD T99 PROBE-4 BY HAND - NO TOOL CHANGE)";
const UNLOAD: &str = "(MSG, REMOVE T99 PROBE-4 BY HAND)";

#[test]
fn a_manual_probe_gets_one_load_stop_and_one_unload_stop_and_no_m6() {
    let program = post(&format!("{}{}", manual_probe(), manual_probe()));
    assert_eq!(count(&program, "T99 M6"), 0, "no tool change for a manual tool:\n{program}");
    assert_eq!(count(&program, LOAD), 1, "{program}");
    assert_eq!(count(&program, UNLOAD), 1, "{program}");
    let lines: Vec<_> = program.lines().collect();
    let load = at(&program, LOAD);
    assert_eq!(lines[load + 1], "M0", "{program}");
    assert_eq!(lines[load - 1], "M5", "the spindle stops before the hand load:\n{program}");
    // Each op still applies the probe's length offset.
    assert_eq!(count(&program, "G43 H99"), 2, "{program}");
    assert!(load < at(&program, "G43 H99"), "{program}");
    // The unload stop is after the last probe move and before M30.
    let unload = at(&program, UNLOAD);
    assert_eq!(lines[unload + 1], "M0", "{program}");
    assert!(unload < at(&program, "M30"), "{program}");
}

#[test]
fn the_next_changer_tool_comes_after_the_unload_stop() {
    let program = post(&format!("{}{DRILL}", manual_probe()));
    assert_eq!(count(&program, "T99 M6"), 0, "{program}");
    let unload = at(&program, UNLOAD);
    let change = at(&program, "T4 M6");
    assert!(unload < change, "{program}");
    assert_eq!(program.lines().nth(unload + 1), Some("M0"), "{program}");
    assert_eq!(count(&program, UNLOAD), 1, "{program}");
}

#[test]
fn a_changer_tool_before_the_manual_tool_still_changes() {
    let program = post(&format!("{DRILL}{}", manual_probe()));
    assert_eq!(count(&program, "T4 M6"), 1, "{program}");
    assert_eq!(count(&program, "T99 M6"), 0, "{program}");
    assert!(at(&program, "T4 M6") < at(&program, LOAD), "{program}");
}

/// #7615 review: with `writeToolLength` off the M6 remap applies each
/// changer tool's length, but a hand-loaded tool gets no M6, so no remap
/// runs for it. Its own G43 H must come before its first probe move, or it
/// moves on the previous tool's length.
#[test]
fn a_manual_tool_applies_its_length_when_the_remap_does() {
    let options = json!({ "retractMode": "g28", "writeToolLength": false });
    let program = post_with(&format!("{DRILL}{}", manual_probe()), &options);
    assert_eq!(count(&program, "T4 M6"), 1, "{program}");
    assert_eq!(count(&program, "G43 H4"), 0, "the remap applies T4's length:\n{program}");
    let load = at(&program, LOAD);
    let g43 = at(&program, "G43 H99");
    assert!(load < g43, "{program}");
    let first_probe = program
        .lines()
        .position(|l| l.starts_with("G38."))
        .unwrap_or_else(|| panic!("no probe move:\n{program}"));
    assert!(g43 < first_probe, "the probe moves on its own length:\n{program}");
}

#[test]
fn an_unmarked_probe_still_changes_by_m6() {
    let program = post(PROBE);
    assert_eq!(count(&program, "T99 M6"), 1, "{program}");
    assert_eq!(count(&program, LOAD), 0, "{program}");
}
