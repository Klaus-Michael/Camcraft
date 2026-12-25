//! #4444 S8: the peak-scratch and wall-time measurement of the threaded
//! kernel guide runner on large fixtures. This binary prints the readings
//! that `docs/decisions/4444-s8-scratch-measure.md` records; it pins no
//! number (the pins of the chosen numbers are the quick-tier tests of
//! `machining2d/kernel_budget_tests.rs`).
//!
//! One example binary, run alone and in release, keeps the readings
//! clean: the counting global allocator of this binary tracks the heap of
//! the whole process, and a single serial run keeps other work from
//! mixing into the windows. It is an example and not a test: the repo
//! caps the motion test binaries at 16 (the xtask pin #3189) and
//! `scan::binaries` does not count examples. Run it with:
//!
//! ```text
//! cargo run -p camcraft-motion --release --example scratch_peak
//! ```
//!
//! Phase A drives the guide with a serial item runner and reads the peak
//! heap bytes of each work item: the per-item scratch the budget
//! estimates. Phase B drives the production entry `kernel_ring_guide`
//! (the threaded runner, `machining2d/kernel_parts.rs`) at the thread
//! limits 1, 2, 4 and 8 and reads the whole-call peak and the wall time;
//! the serial guide gives the baseline.
//!
//! The fixture disc takes its vertex count from `S8_DISC_POINTS` (default
//! 2000; see [`disc_points`] for why). The run prints a flushed progress
//! line per fixture, per sub-phase and every few work items, so a long run
//! is observable in the log.
//! Provenance: our own design (#4444 plan, slice S8;
//! `docs/decisions/4444-s7a-budget.md`, `docs/decisions/4444-motion-parts.md`).
//! No vendor material consulted.

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{
    BYTES_PER_VERTEX, SCRATCH_BUDGET, kernel_item_bytes, kernel_ring_guide, selection_of_area,
};
use camcraft_pathkernel::guide::{
    GuideChoice, GuidePlanner, PartRunner, RingPlanner, RingRef, RingsChoice, WidthPart, WidthWork,
};
use camcraft_pathkernel::{Bounds, KernelRegion, MaterialSide, Refusal, ToolShape, WorkPlane, region};
use rayon::ThreadPoolBuilder;

/// The heap bytes live now, and the high-water mark of this binary. A phase
/// reads `LIVE` as its baseline and resets `PEAK` to it, so
/// `PEAK - baseline` is the peak of that phase alone. The counting is
/// always on: two relaxed atomics per allocation, no behaviour change.
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

/// The counting allocator of this binary: it wraps the system allocator
/// and tracks the live bytes. A dedicated example binary keeps the
/// counting out of the suite binaries, whose parallel tests would pollute
/// the readings. The default `realloc` (alloc, copy, dealloc) keeps the
/// count exact; the trait default is not overridden.
struct Counting;

// SAFETY: forwards every call to the system allocator unchanged; it only
// counts the live bytes and the high-water mark of the whole binary.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            let live = LIVE.fetch_add(layout.size(), Ordering::Relaxed).saturating_add(layout.size());
            PEAK.fetch_max(live, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// The guide tolerance (mm), as the S6 pins.
const TOL: f64 = 1e-3;
/// The tool radius (mm), as the S6 pins.
const R: f64 = 3.0;
/// The large fixture: a disc of radius 40 mm.
const DISC_R: f64 = 40.0;
/// The default vertices of the fixture disc when `S8_DISC_POINTS` is unset.
const DISC_POINTS_DEFAULT: u32 = 2000;

/// The vertices of the fixture disc, from `S8_DISC_POINTS` (default
/// [`DISC_POINTS_DEFAULT`]). The existing fixtures (128 points) are too
/// small for a peak reading, so the harness builds the large region in
/// code and adds no data fixture. The count is `u32` because `f64::from`
/// is not implemented for `usize` (as the S6 pins use it).
///
/// Why the default is 2000 and not 8000: bytes per vertex is near
/// size-invariant (the per-item peak scales with the fixture vertices), so
/// a smaller disc gives the same bytes/vertex reading; 2000 points is
/// still about 16x the 128-point S6 fixture; and the clip scan is
/// quadratic in the vertex count, so 8000 points is infeasible in the
/// measurement lane (the first run spent 90+ minutes on one fixture
/// without finishing it, and the run does seven full guide runs, so the
/// whole run could take hours; see
/// `docs/decisions/4444-s8-scratch-measure.md`). Set `S8_DISC_POINTS` to
/// choose another size.
fn disc_points() -> u32 {
    std::env::var("S8_DISC_POINTS")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(DISC_POINTS_DEFAULT)
}

/// A progress line that reaches the log at once, so a long run shows the
/// phase and the item it is on.
fn progress(msg: &str) {
    println!("{msg}");
    let _ = std::io::stdout().flush();
}
/// The half width of the stock box (mm): the stock is 120 x 120, as the
/// S6 pins.
const STOCK_HALF: f64 = 60.0;
/// The ring stepover (mm): about 40 ring indices on the disc.
const STEP: f64 = 1.0;

fn disc_loop(r: f64, n: u32) -> Vec<Point2> {
    (0..n)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / f64::from(n);
            Point2::new(r * a.cos(), r * a.sin())
        })
        .collect()
}

fn box_loop(half: f64) -> Vec<Point2> {
    vec![
        Point2::new(-half, -half),
        Point2::new(half, -half),
        Point2::new(half, half),
        Point2::new(-half, half),
    ]
}

/// The large-fixture kernel region of one material side, built as the S6
/// pins build theirs (`machining2d/kernel_parts_tests.rs`).
fn kernel_region(side: MaterialSide) -> KernelRegion {
    let area = Region::new(vec![Loop::new(disc_loop(DISC_R, disc_points())).expect("the disc loop")]).expect("the disc area");
    let stock = Region::new(vec![Loop::new(box_loop(STOCK_HALF)).expect("the stock loop")]).expect("the stock area");
    let bounds = Bounds::new(Some(stock), Region::empty(), 0.0, -5.0).expect("the bounds");
    let plane = WorkPlane::setup_xy(0.0).expect("the plane");
    let tool = ToolShape::disc(R, 0.0, true, 20.0).expect("the tool");
    region(&selection_of_area(&area).expect("the selection"), side, &bounds, plane, tool, 0.0).expect("the region")
}

/// The rings choice of the measurement: the boundary reference, the first
/// offset 0, the step [`STEP`], no count (a clearing choice, as a
/// production pocket guide).
fn rings_choice() -> GuideChoice {
    GuideChoice::Rings(RingsChoice::new(RingRef::Boundary, 0.0, STEP, None, None).expect("the rings choice"))
}

/// The vertices of the region, as [`kernel_item_bytes`] counts them.
fn vertices(r: &KernelRegion) -> usize {
    r.planar().map_or(1, |p| {
        let loops = p.center().loops().iter().chain(p.part_walls()).chain(p.stock_edge());
        loops.fold(0_usize, |n, l| n.saturating_add(l.points().len())).max(1)
    })
}

/// The serial item runner of the measurement: each item runs on the
/// caller's thread, and the reading records the peak heap bytes of that
/// one item. The baseline is the live bytes before the call and [`PEAK`]
/// is reset to it, so the reading is the item's own footprint at its peak:
/// its transient scratch plus the marks it returns. That sum is an upper
/// bound of the extra scratch one extra thread holds, which is what the
/// budget reserves (`machining2d/kernel_budget.rs`).
struct ItemPeaks {
    peaks: Mutex<Vec<usize>>,
    start: Instant,
    run_at_ms: Mutex<Option<u128>>,
    run_end_ms: Mutex<Option<u128>>,
}

impl PartRunner for ItemPeaks {
    fn run<'c>(&self, n: usize, part: &WidthWork<'_, 'c>) -> Result<Vec<WidthPart<'c>>, Refusal> {
        let run_at = self.start.elapsed().as_millis();
        *self.run_at_ms.lock().expect("the run_at lock") = Some(run_at);
        progress(&format!("  regular+fill done at {run_at} ms; full_width runs {n} items"));
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let base = LIVE.load(Ordering::Relaxed);
            PEAK.store(base, Ordering::Relaxed);
            let item_t0 = Instant::now();
            let done = part(i);
            let item_ms = item_t0.elapsed().as_millis();
            let peak = PEAK.load(Ordering::Relaxed).saturating_sub(base);
            self.peaks.lock().expect("the peaks lock").push(peak);
            if i % 5 == 4 || i + 1 == n {
                progress(&format!("  item {}/{}: peak {peak} B, {item_ms} ms", i + 1, n));
            }
            out.push(done?);
        }
        *self.run_end_ms.lock().expect("the run_end lock") = Some(self.start.elapsed().as_millis());
        Ok(out)
    }
}

/// The per-item peak readings of one fixture. The ring planner keeps
/// `regular`, `fill`, `finish` and `judge` private, so the harness reads
/// the three boundaries it can see from outside: the time to the first work
/// item (regular + fill), the item span (full_width) and the tail after the
/// last item (finish + judge).
fn item_peaks(name: &str, r: &KernelRegion, g: &GuideChoice) -> Vec<usize> {
    let runner = ItemPeaks {
        peaks: Mutex::new(Vec::new()),
        start: Instant::now(),
        run_at_ms: Mutex::new(None),
        run_end_ms: Mutex::new(None),
    };
    let got = RingPlanner.guide_parts(r, g, TOL, &runner);
    let total = runner.start.elapsed().as_millis();
    let run_at = runner.run_at_ms.lock().expect("the run_at lock").unwrap_or(0);
    let run_end = runner.run_end_ms.lock().expect("the run_end lock").unwrap_or(total);
    let tail = total.saturating_sub(run_end);
    progress(&format!(
        "{name}: planning (regular+fill) {run_at} ms, full_width items done at {run_end} ms, finish+judge tail {tail} ms, total {total} ms"
    ));
    if let Err(e) = got {
        panic!("{name}: the item run refuses: {}", e.reason());
    }
    runner.peaks.lock().expect("the peaks lock").clone()
}

fn report_items(name: &str, peaks: &[usize], v: usize, estimate: usize) {
    if peaks.is_empty() {
        println!("{name}: no work items");
        return;
    }
    let mut sorted = peaks.to_vec();
    sorted.sort_unstable();
    let min = sorted[0];
    let med = sorted[sorted.len() / 2];
    let max = sorted[sorted.len() - 1];
    println!("{name}: {} work items", peaks.len());
    println!("{name}: per-item peak bytes: min {min}, median {med}, max {max}");
    println!("{name}: vertices {v}, item estimate {estimate} (vertices x BYTES_PER_VERTEX)");
    println!("{name}: measured bytes per vertex: {} (floor), {} (ceil)", max / v, max.saturating_add(v - 1) / v);
}

/// One threaded run of the production entry [`kernel_ring_guide`]: the
/// wall time and the whole-call peak bytes (the baseline is the live
/// bytes before the call).
fn threaded_run(r: &KernelRegion, g: &GuideChoice, threads: usize) -> (Duration, usize) {
    let pool = ThreadPoolBuilder::new().num_threads(threads.max(1)).build().expect("the pool");
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let t0 = Instant::now();
    let got = pool.install(|| kernel_ring_guide(r, g, TOL, threads));
    let dt = t0.elapsed();
    let peak = PEAK.load(Ordering::Relaxed).saturating_sub(base);
    let ok = matches!(&got, Ok(Ok(_)));
    assert!(ok, "threads {threads}: the threaded guide runs: {got:?}");
    (dt, peak)
}

/// The wall time of the serial guide (`RingPlanner.guide`, the serial
/// runner), the baseline of the speedups.
fn serial_run(r: &KernelRegion, g: &GuideChoice) -> Duration {
    let t0 = Instant::now();
    let got = RingPlanner.guide(r, g, TOL);
    let dt = t0.elapsed();
    assert!(got.is_ok(), "the serial guide runs: {got:?}");
    dt
}

fn main() {
    let g = rings_choice();
    let inside = kernel_region(MaterialSide::Inside);
    let outside = kernel_region(MaterialSide::Outside);
    println!("S8 measurement: compiled BYTES_PER_VERTEX = {BYTES_PER_VERTEX}, SCRATCH_BUDGET = {SCRATCH_BUDGET}, disc points = {} (S8_DISC_POINTS)", disc_points());

    // Phase A: the per-item scratch of both fixtures.
    for (name, r) in [("inside", &inside), ("outside", &outside)] {
        let v = vertices(r);
        let estimate = kernel_item_bytes(r);
        progress(&format!("{name}: fixture built, {v} vertices, item estimate {estimate} B; measuring per-item scratch"));
        let peaks = item_peaks(name, r, &g);
        report_items(name, &peaks, v, estimate);
    }

    // Phase B: the wall time and the whole-call peak of the threaded
    // runner, on the production shape (Inside).
    let serial = serial_run(&inside, &g);
    println!("timing inside: serial guide {} ms", serial.as_millis());
    for threads in [1_usize, 2, 4, 8] {
        let (dt, peak) = threaded_run(&inside, &g, threads);
        println!("timing inside: threads {threads}: {} ms, whole-call peak {peak} bytes", dt.as_millis());
    }
    let item = kernel_item_bytes(&inside);
    println!("budget inside: item estimate {item}, threads that fit: {}", SCRATCH_BUDGET / item.max(1) + 1);
}