//! Verifier warnings persisted with a cached path (project v3 `OperationDto.cache`).
//! Variant names are that file contract. Split out of `types.rs` so the new
//! rapid-budget kind (#6030) does not lengthen a file already past 400 lines.
//! Provenance: our own verify laws, one variant for each law named in this file.

use super::types::{FallbackCause, FixturePart};

/// Why the envelope law could not judge a path (#7036).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvelopeUnjudgedWhy {
    /// The verifier was given no model to measure against.
    NoModel,
    /// The operation states no finish tolerance.
    NoTolerance,
    /// The envelope scan refused: a model too dense for its work budget,
    /// a lattice too large, or a non-finite input.
    ScanRefused,
    /// The move or the cutter has a shape the law cannot measure: an arc,
    /// a tilted or non-finite move, or a cutter it has no atoms for.
    Unjudgeable,
}

/// The fail-closed read of an envelope law (#7156): nothing was
/// measured, so the path reads "not judged" at `at` - the first move
/// the law could not judge - and never as a false gouge, never as a
/// pass. `EnvelopeUnjudged` blocks the post: an unjudged path is
/// never clean.
#[must_use]
pub(super) fn unjudged(at: Option<usize>, why: EnvelopeUnjudgedWhy) -> Vec<Warning> {
    at.map(|at| vec![Warning::EnvelopeUnjudged { at, why }]).unwrap_or_default()
}

/// The half of an envelope verdict that is over its gate (#7088).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvelopeOver {
    /// The gouge is over its gate, with or without rest: the text
    /// leads with the gouge at the move `at`.
    Gouge,
    /// Only the rest is over its gate; the gouge is inside tolerance.
    /// `x`, `y` is the worst rest point: the text names it, not the
    /// move `at`, which is only the cutting move nearest in XY.
    Rest { x: f64, y: f64 },
}

/// Serde derives: the operation layer persists warnings with the cached
/// path (project v3 `OperationDto.cache`), so the enum is also a file
/// format - variant names are that contract, keep them stable.
/// (`Eq` is deliberately absent - the envelope variant carries
/// measurements, and nothing in this codebase needs warnings to be
/// hashable; `PartialEq` is all the dedup and assert sites use.)
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Warning {
    /// Feed moves `moves[0]` and `moves[1]` cross in XY at shared depth.
    Crossing { moves: [usize; 2] },
    /// Move `move`'s cutter center is inside the finish surface.
    Gouge { at: usize },
    /// Move `move` carries shank/holder through material; `part` marks
    /// whether the offended material is the part/an island (never to be
    /// cut) rather than stock the op simply has not cleared yet.
    /// #6716: `point` and `short_mm` name the finding - the spot on the
    /// standing material where the band met it (the path frame's world
    /// point, at the cell the field resolved) and the radial depth the
    /// band's leading edge stands inside that material (HolderHit's
    /// `short_mm`, read radially). `None`/`0.0` where a law does not
    /// read them yet, and in a cache saved before #6716.
    ShankHit {
        at: usize,
        part: bool,
        #[serde(default)]
        point: Option<[f64; 3]>,
        #[serde(default)]
        short_mm: f64,
    },
    /// #5645: move `at` was read by the enclosing column because the
    /// tool axis is no direction, so the cylinder could not be judged.
    /// `over_mm` is how far that column may stand past the cylinder.
    /// It holds the post: an unreadable pose fails closed.
    ShankEnclosure { at: usize, part: bool, over_mm: f64 },
    /// The assembly swept through material DURING a turn (M5.1 stage
    /// G): the move commands a new pose, and somewhere in the swing -
    /// with the table partway along and the head partway round, in
    /// either family's order of arrival - a band meets steel, though
    /// both endpoint poses pass law (c) clean. Advisory, one per
    /// move, at most: moves law (c) already convicted are not
    /// re-tried here, and `part` reads like (c)'s.
    SweepHit { at: usize, part: bool },
    /// Rapid `move` travels through stock: under the clearance plane,
    /// or (#2121) at it under the stock top.
    RapidInStock { at: usize },
    /// Rapid `at` was not probed to the end (#6030). The program station
    /// budget is spent, or this one segment asks for more stations than
    /// the per-segment cap. This is not a conviction that the rapid hits
    /// stock. It holds the post: an unjudged rapid is never clean.
    RapidNotJudged { at: usize },
    /// The tool assembly meets the finished part on rapid move `at` (#3520).
    RapidInPart { at: usize },
    /// #2901: the path starts at `height_mm`, under the `top_mm` of the
    /// start stock or of a fixture (`fixture`). The first traverse comes
    /// from an X/Y the machine does not know, so it can cross that top
    /// anywhere ([`super::first_traverse_low`]). The law gives the two
    /// heights in the path's frame; the operation layer gives them in
    /// the frame the user sets the heights in (#2991). `tilted`: a 3+2
    /// plane, whose heights are measured along its tool axis - the text
    /// then says so and names the raise, not a Z value. Absent in a
    /// cache saved before #2991: read as upright.
    FirstTraverseLow {
        at: usize,
        height_mm: f64,
        top_mm: f64,
        fixture: bool,
        #[serde(default)]
        tilted: bool,
    },
    /// #3081: a 3+2 plane whose tool axis points down toward the machine
    /// table (a head tilt past 90 degrees). The path starts at `height_mm`
    /// along that axis; the move to it from the tool-change height (the Z
    /// travel top) can end under the table top. A HIGHER plane along the
    /// axis stands LOWER in the world, so the repair is a plane at
    /// `limit_mm` or under it - never a raise. The operation layer gives
    /// the two heights in the frame the user sets them in (#3148).
    FirstTraverseUnderTable { at: usize, height_mm: f64, limit_mm: f64 },
    /// Move `move` carries a modelled lathe holder body (#369) through
    /// material standing about the spindle: `part` as ShankHit reads
    /// it, `short_mm` the clearance shortfall - the radial depth the
    /// body reaches into that material at its worst instant.
    HolderHit { at: usize, part: bool, short_mm: f64 },
    /// Move `move` runs the named `fixture_part` of the machine through
    /// a fixture (M3.2 stage B): a band collision on a cutting move, or
    /// the tool body itself on a rapid. At most one per move - the
    /// first, worst band.
    FixtureHit {
        at: usize,
        fixture_part: FixturePart,
    },
    /// Defensive: a non-finite coordinate, or a tool axis that is
    /// non-finite or of zero length (#1312; generators gate both out).
    NonFinite { at: usize },
    /// A 3-D finish's measured ball envelope misses the model:
    /// `gouge_mm` below it (worst), `rest_mm` above it (worst),
    /// reported at the cutting move nearest the deviation's XY.
    /// `over` (#7088) is the half that is over its gate; `None` for a
    /// law that does not say it, for a turned path with only rest over
    /// its gate, and for a cache saved before #7088.
    Envelope {
        at: usize,
        gouge_mm: f64,
        rest_mm: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        over: Option<EnvelopeOver>,
    },
    /// The envelope could not judge rest. For ball scans the hidden-rest
    /// scan stopped at its budget (`cells` in the lattice, `claims` plane
    /// claims binned), so the reported rest covers only the ridge law.
    /// Zero cells and claims mark the bull-nose sweep, which measures no
    /// rest. Reported at the first cutting move; holds the post.
    RestUnjudged { at: usize, cells: usize, claims: usize },
    /// The envelope law could not judge the path at all (#7036): `why`
    /// names the missing input or the scan's refusal. No gouge was
    /// measured, so it never reads as one; reported at the first cutting
    /// move, which locates nothing. Holds the post.
    EnvelopeUnjudged { at: usize, why: EnvelopeUnjudgedWhy },
    /// #7677: a model section at cut plane `z_mm` failed to slice when
    /// move `at` asked for it (for example an open or unreadable mesh).
    /// Laws that rely on the section stand down for the path rather than
    /// reading a failed plane as empty or as air. Holds the post.
    SectionUnjudged { at: usize, z_mm: f64 },
    /// A flat or bull-nose Waterline leaves `mm` (worst) where its cutter
    /// cannot form the model - a corner tighter than the cutter (#1531):
    /// posed to touch the point, the cutter would enter the model. Measured
    /// against this operation's own cuts, at the cutting move nearest it.
    /// Holds the post.
    RestUnformed { at: usize, mm: f64 },
    /// A 3-D finish's spacing left a scallop past tolerance (M13.9,
    /// the ridge flank law): `mm` standing outside every ball at a
    /// point the pass flanked, against the `gate_mm` the scan holds
    /// (tolerance plus its lattice floor), at the cutting move nearest
    /// it. A quality defect, not a gouge or a collision (RECOMMENDED
    /// "M13.8 B" (3)): shown and named everywhere a warning is, and
    /// the one kind that never blocks the post.
    Scallop { at: usize, mm: f64, gate_mm: f64 },
    /// A 3-D finish's upright ball leaves `mm` (worst) of material hidden
    /// under the part's own roof at `(x, y)` - a closed cross bore, an
    /// undercut - where no upright pose of the ball can touch it
    /// (`stock_sim::envelope_scan_upright`): the body would cut the part
    /// above first. Not this pass's rest; another setup, an undercut
    /// cutter or a lean must cut it. Reported at the cutting move nearest
    /// it; advisory, it does not hold the post.
    BeyondReach { at: usize, mm: f64, x: f64, y: f64 },
    /// A probe op's search limit (#570): the seek at move `at` may run
    /// `mm` past the expected contact before the control alarms, more
    /// than the `limit_mm` a touch probe's stylus is trusted to take. A
    /// missing or misplaced feature then drives the stylus that far into
    /// its overtravel. Advisory like the scallop: shown and named, never
    /// binding - a stated probe distance is the operator's to choose.
    ProbeSearch { at: usize, mm: f64, limit_mm: f64 },
    /// #7133: a bore touch that cannot reach a wall: the nearest surface
    /// along the touch's direction stands past the `limit_mm` its search
    /// reaches (the bore `radius` plus the `overtravel` past the expected
    /// contact, a coarse mesh's excess granted), or the model has no
    /// surface there at all (`wall_mm` `None`). The seek ends in air, the
    /// control alarms and the centre is never found. Blocking like
    /// `Gouge`: the measurement cannot happen. `touch` is the touch's
    /// ordinal in the cycle's order (+X, -X, +Y, -Y).
    ProbeReach { at: usize, touch: u32, wall_mm: Option<f64>, limit_mm: f64 },
    /// A sinker finish out of order (#543): the finish burn at move `at`
    /// is undersized `finish_mm` per side, not less than the `rough_mm`
    /// of the rough burn it follows - the finish electrode is no larger
    /// than the rough, so it takes nothing off the walls the rough left.
    /// Advisory: the finish's own size law already holds the cavity to
    /// size, so the post is not held.
    SinkerFinishOrder { at: usize, finish_mm: f64, rough_mm: f64 },
    /// A stock-source 2D Chamfer whose solid-law check breaks into a
    /// part (#1637): choosing the part as source instead of the stock
    /// avoids cutting into the part edge. Blocking like `Gouge`.
    StockChamferGouge { at: usize },
    /// Move `at` violates a protected "Do not touch" face or edge (#2055):
    /// `item` is its 1-based list index, `part` which section of the tool
    /// assembly came inside clearance, and `short_mm` the shortfall.
    /// Always blocks posting.
    AvoidHit {
        at: usize,
        item: u32,
        part: FixturePart,
        short_mm: f64,
    },
    /// The same for a stock-source Deburr (#2313): it breaks the stock's
    /// edge, and the part under that edge is cut. Blocking like `Gouge`.
    StockDeburrGouge { at: usize },
    /// A hole wider than its drill (#2496): the hole at move `at` is
    /// modelled `hole_mm` across, and the Drill-kind tool drills it at
    /// its own `drill_mm`, so the finished hole is undersize. Advisory: a
    /// pilot drill is a valid plan, so the post is not held, but each such
    /// hole is named.
    DrillUndersize { at: usize, hole_mm: f64, drill_mm: f64 },
    /// An undercut cutter moves in Z at move `at` while material stands
    /// in or over its head's footprint (#1444): a lift there drives the
    /// head into the roof of its own undercut, a dive drives it into
    /// uncut stock it cannot plunge. Blocking like `Gouge`.
    UndercutLift { at: usize },
    /// An Adaptive op whose planner gave `areas` areas (a pocket, a 3-D
    /// level) to the Offset rings (#3035), from the first cut at `at`.
    /// The notes name each one. Advisory: the rings are verified like any
    /// path, so the post is not held - but the strategy the user asked for
    /// did not cut those areas, and the op says so. `cause` (#3542): the
    /// Adaptive plan, or a "Pass starts at" side cut in the Auto order.
    StrategyFallback {
        at: usize,
        areas: usize,
        #[serde(default)]
        cause: FallbackCause,
    },
    /// #3525: the operation cuts `depth_mm` below the stock top, deeper
    /// than the tool's `flute_mm` flute length, from the cutting move
    /// `at` on ([`super::flute_reach`]). Always advisory (#3525
    /// decision): it names the cause of the shank and holder findings that
    /// follow it, and those findings hold the post.
    FluteShort { at: usize, flute_mm: f64, depth_mm: f64 },
    /// #3679: the feed plunge at move `at` reaches `mm` below the floor
    /// that the cuts before it left under the full tool disc, deeper
    /// than the stated stepdown `limit_mm` - the rim stands on stock
    /// that no level above cut, and the cutter takes that much material
    /// in one bite. Always advisory (the #3525 pattern): nothing gouges
    /// and nothing collides, the risk is the tool load, so the finding
    /// is shown and named everywhere a warning is and the post is not
    /// held.
    PlungeTooDeep { at: usize, mm: f64, limit_mm: f64 },
    /// #5447: the feed move `at` goes down at `deg` degrees, steeper
    /// than the tool's maximum ramp angle `limit_deg`, while stock
    /// stands `mm` above the cutter's flat - a ramp, a helix or a
    /// plunge into stock past what the tool is made for. Always
    /// advisory (the #3525 pattern): nothing gouges and nothing
    /// collides, the risk is the tool, so the finding is shown and
    /// named everywhere a warning is and the post is not held.
    RampTooSteep { at: usize, deg: f64, limit_deg: f64, mm: f64 },
    /// #3748: a start-side pass ("Pass starts at" Inside, or Outside when
    /// `inside` is false) round a part that the user set to the `entry`
    /// lead-in, where Arc from the air is the recommended one. The entry
    /// is used as selected, from the first cut at `at`. Advisory: the
    /// path is verified like any other, so the post is not held.
    EntryNotRecommended { at: usize, entry: super::AdvisedEntry, inside: bool },
    /// #3884: a start-side pass where the selected entry did not fit at
    /// `entries` pass starts, from the first cut at `at`: a named stand-in
    /// entry (a ramp, a helix, an axial dive or a plunge) was used there.
    /// Advisory: the path is verified, so the post is not held.
    EntryStandIn { at: usize, entries: usize },
    /// #3884: a start-side pass whose selected Plunge plunges into uncut
    /// stock at a pass start that no earlier cut cleared, from the first
    /// cut at `at`. Advisory: the entry is the user's and is verified.
    PlungeIntoStock { at: usize },
    /// #5730: a planar ladder (not start-side) where the selected entry did
    /// not fit at `dives` levels, from the first cut at `at`: a named axial
    /// dive into the stock at the plunge feed stood in. Advisory (verified).
    StandInDive { at: usize, dives: usize },
    /// #5681: the feed plunge at move `at` of a tool that is not
    /// centre-cutting goes down into stock that the cuts before it left
    /// standing (law (d4), [`super::thin_stock`]). It holds the post: the
    /// tool has no edge at its centre to cut that metal.
    CenterCutPlunge { at: usize },
    /// #7967: the straight feed plunge at move `at` of an NC program takes
    /// stock only in the rim band of the tool, where the stock probe cannot
    /// tell a thin rim from the edge of a wall that a tool already cut
    /// (`nc_plunge`). This is not a conviction that the tool cannot make the
    /// plunge. It holds the post: an unjudged plunge is never clean.
    /// Also: the feed down at move `at` is not straight, is steeper than a
    /// ramp (`PlungeChain::RAMP_LIMIT_DEG`) and takes stock, by a tool that
    /// is not centre-cutting.
    PlungeNotJudged { at: usize },
    /// #3849: a trochoidal clean-up pass measured `measured_deg` of radial
    /// engagement, above the operation's `limit_deg` ceiling, even after
    /// reducing the clean-up peel step. Advisory (tool load risk, not a
    /// gouge): shown on the operation and status line; does not hold the
    /// post.
    EngagementExceeded { at: usize, measured_deg: f64, limit_deg: f64 },
    /// #5566: a Lathe Threading operation uses a Groove tool (e.g. for
    /// helical oil grooves) instead of a V-form threading insert. Advisory:
    /// gouge and collision checks stay in force using the real groove tool
    /// shape, so the post is not held by this notice alone.
    GrooveThreadPattern { at: usize },
    /// #3696: a 2D Adaptive rest pass held back `area_mm2` of rest
    /// material near move `at` where no pass held the optimal load.
    /// Advisory: a finishing pass takes it; does not hold the post.
    RestMaterialLeft { at: usize, area_mm2: f64 },
}

impl Warning {
    /// Whether this warning holds the post: every kind but the advisory
    /// readings - the scallop (M13.9), the probe search, the sinker
    /// order, the undersize drill, the strategy fallback, the flute
    /// reach (#3525), the plunge depth (#3679) and the ramp limit
    /// (#5447) - which name a risk
    /// the collision laws alone decide.
    #[must_use]
    pub fn blocks_post(&self) -> bool {
        !matches!(self, Warning::Scallop { .. }
                | Warning::BeyondReach { .. }
                | Warning::ProbeSearch { .. }
                | Warning::SinkerFinishOrder { .. }
                | Warning::DrillUndersize { .. }
                | Warning::StrategyFallback { .. }
                | Warning::FluteShort { .. }
                | Warning::PlungeTooDeep { .. }
                | Warning::RampTooSteep { .. }
                | Warning::EntryNotRecommended { .. }
                | Warning::EntryStandIn { .. }
                | Warning::PlungeIntoStock { .. }
                | Warning::StandInDive { .. }
                | Warning::EngagementExceeded { .. }
                | Warning::GrooveThreadPattern { .. }
                | Warning::RestMaterialLeft { .. })
    }

    /// The envelope report's unjudged hidden half, as the warning that
    /// says so (M13.1): `Some(RestUnjudged)` exactly when the scan ran
    /// out of budget, located at `at` (the path's first cut).
    #[must_use]
    pub fn hidden_unjudged(rep: &crate::stock_sim::EnvelopeReport, at: usize) -> Option<Self> {
        match rep.hidden {
            crate::stock_sim::HiddenRest::OverBudget { cells, claims } => {
                Some(Warning::RestUnjudged { at, cells, claims })
            }
            crate::stock_sim::HiddenRest::Judged => None,
        }
    }
}

