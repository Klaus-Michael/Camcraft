//! The read-back of a posted program as structured findings (#5859): the rule, the program line,
//! the severity and the "not checked" reason as data, so that no client reads displayed text.
//! Provenance: CamCraft's own read-back (`camcraft_gcode::readback`, plan of #5761) over the
//! operations of the document; fail-closed reporting per the Prime Directive. The Klartext post is
//! the only post that read-back reads today (#2227); every other post is "not checked".

use camcraft_gcode::readback::{
    check, plan_op, CheckInput, Compared, ExpectedPlan, Limits, OpContext, OpFacts, PlanFrame, Report, Status, Unit,
};
use camcraft_gcode::{KlartextOptions, ParseOptions};
use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use crate::post::cnc::Record;
use crate::posting::{self, Posted};
use crate::schema::PostRef;
use crate::{model, operation, tool_numbers};

/// The built-in post that read-back reads.
const KLARTEXT: &str = "Heidenhain Klartext";
/// The rule id of a row that says the whole read-back did not run.
pub const NOT_RUN_RULE: &str = "read-back";

/// How far a program was read back. Only `Passed` means every rule passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Every rule judged the program and found nothing.
    Passed,
    /// No rule failed, but at least one rule did not judge the program: see its row.
    Partial,
    /// No rule judged the program. Never reads as passed.
    NotChecked,
    /// At least one rule has a finding.
    Failed,
}

impl Verdict {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Verdict::Passed => "passed",
            Verdict::Partial => "partial",
            Verdict::NotChecked => "not-checked",
            Verdict::Failed => "failed",
        }
    }
}

/// What a row says: a fact that breaks a rule, or a rule that did not judge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// A finding; it makes the read-back fail.
    Error,
    /// The rule did not judge this program; the message is the reason.
    NotChecked,
}

impl Severity {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::NotChecked => "not-checked",
        }
    }
}

/// One finding of the read-back, as a client shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadbackRow {
    /// The stable text id of the rule (`plan-match`, `coverage`, ...), or [`NOT_RUN_RULE`].
    pub rule: String,
    pub severity: Severity,
    /// 1-based program line; `None` for a row that is about the whole program.
    pub line: Option<usize>,
    /// The finding, or for `NotChecked` the reason.
    pub message: String,
    /// The planned and the posted value, when the finding compares such a pair; else `None`.
    pub compared: Option<Compared>,
}

/// The read-back of one posted program.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadbackView {
    pub verdict: Verdict,
    /// A failed verdict sets this field. The export gate that acts on it is #5764.
    pub blocks_post: bool,
    pub rows: Vec<ReadbackRow>,
    /// Findings past the report cap.
    pub more: usize,
}

impl ReadbackView {
    /// A read-back that did not run, for one reason. It is never "passed".
    #[must_use]
    pub fn not_checked(reason: impl Into<String>) -> Self {
        let row = ReadbackRow { rule: NOT_RUN_RULE.into(), severity: Severity::NotChecked, line: None, message: reason.into(), compared: None };
        Self { verdict: Verdict::NotChecked, blocks_post: false, rows: vec![row], more: 0 }
    }

    /// The structured form of a [`Report`]: each finding, then each rule that did not judge.
    #[must_use]
    pub fn from_report(report: &Report) -> Self {
        let mut rows: Vec<ReadbackRow> = report
            .findings
            .iter()
            .map(|f| ReadbackRow {
                rule: f.rule.id().to_owned(),
                severity: Severity::Error,
                line: Some(f.line),
                message: f.message.clone(),
                compared: f.compared.clone(),
            })
            .collect();
        let mut any_passed = false;
        let mut any_unjudged = false;
        for c in &report.checks {
            match &c.status {
                Status::Pass => any_passed = true,
                Status::Fail => {}
                Status::NotChecked(why) => {
                    any_unjudged = true;
                    rows.push(ReadbackRow { rule: c.rule.id().to_owned(), severity: Severity::NotChecked, line: None, message: why.clone(), compared: None });
                }
            }
        }
        let verdict = if !report.passed() || !report.findings.is_empty() || report.more > 0 {
            Verdict::Failed
        } else if !any_passed {
            if rows.is_empty() {
                return Self::not_checked("the read-back report contains no checks");
            }
            Verdict::NotChecked
        } else if any_unjudged {
            Verdict::Partial
        } else {
            Verdict::Passed
        };
        Self { verdict, blocks_post: report.blocks_post() || verdict == Verdict::Failed, rows, more: report.more }
    }

    /// The JSON that the MCP and the scripts return: `verdict`, `blocks_post`, `findings`, `more`.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let rows: Vec<Value> = self
            .rows
            .iter()
            .map(|r| json!({ "rule": r.rule, "severity": r.severity.word(), "line": r.line, "message": r.message, "compared": compared::to_json(r.compared.as_ref()) }))
            .collect();
        json!({ "verdict": self.verdict.word(), "blocks_post": self.blocks_post, "findings": rows, "more": self.more })
    }
}

/// Qualify the exact source the writer ran before comparing its output with document CL.
pub(crate) fn qualify_source(post: Option<&PostRef>, cps: &str, records: &[Record], machine: &Value) -> Result<(), String> {
    if !matches!(post, Some(PostRef::Named(n)) if n == KLARTEXT) {
        let label = post.map_or_else(|| "an unnamed script".into(), posting::post_ref_label);
        return Err(format!("read-back reads the built-in {KLARTEXT} post only; this program was posted by {label}"));
    }
    if posting::builtin_post_text(KLARTEXT)? != cps {
        return Err(format!("read-back cannot confirm the script is the built-in {KLARTEXT} post"));
    }
    let (_, inverted) = crate::post::invert::stated(machine)?;
    if !inverted.is_empty() {
        return Err("read-back cannot reproduce a frame with machine axis inversion".into());
    }
    for record in records {
        let Record::Param { name, .. } = record else { continue };
        let frame = match name.as_str() {
            "WcsYaw" => "a rotated work offset",
            "WcsFlip" => "a flipped work offset",
            "PartTurn" | "PartShift" => "a turned part",
            "PartInSpindle" => "a part in the spindle",
            "TrunnionAPivot" | "TrunnionWcsOffset" | "TrunnionWorkDatum" => "a trunnion setup",
            _ => continue,
        };
        return Err(format!("read-back cannot reproduce the posted frame for {frame}"));
    }
    Ok(())
}

/// Expected CL and resolved heights of the same active operations that the writer uses, and the
/// stock box and tool radius of each in its posted work frame (#7070).
fn plan_of(world: &World) -> Result<(ExpectedPlan, Vec<OpContext>), String> {
    let active = posting::program_ops(world)?;
    for (name, pattern) in crate::pattern_folder::folders(world) {
        if !pattern.suppressed && active.iter().any(|(op, _)| pattern.members.contains(op)) {
            return Err(format!("{name}: read-back cannot reproduce a posted pattern"));
        }
    }
    let numbers = tool_numbers::numbers(world)?;
    let mut ops = Vec::new();
    let mut ctx = Vec::new();
    for (name, e) in active {
        let op = model::operation_of(world, &e).ok_or_else(|| format!("{name}: no operation"))?;
        let tp = model::toolpath_of(world, &e).ok_or_else(|| format!("{name}: no toolpath"))?;
        let tool = numbers
            .iter()
            .find(|(n, _)| *n == op.tool)
            .map(|(_, t)| *t)
            .ok_or_else(|| format!("{name}: tool {} has no number", op.tool))?;
        let setup = op.setup.as_deref();
        let (wcs, origin) = posting::wcs_context(world, setup);
        let offset = u8::try_from(wcs).ok().filter(|w| (1..=6).contains(w))
            .ok_or_else(|| format!("{name}: read-back cannot compare work offset {wcs}"))?;
        let heights = operation::resolve_params(world, setup, Some(&op.src), &op.params)
            .map_err(|why| format!("{name}: cannot resolve posted heights: {why}"))?;
        // The writer's frame guards reject axis flips and other transforms before we build this plan.
        let frame = PlanFrame { origin, sign: [1.0; 3] };
        let facts = OpFacts {
            name: &name,
            tool_number: tool,
            clearance_z: heights.clearance,
            retract_z: heights.retract.unwrap_or(heights.clearance),
            work_offset: Some(offset),
        };
        ops.push(plan_op(&tp.path, &facts, &frame).map_err(|e| e.to_string())?);
        let stock = given::stock_in_work(world, setup, origin);
        ctx.push(OpContext { stock, tool_radius: given::tool_radius(world, &op.tool), length_offset: Some(tool) });
    }
    Ok((ExpectedPlan { ops }, ctx))
}

/// Read the program that `post` wrote for the world back and hold it to the plan of the world's
/// operations. A post that read-back does not read, or a plan that cannot be built, is "not checked".
#[must_use]
fn readback_of(world: &World, posted: &Posted) -> ReadbackView {
    if let Err(why) = &posted.readback_source {
        return ReadbackView::not_checked(why);
    }
    let (plan, ops) = match plan_of(world) {
        Ok(p) => p,
        Err(e) => return ReadbackView::not_checked(format!("the plan of the operations could not be built: {e}")),
    };
    if posted.ops != plan.ops.len() {
        return ReadbackView::not_checked(format!(
            "read-back cannot compare {} posted operations with {} planned operations",
            posted.ops, plan.ops.len()
        ));
    }
    let klartext = KlartextOptions::default();
    let input = CheckInput {
        text: &posted.program,
        options: &ParseOptions::default(),
        klartext: Some(&klartext),
        unit: Unit::Millimeters,
        plan: &plan,
        ops: &ops,
        travel: given::program_travel(world),
        path_tolerance: None,
        blends: false,
        limits: Limits::DEFAULT,
    };
    match check(&input, &|| false) {
        Ok(report) => {
            let mut view = ReadbackView::from_report(&report);
            skips::explain(&mut view, skips::job_data(world));
            view
        }
        Err(c) => ReadbackView::not_checked(format!("the read-back was cancelled after {} of {} steps", c.done, c.total)),
    }
}

/// The read-back of the program of the world's one mount, posted in memory (nothing is written).
///
/// # Errors
/// The refusal of the post, by name: a program that does not post has nothing to read back.
pub fn readback_document(world: &World) -> Result<ReadbackView, String> {
    let posted = posting::post_setup_unwritten(world)?;
    Ok(readback_of(world, &posted))
}

/// The read-back that a `post` answer carries: one file is read back; a native bundle, several
/// files and one file per operation are "not checked" by name.
#[must_use]
pub fn readback_of_files(world: &World, files: &[posting::PostedMount]) -> ReadbackView {
    match files {
        [one] => readback_of(world, &one.posted),
        many => ReadbackView::not_checked(format!("the program is written as {} files; read-back reads one file", many.len())),
    }
}

mod compared;
mod given;
mod skips;

#[cfg(test)]
mod regression;

#[cfg(test)]
pub(crate) use regression::fixture_builtin_post;

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_gcode::readback::{Check, Finding, RuleId};

    fn report(statuses: [Status; 7], findings: Vec<Finding>) -> Report {
        let checks = RuleId::ALL.iter().zip(statuses).map(|(&rule, status)| Check { rule, status }).collect();
        Report { checks, findings, more: 0 }
    }
    fn all(s: &Status) -> [Status; 7] {
        std::array::from_fn(|_| s.clone())
    }

    #[test]
    fn a_finding_is_a_row_with_its_rule_and_line_and_fails_the_read_back() {
        let f = Finding { rule: RuleId::PlanMatch, line: 14, message: "X10; Y20 is off the plan".into(), compared: None };
        let mut st = all(&Status::Pass);
        st[4] = Status::Fail;
        let v = ReadbackView::from_report(&report(st, vec![f]));
        assert_eq!(v.verdict, Verdict::Failed);
        assert!(v.blocks_post);
        let row = &v.rows[0];
        assert_eq!((row.rule.as_str(), row.severity, row.line), ("plan-match", Severity::Error, Some(14)));
        // The message is data: a semicolon in it does not split it into two findings.
        assert_eq!(row.message, "X10; Y20 is off the plan");
        assert_eq!(v.to_json()["findings"][0]["line"], json!(14));
    }

    #[test]
    fn findings_without_a_failed_check_never_read_as_passed() {
        let f = Finding { rule: RuleId::Coverage, line: 3, message: "a cut is missing".into(), compared: None };
        let v = ReadbackView::from_report(&report(all(&Status::Pass), vec![f]));
        assert_eq!(v.verdict, Verdict::Failed);
        assert!(v.blocks_post);
        assert_eq!(v.rows.len(), 1);
    }

    #[test]
    fn a_report_where_nothing_was_judged_is_not_checked_never_passed() {
        let v = ReadbackView::from_report(&report(all(&Status::NotChecked("no unit word".into())), Vec::new()));
        assert_eq!(v.verdict, Verdict::NotChecked);
        assert!(!v.blocks_post);
        assert_eq!(v.rows.len(), RuleId::ALL.len(), "one not-checked row for each rule");
        assert!(v.rows.iter().all(|r| r.severity == Severity::NotChecked && r.line.is_none() && r.message == "no unit word"));
    }

    #[test]
    fn one_rule_not_checked_makes_the_read_back_partial_and_names_the_reason() {
        let mut st = all(&Status::Pass);
        st[1] = Status::NotChecked("no stock is stated".into());
        let v = ReadbackView::from_report(&report(st, Vec::new()));
        assert_eq!(v.verdict, Verdict::Partial);
        assert_eq!(v.rows.len(), 1);
        assert_eq!((v.rows[0].rule.as_str(), v.rows[0].message.as_str()), ("rapid-in-stock", "no stock is stated"));
    }

    #[test]
    fn only_a_report_where_every_rule_passed_is_passed() {
        let v = ReadbackView::from_report(&report(all(&Status::Pass), Vec::new()));
        assert_eq!((v.verdict, v.rows.len(), v.blocks_post), (Verdict::Passed, 0, false));
        assert_eq!(v.to_json()["verdict"], json!("passed"));
    }

    #[test]
    fn a_read_back_that_did_not_run_is_one_not_checked_row_for_the_whole_program() {
        let v = ReadbackView::not_checked("the program is written as 2 files");
        assert_eq!(v.verdict, Verdict::NotChecked);
        assert_eq!((v.rows[0].rule.as_str(), v.rows[0].line), (NOT_RUN_RULE, None));
        assert_eq!(v.to_json()["findings"][0]["severity"], json!("not-checked"));
    }
}
