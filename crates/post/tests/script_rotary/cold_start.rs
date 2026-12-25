//! The Haas post's coldStart and toolChangeXY options: a machinist's two rules for a trunnion mill.
//!
//! The tool change: coolant and spindle off for the change, Z all the way to the top, the table moved in X and Y to a
//! safe place, and A and B not moved during the change. After it, at the top of Z: brakes off, the table turned,
//! brakes on; only then the spindle and the coolant; then the approach.
//!
//! The restart: the program can be started at the N of any operation, after a reset, with any tool in the spindle and
//! the table at any angle. So every operation starts at its own N and states all it needs: the safe start and its work
//! offset, its tool called again (a Haas skips a change to the tool already in the spindle when Setting 49 is on), G43 H,
//! the table turned, the spindle, the coolant, and an approach that states X, Y and Z, every feed its F.
//!
//! Provenance: our own synthetic stream on the A B test trunnion of `ab_trunnion_pass`; made-up numbers.
//!
//! Gate map: covers haas.cps (startPreamble, toolChangePlace, coldTurn, trunFor, block), post::engine.

use crate::ab_trunnion_pass::trunnion;
use camcraft_post::post::engine;
use serde_json::json;

const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");

/// One operation: up, down 28 at feed, up. `turn` is its PARAM PartTurn, or none for an upright setup.
fn op(name: &str, tool: &str, rpm: u32, turn: Option<&str>) -> String {
    let t = turn.map(|r| format!("PARAM PartTurn {r}\nPARAM PartShift 0 0 0\n")).unwrap_or_default();
    format!(
        "PARAM OperationName {name}\n{t}TOOL {tool}\nPARAM SpindleSpeed {rpm}\nSECTION\nRapid X 0 Y 0 Z 30000\n\
         Feed X 0 Y 0 Z 2000 F 500000\nFeed X 5000 Y 0 Z 2000 F 500000\nRapid X 5000 Y 0 Z 30000\nENDSECTION\n"
    )
}

/// The part turned 30 degrees about X.
const TURN: &str = "1 0 0 0 0.866025404 -0.5 0 0.5 0.866025404";

/// Three operations: T1 upright, then T2 turned twice (the second on the tool already in the spindle).
fn three() -> String {
    format!("; HSMW-CNC v1\n{}{}{}", op("FACE", "1 FACE50", 5000, None), op("SIDE", "2 EM12", 8000, Some(TURN)), op("SIDE2", "2 EM12", 8000, Some(TURN)))
}

fn post(opts: serde_json::Value) -> String {
    let out = engine::run_with(HAAS, &trunnion("B", "tool_rh"), &three(), &opts).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    out.program
}

fn cold() -> String {
    post(json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true, "coldStart": true, "toolChangeXY": "-500 -20" }))
}

/// Each block's words, the N kept, comments dropped.
fn blocks(program: &str) -> Vec<Vec<String>> {
    program
        .lines()
        .map(|l| l.split('(').next().unwrap_or("").split_whitespace().map(str::to_owned).collect::<Vec<_>>())
        .filter(|b| !b.is_empty() && b[0] != "%")
        .collect()
}

fn has(b: &[String], w: &str) -> bool {
    b.iter().any(|x| x == w)
}

fn letter(b: &[String], l: char) -> bool {
    b.iter().any(|x| x.starts_with(l) && x[1..].starts_with(|c: char| c == '-' || c == '.' || c.is_ascii_digit()))
}

/// The first block at or after `from` that matches.
fn find(bs: &[Vec<String>], from: usize, f: impl Fn(&[String]) -> bool) -> usize {
    (from..bs.len()).find(|&i| f(&bs[i])).unwrap_or_else(|| panic!("not found after block {from}: {bs:?}"))
}

#[test]
fn a_tool_change_is_made_cold_at_the_top_of_z_with_the_table_parked_and_a_and_b_left_alone() {
    let p = cold();
    let bs = blocks(&p);
    let changes: Vec<usize> = (0..bs.len()).filter(|&i| has(&bs[i], "M6")).collect();
    assert_eq!(changes.len(), 3, "{p}");
    for &i in &changes {
        // Z to the top, then X Y to the stated place, both in machine coordinates, just before the change.
        assert_eq!(bs[i - 2], ["G53", "G0", "Z0."], "{p}");
        assert_eq!(bs[i - 1], ["G53", "G0", "X-500.", "Y-20."], "{p}");
        // Spindle and coolant off since the last cut; no A or B since then either.
        let last_cut = (0..i).rev().find(|&j| has(&bs[j], "G1")).unwrap_or(0);
        let between = &bs[last_cut..i];
        assert!(between.iter().any(|b| has(b, "M5")) && between.iter().any(|b| has(b, "M9")), "{p}");
        assert!(!between.iter().any(|b| has(b, "M3") || has(b, "M4") || has(b, "M8")), "{p}");
        assert!(!between.iter().any(|b| letter(b, 'A') || letter(b, 'B')), "A or B moves in a tool change:\n{p}");
        // After the change, at the top: brakes off, the table turned, brakes on; then the spindle, the coolant, the approach.
        assert!(bs[i + 1][0] == "G43" && letter(&bs[i + 1], 'H'), "{p}");
        let turn = find(&bs, i, |b| letter(b, 'A') && letter(b, 'B'));
        let lift = (i..turn).rev().find(|&j| bs[j][0] == "G53").expect("a lift before the turn");
        assert_eq!(bs[lift], ["G53", "G0", "Z0."], "{p}");
        assert_eq!(bs[turn - 2..turn], [["M11"], ["M13"]], "{p}");
        assert_eq!(bs[turn + 1..turn + 3], [["M10"], ["M12"]], "{p}");
        let spin = find(&bs, i, |b| has(b, "M3"));
        let cool = find(&bs, i, |b| has(b, "M8"));
        let xy = find(&bs, i, |b| b[0] == "G0" && letter(b, 'X') && letter(b, 'Y'));
        assert!(turn < spin && spin < cool && cool < xy, "turn {turn}, spindle {spin}, coolant {cool}, approach {xy}:\n{p}");
    }
}

#[test]
fn every_operation_starts_cold_at_its_own_n_so_the_program_can_be_started_there() {
    let p = cold();
    let bs = blocks(&p);
    let starts: Vec<usize> = (0..bs.len()).filter(|&i| bs[i][0].starts_with('N')).collect();
    assert_eq!(starts.len(), 3, "one N per operation:\n{p}");
    let ns: Vec<u32> = starts.iter().map(|&i| bs[i][0][1..].parse().expect("an N number")).collect();
    assert!(ns.windows(2).all(|w| w[0] < w[1]), "{ns:?}");
    for (k, &i) in starts.iter().enumerate() {
        let end = starts.get(k + 1).copied().unwrap_or(bs.len());
        let first_cut = find(&bs, i, |b| has(b, "G1"));
        assert!(first_cut < end, "{p}");
        let head = &bs[i..first_cut];
        // The N block is the lift to the machine's safe Z, in absolute mode: Z is up before the length offset goes.
        assert_eq!(bs[i][1..], ["G90", "G53", "G0", "Z0."], "N{}:\n{p}", ns[k]);
        // The whole safe start is the block after it.
        for w in ["G17", "G90", "G94", "G40", "G49", "G80"] {
            assert!(has(&bs[i + 1], w), "the block after N{} lacks {w}:\n{p}", ns[k]);
        }
        // Everything the operation needs, stated between its N and its first cut, the same tool's second operation too.
        for (what, ok) in [
            ("M5", head.iter().any(|b| has(b, "M5"))),
            ("M9", head.iter().any(|b| has(b, "M9"))),
            ("T.. M6", head.iter().any(|b| has(b, "M6") && letter(b, 'T'))),
            ("G43 H", head.iter().any(|b| has(b, "G43") && letter(b, 'H'))),
            ("A and B", head.iter().any(|b| letter(b, 'A') && letter(b, 'B'))),
            ("S and M3", head.iter().any(|b| letter(b, 'S') && has(b, "M3"))),
            ("M8", head.iter().any(|b| has(b, "M8"))),
            ("an X Y approach", head.iter().any(|b| b[0] == "G0" && letter(b, 'X') && letter(b, 'Y'))),
            ("a Z approach", head.iter().any(|b| b[0] == "G0" && letter(b, 'Z'))),
        ] {
            assert!(ok, "N{} does not state {what} before its first cut:\n{p}", ns[k]);
        }
        let cut = &bs[first_cut];
        assert!(letter(cut, 'X') && letter(cut, 'Y') && letter(cut, 'Z') && letter(cut, 'F'), "{p}");
    }
}

/// [`three`] with its third operation running on with the tool already in the spindle: it has no TOOL record.
fn runs_on() -> String {
    let third = op("SIDE2", "2 EM12", 8000, Some(TURN)).replace("TOOL 2 EM12\n", "");
    format!("; HSMW-CNC v1\n{}{}{}", op("FACE", "1 FACE50", 5000, None), op("SIDE", "2 EM12", 8000, Some(TURN)), third)
}

#[test]
fn an_operation_that_runs_on_with_its_tool_calls_it_again_when_cold() {
    let run = |opts: serde_json::Value| engine::run_with(HAAS, &trunnion("B", "tool_rh"), &runs_on(), &opts).expect("posts").program;
    let warm = run(json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true }));
    assert_eq!(warm.matches("M6").count(), 2, "without coldStart the third operation runs on with T2:\n{warm}");
    let cold = run(json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true, "coldStart": true, "toolChangeXY": "-500 -20" }));
    assert_eq!(cold.matches("M6").count(), 3, "cold, the third operation calls T2 again:\n{cold}");
    let last = cold.rfind("M6").expect("a tool call");
    assert!(cold[last..].contains("G43") && cold[..last].rfind('\n').is_some_and(|i| cold[i..last].contains("T2")), "{cold}");
}

#[test]
fn without_the_options_the_program_is_as_it_was() {
    let base = json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true });
    let p = post(base);
    assert!(!p.lines().any(|l| l.starts_with('N')), "{p}");
    assert!(!p.contains("G53 G0 X"), "{p}");
    assert_eq!(p.matches("M6").count(), 3, "every operation calls its tool, as before:\n{p}");
    let spin = p.find("S8000 M3").expect("T2's spindle");
    assert!(spin < p.find("G0 A-30.").expect("the turn"), "without coldStart the spindle starts before the turn, as before:\n{p}");
}

#[test]
fn a_tool_change_place_that_is_not_two_numbers_is_refused() {
    let opts = json!({ "Units": "mm", "trunnionSetups": "index", "toolChangeXY": "-500" });
    let e = engine::run_with(HAAS, &trunnion("B", "tool_rh"), &three(), &opts).expect_err("refused");
    assert!(e.to_string().contains("toolChangeXY"), "{e}");
}

/// The machine X Y block of each tool change, as posted with `xy` in a program of `units`.
fn change_places(units: &str, xy: &str) -> Vec<String> {
    let p = post(json!({ "Units": units, "trunnionSetups": "index", "rotaryBrake": true, "toolChangeXY": xy }));
    let places: Vec<String> = p.lines().filter(|l| l.starts_with("G53 G0 X")).map(str::to_owned).collect();
    assert_eq!(places.len(), 3, "one place per tool change:\n{p}");
    places
}

#[test]
fn the_tool_change_place_is_written_as_stated_in_the_programs_unit() {
    // toolChangeXY is in program units: the numbers the operator reads on the control's machine position page.
    // An mm program writes them as stated ...
    for line in change_places("mm", "-500 -20.5") {
        assert_eq!(line, "G53 G0 X-500. Y-20.5");
    }
    // ... and so does an inch program: never the stated inches read as millimetres (X-0.3937 Y-0.0787).
    for line in change_places("inch", "-10 -2") {
        assert_eq!(line, "G53 G0 X-10. Y-2.");
    }
    // An inch word keeps its four decimals.
    for line in change_places("inch", "-10.1234 -2.5") {
        assert_eq!(line, "G53 G0 X-10.1234 Y-2.5");
    }
}

/// For each tool change after the first: the blocks after the cut before it, up to its T.. M6.
fn later_changes(bs: &[Vec<String>]) -> Vec<&[Vec<String>]> {
    let changes: Vec<usize> = (0..bs.len()).filter(|&i| has(&bs[i], "M6")).collect();
    changes
        .iter()
        .skip(1)
        .map(|&i| {
            let last_cut = (0..i).rev().find(|&j| has(&bs[j], "G1")).expect("a cut before a later tool change");
            &bs[last_cut + 1..=i]
        })
        .collect()
}

/// A block that lifts Z to the top: G91 G28 Z0 (the default safeRetract), or G53 to the test machine's safe Z.
fn is_lift(b: &[String]) -> bool {
    (has(b, "G91") && has(b, "G28") && has(b, "Z0")) || (has(b, "G53") && has(b, "Z0."))
}

/// Z goes up once, by the block `word` (G53 or G28), before the block that cancels the length offset: a Fanuc-family
/// control can move Z on a G49 block. No axis moves between that lift and the G49.
fn assert_lift_before_g49(span: &[Vec<String>], word: &str, p: &str) {
    let g49 = span.iter().position(|b| has(b, "G49")).unwrap_or_else(|| panic!("no G49 before the tool change:\n{p}"));
    let lifts: Vec<usize> = (0..g49).filter(|&i| is_lift(&span[i])).collect();
    assert_eq!(lifts.len(), 1, "one Z lift between the cut and the G49:\n{p}");
    let lift = lifts[0];
    assert!(has(&span[lift], word), "the lift is the {word} one:\n{p}");
    for b in &span[lift + 1..g49] {
        assert!(!"XYZAB".chars().any(|l| letter(b, l)), "an axis moves between the lift and G49:\n{p}");
    }
}

#[test]
fn a_later_tool_change_lifts_z_before_it_cancels_the_length_offset() {
    // toolChangeXY alone: T1 to T2 (a changed tool), then T2 called again. The lift is the one that every later section
    // has (#4372), by the safeRetract method; the parked change adds no second one before the G49.
    let p = post(json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true, "toolChangeXY": "-500 -20" }));
    let bs = blocks(&p);
    let spans = later_changes(&bs);
    assert_eq!(spans.len(), 2, "{p}");
    for span in spans {
        assert_lift_before_g49(span, "G28", &p);
    }
}

/// [`three`] with a Go home after its first operation.
fn home_after_first() -> String {
    three().replacen("SECTION\n", "PARAM AfterOperation home\nSECTION\n", 1)
}

/// #4372 skips the lift when a Go home already made it. A cold start does not skip it: a run started at the N after
/// the Go home has not made that lift, and its G49 comes next.
#[test]
fn a_cold_start_after_a_go_home_still_lifts_z_on_its_n_block() {
    let run = |cold: bool| {
        let opts = json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true, "coldStart": cold });
        let out = engine::run_with(HAAS, &trunnion("B", "tool_rh"), &home_after_first(), &opts).expect("posts");
        assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
        out.program
    };
    let p = run(true);
    let bs = blocks(&p);
    let starts: Vec<usize> = (0..bs.len()).filter(|&i| bs[i][0].starts_with('N')).collect();
    assert_eq!(starts.len(), 3, "{p}");
    for &i in &starts {
        assert_eq!(bs[i][1..], ["G90", "G53", "G0", "Z0."], "{p}");
        assert!(has(&bs[i + 1], "G49"), "{p}");
    }
    assert!(bs[..starts[1]].iter().any(|b| has(b, "G28") && has(b, "X0")), "the Go home stands before the second N:\n{p}");
    // Without coldStart: one lift before the second section's G49 (the Go home's), and one before the third's (its own).
    let p = run(false);
    let bs = blocks(&p);
    for span in later_changes(&bs) {
        let g49 = span.iter().position(|b| has(b, "G49")).expect("a G49");
        assert_eq!(span[..g49].iter().filter(|b| is_lift(b)).count(), 1, "{p}");
    }
}

/// Through-spindle coolant (M88) comes before the spindle speed (#5367); cold, the table turns before both.
#[test]
fn a_cold_start_turns_the_table_before_the_through_spindle_coolant_and_the_spindle() {
    let mut m = trunnion("B", "tool_rh");
    m["kinematics"]["static"]["head"]["toolStation"]["coolants"] = json!([{ "name": "Through-spindle", "mCode": "M88" }]);
    let stream = three().replace("SECTION\nRapid", "PARAM Coolant through-tool\nSECTION\nRapid");
    let opts = json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true, "coldStart": true });
    let out = engine::run_with(HAAS, &m, &stream, &opts).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    let (p, bs) = (&out.program, blocks(&out.program));
    let changes: Vec<usize> = (0..bs.len()).filter(|&i| has(&bs[i], "M6")).collect();
    assert_eq!(changes.len(), 3, "{p}");
    for &i in &changes {
        let turn = find(&bs, i, |b| letter(b, 'A') && letter(b, 'B'));
        let cool = find(&bs, i, |b| has(b, "M88"));
        let spin = find(&bs, i, |b| has(b, "M3"));
        assert!(turn < cool && cool < spin, "turn {turn}, M88 {cool}, spindle {spin}:\n{p}");
    }
}

#[test]
fn a_cold_start_lifts_z_on_its_n_block_before_it_cancels_the_length_offset() {
    // A changed tool (T1 to T2), then the same tool called again by coldStart alone: the third operation has no TOOL
    // record. With and without a tool change place.
    for xy in ["-500 -20", ""] {
        let opts = json!({ "Units": "mm", "trunnionSetups": "index", "rotaryBrake": true, "coldStart": true, "toolChangeXY": xy });
        let p = engine::run_with(HAAS, &trunnion("B", "tool_rh"), &runs_on(), &opts).expect("posts").program;
        let bs = blocks(&p);
        let spans = later_changes(&bs);
        assert_eq!(spans.len(), 2, "a changed tool and the same tool called again:\n{p}");
        for span in spans {
            assert_lift_before_g49(span, "G53", &p);
        }
        // The lift is the N block itself, the first operation's too: a run started at that N makes it, in absolute
        // mode, before the safe start's G49. No G49 stands between the cut before it and that N.
        let starts: Vec<usize> = (0..bs.len()).filter(|&i| bs[i][0].starts_with('N')).collect();
        assert_eq!(starts.len(), 3, "{p}");
        for &i in &starts {
            assert_eq!(bs[i][1..], ["G90", "G53", "G0", "Z0."], "{p}");
            assert!(has(&bs[i + 1], "G49"), "{p}");
            assert!(!bs[..i].iter().rev().take_while(|b| !has(b, "G1")).any(|b| has(b, "G49")), "a G49 before the N block:\n{p}");
        }
    }
}

#[test]
fn a_cold_start_on_a_machine_with_no_safe_z_is_refused() {
    let mut m = trunnion("B", "tool_rh");
    assert!(m.as_object_mut().and_then(|o| o.remove("safeRetractZ")).is_some(), "the test machine states its safe Z");
    let opts = json!({ "Units": "mm", "trunnionSetups": "clamp", "coldStart": true });
    let e = engine::run_with(HAAS, &m, &three(), &opts).expect_err("refused");
    assert!(e.to_string().contains("coldStart") && e.to_string().contains("safe Z"), "{e}");
}

/// One operation with `head` before its SECTION, on the test trunnion, `extra` over the base options.
fn one(head: &str, extra: serde_json::Value) -> Result<String, String> {
    let s = format!(
        "; HSMW-CNC v1\nPARAM OperationName ONE\n{head}SECTION\nRapid X 0 Y 0 Z 30000\n\
         Feed X 0 Y 0 Z 2000 F 500000\nRapid X 0 Y 0 Z 30000\nENDSECTION\n"
    );
    let mut o = json!({ "Units": "mm", "trunnionSetups": "index" });
    if let serde_json::Value::Object(m) = extra {
        for (k, v) in m {
            o[k] = v;
        }
    }
    engine::run_with(HAAS, &trunnion("B", "tool_rh"), &s, &o).map(|o| o.program).map_err(|e| e.to_string())
}

/// Review of #5646 (the SHOULD-FIX on the untested refusals): each option that coldStart cannot run with is refused by
/// name. Each stream posts without coldStart, so the refusal is coldStart's own.
#[test]
fn a_cold_start_with_an_air_test_a_hand_loaded_tool_or_linked_probing_is_refused() {
    // An air test: no tool and no spindle in the stream.
    let air = "PARAM SpindleSpeed 0\n";
    one(air, json!({ "airTest": true })).expect("an air test alone posts");
    let e = one(air, json!({ "airTest": true, "coldStart": true })).expect_err("refused");
    assert!(e.contains("coldStart") && e.contains("air test"), "{e}");
    // A tool put in by hand.
    let hand = "TOOL 1 FACE50\nPARAM SpindleSpeed 5000\n";
    one(hand, json!({ "toolInSpindle": 1 })).expect("a hand-loaded tool alone posts");
    let e = one(hand, json!({ "toolInSpindle": 1, "coldStart": true })).expect_err("refused");
    assert!(e.contains("coldStart") && e.contains("toolInSpindle"), "{e}");
    // Linked probe operations, on this trunnion.
    one(hand, json!({ "probeLinkSections": true })).expect("the link option alone posts");
    let e = one(hand, json!({ "probeLinkSections": true, "coldStart": true })).expect_err("refused");
    assert!(e.contains("coldStart") && e.contains("probeLinkSections"), "{e}");
}

#[test]
fn a_tool_change_place_on_a_machine_with_no_safe_z_is_refused() {
    let mut m = trunnion("B", "tool_rh");
    assert!(m.as_object_mut().and_then(|o| o.remove("safeRetractZ")).is_some(), "the test machine states its safe Z");
    let opts = json!({ "Units": "mm", "trunnionSetups": "clamp", "toolChangeXY": "-500 -20" });
    let e = engine::run_with(HAAS, &m, &three(), &opts).expect_err("refused");
    assert!(e.to_string().contains("toolChangeXY") && e.to_string().contains("safe Z"), "{e}");
    // The same machine with no tool change place posts: the refusal is toolChangeXY's.
    let opts = json!({ "Units": "mm", "trunnionSetups": "clamp" });
    engine::run_with(HAAS, &m, &three(), &opts).expect("posts without a tool change place");
}
