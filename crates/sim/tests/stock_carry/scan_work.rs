//! #7147: the carried-stock boundary scans are paid from one shared work
//! budget. A scan that spends it stops at once and says so; it is never
//! read as "clear". Every scan here runs on a thread with its own timeout,
//! so a scan that does not stop fails the test instead of hanging the gate.
//! Provenance: our own geometry (the #1580 L-shaped model stock and its
//! notch fixture) and our own budgets.
//! Gate map (#7147): covers sim::stock_sim (carried_scan_work,
//! carried_boundary_scan: boundary_box_penetration_within,
//! boundary_mesh_penetration_within).

use std::sync::mpsc;
use std::time::Duration;

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::fixture::FixtureBox;
use camcraft_sim::fixture_mesh::FixtureMesh;
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::stock_sim::{
    Body, Dexel, SCAN_WORK_BUDGET, ScanWork, SimOp, boundary_box_penetration_within, boundary_mesh_penetration_within,
    simulate,
};

/// Longer than any scan here takes in a debug build, far shorter than a hang.
const SCAN_TIMEOUT: Duration = Duration::from_secs(60);

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn boxes(list: &[(Point3, Point3)]) -> Vec<Triangle> {
    list.iter().flat_map(|&(a, b)| cube(a, b).facets.iter().copied().collect::<Vec<_>>()).collect()
}

/// The L-shaped model stock of #1580 and a fixture in its notch that
/// clears it: the scan must prove the notch clear.
fn notch() -> (Body, FixtureMesh, FixtureBox) {
    let l = boxes(&[(p(0.0, 0.0, 0.0), p(2.4, 5.0, 10.0)), (p(2.4, 0.0, 0.0), p(5.0, 2.4, 10.0))]);
    let body = Body::on_mesh(Dexel::block(0.0, 0.0, 5.0, 5.0, 10.0, 1.0).expect("grid"), &l);
    let (lo, hi) = (p(2.45, 2.45, 2.0), p(4.8, 4.8, 8.0));
    let mesh = FixtureMesh::build(&boxes(&[(lo, hi)])).expect("closed mesh");
    (body, mesh, FixtureBox { min: lo, max: hi })
}

#[derive(Clone, Copy)]
enum Path {
    Box,
    Mesh,
}

/// One scan of the notch on its own thread, paid from a budget of `total`:
/// its answer and the work it left. Panics past [`SCAN_TIMEOUT`].
fn scan(path: Path, total: u64) -> (Option<f64>, ScanWork) {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let (body, mesh, b) = notch();
        let mut work = ScanWork::new(total);
        let mut visits = u64::MAX;
        let found = match path {
            Path::Box => boundary_box_penetration_within(&body, &b, None, &mut work),
            Path::Mesh => boundary_mesh_penetration_within(&body, &b, &mesh, 0.01, &mut visits, None, &mut work),
        };
        let _ = tx.send((found, work));
    });
    rx.recv_timeout(SCAN_TIMEOUT).expect("the boundary scan ends within its timeout")
}

#[test]
fn a_finished_scan_is_a_verdict_and_reports_its_work() {
    for path in [Path::Box, Path::Mesh] {
        let (found, work) = scan(path, SCAN_WORK_BUDGET);
        assert_eq!(found, None, "the notch fixture clears the L");
        assert!(!work.spent(), "the full budget finishes this scan");
        assert!(work.regions() >= 1 && work.used() > 0 && work.used() <= work.total(), "{work:?}");
    }
}

#[test]
fn a_scan_short_of_work_stops_and_is_spent_never_clear() {
    for path in [Path::Box, Path::Mesh] {
        let (_, full) = scan(path, SCAN_WORK_BUDGET);
        let half = full.used() / 2;
        let (_, short) = scan(path, half);
        assert!(short.spent(), "half the work cannot finish the scan: {short:?}");
        assert!(short.used() <= half, "a spent scan never pays past its budget: {short:?}");
        assert!(short.regions() <= full.regions(), "it stops, it does not go on: {short:?} vs {full:?}");
        let (_, none) = scan(path, 0);
        assert!(none.spent() && none.used() == 0, "no work is spent at once: {none:?}");
    }
}

#[test]
fn the_work_is_shared_by_every_scan_it_pays_for() {
    let (_, one) = scan(Path::Mesh, SCAN_WORK_BUDGET);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let (body, mesh, b) = notch();
        let mut work = ScanWork::new(SCAN_WORK_BUDGET);
        let mut visits = u64::MAX;
        for _ in 0..3 {
            let _ = boundary_mesh_penetration_within(&body, &b, &mesh, 0.01, &mut visits, None, &mut work);
        }
        let _ = tx.send(work);
    });
    let three = rx.recv_timeout(SCAN_TIMEOUT).expect("three scans end within the timeout");
    assert_eq!(three.used(), one.used() * 3, "one budget pays for all three");
    assert_eq!(three.regions(), one.regions() * 3);
}

/// A right-triangle prism: the hypotenuse is a diagonal face, so an
/// axis-aligned split cannot peel the fixture off it in one cut.
fn wedge() -> Vec<Triangle> {
    let s = 2.0;
    let top = 10.0;
    let (a, b, c) = (p(0.0, 0.0, 0.0), p(s, 0.0, 0.0), p(0.0, s, 0.0));
    let (d, e, f) = (p(0.0, 0.0, top), p(s, 0.0, top), p(0.0, s, top));
    vec![
        Triangle::new(a, c, b),
        Triangle::new(d, e, f),
        Triangle::new(a, b, e),
        Triangle::new(a, e, d),
        Triangle::new(a, d, f),
        Triangle::new(a, f, c),
        Triangle::new(b, c, f),
        Triangle::new(b, f, e),
    ]
}

/// A jaw that crosses the diagonal, so the scan has to split to measure it.
fn close_jaw() -> (FixtureMesh, FixtureBox) {
    let (lo, hi) = (p(0.70, 0.70, 2.0), p(1.60, 1.60, 8.0));
    let mesh = FixtureMesh::build(&boxes(&[(lo, hi)])).expect("jaw");
    (mesh, FixtureBox { min: lo, max: hi })
}

fn far_feeds(n: usize) -> Vec<Move> {
    (0..n)
        .map(|i| {
            let y = 40.0 + f64::from(i as u32) * 0.25;
            Move::new(MoveKind::Feed, Point3::new(0.0, y, 1.0), Point3::new(0.2, y, 1.0), Some(200.0))
        })
        .collect()
}

fn jaw_body(feeds: usize) -> Body {
    let mut body = Body::on_mesh(Dexel::block(0.0, 0.0, 2.0, 2.0, 10.0, 0.5).expect("grid"), &wedge());
    let moves = far_feeds(feeds);
    simulate(&mut body.dex, &[SimOp { moves: &moves, radius: 0.15, ball: false, cone: None, corner: None }])
        .expect("far cuts");
    body
}

fn scan_jaw(body: &Body, mesh: &FixtureMesh, b: &FixtureBox, total: u64) -> (Option<f64>, ScanWork) {
    let (tx, rx) = mpsc::channel();
    let mesh = mesh.clone();
    let b = *b;
    let body = body.clone();
    std::thread::spawn(move || {
        let mut work = ScanWork::new(total);
        let mut visits = u64::MAX;
        let found = boundary_mesh_penetration_within(&body, &b, &mesh, 0.01, &mut visits, None, &mut work);
        let _ = tx.send((found, work));
    });
    rx.recv_timeout(SCAN_TIMEOUT).expect("the jaw scan ends within its timeout")
}

/// #7307. The jaw crosses the wedge, so the hold scan splits. The feeds
/// sit far up +Y and never meet the jaw. Three full reads of those feeds
/// cannot pay every region when each region reads every feed: that budget
/// stops spent (`regions: 4`, nothing left). A full budget reports the
/// 6 mm hit in 6 regions and 552 units (6 × 80 cuts plus the mesh).
#[test]
fn a_diagonal_jaw_is_judged_without_reading_every_far_cut() {
    const FEEDS: usize = 80;
    const BUDGET: u64 = 3 * 80;
    let body = jaw_body(FEEDS);
    let (mesh, b) = close_jaw();
    let (found, work) = scan_jaw(&body, &mesh, &b, BUDGET);
    assert!(!work.spent(), "three full reads judge the jaw: {work:?}");
    assert_eq!(found, Some(6.0), "the jaw stands 6 mm into the wedge");
    assert!(work.regions() > 1, "the diagonal still splits: {work:?}");
    assert!(
        work.used() < u64::try_from(FEEDS).unwrap() * work.regions(),
        "a region does not read the far feeds: {work:?}"
    );
}

/// #7307. A region that no cut reaches still costs work. A stock with
/// cuts, all far from the fixture, must spend an empty budget at once:
/// a free region would let the scan split without end and say "clear".
#[test]
fn a_region_that_meets_no_cut_still_costs_work() {
    let body = jaw_body(80);
    let (mesh, b) = close_jaw();
    let (_, none) = scan_jaw(&body, &mesh, &b, 0);
    assert!(none.spent() && none.used() == 0, "mesh path: {none:?}");
    let mut work = ScanWork::new(0);
    let _ = boundary_box_penetration_within(&body, &b, None, &mut work);
    assert!(work.spent() && work.used() == 0, "box path: {work:?}");
    let mut work = ScanWork::new(SCAN_WORK_BUDGET);
    let _ = boundary_box_penetration_within(&body, &b, None, &mut work);
    assert!(!work.spent() && work.used() >= work.regions(), "each region pays one or more: {work:?}");
}
