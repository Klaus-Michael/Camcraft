//! The load read of the stay-down links (#4272): the load stage changes
//! guide curves only (`stage.rs`), and the link stage comes after it, so a
//! stay-down link that cuts is read here, on the finished plan. A link
//! runs over cleared ground or the air, but for the approach from the air
//! (`link/approach.rs`, #4254): its disc cuts the swath of the piece that
//! it reaches, and it can arrive at full width. The read walks the cuts
//! and the links of the plan in their order on the stock raster of the one
//! engagement law (`law.rs`): a cut clears, a link clears and is read. A
//! link place above the limit is named, as a cut above the limit is, and a
//! full-width place has its own reason. The read changes no step and opens
//! no stock: it names what the plan does.
//! The leads of the entry and exit stage are not walked: the stock that
//! they clear stays material here, so a read can be too high, never too
//! low.
//! Provenance: the engagement law of `law.rs` (Altintas 2000; Stori &
//! Wright 2000; Choy & Chan 2003); our own design record
//! (`RECOMMENDED.md`, `## #4024`) "Stage 3: Load control" and
//! `docs/decisions/4272-kernel-link-load-read.md`.

use super::law::{Read, Stock, Walk, read_walk};
use super::stage::{LOAD_NOT_PLANAR, LoadStage, name_over};
use super::{Engagement, OverLimit, Reading, StockRead, each_named};
use crate::Point2;
use crate::frame::Positive;
use crate::link::Hop;
use crate::plan::{Plan, Step};
use crate::region::KernelRegion;
use crate::verdict::{Refusal, Stage, Verdict};

/// Over-limit reason: a link place above the limit that is not full width.
pub const LINK_OVER: &str = "a stay-down link cuts above the load limit here: the load stage changes the cuts only, and the link stays as proved";
/// Over-limit reason: a link place where the whole front of the tool cuts.
pub const LINK_FULL_WIDTH: &str = "a full-width stretch of a stay-down link: the tool comes in with no earlier pass beside it";

/// The load of the stay-down links of a plan: each reading, and each link
/// place above the limit with its reason.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkLoad {
    readings: Vec<Reading>,
    over: Vec<OverLimit>,
    limit: Engagement,
}

impl LinkLoad {
    /// Every record is valid by its type. Refused as
    /// [`super::Controlled::new`] refuses (law 6): a reading above
    /// `limit x (1 + PLAN_TOL)` is named exactly once, and each record
    /// names such a reading.
    pub fn new(readings: Vec<Reading>, over: Vec<OverLimit>, limit: f64) -> Result<Self, Refusal> {
        let limit = each_named(&readings, &over, limit)?;
        Ok(Self { readings, over, limit })
    }
    #[must_use]
    pub fn readings(&self) -> &[Reading] {
        &self.readings
    }
    /// The link places above the limit.
    #[must_use]
    pub fn over(&self) -> &[OverLimit] {
        &self.over
    }
    /// The full-width link places ([`LINK_FULL_WIDTH`]).
    pub fn full_width(&self) -> impl Iterator<Item = &OverLimit> {
        self.over.iter().filter(|o| o.reason() == LINK_FULL_WIDTH)
    }
    #[must_use]
    pub fn limit(&self) -> f64 {
        self.limit.get()
    }
}

/// The cuts and the stay-down links of `plan` as lines, in plan order.
fn lines(plan: &Plan) -> Vec<Walk> {
    let mut out = Vec::new();
    for step in plan.steps() {
        match step {
            Step::Cut(c) => {
                let mut line: Vec<Point2> = c.curve().pts().iter().map(|q| q.at()).collect();
                if c.curve().closed()
                    && let Some(&f) = line.first()
                {
                    line.push(f);
                }
                out.push(Walk { line, link: false });
            }
            Step::Link(Hop::Stay(path)) => out.push(Walk { line: path.points(), link: true }),
            // A lift, an entry, an exit and a finish lap: not walked (module
            // doc; the finish lap is exempt from the load limit, design 5).
            Step::Link(Hop::Lift(_)) | Step::Entry(_) | Step::Exit(_) | Step::Finish(_) => {}
        }
    }
    out
}

impl LoadStage {
    /// Reads the stay-down links of `plan` on the stock of `stock` with the
    /// engagement law, against the limit of the stage: each link place
    /// above the limit is named, a full-width place with
    /// [`LINK_FULL_WIDTH`], and each reason has one status line note. The
    /// plan is not changed.
    pub fn read_links(&self, plan: &Plan, r: &KernelRegion, stock: &dyn StockRead, tool_r: f64) -> Result<Verdict<LinkLoad>, Refusal> {
        let p = r.planar().ok_or(Refusal::new(Stage::Load, LOAD_NOT_PLANAR))?;
        let tool_r = Positive::new(Stage::Load, tool_r)?.get();
        let lines = lines(plan);
        let limit = self.limit();
        if !lines.iter().any(|w| w.link) {
            return Ok(Verdict::Done { out: LinkLoad::new(Vec::new(), Vec::new(), limit)?, fallbacks: Vec::new(), notes: Vec::new() });
        }
        // The raster covers the cutter-centre area and each walked point: a
        // link runs in the air and the edge band too, and a place off the
        // raster would read as no material.
        let (mut lo, mut hi) = p.center().bounds().ok_or(Refusal::new(Stage::Load, super::NO_RASTER))?;
        for q in lines.iter().flat_map(|w| &w.line) {
            lo = Point2::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Point2::new(hi.x.max(q.x), hi.y.max(q.y));
        }
        let base = Stock::over(lo, hi, stock, tool_r)?;
        let full = base.full_width(tool_r);
        let reads = read_walk(base, &lines, tool_r);
        let why = |rd: &Read| if rd.load >= full { LINK_FULL_WIDTH } else { LINK_OVER };
        let (readings, over, notes) = name_over(&reads, limit, "load of the stay-down links", "link", why)?;
        Ok(Verdict::Done { out: LinkLoad::new(readings, over, limit)?, fallbacks: Vec::new(), notes })
    }
}
