//! #6594: the measured gap of an arc edge whose vertex stands along the
//! circle. Beside `step_edge_gap.rs`, which holds the same for a line edge.
//! Provenance: our own fixture (`testdata/models/filleted_block.step`).
//!
//! Gate map: covers camcraft_kernel::step_edge_measure and
//! camcraft_kernel::step_edge_gap (the measured gap).

use camcraft_kernel::brep_view::{EdgeKind, edges_of};
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::import_step;
use camcraft_kernel::step_edge_gap::measured_edge_gaps;

/// #6594: the face table starts an arc at the angle of its first vertex. A
/// vertex that stands along the circle, off the end of the edge's own arc,
/// moves the start of the arc that a ride follows.
#[test]
fn a_vertex_along_its_arc_is_part_of_the_measured_gap() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/filleted_block.step");
    let bytes = std::fs::read(path).expect("the block");
    let stop = solidcore::kernel::CancelToken::new();
    let i = import_step(&mut SolidcoreKernel::default(), &bytes, &stop).expect("the block reads");
    let mut r = i.solids[0].record.clone();
    for v in &mut r.vertices {
        v.tolerance = 0.01;
    }
    for e in &mut r.edges {
        e.tolerance = 0.01;
    }
    let before = measured_edge_gaps(&r, &stop);
    let arc = edges_of(&r).into_iter().zip(&before).position(|(k, g)| matches!(k, EdgeKind::Circle { sweep, .. } if sweep < 6.0) && g.is_some_and(|g| g < 1e-3));
    let n = arc.expect("an arc edge with a small gap");
    let EdgeKind::Circle { center, axis, radius, .. } = edges_of(&r)[n] else { panic!("an arc") };
    for end in [0, 1] {
        let v = usize::try_from(r.edges[n].vertices[end]).expect("an index");
        let mut m = r.clone();
        let p = m.vertices[v].point;
        let q = [p[0] - center[0], p[1] - center[1], p[2] - center[2]];
        // 0.003 mm along the circle: the axis is a unit vector across it.
        let along = [axis[1] * q[2] - axis[2] * q[1], axis[2] * q[0] - axis[0] * q[2], axis[0] * q[1] - axis[1] * q[0]];
        for (c, a) in m.vertices[v].point.iter_mut().zip(along) {
            *c += 0.003 * a / radius;
        }
        let gap = measured_edge_gaps(&m, &stop)[n].expect("measured");
        let was = before[n].expect("measured");
        assert!(gap >= 0.002_99 && gap <= was + 0.003_1, "end {end}: {gap} mm, before {was} mm");
    }
}

/// #6594: a record can name an edge a circle and give the spline that its
/// trims run on. The kernel takes the name only when it proves the spline on
/// that circle, so a spline 0.003 mm off leaves the edge without a gap, and no
/// ride is proved on it.
#[test]
fn a_circle_whose_spline_stands_off_it_is_not_measured() {
    use solidcore_record::brep::Curve;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/filleted_block.step");
    let bytes = std::fs::read(path).expect("the block");
    let stop = solidcore::kernel::CancelToken::new();
    let i = import_step(&mut SolidcoreKernel::default(), &bytes, &stop).expect("the block reads");
    // The kernel's own record of the body names each circle with its spline.
    let mut k = solidcore::Kernel::default();
    let (mut body, _) = solidcore_convert::brep::to_kernel(&mut k, &i.solids[0].record, true).expect("a body");
    let (mut record, _) = solidcore_convert::brep::to_record(&mut k, &mut body).expect("a record");
    for v in &mut record.vertices {
        v.tolerance = 0.01;
    }
    for e in &mut record.edges {
        e.tolerance = 0.01;
    }
    let before = measured_edge_gaps(&record, &stop);
    let n = (0..record.edges.len())
        .find(|n| matches!((&record.edges[*n].curve, &record.edges[*n].nurbs), (Curve::Circle { .. }, Some(Curve::RationalSpline { .. }))) && before[*n].is_some())
        .expect("a measured circle with its spline");
    let Curve::Circle { frame, radius } = record.edges[n].curve.clone() else { panic!("a circle") };
    for off in [0.003, -0.003] {
        let mut m = record.clone();
        let Some(Curve::RationalSpline { homogeneous, .. }) = &mut m.edges[n].nurbs else { panic!("a spline") };
        for row in homogeneous {
            // Homogeneous: the centre counts times the weight.
            let w = row[3];
            for (c, o) in row.iter_mut().zip(frame.origin) {
                *c = o * w + (*c - o * w) * (1.0 + off / radius);
            }
        }
        assert!(matches!(edges_of(&m)[n], EdgeKind::Circle { .. }), "{off}: the face table still names a circle");
        assert_eq!(measured_edge_gaps(&m, &stop)[n], None, "{off} mm off");
        // The spline itself is a good body: the other edges are measured.
        assert!(measured_edge_gaps(&m, &stop).iter().any(Option::is_some), "{off}: the record reads");
    }
}
