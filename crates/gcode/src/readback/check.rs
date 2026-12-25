//! The entry point of the read-back: the line cap, the parse and the split of reader errors, the trace, the rules in order, the work cap and the cancel probe.
//! Provenance: clean-room, CamCraft's own read-back contract (plan of #5761); RS-274/NGC (NISTIR 6556) and ISO 6983 program semantics; fail-closed per the Prime Directive.

use super::compared::{Compared, Quantity};
use super::coverage::{coverage, CoverOut};
use super::flatten::{match_tol, unit_word, Unit};
use super::matcher::{plan_match, MatchOut};
use super::plan::ExpectedPlan;
use super::report::{Check, Finding, Report, RuleId, Status};
use super::rules_motion::{rules_motion, MotionOut};
use super::rules_tolerance::rules_tolerance;
use super::rules_travel::{half_step, rules_travel, travel_unjudged};
use super::space::quote;
use super::space::{Ctx, Space};
use super::trace::trace;
use super::trace_klartext::trace_klartext;
use crate::klartext::{parse_klartext_with, KlartextOptions};
use crate::types::{GcodeError, ParseOptions};

/// The stock of one operation, work frame, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StockBox {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// What the caller states about one planned operation, in the order of `ExpectedPlan::ops`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpContext {
    pub stock: Option<StockBox>,
    pub tool_radius: f64,
    /// The tool length offset number (`G43 H`) the operation must cut with; None = unstated, and the
    /// compare is not checked.
    pub length_offset: Option<u32>,
}

/// The deterministic size limit of one read-back. The same program gives the same answer on every host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Program lines read at most; counted before the parse.
    pub max_lines: usize,
    /// Point-to-segment distance tests made at most.
    pub max_work: u64,
}

impl Limits {
    pub const DEFAULT: Self = Self { max_lines: 2_000_000, max_work: 500_000_000 };
}

pub struct CheckInput<'a> {
    pub text: &'a str,
    pub options: &'a ParseOptions,
    /// Some: the program is HEIDENHAIN Klartext and is read with these options (`options` is not
    /// read). None: the RS-274 / ISO 6983 reader with `options`.
    pub klartext: Option<&'a KlartextOptions>,
    /// The unit that the caller asked the post to write.
    pub unit: Unit,
    pub plan: &'a ExpectedPlan,
    pub ops: &'a [OpContext],
    /// Program-frame stroke of X, Y, Z, mm; None = unstated. Read by `travel-limits`.
    pub travel: [Option<(f64, f64)>; 3],
    /// The machine's required path tolerance, mm. None: the report has no `path-tolerance` rule.
    pub path_tolerance: Option<f64>,
    /// The control blends corners and its tolerance word is read. Read by `path-tolerance`.
    pub blends: bool,
    pub limits: Limits,
}

/// The cancel probe answered true; no report was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled {
    pub done: usize,
    pub total: usize,
}

/// Read the posted program back and hold it to its plan.
///
/// # Errors
/// [`Cancelled`] when `cancel` answers true; it is asked once for each 4,096 moves of every loop.
pub fn check(input: &CheckInput<'_>, cancel: &dyn Fn() -> bool) -> Result<Report, Cancelled> {
    let mut report = check_all(input, cancel)?;
    if input.path_tolerance.is_none() {
        report.checks.retain(|c| c.rule != RuleId::PathTolerance);
    }
    Ok(report)
}

const ROTARY: &str = "the program turns an indexed rotary axis; read-back covers three linear axes";

fn check_all(input: &CheckInput<'_>, cancel: &dyn Fn() -> bool) -> Result<Report, Cancelled> {
    if input.plan.ops.len() != input.ops.len() {
        return Ok(Report::not_checked("the plan and its operation data do not agree"));
    }
    let lines = count_lines(input.text);
    if lines > input.limits.max_lines {
        let why = format!("the program has {lines} lines; read-back reads at most {}", input.limits.max_lines);
        return Ok(Report::not_checked(&why));
    }
    let read = match input.klartext {
        Some(k) => parse_klartext_with(input.text, &traverse_end_stated(k)),
        // The plan matcher still reconstructs modal state in physical line order.
        // Keep its existing refusal until it can follow calls and returns too.
        None if input.options.dialect.local_subprograms => {
            let mut options = input.options.clone();
            options.dialect.local_subprograms = false;
            crate::parse_with(input.text, &options)
        }
        None => crate::parse_with(input.text, input.options),
    };
    let prog = match read {
        Ok(p) => p,
        Err(e) => return Ok(unread(&e, input.text)),
    };
    let src: Vec<&str> = input.text.lines().collect();
    let tr = if input.klartext.is_some() { trace_klartext(&prog, &src) } else { trace(&prog, &src) };
    let mut mo = MatchOut::default();
    let tol = match tr.unit {
        Some((read, line)) => {
            if read != input.unit {
                let what = format!("the program is in {}; the post was asked for {}", unit_word(read), unit_word(input.unit));
                let word = |u| Some(unit_word(u).to_string());
                let compared = Compared::words(Quantity::ProgramUnit, word(input.unit), word(read));
                mo.findings.push(Finding { rule: RuleId::PlanMatch, line: line.max(1), message: quote(&src, line, &what), compared });
            }
            match_tol(read).min(match_tol(input.unit))
        }
        None => {
            mo.unjudged = Some("the program states no unit word".to_string());
            match_tol(input.unit).min(match_tol(Unit::Millimeters))
        }
    };
    let space = Space::new(input.plan, input.ops);
    let mut ctx = Ctx { prog: &prog, trace: &tr, lines: &src, tol, work: 0, max_work: input.limits.max_work, cancel };
    plan_match(&mut ctx, &space, &mut mo)?;
    let mut co = CoverOut::default();
    match mo.stopped {
        Some(line) => co.stopped = Some(line),
        None => coverage(&mut ctx, &space, &mo.holes, &mo.hole_moves, &mut co)?,
    }
    let rotary = !prog.index_turns.is_empty() || prog.sections.iter().any(|s| s.index_a.is_some());
    let slack = half_step(tr.unit.map_or(input.unit, |u| u.0));
    let mut mot = MotionOut::default();
    if rotary {
        mot.rapid_unjudged = Some(ROTARY.to_string());
        mot.clearance_unjudged = Some(ROTARY.to_string());
    } else if let Some(line) = mo.stopped {
        mot.rapid_unjudged = Some(ctx.stop_reason(line));
        mot.clearance_unjudged = Some(ctx.stop_reason(line));
    } else {
        rules_motion(&mut ctx, &space, input.ops, &mo, slack, &mut mot)?;
        if let Some(line) = mot.stopped {
            mot.rapid_unjudged.get_or_insert_with(|| ctx.stop_reason(line));
            mot.clearance_unjudged.get_or_insert_with(|| ctx.stop_reason(line));
        }
    }
    let mut travel = Vec::new();
    let tl = match (rotary, travel_unjudged(&input.travel)) {
        (true, _) => Status::NotChecked(ROTARY.to_string()),
        (false, Some(why)) => Status::NotChecked(why),
        (false, None) => {
            let unjudged = rules_travel(&ctx, &input.travel, slack, &mut travel)?;
            status(travel.is_empty(), unjudged)
        }
    };
    let mut tolerance = Vec::new();
    let pt = match input.path_tolerance {
        None => Status::NotChecked("the machine states no path tolerance".to_string()),
        Some(r) if !(r.is_finite() && r > 0.0) => {
            Status::NotChecked("the machine's path tolerance is not a length above 0".to_string())
        }
        Some(_) if !input.blends => Status::NotChecked("the tolerance words of this control are not read".to_string()),
        Some(r) => {
            rules_tolerance(&ctx, r, &mut tolerance)?;
            status(tolerance.is_empty(), None)
        }
    };
    let rule_clean = |rule| !mot.findings.iter().any(|f: &Finding| f.rule == rule);
    let ris = status(rule_clean(RuleId::RapidInStock), mot.rapid_unjudged.clone());
    let cl = status(rule_clean(RuleId::Clearance), mot.clearance_unjudged.clone());
    let pm = status(mo.findings.is_empty(), mo.stopped.map(|l| ctx.stop_reason(l)).or(mo.unjudged));
    let cv = status(co.findings.is_empty(), co.stopped.map(|l| ctx.stop_reason(l)));
    let mut report = Report { checks: Vec::with_capacity(RuleId::ALL.len()), findings: Vec::new(), more: 0 };
    for rule in RuleId::ALL {
        let st = match rule {
            RuleId::Readable => Status::Pass,
            RuleId::PlanMatch => pm.clone(),
            RuleId::Coverage => cv.clone(),
            RuleId::RapidInStock => ris.clone(),
            RuleId::Clearance => cl.clone(),
            RuleId::TravelLimits => tl.clone(),
            RuleId::PathTolerance => pt.clone(),
        };
        report.checks.push(Check { rule, status: st });
    }
    report.findings.extend(mo.findings);
    report.findings.extend(co.findings);
    report.findings.extend(mot.findings);
    report.findings.extend(travel);
    report.findings.extend(tolerance);
    report.cap();
    Ok(report)
}

/// The work-frame Z that read-back gives `M140 MB MAX` when the caller states no traverse end: a
/// height far above every part. The retract is a machine-frame rapid in the Klartext trace, so no
/// rule judges a move by this Z, and the axis is unknown until a block states it again.
pub const READBACK_TRAVERSE_END_Z: f64 = 1.0e5;

/// The Klartext options of read-back: the caller's, with [`READBACK_TRAVERSE_END_Z`] where the
/// caller states no traverse end of the tool axis.
fn traverse_end_stated(k: &KlartextOptions) -> KlartextOptions {
    let mut k = k.clone();
    k.tool_axis_max_z.get_or_insert(READBACK_TRAVERSE_END_Z);
    k
}

/// Fail on a finding; else not checked with the first reason; else pass.
fn status(clean: bool, reason: Option<String>) -> Status {
    match (clean, reason) {
        (false, _) => Status::Fail,
        (true, Some(r)) => Status::NotChecked(r),
        (true, None) => Status::Pass,
    }
}

/// Lines of `text`: its line ends, plus one for a last line with no end. One pass over the bytes.
fn count_lines(text: &str) -> usize {
    let ends = text.bytes().filter(|&b| b == b'\n').count();
    if text.is_empty() || text.ends_with('\n') {
        ends
    } else {
        ends.saturating_add(1)
    }
}

/// The report of a program that does not parse. A word the reader states it does not read makes the
/// whole program not checked; a malformed program fails `readable` on its line.
fn unread(e: &GcodeError, text: &str) -> Report {
    let malformed = |line: usize| {
        let mut r = Report::not_checked("the program does not read back");
        if let Some(c) = r.checks.iter_mut().find(|c| c.rule == RuleId::Readable) {
            c.status = Status::Fail;
        }
        let src = text.lines().nth(line.saturating_sub(1)).map_or_else(Vec::new, |l| vec![l]);
        let what = e.to_string();
        r.findings.push(Finding { rule: RuleId::Readable, line: line.max(1), message: quote(&src, 1, &what), compared: None });
        r
    };
    match e {
        GcodeError::UnknownWord { line, word } => {
            Report::not_checked(&format!("line {line}: the reader does not read {word}"))
        }
        GcodeError::UnsupportedCode { line, code, .. } => {
            Report::not_checked(&format!("line {line}: the reader does not read {code}"))
        }
        GcodeError::InvalidOptions { .. } => Report::not_checked(&e.to_string()),
        GcodeError::Syntax { line, .. }
        | GcodeError::MissingUnitMode { line }
        | GcodeError::MissingReferencePosition { line, .. }
        | GcodeError::InvalidArc { line, .. }
        | GcodeError::InvalidCycle { line, .. }
        | GcodeError::InvalidModal { line, .. }
        | GcodeError::OutOfRange { line, .. } => malformed(*line),
        // A G41/G42 program the reader refuses fails `readable`: a refused program never reads as passed.
        GcodeError::CutterComp { line, .. } => malformed(*line),
    }
}
