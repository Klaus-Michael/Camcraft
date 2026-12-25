//! A touch probe kept on through probing, on a classic Haas with an A B
//! trunnion (haas.cps). probeArmedMoves writes every move of a touch-probe
//! operation as a G31 with M78, so the control alarms if anything touches
//! the probe; a solved simultaneous section keeps its inverse-time F as G93
//! G31. probeLinkSections runs a touch-probe operation on from the last when
//! it starts where that one was planned to end, on the table that one left:
//! no lift, no index, no move to its first point, the probe left on. Off,
//! the default, posts as before.
//!
//! Provenance: the Haas Mill Operator's Manual 96-8000 rev V (G31 feeds
//! X Y Z A B until the skip signal; M78 alarms if a skip signal is found;
//! G93 inverse time); our own made-up streams (round numbers, no real
//! machine's data) on the AB test trunnion.
//!
//! Gate map: covers haas.cps (moveBlock, armedForm, probeArm, probeDisarm,
//! linkJudge, tNear, startPreamble, trunFor, solvedMove, xyFirst, onClose),
//! post::engine.

use crate::ab_trunnion_pass::{blocks, num, trunnion};
use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::{json, Value};

const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");

/// A touch-probe operation's parameters: tool 7, put in the spindle by hand.
fn op(name: &str) -> String {
    format!(
        "PARAM OperationName {name}\nPARAM ToolDiameter 4.000000\nPARAM ToolKind Touch probe\n\
         PARAM SpindleSpeed 0.000000\nPARAM WorkOffset 1.000000\nPARAM OriginX 0.000000\n\
         PARAM OriginY 0.000000\nPARAM OriginZ 0.000000\nPARAM ClearancePlane 40.000000\n\
         PARAM RetractPlane 40.000000\nTOOL 7 PROBE-4\n"
    )
}

/// A Z touch at (x, y) mm, the face expected at Z 18; it starts and ends at Z 30.
fn stop(name: &str, x: i64, y: i64) -> String {
    let (x, y) = (x * 1000, y * 1000);
    format!(
        "{}SECTION\nRapid X {x} Y {y} Z 30000\nGUARD {x} {y} 20000 F 120000\n\
         TOUCH {x} {y} 16000 EXPECT {x} {y} 18000 F 30000 M 0\n\
         RETREAT 0 0 2000 EXPECT {x} {y} 20000 F 60000\nGUARD {x} {y} 30000 F 120000\n\
         FOUND CONFIRM TOL 500 AXIS Z 18000 0\nENDSECTION\n",
        op(name)
    )
}

/// A simultaneous section with the probe held at (10, 5, 30), the tool axis
/// from upright through `axes` (the stream's A B C, degrees).
fn turn(name: &str, axes: &[[i64; 3]]) -> String {
    turn_at(name, [10, 5, 30], axes)
}

/// As [`turn`], the probe held at `at` (mm).
fn turn_at(name: &str, at: [i64; 3], axes: &[[i64; 3]]) -> String {
    let [x, y, z] = at.map(|v| v * 1000);
    let mut s = format!("{}PARAM SectionMode simultaneous 5-axis\nSECTION\nRapid X {x} Y {y} Z {z} A 0 B 0 C 0\n", op(name));
    for [a, b, c] in axes {
        s += &format!("Feed X {x} Y {y} Z {z} A {} B {} C {} F 120000\n", a * 1000, b * 1000, c * 1000);
    }
    s + "ENDSECTION\n"
}

/// A touch, a turn out and back to upright, a touch where the turn ended,
/// then a touch somewhere else. Upright, a stated C turns the platter, so
/// the turn comes back at C0: the table the touches stand on.
fn chain() -> String {
    format!(
        "; HSMW-CNC v1\n{}{}{}{}",
        stop("Probe1", 10, 5),
        turn("Turn", &[[0, 20, -90], [0, 0, 0]]),
        stop("Probe2", 10, 5),
        stop("Probe3", -10, 5)
    )
}

/// The program for `text` on machine `m`, the probing options above `extra`.
fn run_on(m: &Value, text: &str, extra: Value) -> Result<engine::PostOutput, String> {
    let mut o = json!({
        "Units": "mm", "probeSkipZ": "length", "probeOn": "G65 P9832", "probeOff": "G65 P9833",
        "probeTouchVar": 800, "probeResultVar": 890, "probeSkipAlarm": "mcode", "toolInSpindle": 7,
        "trunnionSetups": "index", "rotaryBrake": true
    });
    if let Value::Object(m) = extra {
        for (k, v) in m {
            o[k] = v;
        }
    }
    engine::run_with(HAAS, m, text, &o).map_err(|e| e.to_string())
}

fn post(text: &str, extra: Value) -> Result<String, String> {
    let (program, warnings) = run(text, extra)?;
    assert!(warnings.is_empty(), "{warnings:?}\n{program}");
    Ok(program)
}

/// The program and the post's warnings, on the B trunnion.
fn run(text: &str, extra: Value) -> Result<(String, Vec<String>), String> {
    let out = run_on(&trunnion("B", "tool_rh"), text, extra)?;
    Ok((out.program, out.warnings))
}

fn head(w: &[String], h: &[&str]) -> bool {
    w.len() >= h.len() && w[..h.len()] == *h
}

fn count(b: &[Vec<String>], h: &[&str]) -> usize {
    b.iter().filter(|w| head(w, h)).count()
}

/// The program's lines from operation `name`'s comment to the next operation's.
fn section<'a>(p: &'a str, name: &str) -> Vec<&'a str> {
    let lines: Vec<&str> = p.lines().collect();
    let s = lines.iter().position(|l| l.starts_with(&format!("(OPERATION: {name} "))).unwrap_or_else(|| panic!("{name}:\n{p}"));
    let e = lines[s + 1..].iter().position(|l| l.starts_with("(OPERATION:")).map_or(lines.len(), |k| s + 1 + k);
    lines[s..e].to_vec()
}

#[test]
fn armed_every_move_of_a_probe_operation_is_a_g31_that_alarms_on_a_touch() {
    let p = post(&chain(), json!({ "probeArmedMoves": "g93", "probeArmedFeed": 2000 })).expect("posts");
    let b = blocks(&p);
    let is = |w: &[String], s: &str| w.iter().any(|t| t == s);
    // The only G0 and G1 blocks left: the G53 lifts, the A B indexes and the back-offs after a touch.
    for w in b.iter().filter(|w| is(w, "G0") || is(w, "G1")) {
        let index = w[0] == "G0" && w[1..].iter().all(|t| t.starts_with('A') || t.starts_with('B'));
        assert!(head(w, &["G53", "G0"]) || index || head(w, &["G91", "G1"]), "{w:?} in\n{p}");
    }
    // Every G31 alarms: M78 on a move, M79 on a touch (one per stop).
    let g31: Vec<&Vec<String>> = b.iter().filter(|w| is(w, "G31")).collect();
    assert!(g31.iter().all(|w| w.last().is_some_and(|t| t == "M78" || t == "M79")), "{p}");
    assert_eq!(g31.iter().filter(|w| is(w, "M79")).count(), 3, "{p}");
    // A positioning move at the armed feed, a guarded one at its own.
    let mut feeds: Vec<&str> = g31.iter().filter(|w| num(w, 'A').is_none() && is(w, "M78")).filter_map(|w| w.iter().find(|t| t.starts_with('F')).map(String::as_str)).collect();
    feeds.sort_unstable();
    feeds.dedup();
    assert_eq!(feeds, ["F120.", "F2000."], "{p}");
    // The solved section: G93 G31 with A and B, the brakes released before it and set after.
    let first = b.iter().position(|w| head(w, &["G93", "G31"])).unwrap_or_else(|| panic!("no G93 G31:\n{p}"));
    let last = b.iter().rposition(|w| is(w, "G31") && num(w, 'B').is_some()).expect("a solved G31");
    assert!(b[first - 2] == ["M11"] && b[first - 1] == ["M13"], "{p}");
    assert!(b[last + 1] == ["G94"] && b[last + 2] == ["M10"] && b[last + 3] == ["M12"], "{p}");
    assert!(b[first..=last].iter().all(|w| is(w, "G31") && num(w, 'A').is_some() && is(w, "M78")), "{p}");
    // On once, before the first G31; off once, after the last and before the home.
    assert_eq!((count(&b, &["G65", "P9832"]), count(&b, &["G65", "P9833"])), (1, 1), "{p}");
    let at = |h: &[&str]| b.iter().position(|w| head(w, h)).unwrap_or_else(|| panic!("{h:?}:\n{p}"));
    let g31_at: Vec<usize> = b.iter().enumerate().filter(|(_, w)| is(w, "G31")).map(|(i, _)| i).collect();
    assert!(at(&["G65", "P9832"]) < g31_at[0] && at(&["G65", "P9833"]) > g31_at[g31_at.len() - 1], "{p}");
    // Off before the home at the end. Each later operation also lifts with G91 G28 Z0
    // before it cancels G49 (#4372, #6625), the probe still on: a Z-only lift away from
    // the part, never a move at it.
    let homes: Vec<usize> = b.iter().enumerate().filter(|(_, w)| head(w, &["G91", "G28"])).map(|(i, _)| i).collect();
    let (last_home, lifts) = homes.split_last().unwrap_or_else(|| panic!("no home:\n{p}"));
    assert!(at(&["G65", "P9833"]) < *last_home, "{p}");
    assert!(lifts.iter().all(|&i| b[i] == ["G91", "G28", "Z0"]), "a lift that is not Z only:\n{p}");
    // A probe never moves with the spindle turning: nothing starts the spindle.
    let spindle = |w: &Vec<String>| is(w, "M3") || is(w, "M4") || w.iter().any(|t| t.len() > 1 && t.starts_with('S') && t[1..].chars().all(|c| c.is_ascii_digit()));
    assert!(!b.iter().any(spindle), "the spindle starts in a probe program:\n{p}");
}

#[test]
fn off_is_the_default_and_posts_as_before() {
    let unset = post(&chain(), json!({})).expect("posts");
    let off = post(&chain(), json!({ "probeArmedMoves": "off", "probeLinkSections": false })).expect("posts");
    assert_eq!(unset, off);
    // Every operation lifts and indexes, and each stop switches the probe on and off.
    let b = blocks(&unset);
    assert_eq!(count(&b, &["G53", "G0"]), 4, "{unset}");
    assert_eq!((count(&b, &["G65", "P9832"]), count(&b, &["G65", "P9833"])), (3, 3), "{unset}");
    assert!(count(&b, &["G93", "G1"]) == 1 && !b.iter().any(|w| w.iter().any(|t| t == "G31") && num(w, 'A').is_some()), "{unset}");
}

#[test]
fn armed_refuses_what_it_cannot_guard() {
    let err = |text: &str, extra: Value| post(text, extra).expect_err("refused");
    let e = err(&chain(), json!({ "probeArmedMoves": "g93" }));
    assert!(e.contains("probeArmedFeed"), "{e}");
    let e = err(&chain(), json!({ "probeArmedMoves": "g94", "probeArmedFeed": 2000 }));
    assert!(e.contains("probeArmedMoves") && e.contains("g94"), "{e}");
    let arc = format!(
        "; HSMW-CNC v1\n{}SECTION\nRapid X 10000 Y 0 Z 30000\nArc CCW X 0 Y 10000 Z 30000 F 120000 I 0 J 0\nENDSECTION\n",
        op("Arc")
    );
    let armed = json!({ "probeArmedMoves": "g93", "probeArmedFeed": 2000 });
    let e = err(&arc, armed.clone());
    assert!(e.contains("an arc"), "{e}");
    // A canned cycle: its moves are the control's.
    let cycle = format!(
        "; HSMW-CNC v1\n{}SECTION\nRapid X 10000 Y 5000 Z 30000\nCYCLE DRILL X 10000 Y 5000 Z 0 R 11000 ENTRY 10000 Q 0 P 500 F 1\nENDSECTION\n",
        op("Cycle")
    );
    let e = err(&cycle, armed.clone());
    assert!(e.contains("a canned cycle"), "{e}");
    // A move that turns a 4th axis A: G93 G1 pieces, not a G31.
    let hrt = machine::mirror(&parse_mch(include_str!("../../../../assets/machines/haas-vf2-hrt210.mch")).expect("VF-2 + HRT210"));
    let turn_a = format!(
        "; HSMW-CNC v1\n{}SECTION\nRapid X 10000 Y 0 Z 30000 A 0 B 0 C 0\nFeed X 10000 Y 0 Z 30000 A 10000 B 0 C 0 F 120000\nENDSECTION\n",
        op("TurnA")
    );
    let e = run_on(&hrt, &turn_a, armed.clone()).expect_err("refused");
    assert!(e.contains("a move that turns A"), "{e}");
    // A pending cutter comp: a G31 takes none (96-8000 rev V), so the comp is refused by name and the move
    // posts guarded without it.
    let comp = format!(
        "; HSMW-CNC v1\n{}SECTION\nRapid X 10000 Y 0 Z 30000\nCOMP LEFT 2000\nFeed X 20000 Y 0 Z 30000 F 120000\nENDSECTION\n",
        op("Comp")
    );
    let out = run_on(&trunnion("B", "tool_rh"), &comp, armed).expect("posts");
    assert!(out.warnings.iter().any(|w| w.contains("not a protected probe move")), "{:?}\n{}", out.warnings, out.program);
    assert!(!out.program.lines().any(|l| l.contains("G31") && (l.contains("G41") || l.contains("G42"))), "{}", out.program);
}

#[test]
fn linked_a_probe_operation_where_the_last_ended_runs_on_with_the_probe_on() {
    let p = post(&chain(), json!({ "probeLinkSections": true })).expect("posts");
    let b = blocks(&p);
    // Lifted once to start the run and once where it breaks; the probe on and off once for each run.
    assert_eq!(count(&b, &["G53", "G0"]), 2, "{p}");
    assert_eq!((count(&b, &["G65", "P9832"]), count(&b, &["G65", "P9833"])), (2, 2), "{p}");
    let moves = |s: &[&str]| s.iter().filter(|l| l.starts_with("G0 ") || l.starts_with("G53") || l.starts_with("G65")).count();
    // The turn starts at the touch's end on the table the touch left: straight into G93.
    let t = section(&p, "Turn");
    assert!(moves(&t) == 0 && t.iter().any(|l| l.starts_with("G93 G1")), "{t:#?}");
    // The touch where the turn ended: no lift, no index, no move to its first point.
    let s = section(&p, "Probe2");
    assert!(moves(&s) == 0 && s.iter().filter(|l| l.starts_with("G31")).count() == 3, "{s:#?}");
    // A touch somewhere else: the probe off, the lift and the index, then on again for its touch.
    let s = section(&p, "Probe3");
    let at = |h: &str| s.iter().position(|l| l.starts_with(h)).unwrap_or_else(|| panic!("{h}: {s:#?}"));
    assert!(at("G65 P9833") < at("G53 G0 Z") && at("G53 G0 Z") < at("G0 A0. B0.") && at("G0 A0. B0.") < at("G65 P9832"), "{s:#?}");
}

#[test]
fn linked_never_runs_on_from_a_back_off_whose_start_is_where_the_stylus_tripped() {
    // #5629: the touch is expected at Z18, but the trip check accepts a trip 0.5 mm off (Z17.75 say), and the
    // back-off is +2 from there (Z19.75). With no protected move after it, the tool's Z is not known: the turn
    // planned from Z20 must lift, index and move to its first point, not run on.
    let first = stop("Probe1", 10, 5).replace("GUARD 10000 5000 30000 F 120000\n", "");
    let next = turn("Turn", &[[0, 20, -90], [0, 0, 0]]).replace("Z 30000", "Z 20000");
    let p = post(&format!("; HSMW-CNC v1\n{first}{next}"), json!({ "probeLinkSections": true })).expect("posts");
    let t = section(&p, "Turn");
    let at = |h: &str| t.iter().position(|l| l.starts_with(h)).unwrap_or_else(|| panic!("{h}: {t:#?}"));
    assert!(at("G53 G0 Z") < at("G93 G1"), "{t:#?}");
    // The run ends at the touch-probe operation: the probe goes off before the turn's operation starts.
    let b = blocks(&p);
    assert_eq!((count(&b, &["G65", "P9832"]), count(&b, &["G65", "P9833"])), (1, 1), "{p}");
    let off = p.find("G65 P9833").expect("probe off");
    assert!(off < p.find("(OPERATION: Turn ").expect("turn"), "{p}");
}

#[test]
fn linked_a_touch_after_a_turn_that_leaves_the_platter_turned_indexes_first() {
    // Back upright at C-90 the platter stays turned, so the upright touch at B0 is not where the turn ended. Off
    // the platter's axis (10, 5) the touch's point has moved too; on it (0, 0) only the table's B words say so.
    for (x, y) in [(10, 5), (0, 0)] {
        let text = format!(
            "; HSMW-CNC v1\n{}{}{}",
            stop("Probe1", x, y),
            turn_at("Turn", [x, y, 30], &[[0, 20, -90], [0, 0, -90]]),
            stop("Probe2", x, y)
        );
        let p = post(&text, json!({ "probeLinkSections": true })).expect("posts");
        let s = section(&p, "Probe2");
        let at = |h: &str| s.iter().position(|l| l.starts_with(h)).unwrap_or_else(|| panic!("({x}, {y}) {h}: {s:#?}"));
        assert!(at("G65 P9833") < at("G53 G0 Z") && at("G53 G0 Z") < at("G0 A0. B0.") && at("G0 A0. B0.") < at("G65 P9832"), "({x}, {y}): {s:#?}");
    }
}

#[test]
fn linked_an_upright_operation_after_a_turn_to_b360_stays_at_b360() {
    let mut sweep: Vec<[i64; 3]> = (0..=8).map(|k| [0, 10, -90 + 45 * k]).collect();
    sweep.push([0, 0, 360]); // upright, a stated C turns the platter: C360 is the whole turn
    let text = format!("; HSMW-CNC v1\n{}{}{}", stop("Probe1", 10, 5), turn("Round", &sweep), stop("Probe2", 10, 5));
    let off = post(&text, json!({})).expect("posts");
    let on = post(&text, json!({ "probeLinkSections": true })).expect("posts");
    let b = blocks(&on);
    let last = b.iter().rev().find(|w| w.iter().any(|t| t == "G1") && num(w, 'B').is_some()).and_then(|w| num(w, 'B')).expect("a solved B");
    assert!((last.abs() - 360.0).abs() < 1e-9, "the turn ends at B{last}:\n{on}");
    // Off, the upright touch indexes to B0: a whole turn back. Linked, it runs on at B360.
    assert!(section(&off, "Probe2").contains(&"G0 A0. B0."), "{off}");
    let s = section(&on, "Probe2");
    let home = s.iter().position(|l| l.starts_with("G91 G28")).unwrap_or(s.len());
    assert!(!s[..home].iter().any(|l| l.starts_with("G0 ") || l.starts_with("G53")), "{on}");
}

#[test]
fn linked_a_solved_section_on_a_moved_pivot_is_refused_as_unlinked() {
    // Review of #5629: the turn states OriginX 1 and starts at X11, so its solved first point is (10, 5, 30), where
    // the touch ended, but G54's pivot image stands 1 from where it stood in the touch's operation. Unlinked, the
    // post refuses that; a link skips only the lift, the turn and the approach.
    let next = turn("Turn", &[[0, 20, -90], [0, 0, 0]])
        .replace("PARAM OriginX 0.000000", "PARAM OriginX 1.000000")
        .replace("X 10000 Y 5000", "X 11000 Y 5000");
    let text = format!("; HSMW-CNC v1\n{}{next}", stop("Probe1", 10, 5));
    let off = post(&text, json!({})).expect_err("unlinked, the moved pivot is refused");
    assert!(off.contains("from where it stood in operation"), "{off}");
    assert_eq!(post(&text, json!({ "probeLinkSections": true })), Err(off));
}

#[test]
fn linked_a_solved_section_that_turns_the_setup_keeps_trunnion_setups_refuse() {
    // Review of #5629: a part turn of 90 degrees about Z and the first point at (-5, 10) in the part's frame, so the
    // solved first point is again where the touch ended. trunnionSetups refuse refuses the turned setup, linked or not.
    // The turn states no C: a C at the platter's pole in a turned setup is refused earlier, by the trunnion pass.
    let next = turn("Turn", &[[0, 20, 0], [0, 0, 0]])
        .replace("PARAM SectionMode", "PARAM PartTurn 0 -1 0 1 0 0 0 0 1\nPARAM PartShift 0 0 0\nPARAM SectionMode")
        .replace("X 10000 Y 5000", "X -5000 Y 10000");
    let text = format!("; HSMW-CNC v1\n{}{next}", stop("Probe1", 10, 5));
    let off = post(&text, json!({ "trunnionSetups": "refuse" })).expect_err("unlinked, the turned setup is refused");
    assert!(off.contains("set the post option trunnionSetups to index"), "{off}");
    assert_eq!(post(&text, json!({ "probeLinkSections": true, "trunnionSetups": "refuse" })), Err(off));
}

#[test]
fn linked_an_indexed_section_on_a_moved_pivot_is_refused_as_unlinked() {
    // The other way into a link (trunFor) judges the frame first too: an upright touch on OriginX 1 that starts at
    // X11, planned at (10, 5, 30) where the last touch ended, names the moved pivot, linked or not.
    let next = stop("Probe2", 11, 5).replace("PARAM OriginX 0.000000", "PARAM OriginX 1.000000");
    let text = format!("; HSMW-CNC v1\n{}{next}", stop("Probe1", 10, 5));
    let (_, off) = run(&text, json!({})).expect("posts, the section refused by name");
    assert!(off.iter().any(|w| w.contains("from where it stood in operation")), "{off:?}");
    let (_, on) = run(&text, json!({ "probeLinkSections": true })).expect("posts");
    assert_eq!(on, off);
}

/// A program's blocks: the words before any comment, `%` and empty lines dropped.
fn words(p: &str) -> Vec<Vec<&str>> {
    p.lines()
        .map(|l| l.split('(').next().unwrap_or("").split_whitespace().collect::<Vec<_>>())
        .filter(|b| !b.is_empty() && b[0] != "%")
        .collect()
}

/// The block is `w`, an N word in front of it aside.
fn is(b: &[&str], w: &[&str]) -> bool {
    b.iter().skip_while(|x| x.starts_with('N')).copied().eq(w.iter().copied())
}

#[test]
fn cold_a_probe_left_on_goes_off_before_the_next_operations_n_and_each_operation_arms_its_own() {
    // Review of #5646 (the SHOULD-FIX on coldStart's N): under coldStart a run can start at any operation's N after a
    // reset, so the probe is off there. A probe that probeArmedMoves left on at the last operation's end goes off
    // before that N (the probe off block is the last operation's tail, never the N block), and each operation
    // switches its own probe on before its first G31.
    // The second operation calls its tool, or runs on with the probe already in the spindle (no TOOL record).
    // Outside audit of #5646: with showSequenceNumbers op-start the probe off block took an N too, so the operation had
    // two. Each mode gives the same program: one N for each operation, on its lift.
    for second in [stop("Probe2", -10, 5), stop("Probe2", -10, 5).replace("TOOL 7 PROBE-4\n", "")] {
        let text = format!("; HSMW-CNC v1\n{}{second}", stop("Probe1", 10, 5));
        let [off, op_start] = ["off", "op-start"].map(|numbers| cold_probe_case(&text, numbers));
        assert_eq!(off, op_start, "the N of a cold start does not depend on op-start numbering");
    }
}

/// Posts `text` cold with `numbers` as showSequenceNumbers, checks its N blocks and its probe, and returns the program.
fn cold_probe_case(text: &str, numbers: &str) -> String {
    let opts = json!({
        "probeArmedMoves": "g93", "probeArmedFeed": 2000, "coldStart": true, "toolInSpindle": 0,
        "showSequenceNumbers": numbers
    });
    let p = post(text, opts).expect("posts");
    let bs = words(&p);
    let starts: Vec<usize> = (0..bs.len()).filter(|&i| bs[i][0].starts_with('N')).collect();
    assert_eq!(starts.len(), 2, "one N per operation:\n{p}");
    for (k, &n) in starts.iter().enumerate() {
        assert_eq!(bs[n][1..], ["G90", "G53", "G0", "Z0."], "the N block is the lift:\n{p}");
        let end = starts.get(k + 1).copied().unwrap_or(bs.len());
        let first = (n..end).find(|&i| bs[i].contains(&"G31"));
        let first = first.unwrap_or_else(|| panic!("no G31 after N:\n{p}"));
        assert!((n..first).any(|i| is(&bs[i], &["G65", "P9832"])), "operation {} arms no probe before its first G31:\n{p}", k + 1);
        assert!(!(n..first).any(|i| is(&bs[i], &["G65", "P9833"])), "a probe off inside the cold start:\n{p}");
    }
    let off = (0..starts[1]).rev().find(|&i| is(&bs[i], &["G65", "P9833"]));
    assert!(off.is_some_and(|i| i > starts[0]), "the first probe goes off before the second operation's N:\n{p}");
    p
}
