//! Centroid CNC12 / Acorn mill: the "Trailing zeroes" option (#8274).
//! Off (the default) keeps `X8.`; on writes every decimal place of the word
//! format (`X8.000` in G21, `X8.0000` in G20). One test per state and unit.
//!
//! Provenance: clean-room tests against the Centroid CNC12 Mill Operator's
//! Manual v4.20 examples cited in #8274 (sec. 12.2 and 12.3).
//!
//! Gate map (#8274): covers assets/posts/centroid-mill.cps,
//! camcraft_post::post::engine, camcraft_post::post::options.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use camcraft_post::post::options::{declared_options, OptionValue};
use serde_json::{json, Value};

fn mill_cps() -> String {
    std::fs::read_to_string(recorded::repo().join("assets/posts/centroid-mill.cps")).expect("read centroid-mill.cps")
}

fn vmc_mch() -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(recorded::repo().join("assets/machines/3axis-vmc.mch")).expect("read 3axis-vmc.mch"),
    )
    .expect("parse 3axis-vmc.mch")
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

/// The moves of the report (`G01 X8. Y-33. Z-7. F300.`), in mm, scaled by `k`
/// (1.0 for G21, 25.4 for G20 so that the inch words read the same digits),
/// an arc with a whole-number I and a fractional J, and a G82 with a dwell.
fn program(k: f64) -> Vec<Record> {
    vec![
        Record::Param { name: "OperationName".into(), value: json!("Zeroes") },
        Record::Param { name: "SpindleSpeed".into(), value: json!(6000.0) },
        Record::Tool { number: 1, name: "FLAT 6MM".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 20.0 * k, None),
        mv(MoveKind::Feed, 8.0 * k, -33.0 * k, -7.0 * k, Some(300.0 * k)),
        Record::Move(MoveRec {
            kind: MoveKind::Feed,
            x: 8.0 * k,
            y: -30.6 * k,
            z: -7.0 * k,
            feed: Some(300.0 * k),
            center: Some((8.0 * k, -31.8 * k)),
            ccw: true,
            plane: ArcPlane::Xy,
            abc: None,
        }),
        mv(MoveKind::Rapid, 8.0 * k, -30.6 * k, 20.0 * k, None),
        Record::Section { begin: false },
        Record::Section { begin: true },
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill,
            x: 10.0 * k,
            y: 10.0 * k,
            r_z: 2.0 * k,
            bottom_z: -5.0 * k,
            entry_z: 20.0 * k,
            peck: 0.0,
            dwell: 0.5,
            first_move: 0,
            feed: Some(100.0 * k),
        }),
        Record::Section { begin: false },
    ]
}

fn post(k: f64, opts: Value) -> String {
    let out = engine::run_with(&mill_cps(), &vmc_mch(), &cnc::serialize(&program(k)), &opts).expect("centroid-mill runs");
    assert!(out.warnings.is_empty(), "unexpected warnings: {:?}", out.warnings);
    out.program
}

fn has_line(program: &str, words: &[&str]) -> bool {
    program.lines().any(|l| {
        let code: Vec<&str> = l.split(';').next().unwrap_or("").split_whitespace().collect();
        words.iter().all(|w| code.contains(w))
    })
}

/// Every word of `on` has the letter and the numeric value of the same word
/// of `off`: the option changes only how a number is written.
fn same_values(off: &str, on: &str) {
    let (a, b): (Vec<&str>, Vec<&str>) = (off.lines().collect(), on.lines().collect());
    assert_eq!(a.len(), b.len(), "same line count:\n{off}\n---\n{on}");
    for (la, lb) in a.iter().zip(&b) {
        if la.starts_with(';') {
            continue;
        }
        let (wa, wb): (Vec<&str>, Vec<&str>) = (la.split_whitespace().collect(), lb.split_whitespace().collect());
        assert_eq!(wa.len(), wb.len(), "same words: {la} / {lb}");
        for (x, y) in wa.iter().zip(&wb) {
            assert_eq!(x[..1], y[..1], "same letter: {la} / {lb}");
            match (x[1..].parse::<f64>(), y[1..].parse::<f64>()) {
                (Ok(u), Ok(v)) => assert!((u - v).abs() < 1e-12, "same value: {x} / {y}"),
                _ => assert_eq!(x, y, "same word: {la} / {lb}"),
            }
        }
    }
}

#[test]
fn trailing_zeroes_is_a_format_option_that_defaults_off() {
    let schema = declared_options(&mill_cps()).expect("centroid-mill schema");
    let o = schema.iter().find(|o| o.key == "trailingZeroes").expect("centroid-mill declares trailingZeroes");
    assert_eq!(o.default, OptionValue::Bool(false));
}

#[test]
fn trailing_zeroes_off_g21_keeps_the_short_words() {
    let pr = post(1.0, Value::Null);
    assert_eq!(pr, post(1.0, json!({ "trailingZeroes": false })), "default = explicit off");
    assert!(pr.contains("G21"), "G21:\n{pr}");
    assert!(has_line(&pr, &["G01", "X8.", "Y-33.", "Z-7.", "F300."]), "issue line unchanged:\n{pr}");
    assert!(has_line(&pr, &["G03", "I0.", "J1.2"]), "arc centre words:\n{pr}");
    assert!(has_line(&pr, &["G82", "P0.5"]), "dwell word:\n{pr}");
}

#[test]
fn trailing_zeroes_off_g20_keeps_the_short_words() {
    let pr = post(25.4, json!({ "Units": "inch" }));
    assert_eq!(pr, post(25.4, json!({ "Units": "inch", "trailingZeroes": false })), "default = explicit off");
    assert!(pr.contains("G20"), "G20:\n{pr}");
    assert!(has_line(&pr, &["G01", "X8.", "Y-33.", "Z-7.", "F300."]), "inch line unchanged:\n{pr}");
    assert!(has_line(&pr, &["G03", "I0.", "J1.2"]), "arc centre words:\n{pr}");
}

#[test]
fn trailing_zeroes_on_g21_writes_three_places_and_one_on_feed() {
    let on = post(1.0, json!({ "trailingZeroes": true }));
    assert!(has_line(&on, &["G01", "X8.000", "Y-33.000", "Z-7.000", "F300.0"]), "padded line:\n{on}");
    assert!(has_line(&on, &["G03", "I0.000", "J1.200"]), "padded arc centre:\n{on}");
    assert!(has_line(&on, &["G82", "P0.50"]), "padded dwell:\n{on}");
    same_values(&post(1.0, Value::Null), &on);
}

#[test]
fn trailing_zeroes_on_g20_writes_four_places_and_two_on_feed() {
    let on = post(25.4, json!({ "Units": "inch", "trailingZeroes": true }));
    assert!(on.contains("G20"), "G20:\n{on}");
    assert!(has_line(&on, &["G01", "X8.0000", "Y-33.0000", "Z-7.0000", "F300.00"]), "padded line:\n{on}");
    assert!(has_line(&on, &["G03", "I0.0000", "J1.2000"]), "padded arc centre:\n{on}");
    assert!(has_line(&on, &["G82", "P0.50"]), "padded dwell:\n{on}");
    same_values(&post(25.4, json!({ "Units": "inch" })), &on);
}
