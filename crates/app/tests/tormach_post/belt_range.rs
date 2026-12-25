//! #7148: the chosen spindle belt range of the Tormach post (the post
//! option `spindleRange`): a speed the chosen range serves names it, a
//! speed outside it is warned in the program (a comment, the post is not
//! blocked) and names the range it needs; "any" keeps the old notes.
//! Provenance: our own tests over our own post and machine file.
//! Gate map (M4.4): covers post::post (tormach.cps), post::machine (spindle ranges).

use super::{TORMACH_MCH, engine, machine, machine_for, parse_mch, read};

/// One section at `rpm` on `mch`, with the post option `spindleRange`.
fn belt(mch: &serde_json::Value, rpm: u32, range: Option<&str>) -> engine::PostOutput {
    let cps = read("assets/posts/tormach.cps");
    let mut options = serde_json::json!({ "Units": "inch" });
    if let Some(r) = range {
        options["spindleRange"] = serde_json::json!(r);
    }
    let stream = format!(
        "PARAM SpindleSpeed {rpm}\nPARAM ClearancePlane 10\nTOOL 1 T1\nSECTION\nRapid X 0 Y 0 Z 5000\nENDSECTION\n"
    );
    engine::run_with(&cps, mch, &stream, &options).expect("runs")
}

/// The belt comments of a program, in order.
fn notes(out: &engine::PostOutput) -> Vec<&str> {
    out.program.lines().filter(|l| l.contains("BELT RANGE")).collect()
}

#[test]
fn a_chosen_belt_range_names_itself_and_warns_a_speed_outside_it() {
    let mch = machine_for(TORMACH_MCH);
    // The issue's case: 400 rpm (low range only) while the job stays in high.
    let out = belt(&mch, 400, Some("high"));
    assert!(out.warnings.is_empty(), "a warning, not a refusal: {:?}", out.warnings);
    assert_eq!(
        notes(&out),
        [
            "(SPINDLE 400 RPM IS BELOW THE HIGH BELT RANGE MINIMUM OF 525 RPM)",
            "(SPINDLE 400 RPM NEEDS THE LOW BELT RANGE)"
        ],
        "{}",
        out.program
    );
    // Both comments come before the spindle starts.
    let start = out.program.find("S400 M3").expect("the spindle starts");
    assert!(out.program[..start].contains("NEEDS THE LOW BELT RANGE"), "{}", out.program);
    // A speed both ranges serve names the chosen one.
    assert_eq!(notes(&belt(&mch, 2500, Some("high"))), ["(SPINDLE 2500 RPM IN THE HIGH BELT RANGE)"]);
    assert_eq!(notes(&belt(&mch, 2500, Some("low"))), ["(SPINDLE 2500 RPM IN THE LOW BELT RANGE)"]);
    // Above the low range's maximum while the job stays in low.
    let out = belt(&mch, 8000, Some("low"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(
        notes(&out),
        [
            "(SPINDLE 8000 RPM IS ABOVE THE LOW BELT RANGE MAXIMUM OF 3250 RPM)",
            "(SPINDLE 8000 RPM NEEDS THE HIGH BELT RANGE)"
        ]
    );
}

#[test]
fn any_belt_range_keeps_the_needed_range_notes() {
    let mch = machine_for(TORMACH_MCH);
    // Issue item 3: the low range is named too (it already was).
    for range in [None, Some("any")] {
        let out = belt(&mch, 400, range);
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        assert_eq!(notes(&out), ["(SPINDLE 400 RPM NEEDS THE LOW BELT RANGE)"], "{range:?}");
        assert!(notes(&belt(&mch, 2500, range)).is_empty(), "{range:?}");
    }
}

#[test]
fn a_belt_range_choice_on_a_one_range_machine_is_noted_and_a_stranger_refused() {
    let mut m = parse_mch(&read(TORMACH_MCH)).expect("the Tormach machine parses");
    m.spindle_ranges.truncate(1);
    let one = machine::mirror(&m);
    let out = belt(&one, 400, Some("high"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(notes(&out), ["(SPINDLE BELT RANGE HIGH IGNORED - THE MACHINE STATES FEWER THAN TWO RANGES)"]);
    // A value outside the choices (a hand-edited project) is refused by name.
    let out = belt(&machine_for(TORMACH_MCH), 400, Some("middle"));
    assert!(
        out.warnings.iter().any(|w| w.contains("unknown spindle belt range middle")),
        "{:?}",
        out.warnings
    );
}
