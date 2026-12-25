//! The Brother HS wire post (#7518, split in #7600): declared post options
//! and named refusals of `brother-hs-wire.cps` on `brother-hs70a.mch`;
//! golden and registry tests are in `brother_hs_wire_post.rs`; shared
//! fixtures are in `brother_hs_wire_support`.
//! Provenance: our own tests over our own fixtures; the refused words and
//! options are the HS-70A / HS-50A / HS-300 rules listed in
//! `docs/decisions/7518-brother-hs-wire-post.md`. Behaviour only. The
//! output was not run on a control.
//!
//! Gate map (#7518): covers app::posting (post_script), post::engine,
//! post::cnc, the brother-hs-wire.cps script, the brother-hs70a.mch
//! machine file.

#[path = "brother_hs_wire_post/support.rs"]
mod brother_hs_wire_support;

use serde_json::json;

use camcraft_app::machine::parse_mch;
use camcraft_app::post::{self, cnc};

use brother_hs_wire_support::{count, cps, cuts, lines, records, run_with, with_param};

/// The declared options: integer micrometres, the work offset form, the
/// G210 condition call, no unit word, no O line, CR LF.
#[test]
fn brother_options_change_only_their_own_words() {
    let recs = records();
    let plain = run_with(&recs, &serde_json::Value::Null);
    assert!(plain.warnings.is_empty(), "{:?}", plain.warnings);

    let um = run_with(&recs, &json!({ "numberFormat": "micron" }));
    assert!(um.warnings.is_empty(), "{:?}", um.warnings);
    assert!(lines(&um.program).contains(&"G92 X-20000 Y0"), "{}", um.program);
    assert!(!um.program.lines().filter(|l| !l.starts_with('(')).any(|l| l.contains('.')), "no decimal point:\n{}", um.program);
    assert_eq!(cuts(&um.program), cuts(&plain.program));

    let inch_um = run_with(&recs, &json!({ "numberFormat": "micron", "Units": "inch" }));
    assert!(inch_um.warnings.iter().any(|w| w.contains("Integer um")), "{:?}", inch_um.warnings);
    assert_eq!(cuts(&inch_um.program), 0, "{}", inch_um.program);

    let wo = run_with(&recs, &json!({ "startPoint": "work-offset" }));
    assert!(wo.warnings.is_empty(), "{:?}", wo.warnings);
    assert!(lines(&wo.program).contains(&"G54") && lines(&wo.program).contains(&"G0 X-20. Y0."), "{}", wo.program);
    assert_eq!(count(&wo.program, "G92"), 0, "{}", wo.program);

    let g210 = run_with(&recs, &json!({ "conditionCall": "g210" }));
    assert!(g210.warnings.is_empty(), "{:?}", g210.warnings);
    assert!(lines(&g210.program).contains(&"G210 U1"), "{}", g210.program);
    assert!(!g210.program.contains("LOAD CONDITION"), "{}", g210.program);

    let bare = run_with(&recs, &json!({ "unitWord": false, "programNumber": false, "lineEnding": "crlf" }));
    assert!(bare.warnings.is_empty(), "{:?}", bare.warnings);
    assert!(lines(&bare.program).contains(&"G90") && !bare.program.contains("O0001"), "{}", bare.program);
}

/// A G210 call needs a stored condition number; a word id is refused.
#[test]
fn brother_g210_refuses_a_condition_that_is_not_a_number() {
    let mut recs = records();
    for r in &mut recs {
        if let cnc::Record::Param { name, value } = r
            && name == "EdmCondition"
        {
            *value = json!("R1");
        }
    }
    let out = run_with(&recs, &json!({ "conditionCall": "g210" }));
    assert!(out.warnings.iter().any(|w| w.contains("Punch1") && w.contains("condition number")), "{:?}", out.warnings);
    assert_eq!(cuts(&out.program), 0, "{}", out.program);
}

/// Done means: taper, 4-axis, an angle word and a leaning move refuse by
/// name; no U V word is written.
#[test]
fn brother_refuses_taper_by_name() {
    let recs = records();
    for (name, value, said) in [
        ("WireTaper", json!(3.0), "is tapered"),
        ("WireFourAxis", json!("arc-length"), "4-axis"),
        ("WireTaperDialect", json!("angle"), "is tapered"),
    ] {
        let out = run_with(&with_param(recs.clone(), name, value), &serde_json::Value::Null);
        assert!(out.warnings.iter().any(|w| w.contains("Punch1") && w.contains(said) && w.contains("taper code is not confirmed")), "{name}: {:?}", out.warnings);
        assert_eq!(cuts(&out.program), 0, "{name}: {}", out.program);
    }
    let mut lean = recs;
    let m = lean.iter().rposition(|r| matches!(r, cnc::Record::Move(m) if m.kind == camcraft_app::cl::MoveKind::Feed)).expect("a cut");
    lean.insert(m, cnc::Record::Param { name: "WireU".into(), value: json!(0.5) });
    lean.insert(m + 1, cnc::Record::Param { name: "WireV".into(), value: json!(0.0) });
    let out = run_with(&lean, &serde_json::Value::Null);
    assert!(out.warnings.iter().any(|w| w.contains("a leaning move")), "{:?}", out.warnings);
    let code = |l: &str| l.split('(').next().unwrap_or_default().to_owned();
    assert!(!out.program.lines().any(|l| code(l).split_whitespace().any(|w| w.starts_with(['U', 'V']))), "{}", out.program);
}

/// A trip home, a spindle and a non-wire machine refuse by name.
#[test]
fn brother_refuses_home_spindle_and_a_mill() {
    let recs = records();
    let home = run_with(&with_param(recs.clone(), "AfterOperation", json!("home")), &serde_json::Value::Null);
    assert!(home.warnings.iter().any(|w| w.contains("Punch1") && w.contains("trip home")), "{:?}", home.warnings);
    let rpm = run_with(&with_param(recs.clone(), "SpindleSpeed", json!(1000)), &serde_json::Value::Null);
    assert!(rpm.warnings.iter().any(|w| w.contains("rpm")), "{:?}", rpm.warnings);
    let mill = std::fs::read_to_string("../../assets/machines/3axis-vmc.mch").expect("the vmc");
    let m = parse_mch(&mill).expect("parses");
    let out = post::engine::run_with(cps(), &post::machine::mirror(&m), &cnc::serialize(&recs), &serde_json::Value::Null).expect("runs");
    assert!(out.warnings.iter().any(|w| w.contains("is not declared kind wire_edm")), "{:?}", out.warnings);
    assert_eq!(cuts(&out.program), 0, "{}", out.program);
}
