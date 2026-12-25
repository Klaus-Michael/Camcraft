//! Present the findings that held the post, without re-running its gate.
//! Provenance: our own post engine findings and verify warnings (#5490, #5859).

use camcraft_app::{model, operation, posting::Refusal, verify::Warning};
use flecs_ecs::prelude::World;

pub(super) const FLUTE_FIX: &str = "Use a tool with a longer flute.";

#[derive(Clone, Debug)]
pub(super) struct Summary {
    pub(super) cause: Option<String>,
    pub(super) findings: Vec<String>,
}

/// The summary of the findings that held the post (#5859): the findings are
/// data, and no text of the reason is read. `None` keeps the whole reason on
/// show: no finding names a move, or the reason already gives its warnings
/// in groups.
pub(super) fn from_refusal(world: &World, refusal: &Refusal) -> Option<Summary> {
    if refusal.lists_groups() {
        return None;
    }
    let mut rows = Vec::<Row<'_>>::new();
    let mut cause = None;
    let mut has_moves = false;
    for finding in &refusal.findings {
        let line = finding.text.as_str();
        let Some((operation, warning)) = operation::finding_of(finding) else {
            rows.push(Row::Raw(line));
            continue;
        };
        let Some((key, at)) = move_key(warning) else {
            rows.push(Row::Raw(line));
            continue;
        };
        has_moves = true;
        if cause.is_none()
            && matches!(
                key,
                Warning::ShankHit { .. }
                    | Warning::HolderHit { .. }
                    | Warning::SweepHit { .. }
                    | Warning::ShankEnclosure { .. }
            )
            && let Some((first_short, flute_mm, depth_mm)) = short_flute(world, operation)
            && at >= first_short
        {
            cause = Some(format!(
                "{operation}: the {flute_mm} mm flute is too short for a cut {depth_mm} mm below the stock top."
            ));
        }
        if let Some(moves) = rows.iter_mut().find_map(|row| match row {
            Row::Moves {
                operation: other_operation,
                key: other,
                moves,
                ..
            } if *other_operation == operation && *other == key => Some(moves),
            _ => None,
        }) {
            moves.push(at);
        } else {
            rows.push(Row::Moves {
                operation,
                key,
                first_line: line,
                moves: vec![at],
            });
        }
    }
    let mut findings: Vec<String> = rows.into_iter().map(Row::label).collect();
    if let Some(last) = findings.last_mut() {
        last.push_str(&refusal.hint);
    }
    has_moves.then_some(Summary { cause, findings })
}

/// The first move, the flute and the depth of the operation's flute reading.
/// It is advisory, so it is not among the findings that held the post: it is
/// read from the operation that a finding names by its key.
fn short_flute(world: &World, operation: &str) -> Option<(usize, f64, f64)> {
    let entity = model::find_by_name(world, operation)?;
    model::with_toolpath(world, &entity, |path| {
        path.warnings.iter().find_map(|warning| match *warning {
            Warning::FluteShort { at, flute_mm, depth_mm }
                if flute_mm.is_finite() && flute_mm > 0.0 && depth_mm.is_finite() && depth_mm > flute_mm =>
            {
                Some((at, flute_mm, depth_mm))
            }
            _ => None,
        })
    })?
}

enum Row<'a> {
    Raw(&'a str),
    Moves {
        operation: &'a str,
        key: Warning,
        first_line: &'a str,
        moves: Vec<usize>,
    },
}

// Compare the complete typed diagnostic with only the move index removed.
// A crossing names a pair, and unjudged rest does not locate a move.
// #6716: a ShankHit's spot and shortfall also leave the key - they name
// where the first strike landed, measurements of the finding, not its
// identity; moves of one cause group together though each names its own
// spot (the rotary law convicts nearly every move of a flute-reach graze).
fn move_key(mut warning: Warning) -> Option<(Warning, usize)> {
    let at = match &mut warning {
        Warning::Gouge { at }
        | Warning::StockChamferGouge { at }
        | Warning::StockDeburrGouge { at }
        | Warning::ShankEnclosure { at, .. }
        | Warning::HolderHit { at, .. }
        | Warning::SweepHit { at, .. }
        | Warning::RapidInStock { at }
        | Warning::RapidNotJudged { at }
        | Warning::SectionUnjudged { at, .. }
        | Warning::RapidInPart { at }
        | Warning::FirstTraverseLow { at, .. }
        | Warning::FirstTraverseUnderTable { at, .. }
        | Warning::FixtureHit { at, .. }
        | Warning::NonFinite { at }
        | Warning::Envelope { at, .. }
        | Warning::AvoidHit { at, .. }
        | Warning::UndercutLift { at } => std::mem::take(at),
        Warning::ShankHit { at, point, short_mm, .. } => {
            *point = None;
            *short_mm = 0.0;
            std::mem::take(at)
        }
        _ => return None,
    };
    Some((warning, at))
}

impl Row<'_> {
    fn label(self) -> String {
        let (operation, key, first_line, mut moves) = match self {
            Self::Raw(line) => return line.to_owned(),
            Self::Moves {
                operation,
                key,
                first_line,
                moves,
            } => (operation, key, first_line, moves),
        };
        if moves.len() == 1 {
            return first_line.to_owned();
        }
        let findings = moves.len();
        moves.sort_unstable();
        moves.dedup();
        let count = moves.len();
        let ranges = move_ranges(&moves);
        let plural = if count == 1 { "move" } else { "moves" };
        let count = if findings == count {
            format!("{count} {plural}")
        } else {
            format!("{count} {plural}, {findings} findings")
        };
        let location = format!("{plural} {ranges}");
        if let Warning::ShankHit { part, .. } = key {
            let material = if part {
                "the part or an island"
            } else {
                "uncut stock"
            };
            format!("{operation}: shank/holder collides with {material} on {location} ({count})")
        } else {
            format!("{first_line} — {location} ({count})")
        }
    }
}

fn move_ranges(moves: &[usize]) -> String {
    let mut ranges = Vec::new();
    for run in moves.chunk_by(|a, b| a.checked_add(1) == Some(*b)) {
        let start = run[0];
        let end = run[run.len() - 1];
        ranges.push(if start == end {
            start.to_string()
        } else {
            format!("{start}-{end}")
        });
    }
    ranges.join(", ")
}

#[cfg(test)]
mod tests;
