//! #6594: the questions to the kernel's proof and the ends of two arcs.
//! Provenance: our own pins; the answers are made up or worked by hand.

use std::cell::Cell;

use super::{EdgeKind, FINE_MM, HALVINGS, Kernel, edge_kind, own_part, past_ends, tightest};

/// A proof of a gap of `truth` mm: it holds at each distance over `truth`,
/// and its bound is the distance asked for (the loosest that it may give).
fn proof(truth: f64) -> impl Fn(f64) -> Option<f64> {
    move |within| (within >= truth).then_some(within)
}

#[test]
fn the_bound_comes_close_to_the_gap_and_never_under_it() {
    for truth in [0.0, 1e-6, 0.000_4, 0.003, 0.004_5, 0.0099, 0.01] {
        let asked = Cell::new(0);
        let got = tightest(
            |d| {
                asked.set(asked.get() + 1);
                proof(truth)(d)
            },
            0.01,
            || false,
        );
        let got = got.expect("proved at 0.01 mm");
        assert!(got >= truth && got <= truth + 2.0 * FINE_MM, "gap {truth}: {got}");
        assert!(asked.get() <= 2 + HALVINGS, "gap {truth}: {} questions", asked.get());
    }
}

#[test]
fn a_refused_shorter_distance_keeps_the_first_bound() {
    // Only the first question is answered: its bound stands as it is.
    assert_eq!(tightest(|d| (d >= 0.01).then_some(0.008_9), 0.01, || false), Some(0.008_9));
    // A looser later answer does not replace it.
    assert_eq!(tightest(|d| Some(if d >= 0.01 { 0.002 } else { 0.005 }), 0.01, || false), Some(0.002));
    // Not proved at the tolerance: not measured, whatever a later answer is.
    assert_eq!(tightest(|d| (d < 0.01).then_some(d), 0.01, || false), None);
    // A stop leaves a proved bound.
    assert_eq!(tightest(proof(0.004), 0.01, || true), Some(0.01));
}

#[test]
fn an_arc_past_the_ends_of_its_curve_is_seen() {
    let pi = std::f64::consts::PI;
    let tau = 2.0 * pi;
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} is not {b}");
    near(past_ends([0.5, 1.0, 1.5], 0.5, 1.0), 0.0);
    // Across the cut of the angle.
    near(past_ends([pi - 0.1, pi, 0.1 - pi], -pi - 0.1, 0.2), 0.0);
    near(past_ends([0.5, 1.0, 1.5], 0.499, 1.0), 0.001);
    near(past_ends([0.5, 1.0, 1.5], 0.5, 1.002), 0.002);
    // A whole turn from another start angle is the same circle.
    near(past_ends([0.0, pi, 0.0], 2.0, tau), 0.0);
    near(past_ends([0.0, pi, tau - 0.01], 2.0, tau), 0.01);
    // Ends that agree, but a hair of an arc beside nearly a whole turn.
    assert!(past_ends([0.0, pi, -0.001], 0.0, 0.001) > 6.0);
    assert!(past_ends([0.0, 0.0005, 0.001], 0.0, tau - 0.001) > 6.0);
}

/// The kernel's bound skips a use without a trim, and is 0 when no use has
/// one: that says nothing of the gap, so the edge is not measured.
#[test]
fn a_use_without_a_trim_is_not_measured_and_not_counted_as_zero() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/box.step");
    let bytes = std::fs::read(path).expect("the box");
    let stop = solidcore::kernel::CancelToken::new();
    let read = crate::solidcore_step::import_step(&mut crate::solidcore_impl::SolidcoreKernel::default(), &bytes, &stop).expect("the box reads");
    let record = &read.solids[0].record;
    let mut k = Kernel::default();
    let (mut b, order) = solidcore_convert::brep::to_kernel(&mut k, record, true).expect("a body");
    let (e, id) = (&record.edges[0], order.edges[0]);
    let view = edge_kind(record, e);
    assert!(matches!(view, EdgeKind::Line { .. }));
    let held: Vec<_> = b.edge(id).expect("edge").edgeuses.iter().copied().filter(|u| b.edgeuse(*u).expect("use").uv_trim_curve.is_some()).collect();
    assert_eq!(held.len(), 2, "one trim for each of the two faces");
    assert!(own_part(&k, &b, id, record, e, &view).is_some());
    // One face of two without a trim, then none with one.
    for u in held {
        b.edgeuse_mut(u).expect("use").uv_trim_curve = None;
        assert_eq!(own_part(&k, &b, id, record, e, &view), None);
    }
}
