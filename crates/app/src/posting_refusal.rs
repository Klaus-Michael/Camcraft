//! A refused post with its findings next to its words (#5859 I3). The
//! engine gives each warning that holds the post with its data
//! (`post::PostWarning`); a [`Refusal`] keeps them beside the reason, so
//! that the window groups data and never reads the reason back. The data
//! never decides whether a post is refused: a refusal is an `Err`, with or
//! without findings. For the clients (I4) it also keeps the problems of the
//! program gate, and the warnings beside a reason that is more than their list.
//!
//! The entry points here are the posts of the window. The ones of
//! `posting` give the same refusal as its reason alone.
//! Provenance: our own post path; no HSMWorks material involved.

use super::{agie, missing_setup_problem, mounts, per_op, post_script_as, post_script_body_with, script_of, shown_findings, GateProblemKind, GateReport, Posted, PostedFile, PostedMount};
use crate::post::{engine::PostOutput, options::OptionValue, PostWarning};
use crate::post_refusal_groups::{block_swallowed, warning_list, LIST_MAX};
use crate::schema::PostRef;
use flecs_ecs::prelude::{Entity, World};
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

/// Why a post was refused.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refusal {
    /// The whole reason, in the post's own words.
    pub reason: String,
    /// The warnings of the engine that held this post, one for each counted
    /// warning and in its order. Empty when something else refused it.
    pub findings: Vec<PostWarning>,
    /// What `reason` says after the last warning (the offer of another post).
    pub hint: String,
    /// The problems of the program gate that held this post, in its order.
    /// Empty when something else refused it.
    pub gate: Vec<GateProblem>,
    /// The engine's warnings of a refusal that says more than its list of
    /// warnings (a swallowed record, a native job). They are for the
    /// clients: the window shows such a reason whole, so they are not in
    /// `findings`.
    pub beside: Vec<PostWarning>,
}

/// One problem of the program gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateProblem {
    /// The clause that found it; `None` as [`GateReport::kind_of`] says.
    pub kind: Option<GateProblemKind>,
    pub text: String,
    /// The keys of the operations that it names (#4812).
    pub ops: Vec<String>,
}

impl Refusal {
    /// The refusal of a program that came back with warnings. `scope` names
    /// the mount or the operation, and is empty for the one-file post.
    pub(super) fn by_warnings(scope: &str, out: &PostOutput, hint: String) -> Self {
        let scope = if scope.is_empty() { String::new() } else { format!("{scope}: ") };
        let shown = out.formatted_warnings();
        let reason = format!("post blocked - {scope}{}{hint}", warning_list(&shown));
        Self { reason, findings: shown_findings(out), hint, ..Self::default() }
    }

    /// The refusal of a run in which `onCommand` swallowed records (#7820).
    pub(crate) fn by_swallowed(scope: &str, out: &PostOutput) -> Self {
        Self { reason: block_swallowed(scope, out), beside: shown_findings(out), ..Self::default() }
    }

    /// The refusal of a gate with problems: `head`, then the problems joined.
    pub(super) fn by_gate(head: &str, report: &GateReport) -> Self {
        let ops = |i: usize| report.problem_ops.iter().filter(|(k, _)| *k == i).flat_map(|(_, keys)| keys.clone()).collect();
        let problem = |(i, p): (usize, &String)| GateProblem { kind: report.kind_of(i), text: p.clone(), ops: ops(i) };
        Self {
            reason: format!("{head} - {}", report.problems.join("; ")),
            gate: report.problems.iter().enumerate().map(problem).collect(),
            ..Self::default()
        }
    }

    /// A refusal of the program walk, before a record is built. The one of
    /// #8206 (a setup reference that gives no frame) keeps its words and is
    /// also the gate problem that verify gives; each other one has its
    /// words only.
    pub(super) fn of_walk(world: &World, why: String) -> Self {
        let missing = |(key, e): &(String, Entity)| missing_setup_problem(world, key, e).is_some_and(|w| w == why);
        if !crate::active_program::active(world).iter().any(missing) {
            return why.into();
        }
        let problem = GateProblem { kind: Some(GateProblemKind::MissingSetup), text: why.clone(), ops: Vec::new() };
        Self { reason: why, gate: vec![problem], ..Self::default() }
    }

    /// The reason gives the warnings in groups, because they are longer
    /// than [`LIST_MAX`] one by one (`warning_list`, #6126).
    #[must_use]
    pub fn lists_groups(&self) -> bool {
        let joins = "; ".len() * self.findings.len().saturating_sub(1);
        self.findings.iter().map(|f| f.text.len()).sum::<usize>() + joins > LIST_MAX
    }
}

/// The reason, as the refusal has always read.
impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

/// A refusal that no engine warning made.
impl From<String> for Refusal {
    fn from(reason: String) -> Self {
        Self { reason, ..Self::default() }
    }
}

impl From<&str> for Refusal {
    fn from(reason: &str) -> Self {
        Self::from(reason.to_owned())
    }
}

impl From<Refusal> for String {
    fn from(refusal: Refusal) -> Self {
        refusal.reason
    }
}

/// [`super::post_mounts`], with the findings of a refusal.
pub fn post_mounts(world: &World, out_path: &Path) -> Result<Vec<PostedMount>, Refusal> {
    mounts::post_mounts_with(world, out_path, true, None, None)
}

/// [`super::post_per_op`], with the findings of a refusal.
pub fn post_per_op(world: &World, dir: &Path, program: &str) -> Result<Vec<PostedFile>, Refusal> {
    per_op::per_op_by_setup(world, dir, program, None, per_op::PerOpMode::Write)
}

type Overrides<'a> = Option<&'a BTreeMap<String, OptionValue>>;

/// [`super::post_mounts_with_script_options`], or with `explicit` its form
/// for a resolved post, with the findings of a refusal.
///
/// # Errors
/// The refusal of the post; nothing was written.
pub fn post_mounts_through(
    world: &World,
    out_path: &Path,
    explicit: Option<(&PostRef, &str)>,
    extra: Overrides<'_>,
) -> Result<Vec<PostedMount>, Refusal> {
    mounts::post_mounts_with(world, out_path, true, explicit.map(|(post, cps)| (Some(post), cps)), extra)
}

/// [`super::post_per_op_with_script_options`], or with `explicit` its form
/// for a resolved post, with the findings of a refusal.
///
/// # Errors
/// The refusal of the post; nothing was written.
pub fn post_per_op_through(
    world: &World,
    dir: &Path,
    program: &str,
    explicit: Option<(&PostRef, &str)>,
    extra: Overrides<'_>,
) -> Result<Vec<PostedFile>, Refusal> {
    match explicit {
        None => per_op::per_op_by_setup(world, dir, program, extra, per_op::PerOpMode::Write),
        Some((post, cps)) => per_op::per_op_for_post(world, dir, program, post, cps, extra),
    }
}

/// [`super::post_setup_with_script_options`], with the findings of a refusal.
pub(super) fn post_setup(
    world: &World,
    out_path: &Path,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Posted, Refusal> {
    let post = mounts::single(world, true)?.post;
    let (label, cps) = script_of(&post)?;
    post_script_as(world, out_path, &cps, Some(&label), Some(&post), extra)
}

/// [`super::post_setup_unwritten`], with the findings of a refusal.
pub fn post_setup_unwritten(world: &World) -> Result<Posted, Refusal> {
    let post = mounts::single(world, true)?.post;
    if agie::is_native(&post) {
        return Err("Agie Wire EDM jobs require a job directory on the desktop or CLI".into());
    }
    let (label, cps) = script_of(&post)?;
    let posted = post_script_body_with(world, &cps, Some(&label), Some(&post), None);
    match &posted {
        Ok(p) => tracing::info!(bytes = p.program.len(), ops = p.ops, lines = p.lines, "NC program posted, not written"),
        Err(why) => tracing::warn!("NC program not posted: {why}"),
    }
    posted
}
