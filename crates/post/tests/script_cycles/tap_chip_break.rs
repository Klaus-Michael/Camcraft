//! #3482: a rigid tap that breaks the chip. The stream states it as a tap
//! cycle with a peck (`CYCLE TAP ... Q n`). The Fanuc post writes the peck
//! as `Q` on `G84` after `M29 S` (peck rigid tapping), and refuses it by
//! name without its rigid tap option. Each post script that does not
//! declare `tapChipBreak = true` is refused the cycle by the engine, and a
//! floating-holder tap with a peck is refused on each script.
//!
//! Provenance: Fanuc Series 0i-F / 30i-B operator's manual (B-64604EN-2),
//! rigid tapping: `M29 S` before `G84`, the peck rigid tapping cycle
//! `G84 X Y Z R P Q F K`, Q0 means no peck. Read for behaviour only.
//!
//! Gate map: covers assets/posts/fanuc.cps, camcraft_post::post::engine,
//! camcraft_post::post::tap_chip_break.

use camcraft_post::post::engine;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn read(rel: &str) -> String {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn vmc() -> Value {
    serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("vmc machine json")
}

/// One tap section: an M6 x 1 tap at 600 rpm, 15 mm of travel from R 2
/// in pecks of `q` micrometres. The chain is the generator's: each peck
/// backs out to R at the tap feed.
fn stream(word: &str, q: i64) -> String {
    format!(
        r#"; HSMW-CL v1 scale=0.001mm moves=10
PARAM WorkOffset 1
TOOL 15 "TAP M6"
PARAM SpindleSpeed 600
PARAM OperationName Tap1
PARAM ClearancePlane 50
PARAM RetractPlane 10
SECTION
Rapid 14000 14000 10000
Rapid 14000 14000 2000
CYCLE {word} X14000 Y14000 Z-13000 R2000 Q{q} F600000
Feed 14000 14000 -3000 F600000
Feed 14000 14000 2000 F600000
Feed 14000 14000 -8000 F600000
Feed 14000 14000 2000 F600000
Feed 14000 14000 -13000 F600000
Feed 14000 14000 2000 F600000
Rapid 14000 14000 10000
ENDSECTION
"#
    )
}

fn post(script: &str, word: &str, q: i64, options: Value) -> (String, Vec<String>) {
    let out = engine::run_with(&read(script), &vmc(), &stream(word, q), &options).expect("the engine runs");
    (out.program, out.warnings)
}

const FANUC: &str = "assets/posts/fanuc.cps";

#[test]
fn fanuc_writes_the_peck_as_q_on_g84_after_m29() {
    let (p, w) = post(FANUC, "TAP", 5000, json!({ "rigidTapM29": true }));
    assert!(w.is_empty(), "{w:?}\n{p}");
    let lines: Vec<&str> = p.lines().map(str::trim).collect();
    let at = lines.iter().position(|l| l.starts_with("G84 ")).unwrap_or_else(|| panic!("a G84 block:\n{p}"));
    assert_eq!(lines[at], "G84 X14. Y14. Z-13. R2. Q5. F600.", "{p}");
    assert_eq!(lines[at - 1], "M29 S600", "rigid mode is stated on the block before the peck cycle:\n{p}");
    assert_eq!(lines[at - 2], "G99", "{p}");
    // The chain is the cycle's own: no peck is written a second time as moves.
    assert!(!p.contains("G01"), "{p}");
    assert_eq!(p.matches("G84").count(), 1, "{p}");
}

#[test]
fn fanuc_writes_the_peck_in_the_program_unit() {
    let (p, w) = post(FANUC, "TAP", 5080, json!({ "rigidTapM29": true, "Units": "inch" }));
    assert!(w.is_empty(), "{w:?}\n{p}");
    assert!(p.lines().any(|l| l.trim().starts_with("G84 ") && l.contains(" Q0.2 ")), "5.08 mm is Q0.2 in:\n{p}");
}

#[test]
fn fanuc_without_the_rigid_option_refuses_the_peck_by_name() {
    let (p, w) = post(FANUC, "TAP", 5000, json!({}));
    assert!(
        w.iter().any(|m| m.contains("chip-break peck") && m.contains("operation Tap1") && m.contains("rigidTapM29")),
        "{w:?}"
    );
    assert!(!p.contains("G84"), "no tap block is written for the refused cycle:\n{p}");
}

#[test]
fn fanuc_refuses_a_peck_that_rounds_to_q0() {
    let (p, w) = post(FANUC, "TAP", 0, json!({ "rigidTapM29": true }));
    assert!(w.is_empty(), "Q 0 is a plain tap: {w:?}");
    assert!(p.lines().any(|l| l.trim() == "G84 X14. Y14. Z-13. R2. F600."), "{p}");
    // The stream keeps micrometres, so the smallest peck is one output step in mm (Q0.001).
    let (p, w) = post(FANUC, "TAP", 1, json!({ "rigidTapM29": true }));
    assert!(w.is_empty() && p.contains(" Q0.001 "), "{w:?}\n{p}");
    // In an inch program the step is 0.0001 in: 1 micrometre rounds to Q0.
    let (p, w) = post(FANUC, "TAP", 1, json!({ "rigidTapM29": true, "Units": "inch" }));
    assert!(w.iter().any(|m| m.contains("posts as Q0.") && m.contains("no peck")), "{w:?}");
    assert!(!p.contains("G84"), "{p}");
}

/// The plain tap is unchanged by the option and by the flag.
#[test]
fn a_plain_tap_posts_as_before_on_fanuc() {
    for options in [json!({}), json!({ "rigidTapM29": true })] {
        let (p, w) = post(FANUC, "TAP", 0, options);
        assert!(w.is_empty(), "{w:?}");
        assert!(p.lines().any(|l| l.trim() == "G84 X14. Y14. Z-13. R2. F600."), "{p}");
    }
}

/// Each shipped post script but Fanuc: none declares `tapChipBreak`, so the
/// engine refuses the cycle by name whatever the script would write.
#[test]
fn each_post_that_does_not_declare_the_flag_is_refused_by_name() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).expect("assets/posts") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("cps") {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).expect("name").to_owned();
        let text = std::fs::read_to_string(&path).expect("post text");
        let declares = text.lines().any(|l| l.trim_start().starts_with("tapChipBreak = true"));
        assert_eq!(declares, name == "fanuc.cps", "{name}: only the Fanuc post declares tapChipBreak");
        if declares {
            continue;
        }
        // A script that cannot run this mill stream at all has refused it another way.
        let Ok(out) = engine::run_with(&text, &vmc(), &stream("TAP", 5000), &json!({})) else { continue };
        seen += 1;
        assert!(
            out.warnings.iter().any(|m| m.contains("operation Tap1: is a chip-break tap") && m.contains("does not declare tapChipBreak")),
            "{name}: {:?}",
            out.warnings
        );
    }
    assert!(seen >= 10, "the mill posts ran: {seen}");
}

/// A plain tap through the same scripts gets no chip-break refusal.
#[test]
fn a_plain_tap_gets_no_chip_break_refusal_on_another_post() {
    let (_, w) = post("assets/posts/haas.cps", "TAP", 0, json!({}));
    assert!(!w.iter().any(|m| m.contains("chip-break")), "{w:?}");
}

/// A floating holder does not hold the tap to the spindle: refused on each
/// script, the Fanuc post (which declares the flag) included.
#[test]
fn a_floating_tap_with_a_peck_is_refused_on_each_script() {
    for script in [FANUC, "assets/posts/linuxcnc.cps", "assets/posts/heidenhain.cps"] {
        let (_, w) = post(script, "FLOATINGTAP", 5000, json!({ "rigidTapM29": true }));
        assert!(w.iter().any(|m| m.contains("floating-holder tap with a chip-break peck")), "{script}: {w:?}");
        let (_, w) = post(script, "FLOATINGTAP", 0, json!({ "rigidTapM29": true }));
        assert!(!w.iter().any(|m| m.contains("chip-break")), "{script}: {w:?}");
    }
}

/// Q is modal on the control until G80 (B-64604EN-2/01, 5.2.3). The hop
/// law closes a group at each move to another hole, so a group stays open
/// only for a second cycle record at the same hole. A plain tap there after
/// a chip-break tap, with the same Z and R, must close the peck cycle and
/// state a new G84 with no Q: a bare `X Y` block would inherit the peck.
/// The post holds this through the Q in its cycle signature.
#[test]
fn a_plain_tap_after_a_chip_break_tap_closes_the_modal_q() {
    let two = r#"; HSMW-CL v1 scale=0.001mm moves=10
PARAM WorkOffset 1
TOOL 15 "TAP M6"
PARAM SpindleSpeed 600
PARAM OperationName Tap1
PARAM ClearancePlane 50
PARAM RetractPlane 10
SECTION
Rapid 14000 14000 10000
Rapid 14000 14000 2000
CYCLE TAP X14000 Y14000 Z-13000 R2000 Q5000 F600000
Feed 14000 14000 -3000 F600000
Feed 14000 14000 2000 F600000
Feed 14000 14000 -8000 F600000
Feed 14000 14000 2000 F600000
Feed 14000 14000 -13000 F600000
Feed 14000 14000 2000 F600000
CYCLE TAP X14000 Y14000 Z-13000 R2000 Q0 F600000
Feed 14000 14000 -13000 F600000
Feed 14000 14000 2000 F600000
Rapid 14000 14000 10000
ENDSECTION
"#;
    let out = engine::run_with(&read(FANUC), &vmc(), two, &json!({ "rigidTapM29": true })).expect("the engine runs");
    let p = out.program;
    assert!(out.warnings.is_empty(), "{:?}\n{p}", out.warnings);
    let lines: Vec<&str> = p.lines().map(str::trim).collect();
    let first = lines.iter().position(|l| *l == "G84 X14. Y14. Z-13. R2. Q5. F600.").unwrap_or_else(|| panic!("the peck block:\n{p}"));
    let second = lines.iter().position(|l| *l == "G84 X14. Y14. Z-13. R2. F600.").unwrap_or_else(|| panic!("a new G84 with no Q for the plain tap:\n{p}"));
    assert!(second > first, "{p}");
    assert!(lines[first + 1..second].contains(&"G80"), "the peck cycle is closed before the plain tap:\n{p}");
    assert!(!lines.contains(&"X14. Y14."), "the plain tap does not ride the modal peck cycle:\n{p}");
}
