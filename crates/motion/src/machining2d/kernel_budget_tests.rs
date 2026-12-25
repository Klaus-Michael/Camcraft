//! #4444 S7a pins of the scratch budget (O6) and of the batch thread choice:
//! a window whose extra scratch does not fit runs on fewer threads and at
//! the end serially, with the same guide bit for bit; the boundary of the
//! budget; several calls share one budget; each reservation is released on
//! a refusal, a cancel and a panic; a job inside a batch task runs its items
//! on its own thread only, a single job may use the pool.
//! Gate map: camcraft-motion lib tests (quick tier).

use super::*;
use crate::machining2d::kernel_budget::{BYTES_PER_VERTEX, SCRATCH, SCRATCH_BUDGET, ScratchBudget, item_bytes};
use crate::parallel::{BatchScope, batch_map, in_batch};

/// The estimated scratch of one item in these pins (bytes).
const ITEM: usize = 1000;

/// A [`Hook`] whose runner has `threads` and reserves [`ITEM`] in `budget`.
fn sized<B, A>(threads: usize, budget: &ScratchBudget, before: B, after: A) -> Hook<'_, B, A>
where
    B: Fn(usize) -> Result<(), Refusal> + Sync,
    A: Fn(usize) + Sync,
{
    Hook { inner: ThreadedParts::new(threads).sized(budget, ITEM), before, after }
}

/// The most items of a guide call that ran at one time, and the guide.
fn most_at_once(threads: usize, budget: &ScratchBudget, size: usize) -> (usize, Result<Verdict<GuideSet>, Refusal>) {
    let (r, g) = big();
    let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let runner = sized(
        threads,
        budget,
        |_| {
            most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(2));
            Ok(())
        },
        |_| _ = now.fetch_sub(1, Ordering::SeqCst),
    );
    let got = pool(size).install(|| RingPlanner.guide_parts(&r, &g, TOL, &runner));
    (most.load(Ordering::SeqCst), got)
}

#[test]
fn parallel_scratch_budget_falls_back_to_serial() {
    let (r, g) = big();
    let serial = RingPlanner.guide(&r, &g, TOL);
    for limit in [0, ITEM - 1] {
        let budget = ScratchBudget::new(limit);
        let (m, got) = most_at_once(4, &budget, 4);
        assert_eq!(got, serial, "budget {limit}: the serial guide");
        assert_eq!(format!("{got:?}"), format!("{serial:?}"), "budget {limit}: same bits");
        assert_eq!(m, 1, "budget {limit}: one item at a time");
        assert_eq!(budget.in_use(), 0, "budget {limit}: nothing stays reserved");
    }
}

#[test]
fn the_budget_boundary_gives_the_threads_that_fit() {
    // Two extra items fit exactly: three threads; one byte less: two.
    let exact = ScratchBudget::new(2 * ITEM);
    let (k, hold) = exact.fit(4, ITEM);
    assert_eq!((k, exact.in_use()), (3, 2 * ITEM), "the extra scratch of 3 threads");
    drop(hold);
    assert_eq!(exact.in_use(), 0, "released on drop");
    let short = ScratchBudget::new(2 * ITEM - 1);
    let (k, hold) = short.fit(4, ITEM);
    assert_eq!((k, short.in_use()), (2, ITEM), "one byte short: 2 threads");
    drop(hold);
    assert_eq!(ScratchBudget::new(ITEM - 1).fit(4, ITEM).0, 1, "no extra item fits: serial");
    assert_eq!(ScratchBudget::new(0).fit(4, 0).0, 4, "no estimated scratch: the limit");
    assert_eq!(ScratchBudget::new(usize::MAX).fit(3, usize::MAX).0, 2, "no overflow: 2 x MAX does not fit");
    assert_eq!(ScratchBudget::new(SCRATCH_BUDGET).fit(1, ITEM).0, 1, "one thread wants no reservation");
    // A real guide call with room for one extra item: at most 2 at once.
    let (r, g) = big();
    let one = ScratchBudget::new(ITEM);
    let (m, got) = most_at_once(4, &one, 4);
    assert_eq!(got, RingPlanner.guide(&r, &g, TOL));
    assert!(m <= 2, "{m} items at one time");
    assert_eq!(one.in_use(), 0);
}

#[test]
fn concurrent_guide_calls_never_reserve_past_the_budget() {
    let (r, g) = big();
    let serial = RingPlanner.guide(&r, &g, TOL);
    let budget = ScratchBudget::new(3 * ITEM);
    let seen = AtomicUsize::new(0);
    let runner = sized(4, &budget, |_| then_ok(seen.fetch_max(budget.in_use(), Ordering::SeqCst)), |_| ());
    let all: Vec<_> = pool(8).install(|| (0..4).into_par_iter().map(|_| RingPlanner.guide_parts(&r, &g, TOL, &runner)).collect());
    assert!(all.iter().all(|got| *got == serial), "each call gives the serial guide");
    let most = seen.load(Ordering::SeqCst);
    assert!(most > 0 && most <= 3 * ITEM, "{most} bytes reserved at most");
    assert_eq!(budget.in_use(), 0);
}

#[test]
fn a_reservation_is_released_on_refusal_cancel_and_panic() {
    let (r, g) = big();
    let budget = ScratchBudget::new(64 * ITEM);
    let refuse = sized(4, &budget, |i| if i == 2 { Err(Refusal::new(Stage::Guide, BUSY)) } else { Ok(()) }, |_| ());
    let got = pool(4).install(|| RingPlanner.guide_parts(&r, &g, TOL, &refuse));
    assert_eq!((got.map_err(|e| e.reason()).map(|_| ()), budget.in_use()), (Err(BUSY), 0), "refusal");
    let flag = Arc::new(AtomicBool::new(false));
    let cancel = sized(4, &budget, |i| then_ok(i == 1 && flag.swap(true, Ordering::SeqCst)), |_| ());
    let got = pool(4).install(|| {
        let _s = crate::cancel::Scope::install(Arc::clone(&flag));
        RingPlanner.guide_parts(&r, &g, TOL, &cancel)
    });
    assert_eq!((got.map_err(|e| e.reason()).map(|_| ()), budget.in_use()), (Err(PARTS_CANCELLED), 0), "cancel");
    let boom = sized(4, &budget, |i| if i == 2 { panic!("test: a work item panics") } else { Ok(()) }, |_| ());
    let got = pool(4).install(|| RingPlanner.guide_parts(&r, &g, TOL, &boom));
    assert_eq!((got.map_err(|e| e.reason()).map(|_| ()), budget.in_use()), (Err(PARTS_PANICKED), 0), "panic");
}

#[test]
fn the_ring_guide_reserves_the_estimate_of_its_region_in_the_process_budget() {
    for (name, r, _) in cases() {
        let parts = parts_for(&r, 4);
        assert_eq!(parts.item, item_bytes(&r), "{name}");
        assert!(std::ptr::eq(parts.budget, &SCRATCH), "{name}: the process budget");
        let p = r.planar().expect("planar");
        let n: usize = p.center().loops().iter().chain(p.part_walls()).chain(p.stock_edge()).map(|l| l.points().len()).sum();
        assert_eq!(item_bytes(&r), n * BYTES_PER_VERTEX, "{name}: vertices x bytes");
    }
    assert_eq!(SCRATCH_BUDGET, 128 * 1024 * 1024, "O6: 128 MiB");
}

#[test]
fn the_budget_numbers_are_the_ones_s8_measured() {
    // S8 measured the peak scratch on the large fixtures and set
    // BYTES_PER_VERTEX from the measured max bytes per vertex, rounded up
    // to a multiple of 1024 (docs/decisions/4444-s8-scratch-measure.md).
    // The budget stays the owner's 128 MiB (O6); the fit arithmetic and the
    // consequence for large regions are recorded in the same file.
    assert_eq!(BYTES_PER_VERTEX, 51_200, "S8: 50790 measured, rounded up to 1024");
    assert_eq!(SCRATCH_BUDGET, 128 * 1024 * 1024, "O6: 128 MiB");
    // The arithmetic of the record, as compile-time pins (the const-block
    // form, as crates/app/src/operation/stamp_tests.rs): at 51200 B/vertex
    // the 128 MiB budget fits one extra item for a region of at most 2621
    // vertices, so the 4000-vertex measurement fixture falls back to
    // serial. A budget number change makes the pins refuse at compile time.
    const { assert!(2621 * BYTES_PER_VERTEX <= SCRATCH_BUDGET, "2621 vertices: one extra item fits"); };
    const { assert!(2622 * BYTES_PER_VERTEX > SCRATCH_BUDGET, "2622 vertices: one extra item does not fit"); };
}

#[test]
fn a_batch_job_never_gets_more_than_one_inner_thread() {
    let (r, g) = big();
    let serial = RingPlanner.guide(&r, &g, TOL);
    // Inside a batch task: each item on the task's own thread, one at a
    // time, and no extra scratch reserved.
    let budget = ScratchBudget::new(64 * ITEM);
    let reserved = AtomicUsize::new(0);
    type Job = (usize, usize, bool, Result<Verdict<GuideSet>, Refusal>);
    let jobs: Vec<Job> = pool(4).install(|| {
        batch_map(vec![0, 4], |_, threads| {
            let me = std::thread::current().id();
            let (now, most, away) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
            let runner = sized(
                threads,
                &budget,
                |_| {
                    most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    reserved.fetch_max(budget.in_use(), Ordering::SeqCst);
                    then_ok(std::thread::current().id() != me && away.fetch_add(1, Ordering::SeqCst) < usize::MAX)
                },
                |_| _ = now.fetch_sub(1, Ordering::SeqCst),
            );
            let got = RingPlanner.guide_parts(&r, &g, TOL, &runner);
            (most.load(Ordering::SeqCst), away.load(Ordering::SeqCst), in_batch(), got)
        })
    });
    assert_eq!((jobs.len(), reserved.load(Ordering::SeqCst)), (2, 0), "two batch jobs, no reservation");
    for (m, away, marked, got) in jobs {
        assert_eq!((m, away, marked), (1, 0, true), "a batch job: one item at a time, on its own thread");
        assert_eq!(got, serial);
    }
    // The same call as a single job may use the pool: two items overlap.
    let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let single = hook(
        4,
        |_| {
            most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            wait_for(|| most.load(Ordering::SeqCst) >= 2);
            Ok(())
        },
        |_| _ = now.fetch_sub(1, Ordering::SeqCst),
    );
    let got = pool(4).install(|| RingPlanner.guide_parts(&r, &g, TOL, &single));
    assert_eq!(got, serial);
    assert!(most.load(Ordering::SeqCst) >= 2, "a single job: items overlap");
    // The marker is the batch task's: the thread kind decides the threads.
    let _b = BatchScope::install();
    assert_eq!(threads_for(4, false, in_batch()), 1, "a batch thread asks for one");
    assert_eq!(threads_for(4, false, false), 4, "a single job keeps its limit");
}
