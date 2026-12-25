//! #4444 S7a: the scratch budget of the threaded kernel guide work (owner
//! decision O6: 128 MiB, initial, measured later in S8). A parallel window
//! of `k` items holds the scratch of `k` items at one time, the serial loop
//! the scratch of one. Before a window starts, the runner reserves the
//! extra `k - 1` items in a process budget that each guide call shares. A
//! window that cannot reserve its extra scratch runs on fewer threads, and
//! at the end serially: the serial run needs no reservation, so the budget
//! never refuses a guide and never changes one.
//!
//! Provenance: our own design (`docs/decisions/4444-s7a-budget.md`, the
//! reviewed #4444 plan, section (f) Memory). No vendor material consulted.

use std::sync::atomic::{AtomicUsize, Ordering};

use camcraft_pathkernel::KernelRegion;

/// The initial scratch allowance of the threaded guide work (O6), in bytes.
pub const SCRATCH_BUDGET: usize = 128 * 1024 * 1024;

/// The estimated scratch of one work item for each vertex of the region
/// (bytes). One item sweeps the next deeper rings (round joins add arc
/// points), unions the air and clips its own rings; each step keeps a few
/// copies of about the vertices of the region. Set by S8 from the measured
/// peak scratch on the large fixtures: the max bytes per vertex over the
/// two fixtures is 50790 (the Inside disc), rounded up to a multiple of
/// 1024 (docs/decisions/4444-s8-scratch-measure.md). It is an upper bound:
/// the per-item scratch varies widely with the ring geometry, so a high
/// estimate only loses parallelism (the budget falls back to fewer threads,
/// it never refuses a guide), never correctness.
pub const BYTES_PER_VERTEX: usize = 51_200;

/// A budget of scratch bytes that several guide calls share.
#[derive(Debug)]
pub struct ScratchBudget {
    limit: usize,
    used: AtomicUsize,
}

/// The process budget of the threaded guide work ([`SCRATCH_BUDGET`]).
pub static SCRATCH: ScratchBudget = ScratchBudget::new(SCRATCH_BUDGET);

impl ScratchBudget {
    /// A budget of `limit` bytes with nothing reserved.
    #[must_use]
    pub const fn new(limit: usize) -> Self {
        Self { limit, used: AtomicUsize::new(0) }
    }

    /// The bytes reserved now.
    #[must_use]
    pub fn in_use(&self) -> usize {
        self.used.load(Ordering::SeqCst)
    }

    /// Reserves `bytes`, or gives `None` when they do not fit.
    fn reserve(&self, bytes: usize) -> Option<Reserved<'_>> {
        let mut now = self.used.load(Ordering::SeqCst);
        loop {
            let next = now.checked_add(bytes).filter(|&n| n <= self.limit)?;
            match self.used.compare_exchange(now, next, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => return Some(Reserved { budget: self, bytes }),
                Err(seen) => now = seen,
            }
        }
    }

    /// The most threads, at most `want`, whose extra scratch fits (`item`
    /// bytes for each item after the first), and the reservation that holds
    /// it. One thread needs no reservation and always fits.
    pub(super) fn fit(&self, want: usize, item: usize) -> (usize, Option<Reserved<'_>>) {
        for k in (2..=want).rev() {
            let extra = item.checked_mul(k - 1);
            if let Some(hold) = extra.and_then(|b| self.reserve(b)) {
                return (k, Some(hold));
            }
        }
        (1, None)
    }
}

/// Reserved bytes of a [`ScratchBudget`]; released on drop (also on a
/// refusal, a cancel and an unwind).
#[derive(Debug)]
pub(super) struct Reserved<'b> {
    budget: &'b ScratchBudget,
    bytes: usize,
}

impl Drop for Reserved<'_> {
    fn drop(&mut self) {
        self.budget.used.fetch_sub(self.bytes, Ordering::SeqCst);
    }
}

/// The estimated scratch of one work item of a guide of `r`: the vertices
/// of its centre, part walls and stock edge, times [`BYTES_PER_VERTEX`]
/// (saturating). A trace region has no rings: one vertex unit.
#[must_use]
pub fn item_bytes(r: &KernelRegion) -> usize {
    let vertices = r.planar().map_or(1, |p| {
        let loops = p.center().loops().iter().chain(p.part_walls()).chain(p.stock_edge());
        loops.fold(0_usize, |n, l| n.saturating_add(l.points().len()))
    });
    vertices.max(1).saturating_mul(BYTES_PER_VERTEX)
}
