//! #5263: a turning program's cut walk evaluates only the cells near
//! its swept skin. Each rotary sub-chord sweeps the shanked ball, whose
//! shank spans the field, and a brick the skin runs through was walked
//! cell by cell whole; its 4- and 2-cell blocks are now judged first by
//! the brick test's own bound (`field_brick`), so the cells a sweep can
//! never claim are not evaluated. The cut is bit for bit the same
//! (`field_brick_tests`, the equivalence pin); this suite pins the cost.
//!
//! Gate map (#5263): covers sim::stock_sim::field_brick (the block
//! walk), field_rotary (simulate_rotary's posed sweeps).
//! Provenance: our own fixture - the rotary parity suite's laid bar and
//! ring groove (`stock_engines::stock_rotary`).

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::stock::{stock_mesh, StockShape};
use camcraft_sim::stock_sim::{Backend, SimOp, Stock, FIELD_BAND};
use camcraft_sim::verify::RotaryAxis;

/// Cells evaluated per sweep: between the whole-brick walk's 17,845
/// and the block walk's 9,798 on this fixture.
const PER_SWEEP_BOUND: f64 = 12_000.0;

/// The laid bar (radius 10, x in 0..30) cut by a ball riding a
/// half-ring groove, the pose radial at every station.
fn groove() -> Stock {
    let standing = stock_mesh(&StockShape::Cylinder { diameter: 20.0, height: 30.0 }).expect("the bar meshes");
    let s = |q: Point3| Point3::new(q.z, q.x, q.y);
    let laid: Vec<Triangle> = standing.iter().map(|t| Triangle::new(s(t.a), s(t.b), s(t.c))).collect();
    let mut stock = Stock::from_facets(Backend::Field { band: FIELD_BAND }, &laid, 0.5).expect("the laid bar");
    let at = |deg: f64| {
        let (sn, c) = f64::to_radians(deg).sin_cos();
        (Point3::new(15.0, 5.0 * sn, 5.0 * c), [0.0, sn, c])
    };
    let moves: Vec<Move> = (0..10)
        .map(|k| {
            let ((a, _), (b, pose)) = (at(-75.0 + 15.0 * f64::from(k)), at(-60.0 + 15.0 * f64::from(k)));
            Move { rotary: None, kind: MoveKind::Feed, from: a, to: b, feed: Some(300.0), arc: None, axis: Some(pose) }
        })
        .collect();
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let op = [SimOp { moves: &moves, radius: 3.0, ball: true, cone: None, corner: None }];
    stock.simulate_rotary(&op, &ax, 1e-3).expect("the groove cuts");
    stock
}

#[test]
fn a_turning_groove_evaluates_only_cells_near_its_skin() {
    let stock = groove();
    let st = stock.field().expect("a field stock").cut_stats();
    let per = st.cells_evaluated as f64 / st.sweeps.max(1) as f64;
    println!("groove: {st:?}, {per:.0} cells evaluated per sweep");
    assert!(st.sweeps > 100, "the groove is chorded: {st:?}");
    // Measured on this fixture (#5263): 17,845 cells per sweep when a
    // mixed brick was walked whole, 9,798 with the block walk.
    assert!(per <= PER_SWEEP_BOUND, "{per:.0} cells evaluated per sweep, bound {PER_SWEEP_BOUND}: {st:?}");
}
