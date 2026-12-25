//! #4895 step a5, law `load_limit_work`: the stock queries of the load limit
//! are bounded before the first one is made. A valid tiny step (1e-12) makes
//! the stock piece `delta` about 1e-14 and one read of the diameter 1e9
//! queries: the stage must refuse by name (`LIMIT_TOO_MUCH_STOCK`), not stall
//! (finding of the precheck of #7495; `docs/decisions/4895-a5-work-bound.md`).

use super::boundary_field::{p, pocket, poly};
use camcraft_pathkernel::load::{LIMIT_TOO_MUCH_STOCK, LimitInput, MAX_LIMIT_READS, StockRead, load_limit};
use camcraft_pathkernel::{KernelRegion, Loop, Point2, Stage};
use std::cell::Cell;

/// Air that counts its queries and fails the test fast above the bound, so
/// that a regression does not hang.
struct Counting {
    calls: Cell<usize>,
}

impl StockRead for Counting {
    fn material_at(&self, _: Point2) -> Option<bool> {
        let n = self.calls.get() + 1;
        self.calls.set(n);
        assert!(n <= MAX_LIMIT_READS, "more than {MAX_LIMIT_READS} stock queries were made");
        Some(false)
    }
    /// Always air, and this reader names no boundary.
    fn boundary(&self) -> Vec<&Loop> {
        Vec::new()
    }
}

fn square() -> KernelRegion {
    pocket(poly(&[(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)]), vec![])
}

fn run(step: f64, cut: Vec<Vec<Point2>>) -> (Result<usize, (Stage, &'static str)>, usize) {
    let air = Counting { calls: Cell::new(0) };
    let got = load_limit(&square(), &air, &LimitInput::new(step, 0.01).unwrap(), &cut).map(|v| v.out().map_or(0, |o| o.reads)).map_err(|e| (e.refusal().stage(), e.reason()));
    (got, air.calls.get())
}

#[test]
fn load_limit_work_a_tiny_step_is_refused_by_name_before_any_query() {
    for step in [1e-12, 1e-9, 1e-7] {
        let (got, calls) = run(step, vec![vec![p(-1.0, 0.0), p(1.0, 0.0)]]);
        assert_eq!(got, Err((Stage::Load, LIMIT_TOO_MUCH_STOCK)), "step {step}");
        assert_eq!(calls, 0, "step {step}: refused before the first stock query");
    }
}

#[test]
fn load_limit_work_a_usual_step_reads_within_the_bound_and_is_not_refused() {
    let (got, calls) = run(1.6, vec![vec![p(-30.0, 0.0), p(30.0, 0.0)]]);
    assert!(got.is_ok(), "{got:?}");
    assert!(calls > 0 && calls <= MAX_LIMIT_READS, "{calls} queries");
}
