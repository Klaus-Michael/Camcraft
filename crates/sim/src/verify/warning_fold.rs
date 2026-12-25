//! The moves each verifier warning names and the display fold of a
//! warning list (#261, #6030, #6716): one line per group of the same
//! kind, the first warning's own text with the group's size after it,
//! and the move a click on the line frames. Pure functions over
//! [`Warning`]; the app re-exports them for the verify report, the
//! viewport and the operation pane.
//!
//! Provenance: our own grouping of our own `verify::Warning` list; no
//! vendor material consulted.

use super::types::Warning;

/// The moves `w` names, in its own order (`Crossing`'s pair, or the
/// one `at`); `[None, None]` for a warning that locates nothing.
#[must_use]
pub fn moves_named(w: &Warning) -> [Option<usize>; 2] {
    match w {
        Warning::Crossing { moves } => [Some(moves[0]), Some(moves[1])],
        Warning::Gouge { at }
        | Warning::StockChamferGouge { at }
        | Warning::StockDeburrGouge { at }
        | Warning::ShankHit { at, .. }
        | Warning::ShankEnclosure { at, .. }
        | Warning::SweepHit { at, .. }
        | Warning::RapidInStock { at }
        | Warning::RapidNotJudged { at }
        | Warning::PlungeNotJudged { at }
        | Warning::CenterCutPlunge { at }
        | Warning::RapidInPart { at }
        | Warning::UndercutLift { at }
        | Warning::FirstTraverseLow { at, .. }
        | Warning::FirstTraverseUnderTable { at, .. }
        | Warning::FixtureHit { at, .. }
        | Warning::AvoidHit { at, .. }
        | Warning::HolderHit { at, .. }
        | Warning::NonFinite { at }
        | Warning::Envelope { at, .. }
        // #1531: the cutting move nearest the worst unformed rest.
        | Warning::RestUnformed { at, .. }
        | Warning::Scallop { at, .. }
        | Warning::BeyondReach { at, .. }
        | Warning::ProbeSearch { at, .. }
        // #7133: a bore touch that cannot reach a wall.
        | Warning::ProbeReach { at, .. }
        | Warning::SinkerFinishOrder { at, .. }
        | Warning::DrillUndersize { at, .. }
        // #3525: the first cutting move below the flute's reach.
        | Warning::FluteShort { at, .. }
        // #3679: the feed plunge deeper than one stepdown below the
        // uncut floor.
        | Warning::PlungeTooDeep { at, .. }
        | Warning::SectionUnjudged { at, .. }
        // #5447: the feed that goes down steeper than the tool's ramp limit.
        | Warning::RampTooSteep { at, .. } => [Some(*at), None],
        // #3748: the first cut of the selected entry.
        | Warning::EntryNotRecommended { at, .. }
        // #3884: the plunge is the user's entry; its first cut.
        | Warning::PlungeIntoStock { at }
        // #3849: clean-up pass above the engagement limit.
        | Warning::EngagementExceeded { at, .. }
        // #5566: Groove tool running a Threading pattern.
        | Warning::GrooveThreadPattern { at }
        // #3696: rest material held back where no pass holds the load.
        | Warning::RestMaterialLeft { at, .. } => [Some(*at), None],
        // #3035: the fallback names areas in the notes, not one move;
        // #3884: so do the stand-in entries; #5730: and the stand-in dives.
        Warning::RestUnjudged { .. }
        // #7036: an unjudged envelope measured nothing to locate.
        | Warning::EnvelopeUnjudged { .. }
        | Warning::StrategyFallback { .. }
        | Warning::EntryStandIn { .. }
        | Warning::StandInDive { .. } => [None, None],
    }
}

/// The first move `w` names - the one a click on its line frames.
#[must_use]
pub fn first_move(w: &Warning) -> Option<usize> {
    moves_named(w)[0]
}

/// The display fold of verifier warnings (#261, #6030, #6716): one line
/// per group of the same kind, in first-appearance order - the first
/// warning's own text (naming the spot and the cause where its law read
/// them), with the group's size spelled after it. Each line's first
/// located move: the move a click on the line frames and the viewport
/// marks; `None` for a group whose first warning locates nothing
/// (`RestUnjudged`).
///
/// The verify report's warnings row and the operation pane's lines are
/// this one fold (#6716): a law that convicts nearly every move of a
/// path reports one named finding, not a wall of bare lines. The full
/// list is the persisted cache format and still round-trips through the
/// project file; `ShankHit`'s two flavors (stock vs part/island) group
/// apart because they read differently and mean different fixes.
#[must_use]
pub fn fold_warnings_located(warnings: &[Warning]) -> Vec<(String, Option<usize>)> {
    fn key(w: &Warning) -> (u8, bool) {
        match w {
            Warning::Crossing { .. } => (0, false),
            Warning::Gouge { .. } => (1, false),
            Warning::StockChamferGouge { .. } | Warning::StockDeburrGouge { .. } => (1, true),
            Warning::ShankHit { part, .. } => (2, *part),
            Warning::RapidInStock { .. } => (3, false),
            Warning::RapidInPart { .. } => (3, true),
            // #2901: the first traverse under a top - its own fix (raise
            // the clearance height), clear of the avoid range (216..=220).
            Warning::FirstTraverseLow { .. } => (221, false),
            // #3081: a down-pointing tool axis under the table top - the
            // opposite fix (lower the clearance plane), so its own line.
            Warning::FirstTraverseUnderTable { .. } => (224, false),
            Warning::NonFinite { .. } => (4, false),
            Warning::Envelope { .. } => (5, false),
            // Fixture hits group by the part that hit (M3.2 stage B): a
            // shank against a vise reads differently from a rapid into
            // the table, and the fixes differ too.
            Warning::FixtureHit { fixture_part, .. } => (6 + *fixture_part as u8, false),
            Warning::AvoidHit { part, .. } => (216 + *part as u8, false),
            // Sweep hits (M5.1 stage G) split stock from part like the
            // shank law's two flavors; the key space starts clear of
            // the fixture range's worst case.
            Warning::SweepHit { part, .. } => (200 + *part as u8, false),
            // The envelope's unjudged hidden half (M13.1) reads apart from
            // its measured numbers: "not judged" is not a deviation.
            Warning::RestUnjudged { .. } => (210, false),
            // #7036: the envelope not judged at all - its own line.
            Warning::EnvelopeUnjudged { .. } => (236, false),
            // #5566: Groove tool running a thread pattern - advisory.
            Warning::GrooveThreadPattern { .. } => (237, false),
            // The scallop reading (M13.9): a quality note, its own line.
            Warning::Scallop { .. } => (211, false),
            // Material beyond an upright ball's reach: advisory, its own line
            // (237 is held by #5447's ramp limit PR #5626).
            Warning::BeyondReach { .. } => (240, false),
            // A probe's deep search limit (#570): advisory, its own line.
            Warning::ProbeSearch { .. } => (214, false),
            // #7133: a bore touch that cannot reach a wall - blocking,
            // its own line. At this branch's base 236 was the next free;
            // main then took 236 (EnvelopeUnjudged), and 237 is held by
            // #5447's ramp step (pushed, in the queue), so ProbeReach
            // takes 238. A shared key groups the two kinds on one display
            // line, which a blocking finding must not do.
            Warning::ProbeReach { .. } => (238, false),
            // #7677: failed model slice - blocking, its own line naming the plane and move.
            Warning::SectionUnjudged { .. } => (239, false),
            // A sinker finish out of order (#543): advisory, its own line.
            Warning::SinkerFinishOrder { .. } => (215, false),
            // An undercut cutter's Z move under material (#1444): its own line,
            // clear of the avoid range (216..=220) and of 221.
            Warning::UndercutLift { .. } => (222, false),
            // A hole wider than its drill (#2496): advisory, its own line,
            // clear of the avoid range (216..=220) and of 221 (#3040).
            Warning::DrillUndersize { .. } => (223, false),
            // Adaptive's fallback to Offset rings (#3035): advisory, its
            // own line, clear of the keys above (224 is the table's).
            Warning::StrategyFallback { .. } => (225, false),
            // #3525: a cut deeper than the flute length - the cause of
            // the shank findings after it, its own line (advisory).
            Warning::FluteShort { .. } => (226, false),
            // #3679: a feed plunge deeper than one stepdown below the
            // uncut floor - a tool-load note, its own line (advisory).
            Warning::PlungeTooDeep { .. } => (227, false),
            // #3748: a selected entry that is not the recommended Arc on
            // a start-side pass - advisory, its own line.
            Warning::EntryNotRecommended { .. } => (227, false),
            // #3884: the stand-in entries and a selected Plunge into
            // uncut stock of a start-side pass - advisory, own lines.
            Warning::EntryStandIn { .. } => (228, false),
            Warning::PlungeIntoStock { .. } => (229, false),
            // #3849: trochoidal clean-up engagement above limit - advisory.
            Warning::EngagementExceeded { .. } => (230, false),
            // #5681: a plunge of a tool that is not centre-cutting into stock - holds the post.
            Warning::CenterCutPlunge { .. } => (231, false),
            // #5730: a stand-in axial dive on a planar ladder - advisory, its own line.
            Warning::StandInDive { .. } => (232, false),
            // #6030: the station budget stopped before this rapid was
            // judged. It holds the post, and it is not a stock hit.
            Warning::RapidNotJudged { .. } => (233, false),
            // #7967: a plunge at a rim that the stock probe cannot read. It
            // holds the post, and it is not a conviction.
            Warning::PlungeNotJudged { .. } => (233, false),
            // #3696: rest material held back where no pass holds the load.
            Warning::RestMaterialLeft { .. } => (234, false),
            // #1531: rest a flat or bull-nose cannot form, its own line.
            Warning::RestUnformed { .. } => (234, false),
            // #5645: the column reading, when the axis is no direction.
            // Its own line: the words differ from a cylinder collision.
            Warning::ShankEnclosure { part, .. } => (235, *part),
            // #5447: a feed down steeper than the tool's ramp limit -
            // a tool note, its own line (advisory), clear of 236.
            Warning::RampTooSteep { .. } => (237, false),
            // A lathe holder's rub (#369) splits part from stock too.
            Warning::HolderHit { part, .. } => (212 + *part as u8, false),
        }
    }
    fn last_move(w: &Warning) -> usize {
        match w {
            Warning::Crossing { moves } => moves[1],
            Warning::Gouge { at }
            | Warning::StockChamferGouge { at }
            | Warning::StockDeburrGouge { at }
            | Warning::ShankHit { at, .. }
            | Warning::ShankEnclosure { at, .. }
            | Warning::HolderHit { at, .. }
            | Warning::SweepHit { at, .. }
            | Warning::RapidInStock { at }
            | Warning::RapidNotJudged { at }
            | Warning::PlungeNotJudged { at }
            | Warning::CenterCutPlunge { at }
            | Warning::RapidInPart { at }
            | Warning::UndercutLift { at }
            | Warning::FirstTraverseLow { at, .. }
            | Warning::FirstTraverseUnderTable { at, .. }
            | Warning::FixtureHit { at, .. }
            | Warning::AvoidHit { at, .. }
            | Warning::NonFinite { at }
            | Warning::Envelope { at, .. }
            | Warning::RestUnjudged { at, .. }
            | Warning::EnvelopeUnjudged { at, .. }
            | Warning::RestUnformed { at, .. }
            | Warning::Scallop { at, .. }
            | Warning::BeyondReach { at, .. }
            | Warning::ProbeSearch { at, .. }
            | Warning::ProbeReach { at, .. }
            | Warning::SectionUnjudged { at, .. }
            | Warning::SinkerFinishOrder { at, .. }
            | Warning::DrillUndersize { at, .. }
            | Warning::StrategyFallback { at, .. }
            | Warning::FluteShort { at, .. }
            | Warning::PlungeTooDeep { at, .. }
            | Warning::RampTooSteep { at, .. }
            | Warning::EntryNotRecommended { at, .. }
            | Warning::EntryStandIn { at, .. }
            | Warning::PlungeIntoStock { at }
            | Warning::StandInDive { at, .. }
            | Warning::EngagementExceeded { at, .. }
            | Warning::GrooveThreadPattern { at }
            | Warning::RestMaterialLeft { at, .. } => *at,
        }
    }
    let mut lines: Vec<(String, Option<usize>)> = Vec::new();
    let mut groups: Vec<((u8, bool), usize, usize)> = Vec::new();
    for w in warnings {
        match groups.iter_mut().find(|g| g.0 == key(w)) {
            Some(g) => {
                g.1 += 1;
                g.2 = last_move(w);
            }
            None => {
                groups.push((key(w), 1, last_move(w)));
                lines.push((format!("warning: {w}"), first_move(w)));
            }
        }
    }
    for ((line, _), (_, count, last)) in lines.iter_mut().zip(&groups) {
        let extra = count - 1;
        if extra > 0 {
            let noun = if extra == 1 { "move" } else { "moves" };
            line.push_str(&format!(" - repeated on {extra} more {noun} (to {last})"));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fold_groups_a_flood_into_one_named_finding() {
        // #6716: a law that convicts nearly every move of a path reports
        // one line naming the spot and the cause, with the group's size
        // spelled after it - not a wall of bare lines.
        let w = [
            Warning::ShankHit { at: 4, part: false, point: Some([1.0, 2.0, 3.0]), short_mm: 0.132 },
            Warning::ShankHit { at: 5, part: false, point: Some([1.1, 2.0, 3.0]), short_mm: 0.140 },
            Warning::ShankHit { at: 6, part: false, point: Some([1.2, 2.0, 3.0]), short_mm: 0.150 },
        ];
        let located = fold_warnings_located(&w);
        assert_eq!(located.len(), 1, "{located:?}");
        assert_eq!(located[0].1, Some(4));
        let line = &located[0].0;
        assert!(line.contains("move 4") && line.contains("X1.000 Y2.000 Z3.000"), "{line}");
        assert!(line.contains("0.132 mm short of the standing stock") && line.contains("repeated on 2 more moves (to 6)"), "{line}");
    }

    #[test]
    fn beyond_reach_keeps_its_own_display_group() {
        let w = [
            Warning::EnvelopeUnjudged { at: 1, why: crate::verify::EnvelopeUnjudgedWhy::NoModel },
            Warning::BeyondReach { at: 2, mm: 6.0, x: 1.0, y: 2.0 },
            Warning::ProbeReach { at: 3, touch: 1, wall_mm: None, limit_mm: 5.0 },
            Warning::SectionUnjudged { at: 4, z_mm: 0.0 },
            Warning::BeyondReach { at: 5, mm: 7.0, x: 2.0, y: 3.0 },
        ];
        let located = fold_warnings_located(&w);
        assert_eq!(located.len(), 4, "{located:?}");
        assert!(located[1].0.contains("an upright ball cannot reach") && located[1].0.contains("repeated on 1 more move (to 5)"), "{located:?}");
    }
}
