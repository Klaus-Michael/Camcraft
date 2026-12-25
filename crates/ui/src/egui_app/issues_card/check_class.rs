//! Which Checks row owns each stored warning (#5504, review of #5700): one
//! exhaustive match over `Warning`, so a new warning kind does not compile
//! until it is placed. Every kind that stops the post belongs to a row, or
//! marks its operation as not judged; only the advisory kinds (those that
//! never stop the post) belong to no row. A test pins that split against
//! `Warning::blocks_post` for every kind.
//! Provenance: our own code over our own warning kinds; no HSMWorks
//! material.

use camcraft_app::verify::Warning;

/// What a stored warning means for the Checks tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CheckClass {
    /// The tool, shank, holder or a rapid against the part, the stock or
    /// an avoid face; a gouge or a crossing.
    Collision,
    /// A fixture or the machine table.
    Fixture,
    /// The path could not be judged: no check may pass for its operation.
    Unjudged,
    /// Advice only: it never stops the post and no check owns it.
    Advisory,
}

/// The one classification of a warning.
pub(crate) fn class(w: &Warning) -> CheckClass {
    match w {
        Warning::Crossing { .. }
        | Warning::Gouge { .. }
        | Warning::ShankHit { .. }
        | Warning::ShankEnclosure { .. }
        | Warning::SweepHit { .. }
        | Warning::RapidInStock { .. }
        | Warning::RapidInPart { .. }
        | Warning::CenterCutPlunge { .. }
        | Warning::FirstTraverseLow { fixture: false, .. }
        | Warning::HolderHit { .. }
        | Warning::Envelope { .. }
        // #1531: stock in a corner tighter than the cutter, measured and held,
        // the same row as the Envelope rest it sits beside.
        | Warning::RestUnformed { .. }
        | Warning::StockChamferGouge { .. }
        | Warning::AvoidHit { .. }
        | Warning::StockDeburrGouge { .. }
        | Warning::UndercutLift { .. } => CheckClass::Collision,
        Warning::FixtureHit { .. }
        | Warning::FirstTraverseLow { fixture: true, .. }
        | Warning::FirstTraverseUnderTable { .. } => CheckClass::Fixture,
        // #6030: the station budget stopped before the rapid was probed;
        // not a stock hit, but it holds the post.
        Warning::NonFinite { .. }
        | Warning::RestUnjudged { .. }
        | Warning::EnvelopeUnjudged { .. }
        | Warning::RapidNotJudged { .. }
        // #7967: a plunge at a rim that the stock probe cannot read.
        | Warning::PlungeNotJudged { .. }
        // #7133: a bore touch that cannot trip - the measurement cannot
        // happen, so no check may pass for its operation.
        | Warning::ProbeReach { .. }
        // #7677: a failed model section leaves rest and island laws unjudged.
        | Warning::SectionUnjudged { .. } => {
            CheckClass::Unjudged
        }
        Warning::Scallop { .. }
        | Warning::BeyondReach { .. }
        | Warning::ProbeSearch { .. }
        | Warning::SinkerFinishOrder { .. }
        | Warning::DrillUndersize { .. }
        | Warning::StrategyFallback { .. }
        | Warning::FluteShort { .. }
        | Warning::PlungeTooDeep { .. }
        | Warning::EntryNotRecommended { .. }
        | Warning::EntryStandIn { .. }
        | Warning::PlungeIntoStock { .. }
        | Warning::StandInDive { .. }
        | Warning::EngagementExceeded { .. }
        | Warning::RampTooSteep { .. }
        | Warning::GrooveThreadPattern { .. }
        | Warning::RestMaterialLeft { .. } => CheckClass::Advisory,
    }
}

/// One warning of every kind (both `fixture` values of the first
/// traverse).
#[cfg(test)]
pub(crate) fn every_kind() -> Vec<Warning> {
    use camcraft_app::verify::{AdvisedEntry, FallbackCause, FixturePart};
    vec![
        Warning::Crossing { moves: [0, 1] },
        Warning::Gouge { at: 0 },
        Warning::ShankHit { at: 0, part: true, point: None, short_mm: 0.0 },
        Warning::ShankEnclosure { at: 0, part: false, over_mm: 1.0 },
        Warning::SweepHit { at: 0, part: false },
        Warning::RapidInStock { at: 0 },
        Warning::RapidInPart { at: 0 },
        Warning::CenterCutPlunge { at: 0 },
        Warning::FirstTraverseLow { at: 0, height_mm: 8.0, top_mm: 10.0, fixture: false, tilted: false },
        Warning::FirstTraverseLow { at: 0, height_mm: 8.0, top_mm: 10.0, fixture: true, tilted: false },
        Warning::FirstTraverseUnderTable { at: 0, height_mm: 5.0, limit_mm: 2.0 },
        Warning::HolderHit { at: 0, part: true, short_mm: 1.0 },
        Warning::FixtureHit { at: 0, fixture_part: FixturePart::Holder },
        Warning::NonFinite { at: 0 },
        Warning::Envelope { at: 0, gouge_mm: 0.1, rest_mm: 0.0, over: None },
        Warning::RestUnjudged { at: 0, cells: 1, claims: 1 },
        Warning::Scallop { at: 0, mm: 0.1, gate_mm: 0.05 },
        Warning::ProbeSearch { at: 0, mm: 5.0, limit_mm: 2.0 },
        Warning::SinkerFinishOrder { at: 0, finish_mm: 1.0, rough_mm: 2.0 },
        Warning::StockChamferGouge { at: 0 },
        Warning::AvoidHit { at: 0, item: 0, part: FixturePart::Shank, short_mm: 1.0 },
        Warning::StockDeburrGouge { at: 0 },
        Warning::DrillUndersize { at: 0, hole_mm: 6.0, drill_mm: 5.0 },
        Warning::UndercutLift { at: 0 },
        Warning::StrategyFallback { at: 0, areas: 1, cause: FallbackCause::Adaptive },
        Warning::FluteShort { at: 0, flute_mm: 10.0, depth_mm: 12.0 },
        Warning::PlungeTooDeep { at: 0, mm: 5.0, limit_mm: 2.0 },
        Warning::EntryNotRecommended { at: 0, entry: AdvisedEntry::Plunge, inside: true },
        Warning::EntryStandIn { at: 0, entries: 1 },
        Warning::PlungeIntoStock { at: 0 },
        Warning::EngagementExceeded { at: 0, measured_deg: 120.0, limit_deg: 90.0 },
        Warning::StandInDive { at: 0, dives: 1 },
        Warning::RapidNotJudged { at: 0 },
        Warning::RampTooSteep { at: 0, deg: 14.0, limit_deg: 5.0, mm: 5.0 },
        Warning::GrooveThreadPattern { at: 0 },
        Warning::RestUnformed { at: 0, mm: 0.4 },
        Warning::RestMaterialLeft { at: 0, area_mm2: 1.5 },
        Warning::EnvelopeUnjudged { at: 0, why: camcraft_app::verify::EnvelopeUnjudgedWhy::ScanRefused },
        Warning::ProbeReach { at: 0, touch: 0, wall_mm: Some(9.5), limit_mm: 4.2 },
        Warning::SectionUnjudged { at: 0, z_mm: 5.0 },
        Warning::BeyondReach { at: 0, mm: 6.0, x: 1.0, y: -10.0 },
        Warning::PlungeNotJudged { at: 0 },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The place of each kind in `every_kind`'s first-of-kind order: an
    /// exhaustive match, so a new `Warning` kind does not compile until it
    /// is listed here, and the test below then demands a sample of it.
    fn kind_index(w: &Warning) -> usize {
        match w {
            Warning::Crossing { .. } => 0,
            Warning::Gouge { .. } => 1,
            Warning::ShankHit { .. } => 2,
            Warning::ShankEnclosure { .. } => 32,
            Warning::SweepHit { .. } => 3,
            Warning::RapidInStock { .. } => 4,
            Warning::RapidInPart { .. } => 5,
            Warning::CenterCutPlunge { .. } => 6,
            Warning::FirstTraverseLow { .. } => 7,
            Warning::FirstTraverseUnderTable { .. } => 8,
            Warning::HolderHit { .. } => 9,
            Warning::FixtureHit { .. } => 10,
            Warning::NonFinite { .. } => 11,
            Warning::Envelope { .. } => 12,
            Warning::RestUnjudged { .. } => 13,
            Warning::Scallop { .. } => 14,
            Warning::ProbeSearch { .. } => 15,
            Warning::SinkerFinishOrder { .. } => 16,
            Warning::StockChamferGouge { .. } => 17,
            Warning::AvoidHit { .. } => 18,
            Warning::StockDeburrGouge { .. } => 19,
            Warning::DrillUndersize { .. } => 20,
            Warning::UndercutLift { .. } => 21,
            Warning::StrategyFallback { .. } => 22,
            Warning::FluteShort { .. } => 23,
            Warning::PlungeTooDeep { .. } => 24,
            Warning::EntryNotRecommended { .. } => 25,
            Warning::EntryStandIn { .. } => 26,
            Warning::PlungeIntoStock { .. } => 27,
            Warning::EngagementExceeded { .. } => 28,
            Warning::StandInDive { .. } => 29,
            Warning::RapidNotJudged { .. } => 30,
            // #5447: the branch opened with 35 the next free index, but
            // main's refreshes took 35 (ProbeReach), 36 (SectionUnjudged),
            // 37 (BeyondReach), 38 (GrooveThreadPattern) and 39
            // (PlungeNotJudged), so this merge gives the ramp kind the next
            // free 40. The set test below demands the contiguous
            // {0..arms-1}; a duplicate index is red.
            Warning::RampTooSteep { .. } => 40,
            Warning::RestUnformed { .. } => 31,
            Warning::RestMaterialLeft { .. } => 33,
            Warning::EnvelopeUnjudged { .. } => 34,
            // #7265 refresh: main took 34 (EnvelopeUnjudged) after this branch
            // opened, so ProbeReach takes the next free 35. The set test below
            // demands the contiguous {0..arms-1}; a duplicate index is red.
            Warning::ProbeReach { .. } => 35,
            Warning::SectionUnjudged { .. } => 36,
            Warning::BeyondReach { .. } => 37,
            Warning::GrooveThreadPattern { .. } => 38,
            // #7977 refresh: main took 37 (BeyondReach) and 38
            // (GrooveThreadPattern), so PlungeNotJudged takes the next free 39.
            Warning::PlungeNotJudged { .. } => 39,
        }
    }

    #[test]
    fn every_kind_lists_each_warning_kind() {
        let mut seen = std::collections::BTreeSet::new();
        for w in every_kind() {
            seen.insert(kind_index(&w));
        }
        // The count is read off `kind_index` itself: one arm per kind, so a
        // new kind raises it and `every_kind` must then carry a sample.
        let arms = include_str!("check_class.rs")
            .split("fn kind_index")
            .nth(1)
            .and_then(|rest| rest.split("\n    }\n").next())
            .map_or(0, |body| body.matches("Warning::").count());
        let all: std::collections::BTreeSet<usize> = (0..arms).collect();
        assert_eq!(seen, all, "every_kind lacks a sample of a warning kind");
    }

    #[test]
    fn every_warning_that_stops_the_post_belongs_to_a_check() {
        for w in every_kind() {
            let c = class(&w);
            assert_eq!(c == CheckClass::Advisory, !w.blocks_post(), "{w:?} is {c:?}");
        }
    }

    #[test]
    fn a_low_first_traverse_belongs_to_collision_or_fixture() {
        let low = |fixture| Warning::FirstTraverseLow { at: 0, height_mm: 8.0, top_mm: 10.0, fixture, tilted: false };
        assert_eq!(class(&low(false)), CheckClass::Collision, "into the stock");
        assert_eq!(class(&low(true)), CheckClass::Fixture, "into a fixture");
    }
}
