//! Provenance: #3565 (after #6139), original tests of our stream and the Mach4 post's
//! `skipSameToolChange` option.
//! Gate map: covers assets/posts/mach4.cps, camcraft_post::post::engine.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::json;

const POST: &str = include_str!("../../../../assets/posts/mach4.cps");
const MILL: &str = include_str!("../../../../assets/machines/linuxcnc-3axis.mch");
const TRUNNION: &str = include_str!("../../../../assets/machines/ac-trunnion-mach4.mch");

/// One section at X `x` mm, as the app states it: from Z `end` down to Z -10 and back up to `end`.
/// `extra` holds the section's own PARAM lines.
fn section(tool: u32, rpm: u32, x: i32, end: i32, extra: &str) -> String {
    let (x, end) = (x * 1000, end * 1000);
    format!(
        "PARAM OperationName Op\nPARAM ToolDiameter 6\nPARAM ToolKind Flat Endmill\n{extra}PARAM SpindleSpeed {rpm}\nPARAM ClearancePlane 25\nPARAM RetractPlane 5\nTOOL {tool} MILL\nSECTION\nRapid {x} 10000 {end}\nPlunge {x} 10000 -10000 F120000\nRapid {x} 10000 {end}\nENDSECTION\n"
    )
}

fn run_on(mch: &str, stream: &str, options: &serde_json::Value) -> String {
    let mch = parse_mch(mch).expect("machine");
    let out = engine::run_with(POST, &machine::mirror(&mch), stream, options).expect("post");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

fn post(stream: &str) -> String {
    run_on(MILL, stream, &json!({ "skipSameToolChange": true }))
}

fn post_off(stream: &str) -> String {
    run_on(MILL, stream, &json!({}))
}

fn count(program: &str, line: &str) -> usize {
    program.lines().filter(|l| *l == line).count()
}

/// The lines from the second operation's comment to its first feed move.
fn second_start(program: &str) -> Vec<&str> {
    let lines: Vec<_> = program.lines().collect();
    let at = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with("(OPERATION:"))
        .map(|(i, _)| i)
        .nth(1)
        .expect("second operation");
    let feed = lines[at..].iter().position(|l| l.starts_with("G01") || l.starts_with("G8")).expect("feed");
    lines[at..at + feed].to_vec()
}

const FULL_CHANGE: [&str; 9] = [
    "G17 G90 G54 G40 G80",
    "M5",
    "M9",
    "G91 G28 Z0.",
    "G90",
    "(T4 MILL - FLAT ENDMILL D6)",
    "T4 M6",
    "G43 H4",
    "S9500 M3",
];

/// The option is off by default, and Off writes a full tool change for each operation.
#[test]
fn off_is_the_default_and_writes_the_full_change() {
    let stream = section(4, 9500, 20, 25, "") + &section(4, 9500, 60, 25, "");
    let program = post_off(&stream);
    assert_eq!(program, run_on(MILL, &stream, &json!({ "skipSameToolChange": false })));
    let start = second_start(&program);
    assert_eq!(start[1..10], FULL_CHANGE, "{program}");
    assert_eq!(start[10..], ["M8", "G00 Z25.", "G00 X60. Y10. Z25."], "{program}");
}

/// On: the same tool, speed and direction run on. Only the comment, the safe-start line and the
/// approach at the clearance height stand between the two operations.
#[test]
fn the_same_tool_runs_on_with_no_change() {
    let program = post(&(section(4, 9500, 20, 25, "") + &section(4, 9500, 60, 25, "")));
    assert_eq!(
        second_start(&program),
        ["(OPERATION: Op - G54)", "G17 G90 G54 G40 G80", "G00 Z25.", "G00 X60. Y10. Z25."],
        "{program}"
    );
    for word in ["T4 M6", "G43 H4", "S9500 M3", "M8", "M5", "M9"] {
        assert_eq!(count(&program, word), 1, "{word}:\n{program}");
    }
    assert!(program.ends_with("M9\nM5\nG91 G28 Z0.\nG90\nM30\n%\n"), "{program}");
}

/// The traverse is never below the height where the last operation ended, and never below the
/// clearance height of the next one. The move down comes after X Y.
#[test]
fn the_traverse_keeps_the_higher_of_the_two_heights() {
    let down = post(&(section(4, 9500, 20, 40, "") + &section(4, 9500, 60, 25, "")));
    assert_eq!(second_start(&down)[2..], ["G00 Z40.", "G00 X60. Y10.", "G00 X60. Y10. Z25."], "{down}");
    let up = post(&(section(4, 9500, 20, 8, "") + &section(4, 9500, 60, 25, "")));
    assert_eq!(second_start(&up)[2..], ["G00 Z25.", "G00 X60. Y10. Z25."], "{up}");
}

/// A canned cycle leaves the tool at its R plane: the next traverse goes up to the clearance
/// first, and a cycle that starts a section gets the same traverse.
#[test]
fn a_drill_cycle_runs_on_through_the_clearance_height() {
    let drill = |x: i32| {
        format!(
            "PARAM OperationName Op\nPARAM SpindleSpeed 1500\nPARAM ClearancePlane 25\nPARAM RetractPlane 5\nTOOL 4 DRILL\nSECTION\nCYCLE DRILL X {x} Y 10000 R 2000 Z -5000 F 60000\nRapid X {x} Y 10000 Z 2000\nPlunge X {x} Y 10000 Z -5000 F 60000\nRapid X {x} Y 10000 Z 2000\nENDSECTION\n"
        )
    };
    let program = post(&(drill(10000) + &drill(50000)));
    let start = second_start(&program);
    let z = start.iter().position(|l| *l == "G00 Z25.").expect("clearance");
    assert_eq!(start[z + 1], "G00 X50. Y10.", "{program}");
    assert_eq!(count(&program, "T4 M6"), 1, "{program}");
}

/// A new speed or direction with the same tool: the full stop and lift, and no second T M6, as
/// the Tormach post (#6139).
#[test]
fn a_new_speed_or_direction_stops_and_lifts_with_no_m6() {
    for (rpm, extra, spin) in [(9000, "", "S9000 M3"), (9500, "PARAM MillSpindle reverse\n", "S9500 M4")] {
        let program = post(&(section(4, 9500, 20, 25, "") + &section(4, rpm, 60, 25, extra)));
        assert_eq!(
            second_start(&program)[2..9],
            ["M5", "M9", "G91 G28 Z0.", "G90", "(T4 MILL - FLAT ENDMILL D6)", "G43 H4", spin],
            "{program}"
        );
        assert_eq!(count(&program, "T4 M6"), 1, "{program}");
    }
}

/// A new tool, and a return to the first tool, each get the full change.
#[test]
fn a_new_tool_gets_the_full_change() {
    let stream = section(4, 9500, 20, 25, "") + &section(7, 9500, 60, 25, "") + &section(4, 9500, 20, 25, "");
    let program = post(&stream);
    assert_eq!(program, post_off(&stream));
    assert_eq!(count(&program, "T4 M6"), 2, "{program}");
}

/// A new setup, a new work offset, a stop, an optional stop and a trip home each give the same
/// program as Off.
#[test]
fn a_setup_change_or_a_stop_gets_the_full_change() {
    let cases = [
        ("PARAM SetupName Top\n", "PARAM SetupName Side\n"),
        ("", "PARAM WorkOffset 2\n"),
        ("PARAM AfterOperation stop\n", ""),
        ("PARAM AfterOperation optional-stop\n", ""),
        ("PARAM AfterOperation home\n", ""),
        ("PARAM SetupName A\nPARAM SetupChange B\nPARAM AfterOperation stop\n", "PARAM SetupName B\n"),
    ];
    for (first, second) in cases {
        let stream = section(4, 9500, 20, 25, first) + &section(4, 9500, 60, 25, second);
        let program = post(&stream);
        assert_eq!(program, post_off(&stream), "{first}{second}");
        assert_eq!(count(&program, "T4 M6"), 2, "{program}");
    }
}

/// A hand-loaded tool and a touch probe give the same program as Off.
#[test]
fn a_manual_tool_and_a_probe_never_run_on() {
    let manual = "PARAM ToolManualLoad 1\n";
    let probe = |x| section(4, 0, x, 25, "").replace("Flat Endmill", "Touch Probe").replace("Plunge", "Rapid").replace(" F120000", "");
    for stream in [
        section(4, 9500, 20, 25, manual) + &section(4, 9500, 60, 25, manual),
        section(4, 9500, 20, 25, "") + &section(4, 9500, 60, 25, manual) + &section(4, 9500, 20, 25, ""),
        probe(20) + &probe(60),
    ] {
        assert_eq!(post(&stream), post_off(&stream));
    }
}

/// Coolant is written only when it changes; the spindle runs on.
#[test]
fn a_new_coolant_ask_writes_only_the_coolant() {
    for (ask, words) in [("off", &["M9"][..]), ("mist", &["M9", "M7"][..])] {
        let program =
            post(&(section(4, 9500, 20, 25, "") + &section(4, 9500, 60, 25, &format!("PARAM Coolant {ask}\n"))));
        let start = second_start(&program);
        assert_eq!(&start[2..start.len() - 2], words, "{program}");
        assert_eq!(start[start.len() - 2..], ["G00 Z25.", "G00 X60. Y10. Z25."], "{program}");
        assert_eq!(count(&program, "S9500 M3"), 1, "{program}");
    }
}

/// Two sections at one table tilt: the traverse of a tilted section is X Y first, so the tool
/// still goes up to the safe Z before it. The spindle runs on.
#[test]
fn a_tilted_section_still_lifts_before_its_traverse() {
    let tilted = |x: i32| {
        format!(
            "PARAM OperationName Op\nPARAM SpindleSpeed 9000\nPARAM ClearancePlane 50\nPARAM RetractPlane 10\nTOOL 2 MILL\nSECTION\nRapid X {x} Y 20000 Z 30000 A -45000 B 0 C 0\nFeed X {x} Y 20000 Z 25000 F 500000 A -45000 B 0 C 0\nRapid X {x} Y 20000 Z 30000 A -45000 B 0 C 0\nENDSECTION\n"
        )
    };
    let program = run_on(TRUNNION, &(tilted(0) + &tilted(20000)), &json!({ "skipSameToolChange": true }));
    let start = second_start(&program);
    let lift = start.iter().position(|l| *l == "G91 G28 Z0.").expect("lift");
    let traverse = start.iter().position(|l| l.starts_with("G00 X")).expect("traverse");
    assert!(lift < traverse, "{program}");
    assert_eq!(count(&program, "T2 M6"), 1, "{program}");
    assert_eq!(count(&program, "S9000 M3"), 1, "{program}");
}
