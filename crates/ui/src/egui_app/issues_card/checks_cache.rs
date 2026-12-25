//! The Checks rows' cache (#5504, review of #5700; the #2238 frame-cost
//! rule in `crates/ui/AGENTS.md`). The machine's limit check walks every
//! move and the collision row may run the stock sim (#6238), so the rows
//! are computed only when their inputs change. The key
//! is the inputs themselves, read cheaply each frame: for each operation
//! its name, state word, stored generation stamp, whether it is suppressed, warning counts and the
//! live work offset the machine check judges it in (the WCS index, origin
//! and axis flips: `machine::check_ops` reads them, and moving the offset
//! changes no stamp); for each setup its machine; and the document's edit
//! revision (`doc_version`), so an edit to any other input the machine
//! check reads (tools, numbers, bodies, speeds) computes the rows again.
//! `doc_version` is never the key alone: a value that changes without an
//! edit still counts. `State` owns the cache (never a widget), and with it
//! each operation's post hold (#6123, `PostHoldCache`). The post gate
//! never reads either.
//! Provenance: our own code; no HSMWorks material.

use camcraft_app::operation::GenStamp;
use camcraft_app::{model, posting, program_entry, setup, setup_mount, setup_wcs_flip};

use super::checks::{self, CheckRow};
use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// What the rows read of one operation.
#[derive(Clone, Debug, PartialEq)]
struct OpKey {
    name: String,
    word: Word,
    stamp: Option<GenStamp>,
    /// Out of the program: the rows count it as not judged (#6583).
    suppressed: bool,
    warnings: usize,
    refusing: usize,
    /// The work offset its travel is judged in: (index, origin), flips.
    wcs: (u32, [f64; 3]),
    flip: [bool; 3],
}

/// Everything the Checks rows read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Key {
    ops: Vec<OpKey>,
    machines: Vec<(String, Option<camcraft_app::machine::Machine>)>,
    /// The document's edit revision: the catch-all for the inputs that are
    /// not named above.
    docs: u64,
}

impl Key {
    pub(crate) fn of(state: &State) -> Self {
        let w = &state.world;
        let ops = program_entry::sequence(w)
            .into_iter()
            .filter(|(_, e)| model::is_operation(w, e) && !program_entry::is_entry(w, e))
            .map(|(name, e)| {
                let st = OperationState::read(state, &e);
                let op = model::operation_of(w, &e);
                let setup = op.as_ref().and_then(|o| o.setup.as_deref());
                OpKey {
                    name,
                    word: st.word,
                    stamp: op.as_ref().and_then(|o| o.stamp),
                    suppressed: op.as_ref().is_some_and(|o| o.suppressed),
                    warnings: st.warnings,
                    refusing: st.refusing,
                    wcs: posting::wcs_context(w, setup),
                    flip: setup_wcs_flip::of_setup(w, setup),
                }
            })
            .collect();
        let names = setup::names(w);
        let ctxs: Vec<Option<&str>> = if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
        let machines = ctxs.into_iter().map(|ctx| setup_mount::machine_of(w, ctx)).collect();
        Self { ops, machines, docs: state.doc_version }
    }
}

/// The cached rows and the inputs they were computed from.
#[derive(Default)]
pub(crate) struct ChecksCache {
    key: Option<Key>,
    rows: Vec<CheckRow>,
    /// The Stale rows' warning lines (#6185): the same owner, no new field
    /// on `State`.
    pub(crate) stale_lines: super::stale_lines::StaleLines,
    /// The Stale rows' reasons (#6629): kept here so a dropped or new
    /// `State` shares none, cleared when the document closes.
    pub(crate) stale_reasons: super::stale_reason_cache::StaleReasons,
    /// The trunnion and rotary refusal rows (#6185): one slot, replaced when
    /// the edit revision moves.
    pub(crate) setup_refusals: super::setup_refusals::SetupRefusals,
    /// #6300: the stock-carry refusals of the setups, built once per input.
    pub(crate) stock: super::stock_reasons::StockReasons,
    /// #8329: the gaps between fixtures, read once per change.
    pub(crate) gaps: super::gap_rows::GapRows,
    /// #8305: the fixtures that do not stand at the machined stock, once per change.
    pub(crate) seats: super::seat_rows::SeatRows,
    /// The Classic Cut 2S separation gap (#6384): one slot, replaced when its inputs change.
    pub(crate) separation: super::separation_reason::SeparationReason,
    /// The Threading insert-wider-than-pitch rows (#6383): one entry for each
    /// Threading operation, rebuilt only when that operation's own inputs
    /// (tool width and kind, pitch, tolerance) change; not keyed on the
    /// edit revision.
    pub(crate) thread_fit: super::thread_fit_rows::ThreadFitRows,
    /// #6238: the one stock-sim reading of the Checks collision row and the
    /// Issues card's sim rows, under the same key as the rows.
    pub(crate) sim: super::sim_rows::SimRows,
    /// #6372: the Fixture row's verdict as of the last computation, one
    /// `Copy` word, so the playback readout reads it without the rows.
    fixture: Option<checks::Verdict>,
    /// #6372: the bodies the Fixture row covered, from the same computation.
    pub(crate) cover: std::sync::Arc<super::fixture_cover::Coverage>,
    /// The `doc_version` at which the readout last asked for it.
    fixture_docs: Option<u64>,
    /// How many times the rows were computed (the counter test reads it).
    #[cfg_attr(not(test), allow(dead_code))]
    computed: usize,
    /// #6123: each operation's post hold, once per change (`OperationState::read`).
    pub(crate) holds: crate::operation_state::PostHoldCache,
}

impl ChecksCache {
    /// How many times the rows were computed.
    #[cfg(test)]
    pub(crate) fn computed(&self) -> usize {
        self.computed
    }
}

impl State {
    /// The Checks rows: from the cache while their inputs are unchanged.
    pub(crate) fn check_rows(&mut self) -> Vec<CheckRow> {
        let key = Key::of(self);
        if self.checks_cache.key.as_ref() != Some(&key) {
            let _span = crate::frame_cost::span("issues_checks");
            let (rows, cover) = checks::collect_covered(self);
            self.checks_cache.rows = rows;
            self.checks_cache.cover = std::sync::Arc::new(cover);
            self.checks_cache.fixture =
                self.checks_cache.rows.iter().find(|r| r.check == checks::Check::Fixture).map(|r| r.verdict);
            self.checks_cache.key = Some(key);
            self.checks_cache.computed += 1;
        }
        self.checks_cache.rows.clone()
    }

    /// The Fixture row's verdict without the rows' clone (#6372). It reads
    /// the stored word; the rows are computed again first only when the
    /// document changed since the readout last asked. A change that moves
    /// no `doc_version` is picked up when `check_rows` runs (the Issues
    /// card runs it each frame), so the word never outlives its rows.
    pub(crate) fn fixture_verdict(&mut self) -> Option<checks::Verdict> {
        if self.checks_cache.fixture_docs != Some(self.doc_version) {
            let _ = self.check_rows();
            self.checks_cache.fixture_docs = Some(self.doc_version);
        }
        self.checks_cache.fixture
    }

    /// The Fixture verdict with the bodies it covered (#6372), for the readout.
    pub(crate) fn fixture_read(&mut self) -> Option<(checks::Verdict, super::fixture_cover::Cover)> {
        let verdict = self.fixture_verdict()?;
        Some((verdict, self.checks_cache.cover.cover()))
    }
}
