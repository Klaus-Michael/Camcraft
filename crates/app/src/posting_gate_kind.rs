//! Stable kind names for the post gate's problems and for the
//! non-blocking warnings of a written post (#5859, item I2). Each clause
//! of the gate names the kind of the problems that it adds; the texts and
//! the blocking decision (`problems` not empty) do not change. As JSON, a
//! problem or a warning has the shape of the verify tool's findings:
//! `op`, `move`, `kind`, `message`, `blocks_post`.
//! Provenance: our own names for our own gate clauses (issue #5859).

use super::{GateWarning, Posted};
use serde_json::{json, Value};

/// The clause of the post gate that found a problem. One kind for each
/// clause that adds problems today; the name is stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GateProblemKind {
    /// #864: a model imported too coarsely to verify against.
    ModelFidelity,
    /// #8206: an operation whose setup reference gives it no frame.
    MissingSetup,
    /// #1517: an operation that still carries migration review notes.
    MigrationReview,
    /// The waterjet clause.
    Waterjet,
    /// #6374: a replaced modeled thread that no operation cuts as the model shows it.
    ThreadCallout,
    /// The stock simulation (a gouge, or a program that it cannot judge).
    StockSim,
    /// #672: the plasma through-cut laws.
    Plasma,
    /// #534: the wire EDM laws.
    Wire,
    /// #110: an operation generated against a suppressed operation's cut.
    SuppressedCut,
    /// #315, #760: a rotated work offset that the post does not carry.
    RotatedWcs,
    /// #1649: a flipped axis that the post does not carry.
    WcsFlip,
    /// #931: a work offset index over the post's maximum.
    OffsetRange,
    /// #389: setups that disagree on the program-wide post options.
    PostOptions,
    /// #1031, #1174: the work spindle over the workholding's maximum.
    WorkholdingRpm,
    /// #3070: a sheet job's allowance floor and clamp plane.
    SheetJob,
    /// #3406, #4486: a part-in-spindle setup.
    PartInSpindle,
    /// #319: a feed move into carried material outside the declared stock.
    CarriedStock,
    /// #8078: a setup on an unedited copy of a stock that is larger now.
    CopiedStock,
    /// M2.3 D, #388: a machine limit that the program outruns.
    MachineLimits,
    /// #2598: a hole operation that feeds above its tool's stated feed.
    FeedRating,
    /// #5172: a spindle override on an operation whose feed follows the rpm.
    SyncedFeed,
    /// #8143: a feed and the speed that posts, outside the cutting-data table.
    ChipLoad,
    /// #804: the retracted tool against what an A index sweeps.
    IndexSwing,
    /// #5455: a swing about a WCS origin that is not on the pivot.
    SwingPivot,
    /// #1107: the swept work against the rotary's face and fixed fixtures.
    SwingStanding,
    /// M3.2 B: a live collision with the workholding.
    Fixture,
    /// #321: a carried setup's fixtures against the body it is entered with.
    CarriedFixture,
    /// #8329: a fixture modelled with a gap over the one that it stands on.
    FixtureStack,
    /// M5.3 D: a probe ask that the program's cuts cannot measure to.
    Probe,
    /// "Do not touch" geometry, in the mounted and in an explicit script's order.
    DoNotTouch,
    /// #3012: a shifted copy of a pattern folder.
    PatternCopy,
    /// #8551: the post's own plan refuses the program (a gap, a tool number, a family).
    ProgramPlan,
    /// #1232: a post that does not serve the machine kind (added by each post, and by verify: #8606).
    PostServes,
    /// #196: one offset register for two placements (added by each post, and by verify: #8606).
    SharedOffsetWord,
    /// #5855: no operation in the program (the verify gate only).
    EmptyProgram,
}

impl GateProblemKind {
    /// Every kind, in the order of the gate's clauses (#5859 I2 pins the
    /// names and their order).
    pub const ALL: [Self; 35] = [
        Self::ModelFidelity, Self::MissingSetup, Self::MigrationReview, Self::Waterjet, Self::ThreadCallout, Self::StockSim, Self::Plasma,
        Self::Wire, Self::SuppressedCut, Self::RotatedWcs, Self::WcsFlip, Self::OffsetRange,
        Self::PostOptions, Self::WorkholdingRpm, Self::SheetJob, Self::PartInSpindle,
        Self::CarriedStock, Self::CopiedStock, Self::MachineLimits, Self::FeedRating, Self::SyncedFeed,
        Self::ChipLoad, Self::IndexSwing, Self::SwingPivot, Self::SwingStanding,
        Self::Fixture, Self::CarriedFixture, Self::FixtureStack, Self::Probe, Self::DoNotTouch, Self::PatternCopy, Self::ProgramPlan, Self::PostServes,
        Self::SharedOffsetWord, Self::EmptyProgram,
    ];

    /// The stable name that a client reads (`gate_kind`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::ModelFidelity => "model_fidelity",
            Self::MissingSetup => "missing_setup",
            Self::MigrationReview => "migration_review",
            Self::Waterjet => "waterjet",
            Self::ThreadCallout => "thread_callout",
            Self::StockSim => "stock_sim",
            Self::Plasma => "plasma",
            Self::Wire => "wire",
            Self::SuppressedCut => "suppressed_cut",
            Self::RotatedWcs => "rotated_wcs",
            Self::WcsFlip => "wcs_flip",
            Self::OffsetRange => "offset_range",
            Self::PostOptions => "post_options",
            Self::WorkholdingRpm => "workholding_rpm",
            Self::SheetJob => "sheet_job",
            Self::PartInSpindle => "part_in_spindle",
            Self::CarriedStock => "carried_stock",
            Self::CopiedStock => "copied_stock",
            Self::MachineLimits => "machine_limits",
            Self::FeedRating => "feed_rating",
            Self::SyncedFeed => "synced_feed",
            Self::ChipLoad => "chip_load",
            Self::IndexSwing => "index_swing",
            Self::SwingPivot => "swing_pivot",
            Self::SwingStanding => "swing_standing",
            Self::Fixture => "fixture",
            Self::CarriedFixture => "carried_fixture",
            Self::FixtureStack => "fixture_stack",
            Self::Probe => "probe",
            Self::DoNotTouch => "do_not_touch",
            Self::PatternCopy => "pattern_copy",
            Self::ProgramPlan => "program_plan",
            Self::PostServes => "post_serves",
            Self::SharedOffsetWord => "shared_offset_word",
            Self::EmptyProgram => "empty_program",
        }
    }
}

/// The verification gate's whole answer: the blocking problems, and
/// the stock sim's visible not-judged line (see [`super::sim_clause`]), and
/// (#3456) the program laws' non-blocking findings, one per op.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct GateReport {
    pub problems: Vec<String>,
    pub not_judged: Option<String>,
    pub warnings: Vec<GateWarning>,
    pub problem_ops: Vec<(usize, Vec<String>)>, // #4812: the op keys a problem names, by its index; `problems` only grows
    /// #5859: the kind of each problem, in the order of `problems`. Read
    /// through [`GateReport::kind_of`]: a problem pushed to `problems`
    /// without its kind makes the two lists unequal, and then no problem
    /// has a kind (never a kind of a different problem).
    kinds: Vec<GateProblemKind>,
}

impl GateReport {
    /// Add `problems` at the end, each found by the clause `kind`.
    pub fn add(&mut self, kind: GateProblemKind, problems: impl IntoIterator<Item = String>) {
        for p in problems {
            self.problems.push(p);
            self.kinds.push(kind);
        }
    }

    /// Add `problems` at the end with the op keys that some of them name
    /// (#4812): `ops` holds indices into `problems`, as `problem_ops` does.
    pub fn add_named(&mut self, kind: GateProblemKind, problems: Vec<String>, ops: Vec<(usize, Vec<String>)>) {
        let at = self.problems.len();
        self.problem_ops.extend(ops.into_iter().filter(|(i, _)| *i < problems.len()).map(|(i, keys)| (at + i, keys)));
        self.add(kind, problems);
    }

    /// Add `problems` ahead of the others, in their order. The indices of
    /// `problem_ops` move with the problems that they name.
    pub fn add_first(&mut self, kind: GateProblemKind, problems: impl IntoIterator<Item = String>) {
        let problems: Vec<String> = problems.into_iter().collect();
        let n = problems.len();
        self.problems.splice(0..0, problems);
        self.kinds.splice(0..0, std::iter::repeat_n(kind, n));
        for (i, _) in &mut self.problem_ops {
            *i += n;
        }
    }

    /// Add `problem` at the end, unless the same text is there already.
    pub fn add_once(&mut self, kind: GateProblemKind, problem: String) {
        if !self.problems.contains(&problem) {
            self.add(kind, [problem]);
        }
    }

    /// The kind of the problem at `i`; `None` when the lists are unequal.
    #[must_use]
    pub fn kind_of(&self, i: usize) -> Option<GateProblemKind> {
        if self.kinds.len() != self.problems.len() {
            return None;
        }
        self.kinds.get(i).copied()
    }

    /// The kind name of each problem, in order (null when it has none).
    #[must_use]
    pub fn kind_names(&self) -> Vec<Option<&'static str>> {
        (0..self.problems.len()).map(|i| self.kind_of(i).map(GateProblemKind::name)).collect()
    }

    /// Each problem as a verify finding ([`gate_finding`]), in order.
    #[must_use]
    pub fn findings(&self) -> Vec<Value> {
        self.problems
            .iter()
            .enumerate()
            .map(|(i, p)| gate_finding(self.kind_of(i).map(GateProblemKind::name), p))
            .collect()
    }
}

/// A gate problem as a verify finding: it speaks of the whole program, so
/// it has no move, and it holds the post. `kind` stays `post_gate`, as
/// clients read it; `gate_kind` names the clause. Verify sets `op` and
/// `ops` for a problem that names its operations (#4812).
#[must_use]
pub fn gate_finding(gate_kind: Option<&str>, message: &str) -> Value {
    json!({ "op": null, "move": null, "kind": "post_gate", "gate_kind": gate_kind, "message": message, "blocks_post": true })
}

/// [`gate_finding`] for a problem that names the operations `ops` (their
/// labels): `ops` lists them, and `op` is that operation only when it is
/// the one named - never a guess among several. No `ops` when it names none.
pub(crate) fn gate_finding_of(gate_kind: Option<&str>, message: &str, ops: &[String]) -> Value {
    let mut f = gate_finding(gate_kind, message);
    if let [one] = ops {
        f["op"] = json!(one);
    }
    if !ops.is_empty() {
        f["ops"] = json!(ops);
    }
    f
}

/// A non-blocking warning as a verify finding: no op, no move, and it
/// holds nothing. `kind` is null for a text with no known kind.
pub(crate) fn warning_finding(kind: Option<PostWarningKind>, message: &str) -> Value {
    json!({ "op": null, "move": null, "kind": kind.map(PostWarningKind::name), "message": message, "blocks_post": false })
}

/// The kind of a non-blocking warning of a written post.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PostWarningKind {
    /// #6132: the post differs from the mounted machine's named post.
    PostMismatch,
    /// #3596: an EXAMPLE condition row of a wire post.
    ExampleCondition,
    /// #6771: a turned work offset baked into table axes.
    YawBake,
    /// #8143: a feed and posted speed over the chip table, up to twice its limit.
    ChipLoad,
    /// #8305: the seat of a fixture that nobody could judge.
    FixtureSeat,
    /// #7223: a tool or holder clears a fixture by less than the warning threshold.
    FixtureClearance,
    /// A keyless drill chuck holds a tool that cuts sideways.
    DrillChuck,
}

impl PostWarningKind {
    /// Every kind, in the order a post reports them.
    pub const ALL: [Self; 7] = [Self::PostMismatch, Self::ExampleCondition, Self::YawBake, Self::ChipLoad, Self::FixtureSeat, Self::FixtureClearance, Self::DrillChuck];

    /// The stable name that a client reads (`kind`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::PostMismatch => "post_mismatch",
            Self::ExampleCondition => "example_condition",
            Self::YawBake => "yaw_bake",
            Self::ChipLoad => "chip_load",
            Self::FixtureSeat => "fixture_seat_not_checked",
            Self::FixtureClearance => "fixture_clearance",
            Self::DrillChuck => "drill_chuck",
        }
    }
}

/// The non-blocking warnings of one written file and the kind of each, in
/// the order that every post reports them: the post that differs from the
/// machine's, the EXAMPLE condition rows, the baked yaw of each setup, the
/// chip load pairs (#8143), the seats that were not checked (#8305), and any
/// fixture clearance below threshold (#7223).
pub(super) fn posted_warnings(
    mismatch: Option<String>,
    notices: Vec<String>,
    bake: Vec<String>,
    chip: Vec<String>,
    seat: Vec<String>,
    clearance: Vec<String>,
    chucks: Vec<String>,
) -> (Vec<String>, Vec<PostWarningKind>) {
    let mut out = (Vec::new(), Vec::new());
    let parts = [
        (PostWarningKind::PostMismatch, mismatch.into_iter().collect()),
        (PostWarningKind::ExampleCondition, notices),
        (PostWarningKind::YawBake, bake),
        (PostWarningKind::ChipLoad, chip),
        (PostWarningKind::FixtureSeat, seat),
        (PostWarningKind::FixtureClearance, clearance),
        (PostWarningKind::DrillChuck, chucks),
    ];
    for (kind, texts) in parts {
        for text in texts {
            out.0.push(text);
            out.1.push(kind);
        }
    }
    out
}

impl Posted {
    /// The kind of the warning at `i`; `None` when the lists are unequal.
    #[must_use]
    pub fn warning_kind(&self, i: usize) -> Option<PostWarningKind> {
        if self.warning_kinds.len() != self.warnings.len() {
            return None;
        }
        self.warning_kinds.get(i).copied()
    }

    /// Each non-blocking warning as a verify finding: no op, no move, and
    /// it holds nothing (the file was written).
    #[must_use]
    pub fn warning_findings(&self) -> Vec<Value> {
        self.warnings
            .iter()
            .enumerate()
            .map(|(i, w)| warning_finding(self.warning_kind(i), w))
            .collect()
    }
}

#[cfg(test)]
#[path = "posting_gate_kind_tests.rs"]
mod tests;
