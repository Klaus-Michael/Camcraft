//! Tests of the planned and the posted value in the JSON of `post` and `get_readback` (#5859).
//! The bad programs come from the shipped Klartext post with one word of the script changed.

use camcraft_gcode::readback::{Check, Compared, Finding, PlanValue, Quantity, Report, RuleId, Status};
use serde_json::{json, Value};

use crate::commands::{AddTool, CreateOperation, GenerateOperation, SetSetupPost};
use crate::operation::{Height, OpParams, SrcRef};
use crate::posting_readback::{regression::with_script, ReadbackView, Verdict, KLARTEXT};
use crate::schema::PostRef;

/// The read-back JSON of `post` (the same as of `get_readback`) for one Face, written by the shipped
/// Klartext post with `from` replaced by `to` in its script.
fn read_back_with(from: &str, to: &str) -> Value {
    let shipped = crate::posting::builtin_post_text(KLARTEXT).expect("shipped script");
    assert_eq!(shipped.matches(from).count(), 1, "the script holds {from:?} one time");
    let script: &'static str = Box::leak(shipped.replacen(from, to, 1).into_boxed_str());
    let mut got = Value::Null;
    with_script(script, |mut env| {
        crate::mcp::call(&mut env, "load_machine", &json!({ "builtin": "Fehlmann Picomax 55 (iTNC 530)" })).expect("machine");
        let (world, history) = env.session.parts();
        let post = Some(PostRef::Named(KLARTEXT.into()));
        history.execute(world, SetSetupPost::new(world, "Setup1", post).expect("post"));
        let tool = "EM-0400-2FL";
        let def = crate::tools::catalog().into_iter().find(|(name, _)| *name == tool).expect("catalog tool").1;
        history.execute(world, AddTool::new(world, tool, def).expect("tool"));
        // The Picomax spindle turns 9000 rpm at most.
        crate::mcp::call(&mut env, "edit_tool", &json!({ "name": tool, "patch": { "rpm": 6000.0 } })).expect("speed");
        let (world, history) = env.session.parts();
        let params = OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: true, blend_radius: None,
            tilt: None, stepover: 3.0, clearance_z: Height::fixed(25.0), cut_z: Height::fixed(19.5),
            top_z: None, stepdown: None, feed: 1200.0, plunge_feed: 300.0, climb: true,
            picks: Default::default(),
        };
        history.execute(world, CreateOperation::new(world, "Face1", tool, SrcRef::Stock, params).expect("face"));
        history.execute(world, GenerateOperation::new(world, "Face1").expect("generate"));
        let dir = tempfile::tempdir().expect("post directory");
        let output = dir.path().join("face.h");
        let posted = crate::mcp::call(&mut env, "post", &json!({ "output": output })).expect("posts to a file");
        got = crate::mcp::call(&mut env, "get_readback", &json!({})).expect("posts in memory");
        assert_eq!(posted["readback"], got, "post and get_readback give the same read-back");
    });
    got
}

fn row<'v>(rb: &'v Value, quantity: &str) -> &'v Value {
    rb["findings"].as_array().expect("findings").iter().find(|f| f["compared"]["quantity"] == json!(quantity))
        .unwrap_or_else(|| panic!("no {quantity} finding: {rb}"))
}

#[test]
fn a_wrong_tool_in_the_program_gives_both_numbers_in_post_and_get_readback() {
    let clean = read_back_with("\"TOOL CALL \" + section.tool", "\"TOOL CALL \" + (section.tool)");
    assert_ne!(clean["verdict"], json!("failed"), "{clean}");
    assert!(clean["findings"].as_array().expect("findings").iter().all(|f| f["compared"].is_null()), "{clean}");

    let rb = read_back_with("\"TOOL CALL \" + section.tool", "\"TOOL CALL \" + (Number(section.tool) + 4)");
    assert_eq!((&rb["verdict"], &rb["blocks_post"]), (&json!("failed"), &json!(true)), "{rb}");
    let f = row(&rb, "tool-number");
    assert_eq!(f["compared"], json!({ "quantity": "tool-number", "axis": null, "unit": null, "planned": 1, "posted": 5 }));
    assert_eq!((&f["rule"], &f["severity"]), (&json!("plan-match"), &json!("error")));
    assert!(f["message"].as_str().is_some_and(|m| m.ends_with("cuts with T5; the plan's tool is T1 (Face1)")), "{f}");
    let h = row(&rb, "length-offset");
    assert_eq!((&h["compared"]["planned"], &h["compared"]["posted"]), (&json!(1), &json!(5)), "{h}");
}

#[test]
fn a_program_that_cuts_too_deep_gives_both_depths_in_post_and_get_readback() {
    let rb = read_back_with("coord(\"Y\", y) + \" \" + coord(\"Z\", z)", "coord(\"Y\", y) + \" \" + coord(\"Z\", z - 0.25)");
    assert_eq!(rb["verdict"], json!("failed"), "{rb}");
    let f = row(&rb, "pass-depth");
    let c = &f["compared"];
    assert_eq!((&c["axis"], &c["unit"]), (&json!("Z"), &json!("mm")), "{f}");
    let (planned, posted) = (c["planned"].as_f64().expect("planned"), c["posted"].as_f64().expect("posted"));
    assert!((planned - posted - 0.25).abs() < 1e-9, "{f}");
    let words = format!("cuts at Z{posted:.3}; the plan's pass is at Z{planned:.3} (Face1)");
    assert!(f["message"].as_str().is_some_and(|m| m.ends_with(&words)), "{f}");
}

/// A report with `findings` whose rules all pass, save the rules that `findings` names.
fn view(findings: Vec<Finding>) -> ReadbackView {
    let checks = RuleId::ALL.iter().map(|&rule| {
        let status = if findings.iter().any(|f| f.rule == rule) { Status::Fail } else { Status::Pass };
        Check { rule, status }
    }).collect();
    ReadbackView::from_report(&Report { checks, findings, more: 0 })
}

#[test]
fn a_row_has_its_pair_or_null_and_the_pair_changes_no_other_field() {
    let finding = |compared| Finding { rule: RuleId::PlanMatch, line: 14, message: "cuts at Z-2.500".into(), compared };
    let pair = Compared { quantity: Quantity::PassDepth, planned: Some(PlanValue::Mm(-2.0)), posted: Some(PlanValue::Mm(-2.5)) };
    let word = Compared { quantity: Quantity::LengthOffset, planned: Some(PlanValue::Number(3)), posted: None };
    let mut with = view(vec![finding(Some(pair)), finding(Some(word))]).to_json();
    let without = view(vec![finding(None), finding(None)]).to_json();
    assert_eq!(with["findings"][0]["compared"],
        json!({ "quantity": "pass-depth", "axis": "Z", "unit": "mm", "planned": -2.0, "posted": -2.5 }));
    assert_eq!(with["findings"][1]["compared"],
        json!({ "quantity": "length-offset", "axis": null, "unit": null, "planned": 3, "posted": null }));
    for i in 0..2 {
        with["findings"][i]["compared"] = Value::Null;
    }
    assert_eq!(with, without);
    assert_eq!(without, json!({ "verdict": "failed", "blocks_post": true, "more": 0, "findings": [
        { "rule": "plan-match", "severity": "error", "line": 14, "message": "cuts at Z-2.500", "compared": null },
        { "rule": "plan-match", "severity": "error", "line": 14, "message": "cuts at Z-2.500", "compared": null },
    ] }));
}

#[test]
fn a_pair_with_equal_values_still_fails_and_only_a_clean_report_passes() {
    // The values are data for a client: they never talk a finding down.
    let same = Compared { quantity: Quantity::ToolNumber, planned: Some(PlanValue::Number(3)), posted: Some(PlanValue::Number(3)) };
    let f = Finding { rule: RuleId::PlanMatch, line: 14, message: "a finding".into(), compared: Some(same) };
    let v = view(vec![f]);
    assert_eq!((v.verdict, v.blocks_post), (Verdict::Failed, true));
    let clean = view(Vec::new());
    assert_eq!((clean.verdict, clean.blocks_post, clean.rows.len()), (Verdict::Passed, false, 0));
    let unread = ReadbackView::not_checked("two files");
    assert_eq!(unread.verdict, Verdict::NotChecked);
    assert!(unread.to_json()["findings"][0]["compared"].is_null());
}
