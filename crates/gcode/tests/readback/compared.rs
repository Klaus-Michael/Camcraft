//! Tests of the planned and the posted value that a finding carries next to its message (#5859).
//! Each case changes one word of a clean program, so both values are known without a look at the message.
//! Lines: pocket 3 `G21`, 6 `G54`, 8 `T03 M6`, 15 the first cut at Z-2; drilling 21 the second `G81` to Z-3.

use camcraft_gcode::readback::{Compared, Finding, PlanValue, Quantity, Report, RuleId};

use super::klartext::{drill_as, tap, TAP_206};
use super::{drop_line, fanuc_drill, fanuc_pocket, linuxcnc_contour, mutate, Case, WIDE};

/// The one finding on `quantity` with its two values.
fn pair(r: &Report, quantity: Quantity) -> (&Finding, &Compared) {
    r.findings.iter().find_map(|f| f.compared.as_ref().filter(|c| c.quantity == quantity).map(|c| (f, c)))
        .unwrap_or_else(|| panic!("no {quantity:?}: {:#?}", r.findings))
}

fn assert_mm(r: &Report, rule: RuleId, quantity: Quantity, planned: f64, posted: f64) {
    let (f, c) = pair(r, quantity);
    assert_eq!(f.rule, rule);
    let (Some(PlanValue::Mm(p)), Some(PlanValue::Mm(q))) = (&c.planned, &c.posted) else { panic!("{c:?}") };
    assert!((p - planned).abs() < 1e-9 && (q - posted).abs() < 1e-9, "{c:?}");
    for z in [planned, posted] {
        assert!(f.message.contains(&format!("Z{z:.3}")), "{z}: {}", f.message);
    }
    assert!(r.blocks_post());
}

fn assert_pair(r: &Report, quantity: Quantity, planned: Option<PlanValue>, posted: Option<PlanValue>, words: &[&str]) {
    let (f, c) = pair(r, quantity);
    assert_eq!(f.rule, RuleId::PlanMatch);
    assert_eq!((&c.planned, &c.posted), (&planned, &posted), "{}", f.message);
    for w in words {
        assert!(f.message.contains(w), "{w}: {}", f.message);
    }
    assert!(r.blocks_post());
}

fn word(w: &str) -> Option<PlanValue> {
    Some(PlanValue::Word(w.to_string()))
}

fn changed(case: &Case, line: usize, from: &str, to: &str) -> Report {
    case.with_text(mutate(&case.text, line, from, to)).run()
}

#[test]
fn a_cut_too_deep_carries_the_planned_and_the_posted_depth() {
    let r = changed(&fanuc_pocket(), 15, "Z-2.", "Z-2.5");
    assert_mm(&r, RuleId::PlanMatch, Quantity::PassDepth, -2.0, -2.5);
}

#[test]
fn a_very_deep_cut_carries_its_depth_and_never_reads_as_passed() {
    let r = changed(&fanuc_pocket(), 15, "Z-2.", "Z-99999.");
    // The planned value is the nearest pass: the pocket has passes at Z-2 and Z-4.
    assert_mm(&r, RuleId::PlanMatch, Quantity::PassDepth, -4.0, -99999.0);
}

#[test]
fn a_hole_too_deep_and_a_hole_too_shallow_carry_both_bottoms() {
    let case = fanuc_drill();
    assert_mm(&changed(&case, 21, "Z-3.", "Z-4."), RuleId::PlanMatch, Quantity::HoleBottom, -3.0, -4.0);
    assert_mm(&changed(&case, 21, "Z-3.", "Z-2.5"), RuleId::Coverage, Quantity::HoleBottom, -3.0, -2.5);
}

#[test]
fn a_wrong_tool_offset_or_unit_carries_both_words() {
    let case = fanuc_pocket();
    let n = |n| Some(PlanValue::Number(n));
    let r = changed(&case, 8, "T03 M6", "T05 M6");
    assert_pair(&r, Quantity::ToolNumber, n(3), n(5), &["T3 ", "T5;"]);
    let r = changed(&case, 6, "G54", "G55");
    assert_pair(&r, Quantity::WorkOffset, word("G54"), word("G55"), &["G54", "G55"]);
    let r = changed(&case, 3, "G21", "G20");
    assert_pair(&r, Quantity::ProgramUnit, word("G21"), word("G20"), &["in G20", "asked for G21"]);
}

#[test]
fn a_wrong_length_offset_carries_both_numbers_and_a_missing_one_has_no_posted_value() {
    let case = fanuc_pocket();
    let line = case.text.lines().position(|l| l.contains("G43 H03")).expect("the G43 line") + 1;
    let r = changed(&case, line, "H03", "H09");
    assert_pair(&r, Quantity::LengthOffset, Some(PlanValue::Number(3)), Some(PlanValue::Number(9)), &["H9;", "H3 "]);
    let r = changed(&case, line, "G43 H03 ", "");
    assert_pair(&r, Quantity::LengthOffset, Some(PlanValue::Number(3)), None, &["no tool length offset", "H3 "]);
}

#[test]
fn a_wrong_cycle_carries_the_allowed_words_and_the_posted_word() {
    let r = changed(&fanuc_drill(), 21, "G81", "G85");
    // The first hole keeps G81; the second one is written as G85.
    assert_pair(&r, Quantity::Cycle, word("G81 or G82"), word("G85"), &["drills with G85", "(G81 or G82)"]);
    let r = drill_as("Peck", 200).run();
    let both = "CYCL DEF 203 or CYCL DEF 205";
    assert_pair(&r, Quantity::Cycle, word(both), word("CYCL DEF 200"), &["CYCL DEF 200", both]);
    // No Klartext cycle writes a bore: the plan has no word to give.
    let r = drill_as("Bore", 200).run();
    assert_pair(&r, Quantity::Cycle, None, word("CYCL DEF 200"), &["no Klartext cycle"]);
}

#[test]
fn a_left_hand_tap_carries_both_spindle_words() {
    let r = tap(TAP_206, "M4").run();
    assert_pair(&r, Quantity::SpindleDirection, word("M3"), word("M4"), &["left-hand tap"]);
}

#[test]
fn travel_below_the_planned_height_carries_both_heights() {
    let r = changed(&fanuc_pocket(), 12, "Z5.", "Z1.");
    assert_mm(&r, RuleId::Clearance, Quantity::ClearanceHeight, 5.0, 1.0);
    let mut case = fanuc_pocket();
    case.plan.ops[0].retract_z = 2.0;
    let text = mutate(&mutate(&mutate(&case.text, 19, "Z5.", "Z1."), 20, "Z5.", "Z1."), 21, "Z2.", "Z1.");
    assert_mm(&case.with_text(text).run(), RuleId::Clearance, Quantity::RetractHeight, 2.0, 1.0);
}

/// All findings of `rule`: at least one, and none has a pair.
fn assert_no_pair(r: &Report, rule: RuleId) {
    let of: Vec<_> = r.findings.iter().filter(|f| f.rule == rule).collect();
    assert!(!of.is_empty(), "{:#?}", r.findings);
    assert!(of.iter().all(|f| f.compared.is_none()), "{of:#?}");
    assert!(r.blocks_post());
}

#[test]
fn a_finding_that_compares_no_planned_value_has_no_pair() {
    let pocket = fanuc_pocket();
    // Off the plan in XY: no planned value belongs to the point.
    let r = changed(&pocket, 15, "X4.01", "X60.");
    assert!(r.findings.iter().any(|f| f.message.contains("cuts off the plan at") && f.compared.is_none()), "{:#?}", r.findings);
    // A cut that the program leaves out has no posted value.
    assert_no_pair(&pocket.with_text(drop_line(&pocket.text, 15)).run(), RuleId::Coverage);
    // A program that does not parse.
    assert_no_pair(&changed(&pocket, 15, "Y4.01", "Y"), RuleId::Readable);
    // A machine limit is not a planned value: the stroke and the path tolerance.
    let narrow = [Some((-500.0, 20.0)), WIDE[1], WIDE[2]];
    assert_no_pair(&pocket.with_travel(narrow).run(), RuleId::TravelLimits);
    assert_no_pair(&linuxcnc_contour().with_tolerance(Some(0.0001), true).run(), RuleId::PathTolerance);
    // The stock top is setup data, not a value of the plan.
    let dive = mutate(&pocket.text, 12, "Z5.", "Z-1.");
    assert_no_pair(&pocket.with_text(dive).run(), RuleId::RapidInStock);
}
