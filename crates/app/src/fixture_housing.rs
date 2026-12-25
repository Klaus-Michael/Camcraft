//! The spindle housing the fixture laws judge, and the coverage line for
//! each part of it they cannot judge (#5775, #7025, #7251): a machine
//! that states no spindle body, and one that states only the nose below
//! a wider head. No housing size is ever assumed; what was not judged is
//! named, never read as clear.
//!
//! Provenance: our own composition over the machine file's stated spindle
//! body; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::fixture;
use crate::machine::Machine;
use crate::model;

/// The spindle housing the fixture laws judge, as `(radius, length)`:
/// only a machine that states both its body diameter and its body length
/// has one. The one read for the fixture check, its coverage line and the
/// NC simulation (#5775).
#[must_use]
pub fn housing_of(machine: Option<&Machine>) -> Option<(f64, f64)> {
    machine.and_then(|m| m.spindle_d.zip(m.spindle_len)).map(|(d, l)| (d * 0.5, l))
}

/// Whether the machine carries its tool in a milling spindle, whose
/// housing the fixture laws can judge: a plasma, waterjet, laser or EDM
/// head, and a lathe turret, have no such housing to be missing. No
/// machine reads as the default mill.
#[must_use]
pub fn spindle_turns(machine: Option<&Machine>) -> bool {
    use crate::machine::Kind;
    matches!(crate::machine::kind(machine), Kind::Mill | Kind::MillTurn)
}

/// The prefix of the coverage line when the spindle housing is unknown.
pub const HOUSING_NOT_JUDGED: &str = "spindle housing not checked against the workholding";

/// #7251: the prefix of the coverage line when the machine states only
/// the spindle nose (`spindle.body_nose_only`).
pub const HEAD_NOT_JUDGED: &str = "spindle head above the nose not checked against the workholding";

/// Which part of the spindle housing the fixture check could not judge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HousingGap {
    /// No body is stated (or no machine is mounted): no housing at all.
    Body,
    /// #7251: the nose is stated and judged; the head above it is not.
    Head,
}

impl HousingGap {
    /// The `check` word of `get_fixture_findings`' `not_checked` entry.
    #[must_use]
    pub fn check(self) -> &'static str {
        match self {
            Self::Body => "spindle housing",
            Self::Head => "spindle head above the nose",
        }
    }

    fn line(self) -> &'static str {
        match self {
            Self::Body => HOUSING_NOT_JUDGED,
            Self::Head => HEAD_NOT_JUDGED,
        }
    }

    fn judged(self) -> &'static str {
        match self {
            Self::Body => "only the tool, shank and holder were checked",
            Self::Head => "the tool, shank, holder and spindle nose were checked",
        }
    }
}

/// The part of the housing this machine leaves unjudged; `None` when its
/// whole stated body is judged, or it has no milling spindle.
#[must_use]
pub fn gap_of(machine: Option<&Machine>) -> Option<HousingGap> {
    if !spindle_turns(machine) {
        return None;
    }
    match (housing_of(machine), machine) {
        (None, _) => Some(HousingGap::Body),
        (Some(_), Some(m)) if m.spindle_nose_only => Some(HousingGap::Head),
        _ => None,
    }
}

/// #5775/#7251: the not-judged lines for the ops whose fixture check ran
/// without (part of) the spindle housing - their setup has workholding
/// steel, and its machine states no body, only the nose, or no machine
/// is mounted. One clause per machine, the ops in program order.
#[must_use]
pub fn housing_not_judged(world: &World) -> Option<String> {
    let gaps = housing_gaps(world);
    let lines: Vec<String> = [HousingGap::Body, HousingGap::Head]
        .into_iter()
        .filter_map(|kind| {
            let clauses: Vec<String> = gaps
                .iter()
                .filter(|(g, _, _)| *g == kind)
                .map(|(_, label, names)| format!("{label} ({})", names.join(", ")))
                .collect();
            (!clauses.is_empty()).then(|| format!("{}: {} - {}", kind.line(), clauses.join("; "), kind.judged()))
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join("; "))
}

/// #7025: the same gaps as data, for `get_fixture_findings`: one
/// `(gap, reason, operation keys)` per machine, the ops in program order.
/// Empty when every op beside workholding had its housing judged, and
/// over stale paths (the fixture walk then gives no verdict at all).
#[must_use]
pub fn housing_gaps(world: &World) -> Vec<(HousingGap, String, Vec<String>)> {
    let Ok(ops) = crate::posting::program_ops(world) else { return Vec::new() };
    let mut by_machine: Vec<(HousingGap, String, Vec<String>)> = Vec::new();
    for (name, e) in ops {
        let Some(op) = model::operation_of(world, &e) else { continue };
        if model::toolpath_of(world, &e).is_none() {
            continue;
        }
        let (turning, fixed) = fixture::workholding_for(world, op.setup.as_deref());
        if turning.is_empty() && fixed.is_empty() {
            continue;
        }
        let (path, machine) = crate::machine::of_setup(world, op.setup.as_deref());
        let Some(gap) = gap_of(machine.as_ref()) else { continue };
        let label = match machine {
            Some(m) => {
                let name = if m.model.is_empty() { path.to_string() } else { m.model.clone() };
                // #7025: name the size the file leaves out, not both when one is stated.
                let missing = match (m.spindle_d, m.spindle_len) {
                    (Some(_), None) => "length",
                    (None, Some(_)) => "diameter",
                    _ => "diameter and length",
                };
                match gap {
                    HousingGap::Body => format!("machine '{name}' states no spindle body {missing}"),
                    HousingGap::Head => format!("machine '{name}' states the spindle nose only"),
                }
            }
            None => "no machine is mounted".to_owned(),
        };
        match by_machine.iter_mut().find(|(g, l, _)| *g == gap && *l == label) {
            Some((_, _, names)) => names.push(name),
            None => by_machine.push((gap, label, vec![name])),
        }
    }
    by_machine
}

/// The NC simulation's note for the same gap: steel to judge, and a
/// housing (or the head above its nose) the machine does not state.
#[must_use]
pub fn sim_note(machine: Option<&Machine>, has_fixtures: bool) -> Option<String> {
    let gap = gap_of(machine).filter(|_| has_fixtures)?;
    let why = match (gap, machine) {
        (_, None) => "no machine is mounted",
        (HousingGap::Body, Some(_)) => "the machine states no spindle body diameter and length",
        (HousingGap::Head, Some(_)) => "the machine states the spindle nose only",
    };
    Some(format!("{}: {why} - {}", gap.line(), gap.judged()))
}
