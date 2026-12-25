//! #7144: the grblHAL and FluidNC posts declare `manualLoadTools = true`. A
//! tool marked "manual load" gets a `(MSG, LOAD ...)` + `M0` stop before its
//! first operation and a `(MSG, REMOVE ...)` + `M0` stop after its last, and
//! never a `Tn M6`. Where a changer (`T M6`) meets a hand-loaded tool, the
//! post refuses by name.
//! Provenance: issues #7144 and #7127, our own stream fixtures; the stops
//! follow our own linuxcnc.cps. No controller source read.
//! Gate map: covers assets/posts/fluidnc.cps, assets/posts/grblhal.cps,
//! camcraft_post::post::engine.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::{json, Value};

const FLUIDNC: (&str, &str) = (
    include_str!("../../../../assets/posts/fluidnc.cps"),
    include_str!("../../../../assets/machines/fluidnc-3040.mch"),
);
/// Its machine file states `safe_retract`, so the lift is `G53 G0 Z0`.
const GRBLHAL: (&str, &str) = (
    include_str!("../../../../assets/posts/grblhal.cps"),
    include_str!("../../../../assets/machines/sienci-altmill-4x4.mch"),
);
const M0_STOPS: &str = "m0";
const T_M6: &str = "m6";
const LOAD: &str = "(MSG, LOAD T2 BY HAND - SET Z ZERO - FLAT)";
const UNLOAD: &str = "(MSG, REMOVE T2 BY HAND - FLAT)";
/// The control may refuse a jog at `M0`: the line before each load message.
const NO_JOG_FIRST: &str = "(MSG, IF IT WILL NOT JOG - RESET, SET Z ZERO, START AT THE TOP)";
const NO_JOG_T3: &str = "(MSG, IF IT WILL NOT JOG - RESET, POST T3 AS ITS OWN PROGRAM)";

/// One section: `head` is any PARAM line that goes before the tool.
fn section(tool: u32, name: &str, head: &str) -> String {
    format!("{head}PARAM OperationName Op{tool}\nPARAM SpindleSpeed 12000\nTOOL {tool} {name}\nPARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\nSECTION\nRapid 20000 10000 2000\nPlunge 20000 10000 -10000 F120000\nRapid 20000 10000 2000\nENDSECTION\n")
}

fn hand(tool: u32) -> String {
    section(tool, "FLAT", "PARAM ToolManualLoad 1\n")
}

fn changer(tool: u32) -> String {
    section(tool, "FLAT", "")
}

fn run((script, mch): (&str, &str), stream: &str, options: &Value) -> engine::PostOutput {
    let mch = parse_mch(mch).expect("machine");
    engine::run_with(script, &machine::mirror(&mch), stream, options).expect("post")
}

fn post(which: (&str, &str), stream: &str) -> String {
    let out = run(which, stream, &json!({ "toolChange": M0_STOPS }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

fn count(program: &str, line: &str) -> usize {
    program.lines().filter(|l| *l == line).count()
}

fn at(program: &str, line: &str) -> usize {
    program.lines().position(|l| l == line).unwrap_or_else(|| panic!("{line} missing:\n{program}"))
}

/// The lines from the first tool comment on, after the header.
fn body(program: &str) -> String {
    let first = at(program, "(OPERATION: Op2 - G54)");
    program.lines().skip(first).collect::<Vec<_>>().join("\n")
}

/// The whole program of two operations with one hand-loaded tool: one load
/// stop, one unload stop. On this machine the lift is in the work offset, so
/// no lift comes before the first stop: the tool's Z zero is not set yet.
#[test]
fn fluidnc_hand_tool_program_has_one_load_stop_and_one_unload_stop() {
    let program = post(FLUIDNC, &format!("{}{}", hand(2), hand(2)));
    let expected = "\
(OPERATION: Op2 - G54)
G17 G90 G54 G40 G80
(T2 FLAT)
M5
(MSG, IF IT WILL NOT JOG - RESET, SET Z ZERO, START AT THE TOP)
(MSG, LOAD T2 BY HAND - SET Z ZERO - FLAT)
M0
G0 Z25.4
S12000 M3
G0 Z25.4
G0 X20 Y10
G0 X20 Y10 Z2
G1 X20 Y10 Z-10 F120
G0 X20 Y10 Z2
M5
(OPERATION: Op2 - G54)
G17 G90 G54 G40 G80
(T2 FLAT)
G0 Z25.4
S12000 M3
G0 Z25.4
G0 X20 Y10
G0 X20 Y10 Z2
G1 X20 Y10 Z-10 F120
G0 X20 Y10 Z2
M5
G0 Z25.4
(MSG, REMOVE T2 BY HAND - FLAT)
M0
M30";
    assert_eq!(body(&program), expected, "{program}");
}

/// The same program on a homed grblHAL machine: the lift is in machine
/// coordinates, so it also comes before the first stop.
#[test]
fn grblhal_hand_tool_program_has_one_load_stop_and_one_unload_stop() {
    let program = post(GRBLHAL, &format!("{}{}", hand(2), hand(2)));
    let expected = "\
(OPERATION: Op2 - G54)
G17 G90 G54 G40 G80
(T2 FLAT)
G53 G0 Z0
M5
(MSG, IF IT WILL NOT JOG - RESET, SET Z ZERO, START AT THE TOP)
(MSG, LOAD T2 BY HAND - SET Z ZERO - FLAT)
M0
G53 G0 Z0
S12000 M3
M8
G0 Z25.4
G0 X20 Y10
G0 X20 Y10 Z2
G1 X20 Y10 Z-10 F120
G0 X20 Y10 Z2
M9
M5
(OPERATION: Op2 - G54)
G17 G90 G54 G40 G80
(T2 FLAT)
G53 G0 Z0
S12000 M3
M8
G0 Z25.4
G0 X20 Y10
G0 X20 Y10 Z2
G1 X20 Y10 Z-10 F120
G0 X20 Y10 Z2
M9
M5
G53 G0 Z0
(MSG, REMOVE T2 BY HAND - FLAT)
M0
M30";
    assert_eq!(body(&program), expected, "{program}");
}

/// #8074 review, mutation G5: without a stated `safe_retract` the lift is in
/// the work offset, and the first tool's Z zero is not set yet.
#[test]
fn grblhal_without_safe_retract_writes_no_lift_before_the_first_stop() {
    let program = post((GRBLHAL.0, FLUIDNC.1), &format!("{}{}", hand(2), hand(3)));
    let lines: Vec<_> = program.lines().collect();
    let load = at(&program, LOAD);
    assert!(lines[..load].iter().all(|l| !l.contains("G0 ")), "{program}");
    assert_eq!((lines[load + 1], lines[load + 2]), ("M0", "G0 Z25.4"), "{program}");
    // The next tool has a valid zero in force until its stop: lift first.
    let next = at(&program, "(MSG, LOAD T3 BY HAND - SET Z ZERO - FLAT)");
    assert_eq!((lines[next - 3], lines[next - 2]), ("G0 Z25.4", "M5"), "{program}");
}

/// #8074 review, mutation G12: a hand-loaded touch probe states its spindle
/// stopped before the first lift of each section, and never starts it.
#[test]
fn a_hand_loaded_touch_probe_stops_the_spindle_before_each_lift() {
    let probe = section(2, "PROBE", "PARAM ToolKind Touch Probe\nPARAM ToolManualLoad 1\n")
        .replace("SpindleSpeed 12000", "SpindleSpeed 0");
    for which in [FLUIDNC, GRBLHAL] {
        let program = post(which, &format!("{probe}{probe}"));
        let sections: Vec<_> = program.split("(OPERATION: ").skip(1).collect();
        assert_eq!(sections.len(), 2, "{program}");
        for one in sections {
            let stop = at(one, "M5");
            let lift = one.lines().position(|l| l.contains("G0 Z")).expect("lift");
            assert!(stop < lift, "{program}");
        }
        assert_eq!(count(&program, "(MSG, LOAD T2 BY HAND - SET Z ZERO - PROBE)"), 1, "{program}");
        let banned = ["M3", "M4", "M6", "M8"];
        assert!(!program.split_whitespace().any(|w| banned.contains(&w)), "{program}");
    }
}

#[test]
fn two_hand_tools_unload_before_the_next_load() {
    for which in [FLUIDNC, GRBLHAL] {
        let program = post(which, &format!("{}{}", hand(2), hand(3)));
        let lines: Vec<_> = program.lines().collect();
        let unload = at(&program, UNLOAD);
        let load = at(&program, "(MSG, LOAD T3 BY HAND - SET Z ZERO - FLAT)");
        assert!(at(&program, LOAD) < unload && unload < load, "{program}");
        assert_eq!((lines[unload + 1], lines[load + 1]), ("M0", "M0"), "{program}");
        // Z goes up before each of the two stops, with the spindle stopped.
        assert!(lines[unload - 1].contains("G0 Z"), "{program}");
        assert_eq!(lines[load - 1], NO_JOG_T3, "{program}");
        assert_eq!(lines[load - 2], "M5", "{program}");
        assert!(lines[load - 3].contains("G0 Z"), "{program}");
        // Only the program's first tool may start again at the top.
        assert_eq!(count(&program, NO_JOG_FIRST), 1, "{program}");
        assert_eq!(lines[at(&program, LOAD) - 1], NO_JOG_FIRST, "{program}");
        assert_eq!(count(&program, "M0"), 4, "{program}");
        assert!(!program.contains("M6"), "{program}");
    }
}

#[test]
fn fluidnc_normal_tool_after_a_hand_tool_waits_for_the_unload_and_its_own_stop() {
    let program = post(FLUIDNC, &format!("{}{}", hand(2), changer(1)));
    let lines: Vec<_> = program.lines().collect();
    let unload = at(&program, UNLOAD);
    let change = at(&program, "(TOOL CHANGE - LOAD T1 - SET Z ZERO - RESUME)");
    assert!(unload < change, "{program}");
    assert_eq!((lines[unload + 1], lines[change + 1]), ("M0", "M0"), "{program}");
    assert!(!program.contains("BEFORE THE START"), "{program}");
}

/// The number alone does not say that the tool is still in the spindle.
#[test]
fn fluidnc_same_number_with_and_without_the_mark_is_asked_for_again() {
    let program = post(FLUIDNC, &format!("{}{}{}", changer(2), hand(2), changer(2)));
    let (load, unload) = (at(&program, LOAD), at(&program, UNLOAD));
    let change = at(&program, "(TOOL CHANGE - LOAD T2 - SET Z ZERO - RESUME)");
    assert!(load < unload && unload < change, "{program}");
    assert_eq!(count(&program, "M0"), 3, "{program}");
}

/// #7127 point 5: a program stop does not ask for the hand-loaded tool again.
#[test]
fn a_program_stop_writes_no_second_load_stop() {
    for which in [FLUIDNC, GRBLHAL] {
        let stop = section(2, "FLAT", "PARAM AfterOperation stop\nPARAM ToolManualLoad 1\n");
        let program = post(which, &format!("{stop}{}", hand(2)));
        assert_eq!(count(&program, LOAD), 1, "{program}");
        assert_eq!(count(&program, UNLOAD), 1, "{program}");
        assert_eq!(count(&program, "M0"), 3, "load, program stop, unload:\n{program}");
    }
}

/// FluidNC cuts a comment at 79 characters: the name goes last, so the cut
/// never takes the words that ask for the Z zero.
#[test]
fn a_long_tool_name_keeps_the_z_zero_request() {
    for which in [FLUIDNC, GRBLHAL] {
        let name = "LONG REACH TAPERED BALL NOSE CUTTER NO 12345678";
        let program = post(which, &section(123, name, "PARAM ToolManualLoad 1\n"));
        let load = program.lines().find(|l| l.starts_with("(MSG, LOAD T123 ")).unwrap_or_else(|| panic!("{program}"));
        assert!(load.contains("BY HAND - SET Z ZERO - LONG REACH") && load.ends_with(')'), "{load}");
        assert!(load.len() <= 80, "{load}");
        // The line for a control that will not jog is never cut either.
        let two = post(which, &format!("{}{}", hand(2), section(12345, name, "PARAM ToolManualLoad 1\n")));
        assert_eq!(count(&two, "(MSG, IF IT WILL NOT JOG - RESET, POST T12345 AS ITS OWN PROGRAM)"), 1, "{two}");
    }
    let program = post(FLUIDNC, &section(123, &"W".repeat(60), "PARAM ToolManualLoad 1\n"));
    assert!(program.lines().all(|l| l.len() <= 79), "{program}");
}

#[test]
fn fluidnc_t_m6_mode_refuses_a_hand_tool_by_name() {
    for stream in [hand(2), format!("{}{}", changer(1), hand(2))] {
        let out = run(FLUIDNC, &stream, &json!({ "toolChange": T_M6 }));
        assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
        let why = &out.warnings[0];
        assert!(why.contains("Op2") && why.contains("T2") && why.contains("Tool change"), "{why}");
        assert_eq!(count(&out.program, "T2 M6"), 0, "{}", out.program);
    }
}

/// The length offset of a changer tool stays active under a hand-loaded one,
/// and a Z zero set under it is wrong for the next changer tool.
#[test]
fn grblhal_refuses_a_program_that_mixes_hand_and_changer_tools() {
    for (stream, op) in [
        (format!("{}{}", changer(1), hand(2)), "Op2"),
        (format!("{}{}", hand(2), changer(1)), "Op1"),
    ] {
        let out = run(GRBLHAL, &stream, &json!({}));
        assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
        let why = &out.warnings[0];
        assert!(why.contains(op) && why.contains("length offset"), "{why}");
        assert_eq!(count(&out.program, "T2 M6"), 0, "{}", out.program);
    }
}

/// A guard, green on base too: an unmarked tool posts as before.
#[test]
fn an_unmarked_tool_posts_as_before() {
    let two = format!("{}{}", changer(1), changer(2));
    let program = post(GRBLHAL, &two);
    assert_eq!((count(&program, "T1 M6"), count(&program, "T2 M6")), (1, 1), "{program}");
    assert_eq!(count(&program, "M0"), 0, "{program}");
    let fluid = post(FLUIDNC, &two);
    assert_eq!(count(&fluid, "(LOAD T1 AND SET Z ZERO BEFORE THE START)"), 1, "{fluid}");
    assert_eq!(count(&fluid, "(TOOL CHANGE - LOAD T2 - SET Z ZERO - RESUME)"), 1, "{fluid}");
    assert!(!program.contains("BY HAND") && !fluid.contains("BY HAND"), "{program}{fluid}");
}
