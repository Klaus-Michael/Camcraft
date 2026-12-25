//! One shared work budget for the carried-stock boundary scans (#7147).
//! Provenance: our own design - a bounded-work guard for an adaptive
//! subdivision (the k-d bisection of `carried_boundary_scan`); when the
//! work is spent the scan stops and says so, it never returns "clear".
//!
//! Each region the scan classifies, and each point it samples, reads the
//! history cuts whose XY reach can meet that region (#7307). A cut with
//! no finite XY bound is read every time. A program with many moves and a
//! fixture that touches a curved face along a wide band used to read every
//! cut in every region and ran for hours (#7147). The budget counts those
//! reads (one unit per history cut read) over ALL fixtures of ALL setups
//! of one gate run, so the gate ends in seconds whatever the program; a
//! spent budget is a "could not judge" that holds the post.

use super::carry::Body;

/// History-cut reads one gate run may spend on the boundary scans of all
/// its carried fixtures. Measured (#7147, release build, a two-setup
/// program of about 137,000 history cuts): a built-in vise that holds
/// the flipped part needed 34 million reads (about 8 s) and is judged; a
/// nest that touches the part's fillets stops at this budget after about
/// 75 s and is "could not judge". A debug build is slower but still ends.
pub const SCAN_WORK_BUDGET: u64 = 100_000_000;

/// The work left and spent by the boundary scans of one gate run.
#[derive(Debug, Clone)]
pub struct ScanWork {
    total: u64,
    left: u64,
    regions: u64,
    spent: bool,
}

impl ScanWork {
    /// A budget of `total` history-cut reads.
    #[must_use]
    pub fn new(total: u64) -> Self {
        Self { total, left: total, regions: 0, spent: false }
    }

    /// True once a read was refused: the scans that saw it did not finish,
    /// and their answer is not a verdict.
    #[must_use]
    pub fn spent(&self) -> bool {
        self.spent
    }

    /// The budget this work started with.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.total
    }

    /// The history-cut reads spent so far.
    #[must_use]
    pub fn used(&self) -> u64 {
        self.total - self.left
    }

    /// The regions classified so far.
    #[must_use]
    pub fn regions(&self) -> u64 {
        self.regions
    }

    /// Pay for `n` reads. False (and spent from now on) when the budget
    /// cannot pay: the caller stops its scan without a verdict.
    pub(crate) fn pay(&mut self, n: u64) -> bool {
        if self.spent {
            return false;
        }
        match self.left.checked_sub(n) {
            Some(rest) => {
                self.left = rest;
                true
            }
            None => {
                self.left = 0;
                self.spent = true;
                false
            }
        }
    }

    /// Pay for one region of `body` over `x × y`, grown by `pad`.
    /// The count is the cuts that region will read (#7307).
    pub(crate) fn pay_region(&mut self, body: &Body, x: (f64, f64), y: (f64, f64), pad: f64) -> bool {
        self.regions = self.regions.saturating_add(1);
        self.pay(read_cost(body, x, y, pad))
    }

    /// Pay for `points` point reads inside `x × y`, grown by `pad`.
    pub(crate) fn pay_points(&mut self, body: &Body, x: (f64, f64), y: (f64, f64), pad: f64, points: u64) -> bool {
        self.pay(read_cost(body, x, y, pad).saturating_mul(points))
    }
}

/// Cuts one read of this region walks, at least one: a read that meets no
/// cut still reads the mesh and the bounds. A free read would let a scan
/// split without end inside the budget (#7147).
fn read_cost(body: &Body, x: (f64, f64), y: (f64, f64), pad: f64) -> u64 {
    let Some(h) = &body.dex.history else { return 1 };
    let n = h.region_cut_ids(x.0 - pad, x.1 + pad, y.0 - pad, y.1 + pad).len();
    u64::try_from(n).unwrap_or(u64::MAX).max(1)
}
