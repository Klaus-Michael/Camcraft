//! The words of a skipped stock or travel row, by case (#7029).

use super::*;
use crate::posting_readback::Verdict;
use camcraft_gcode::readback::{Check, Report, Status};

fn view(stock: Status, travel: Status) -> ReadbackView {
    let checks = RuleId::ALL
        .iter()
        .map(|&rule| {
            let status = match rule {
                RuleId::RapidInStock => stock.clone(),
                RuleId::TravelLimits => travel.clone(),
                _ => Status::Pass,
            };
            Check { rule, status }
        })
        .collect();
    ReadbackView::from_report(&Report { checks, findings: Vec::new(), more: 0 })
}

fn skipped() -> ReadbackView {
    view(Status::NotChecked(GCODE_NO_STOCK.into()), Status::NotChecked(GCODE_NO_TRAVEL.into()))
}

fn rows(v: &ReadbackView) -> Vec<(&str, &str)> {
    v.rows.iter().map(|r| (r.rule.as_str(), r.message.as_str())).collect()
}

#[test]
fn no_stock_and_no_limits_say_so() {
    let mut v = skipped();
    explain(&mut v, JobData { stock: false, travel: false });
    assert_eq!(rows(&v), [("rapid-in-stock", STOCK_NOT_DEFINED), ("travel-limits", TRAVEL_NOT_DEFINED)]);
    assert_eq!(STOCK_NOT_DEFINED, "stock check skipped: no stock is defined for the setup");
    assert_eq!(TRAVEL_NOT_DEFINED, "travel check skipped: the machine has no limits (no axis states a travel)");
    assert_eq!(v.verdict, Verdict::Partial);
}

#[test]
fn defined_stock_and_travel_that_the_read_back_is_not_given_say_that() {
    let mut v = skipped();
    explain(&mut v, JobData { stock: true, travel: true });
    assert_eq!(rows(&v), [("rapid-in-stock", STOCK_NOT_GIVEN), ("travel-limits", TRAVEL_NOT_GIVEN)]);
    assert!(STOCK_NOT_GIVEN.starts_with("stock check skipped:") && STOCK_NOT_GIVEN.contains("is not given it"));
    assert!(TRAVEL_NOT_GIVEN.starts_with("travel check skipped:") && TRAVEL_NOT_GIVEN.contains("is not given it"));
    assert_eq!(v.verdict, Verdict::Partial);
}

#[test]
fn each_skip_reads_its_own_facts() {
    let mut v = skipped();
    explain(&mut v, JobData { stock: true, travel: false });
    assert_eq!(rows(&v), [("rapid-in-stock", STOCK_NOT_GIVEN), ("travel-limits", TRAVEL_NOT_DEFINED)]);
    let mut v = skipped();
    explain(&mut v, JobData { stock: false, travel: true });
    assert_eq!(rows(&v), [("rapid-in-stock", STOCK_NOT_DEFINED), ("travel-limits", TRAVEL_NOT_GIVEN)]);
}

#[test]
fn all_rules_that_ran_add_no_row_and_stay_passed() {
    let mut v = view(Status::Pass, Status::Pass);
    explain(&mut v, JobData { stock: false, travel: false });
    assert_eq!((v.verdict, v.rows.len(), v.blocks_post), (Verdict::Passed, 0, false));
}

#[test]
fn another_reason_or_rule_keeps_its_words() {
    let mut v = view(Status::NotChecked("the tool radius is not a length".into()), Status::NotChecked("the stated travel of X is not a range".into()));
    explain(&mut v, JobData { stock: false, travel: false });
    assert_eq!(rows(&v), [("rapid-in-stock", "the tool radius is not a length"), ("travel-limits", "the stated travel of X is not a range")]);
    // The same words on a different rule are not rewritten.
    let mut other = view(Status::Pass, Status::Pass);
    other.rows.push(crate::posting_readback::ReadbackRow {
        rule: "coverage".into(),
        severity: Severity::NotChecked,
        line: None,
        message: GCODE_NO_STOCK.into(),
        compared: None,
    });
    explain(&mut other, JobData { stock: false, travel: false });
    assert_eq!(rows(&other), [("coverage", GCODE_NO_STOCK)]);
}

#[test]
fn explaining_keeps_verdict_and_blocking() {
    let mut v = skipped();
    let (verdict, blocks) = (v.verdict, v.blocks_post);
    explain(&mut v, JobData { stock: true, travel: true });
    assert_eq!((v.verdict, v.blocks_post, v.more), (verdict, blocks, 0));
}

// #7070: one operation in a setup without stock makes the stock fact false; no operation gives no fact.
#[test]
fn the_stock_fact_needs_stock_for_every_operation() {
    assert!(every(&[true, true]));
    assert!(!every(&[true, false]));
    assert!(!every(&[false, true]));
    assert!(!every(&[]));
}
