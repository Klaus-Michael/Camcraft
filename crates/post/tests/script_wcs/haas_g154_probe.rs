//! #1979: a Haas probe operation in a setup at a G154 work offset. A probe
//! Set writes G54-G59 only (`G10 L2 P1`-`P6`): measured in G154 Pn it would
//! overwrite a G54-G59 offset (perhaps another fixture's zero) and leave Pn
//! uncorrected while the program cuts in it, so a Set there is refused by
//! name until `G10 L20` is built. Report and stop (measure only, no G10)
//! posts in every G154 offset.
//!
//! Provenance: Haas Mill Operator's Manual 96-8000 rev Y (December 2009,
//! public, haascnc.com): G154 p. 188, G10 p. 137-138 (L2 P1-P6 for
//! G54-G59, L20 P1-P99 for G154).
//!
//! Gate map (#1979): covers assets/posts/haas.cps (onProbeResult).

use camcraft_post::post::engine;
use serde_json::{json, Value};

const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");
/// The recorded probe stream (bore probe, FOUND SET 1 = write G55).
const PROBE: &str = include_str!("../recorded/streams/probe.cnc");
const AT_G54: &str = "PARAM WorkOffset 1.000000\n";
const SET: &str = "FOUND SET 1 ";
const CONFIRM: &str = "FOUND CONFIRM ";

/// The probe stream measured in 1-based work offset `n`; `set` keeps its
/// Set (write G55), else it reports and stops.
fn at(n: u32, set: bool) -> String {
    assert!(PROBE.contains(AT_G54) && PROBE.contains(SET), "the recorded stream measures in G54 and sets G55");
    let s = PROBE.replace(AT_G54, &format!("PARAM WorkOffset {n}\n"));
    if set { s } else { s.replace(SET, CONFIRM) }
}

fn post(n: u32, set: bool, options: &Value) -> Result<engine::PostOutput, String> {
    engine::run_with(HAAS, &Value::Null, &at(n, set), options).map_err(|e| e.to_string())
}

fn has_line(program: &str, word: &str) -> bool {
    program.lines().any(|l| l == word || l.split_whitespace().any(|w| w == word))
}

/// A Set measured in G154 P1, P19 and P99 is refused, naming the operation,
/// the measured offset, the G54-G59 offset it would move, and what to do instead.
#[test]
fn a_set_measured_in_a_g154_offset_is_refused_by_name() {
    for n in [7, 25, 105] {
        let p = n - 6;
        let e = post(n, true, &Value::Null).expect_err("a Set in G154 is refused");
        for part in ["probe operation Probe1", &format!("measures in G154 P{p}") as &str, "move G55", &format!("leave G154 P{p} uncorrected"), "G10 L20", "report and stop", "G54-G59"] {
            assert!(e.contains(part), "offset {n}: {part:?} in {e}");
        }
    }
}

/// Report and stop posts in every G154 range end: the offset is selected,
/// the deviation is reported and the program stops, and no offset is
/// written. Inch posts the same way.
#[test]
fn report_and_stop_posts_in_a_g154_offset() {
    for (n, word) in [(7, "G154 P1"), (26, "G154 P20"), (27, "G154 P21"), (105, "G154 P99")] {
        for units in ["mm", "inch"] {
            let out = post(n, false, &json!({ "Units": units })).unwrap_or_else(|e| panic!("offset {n} {units}: {e}"));
            assert!(out.warnings.is_empty(), "offset {n} {units}: {:?}", out.warnings);
            let nc = &out.program;
            assert!(nc.lines().any(|l| l == word), "{word} on its own line:\n{nc}");
            assert!(!nc.contains("G10 "), "no offset write:\n{nc}");
            assert!(nc.contains("#3006=1(CHECK"), "the report stops for the operator:\n{nc}");
            assert!(!["G54", "G55", "G56", "G57", "G58", "G59"].iter().any(|w| has_line(nc, w)), "never G54-G59:\n{nc}");
        }
    }
}

/// Report and stop in G154 P19 is the G54 program but for the offset's own
/// words: the operation title and the selection word (its own line).
#[test]
fn report_and_stop_in_g154_differs_from_g54_only_in_the_offset() {
    let g54 = post(1, false, &Value::Null).expect("G54").program;
    let p19 = post(25, false, &Value::Null).expect("G154 P19").program;
    let a: Vec<String> = g54.lines().map(|l| l.replace(" - G54)", " - OFFSET)").replace(" G54", "")).collect();
    let b: Vec<String> = p19.lines().filter(|l| *l != "G154 P19").map(|l| l.replace(" - G154 P19)", " - OFFSET)")).collect();
    assert_eq!(a, b, "G54:\n{g54}\nG154 P19:\n{p19}");
}

/// A Set measured in G54-G59 still posts its G10 from the measured
/// offset's own register.
#[test]
fn a_set_in_g54_to_g59_still_writes() {
    for (n, x) in [(1, 5221), (6, 5321)] {
        let out = post(n, true, &Value::Null).expect("posts");
        let want = format!("G10 L2 P2 X[#{x}+#190] Y[#{}+#191]", x + 1);
        assert!(out.program.lines().any(|l| l == want), "offset {n}: {want}\n{}", out.program);
    }
}

/// One past P99 is refused by name: the engine's counted warning, which
/// blocks the post (the app writes no program while a warning stands).
#[test]
fn one_past_g154_p99_is_refused() {
    let out = engine::run(HAAS, &Value::Null, &at(106, false)).expect("the engine runs");
    assert!(
        out.warnings.iter().any(|w| w.contains("uses work offset 106") && w.contains("1-105")),
        "{:?}",
        out.warnings
    );
}
