//! #7285: the tests of the published-specification check (`machine_specs.rs`): the shipped files
//! against `testdata/machine-specs/published.json`, and small self-made machine files and tables
//! that show each rule of the check (a wrong travel, units, the printed precision, variants, the
//! files with no stroke or housing, a value the table lacks).
//!
//! Provenance: our own contract; the machine files below are written for these tests and copy no
//! vendor file; the shipped table's values come from the public maker documents it cites.
//! Gate map (M4.4): covers post::machine.

use super::machine_specs::{check, parse_printed, read_table, Finding, Printed};
use std::path::{Path, PathBuf};

/// The gaps the shipped files have today against the table, each tied to its open issue. The
/// shipped test requires exactly these: a new disagreement fails it, and so does a fix (the fix
/// removes its entries here, in its own change). The Haas VF-2 strokes (#7247), the Tormach
/// PCNC 770 spindle nose (#7251) and the DT-1, Mini Mill and VF-2SS YT strokes (#8057) were fixed
/// on main; the entries below are from the second and third slices.
const OPEN_GAPS: &[(&str, &str, &str)] = &[
    // DN Solutions publishes an X travel of 1050 mm for the DNM 5700; the files state 1020 mm.
    ("doosan-dnm-3axis.mch", "travel_x", "#7921"),
    ("doosan-dnm-3axis.mch", "stroke_x", "#7921"),
    ("doosan-dnm.mch", "travel_x", "#7921"),
    ("doosan-dnm.mch", "stroke_x", "#7921"),
    // Haas prints 800 ipm rapids and 650 ipm cutting for the Mini Mill; the file states 400 ipm.
    ("haas-mini-mill.mch", "rapid_x", "#8058"),
    ("haas-mini-mill.mch", "rapid_y", "#8058"),
    ("haas-mini-mill.mch", "rapid_z", "#8058"),
    ("haas-mini-mill.mch", "max_feed_x", "#8058"),
    ("haas-mini-mill.mch", "max_feed_y", "#8058"),
    ("haas-mini-mill.mch", "max_feed_z", "#8058"),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn shipped_text(name: &str) -> String {
    let path = root().join("assets/machines").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn the_shipped_machine_files_agree_with_the_published_table_but_for_the_open_gaps() {
    let json = std::fs::read_to_string(root().join("testdata/machine-specs/published.json")).expect("the table");
    let table = read_table(&json).unwrap_or_else(|e| panic!("{e}"));
    let found = check(&table, &shipped_text);
    let known = |f: &Finding| OPEN_GAPS.iter().any(|(file, q, _)| (*file, *q) == (f.file.as_str(), f.quantity.as_str()));
    let new: Vec<&str> = found.iter().filter(|f| !known(f)).map(|f| f.text.as_str()).collect();
    assert!(new.is_empty(), "a shipped machine file disagrees with its published value:\n{}", new.join("\n"));
    for (file, q, issue) in OPEN_GAPS {
        assert!(
            found.iter().any(|f| (f.file.as_str(), f.quantity.as_str()) == (*file, *q)),
            "{file}: {q} is no longer a gap, so {issue} looks fixed: remove it from OPEN_GAPS"
        );
    }
}

const TABLE: &str = r#"{
 "sources": [{"id":"s1","title":"Spec sheet","edition":"07/21","published":"https://example.com/spec.pdf"}],
 "machines": [{"file":"a.mch","model":"Test Mill","variant":"A"},{"file":"b.mch","model":"Test Mill","variant":"B"}],
 "values": [
  {"model":"Test Mill","variant":"A","quantity":"travel_x","value":"14 in","source":"s1","at":"page 1"},
  {"model":"Test Mill","variant":"B","quantity":"travel_x","value":"762 mm","source":"s1","at":"page 2"},
  {"model":"Test Mill","variant":"B","quantity":"spindle_nose_diameter","value":"3 3/8 in","source":"s1","at":"page 2"}
 ]
}"#;

/// A small file; `travel` is the X maximum in inches or mm, `stroke` the stated stroke.
fn mch(unit: &str, travel: f64, stroke: Option<f64>, body: Option<f64>) -> String {
    let stroke = stroke.map(|s| format!(r#", "stroke": {s}"#)).unwrap_or_default();
    let body = body.map(|d| format!(r#", "body_diameter": {d}, "body_length": 1.0"#)).unwrap_or_default();
    format!(
        r#"{{"general": {{"model": "Test Mill", "vendor": "Camcraft", "kind": "mill"}},
 "kinematics": {{"default": {{"units": {{"length": "{unit}", "angle": "degrees"}}, "parts": [
  {{"id":"b","name":"table","type":"table","parts":[
   {{"id":"s","name":"X","type":"linear","travel":{{"min":-{travel},"max":{travel}}}{stroke}}},
   {{"id":"c","name":"Z","type":"linear","travel":{{"min":-5,"max":5}},"parts":[
    {{"id":"h","name":"head","type":"head","spindle":{{"max_speed":8000{body}}}}}]}}]}}]}}}},
 "controller": {{"synced_configuration": {{"parts": {{"X": {{"coordinate":0}}, "Z": {{"coordinate":2}}}}}}}}}}"#
    )
}

fn run(a: String, b: String) -> Vec<Finding> {
    let table = read_table(TABLE).unwrap_or_else(|e| panic!("{e}"));
    check(&table, &|name| if name == "a.mch" { a.clone() } else { b.clone() })
}

fn texts(found: &[Finding]) -> Vec<&str> {
    found.iter().map(|f| f.text.as_str()).collect()
}

#[test]
fn a_wrong_travel_fails_naming_the_file_the_quantity_both_values_and_the_source() {
    let found = run(mch("inch", 20.0, Some(20.0), None), mch("mm", 762.0, Some(762.0), Some(85.725)));
    let t = texts(&found);
    assert_eq!(found.len(), 2, "the travel and its stroke, nothing else: {t:?}");
    let want = "a.mch: travel_x: the file states 20.0000 in (508.0000 mm), the table has 14 in (Spec sheet, 07/21, https://example.com/spec.pdf, page 1)";
    assert_eq!(t[0], want);
    assert!(t[1].starts_with("a.mch: stroke_x: the file states 20.0000 in"), "{}", t[1]);
}

#[test]
fn a_file_that_agrees_in_another_unit_passes_and_a_file_with_no_stroke_or_no_housing_is_listed() {
    // a.mch: 14 in written in mm (355.6), no stroke. b.mch: 762 mm in inches, stroke stated, no housing.
    let found = run(mch("mm", 355.6, None, None), mch("inch", 30.0, Some(30.0), None));
    let t = texts(&found);
    assert_eq!(found.len(), 2, "{t:?}");
    assert!(t[0].starts_with("a.mch: stroke_x: the file states no stroke, the table has the travel 14 in"), "{}", t[0]);
    assert!(t[1].starts_with("b.mch: spindle_nose_diameter: the file states no spindle housing, the table has 3 3/8 in"), "{}", t[1]);
}

#[test]
fn the_variants_rows_are_the_files_own_and_the_printed_precision_sets_the_tolerance() {
    // b.mch is variant B (762 mm = 30 in): the A row (14 in) must not judge it. 762.4 mm is within the
    // half millimetre of "762 mm"; 762.6 mm is not.
    let ok = run(mch("mm", 355.6, Some(355.6), None), mch("mm", 762.4, Some(762.4), Some(85.725)));
    assert!(ok.is_empty(), "{:?}", texts(&ok));
    let bad = run(mch("mm", 355.6, Some(355.6), None), mch("mm", 762.6, Some(762.6), Some(85.725)));
    assert_eq!(bad.len(), 2, "{:?}", texts(&bad));
    assert!(bad.iter().all(|f| f.file == "b.mch"), "{:?}", texts(&bad));
    // 3 3/8 in is judged to 1/16 in: 85.725 mm passes (above), 87.5 mm (3.445 in) fails.
    let nose = run(mch("mm", 355.6, Some(355.6), None), mch("mm", 762.0, Some(762.0), Some(87.5)));
    assert_eq!(nose.len(), 1, "{:?}", texts(&nose));
    assert_eq!(nose[0].quantity, "spindle_nose_diameter");
}

#[test]
fn a_value_the_table_does_not_have_is_not_judged() {
    // Spindle speed, feed and taper have no row in TABLE: an 8000 rpm file with odd rates is not judged.
    let found = run(mch("inch", 14.0, Some(14.0), None), mch("mm", 762.0, Some(762.0), Some(85.725)));
    assert!(found.is_empty(), "{:?}", texts(&found));
}

#[test]
fn values_are_read_as_printed() {
    assert_eq!(parse_printed("30.0 in"), Ok(Printed::Number { value: 30.0, half: 0.05, unit: "in".into() }));
    assert_eq!(parse_printed("10,000 RPM"), Ok(Printed::Number { value: 10000.0, half: 0.5, unit: "RPM".into() }));
    assert_eq!(parse_printed("BT30"), Ok(Printed::Text("BT30".into())));
    assert!(parse_printed("14").is_err(), "a number with no unit");
}

#[test]
fn a_row_the_check_cannot_judge_is_an_error_not_a_skip() {
    let rows = |extra: &str| TABLE.replace(r#""values": ["#, &format!(r#""values": [{extra},"#));
    let row = |q: &str, v: &str, var: &str| format!(r#"{{"model":"Test Mill","variant":"{var}","quantity":"{q}","value":"{v}","source":"s1","at":"p 1"}}"#);
    for (bad, why) in [
        (row("travel_w", "1 in", "A"), "unknown quantity"),
        (row("travel_y", "1 furlong", "A"), "unknown unit"),
        (row("travel_y", "1 in", "C"), "no bound file"),
        (row("travel_x", "9 in", "A"), "repeated"),
    ] {
        assert!(read_table(&rows(&bad)).is_err(), "{why} was accepted");
    }
    assert!(read_table(&TABLE.replace(r#""source":"s1","at":"page 1""#, r#""source":"zz","at":"page 1""#)).is_err(), "an unknown source");
}
