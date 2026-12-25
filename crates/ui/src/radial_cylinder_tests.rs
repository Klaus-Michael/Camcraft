//! The cylinder's geometry (#8007; the basis pins are from #3490): every
//! point stands at the radius, on any axis, and the shape is built once.
//! Provenance: our own tests; elementary geometry.

use super::*;

/// The three world axes and one oblique line, through a point off the origin.
fn cylinders() -> Vec<Cylinder> {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], unit([1.0, 2.0, 3.0]), unit([-0.3, 0.1, -2.0])]
        .into_iter()
        .map(|dir| Cylinder { rgb: [0.4, 0.7, 0.95], radius: 4.0, on_axis: [12.0, -7.0, 5.5], dir, span: (-3.0, 9.0) })
        .collect()
}

/// (station, radius) of `p` about the cylinder's axis.
fn read(c: &Cylinder, p: [f64; 3]) -> (f64, f64) {
    let w: [f64; 3] = std::array::from_fn(|k| p[k] - c.on_axis[k]);
    let s = w[0] * c.dir[0] + w[1] * c.dir[1] + w[2] * c.dir[2];
    let off: [f64; 3] = std::array::from_fn(|k| w[k] - c.dir[k] * s);
    (s, (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt())
}

#[test]
fn the_basis_is_orthonormal_on_every_axis() {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    for c in cylinders() {
        let (u, v) = ring_basis(c.dir);
        for (what, got, want) in [("u", dot(u, u), 1.0), ("v", dot(v, v), 1.0), ("u.d", dot(u, c.dir), 0.0), ("v.d", dot(v, c.dir), 0.0), ("u.v", dot(u, v), 0.0)] {
            assert!((got - want).abs() < 1e-9, "{:?}: {what} reads {got}", c.dir);
        }
    }
}

#[test]
fn every_point_of_the_lines_and_of_the_fill_stands_at_the_radius_between_the_ends() {
    for c in cylinders() {
        let d = build(&[c]);
        assert_eq!(d.lines.len(), 2 * (2 * SEGMENTS + RULES), "two circles and the lines along the length");
        assert_eq!(d.fill.len(), 12 * SEGMENTS, "one quad a chord, both windings");
        assert_eq!(d.classes.len(), d.fill.len(), "each fill vertex carries its colour");
        let line_points = d.lines.iter().map(|l| [l[0], l[1], l[2]]);
        let mut seen = [0usize; 2];
        for p in line_points.chain(d.fill.iter().copied()) {
            let (s, r) = read(&c, p.map(f64::from));
            assert!((r - c.radius).abs() < 1e-5, "{:?}: {p:?} stands at {r}", c.dir);
            let end = usize::from((s - c.span.1).abs() < 1e-5);
            assert!(end == 1 || (s - c.span.0).abs() < 1e-5, "{:?}: {p:?} stands at station {s}, no end", c.dir);
            seen[end] += 1;
        }
        assert_eq!(seen[0], seen[1], "the two ends carry the same points");
        // The circle is round, not collapsed onto a line (#3490).
        let ring = c.circle(0.0);
        for i in 0..SEGMENTS {
            let (a, b) = (ring[i], ring[(i + 1) % SEGMENTS]);
            let chord = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            let want = 2.0 * c.radius * (std::f64::consts::PI / SEGMENTS as f64).sin();
            assert!((chord - want).abs() < 1e-9, "{:?}: chord {i} is {chord}, not {want}", c.dir);
        }
    }
}

/// The region pass culls back faces: the far wall, and any wall seen from
/// inside, draw only through the second winding.
#[test]
fn each_wall_facet_is_there_in_both_windings() {
    let d = build(&cylinders()[..1]);
    let tris = d.fill.as_chunks::<3>().0;
    for t in tris {
        let turned = [t[2], t[1], t[0]];
        let same = |o: &[[f32; 3]; 3]| (0..3).any(|k| (0..3).all(|i| o[i] == turned[(i + k) % 3]));
        assert!(tris.iter().any(same), "the facet {t:?} has no back");
    }
}

/// The class unpacks as `fs_region` does it, to the nearest 1/63, and is
/// never the cut region's 0.
#[test]
fn the_fill_class_carries_the_colour() {
    for rgb in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], crate::interact::CLEARANCE_RGB, crate::interact::RETRACT_RGB, [0.0, 1.0, 0.0]] {
        let class = fill_class(rgb);
        assert!(class >= 1.0, "{rgb:?}: class {class} would paint the cut region's orange");
        let packed = (class - 0.5) as u32;
        let back = [packed >> 12 & 63, packed >> 6 & 63, packed & 63].map(|c| c as f32 / 63.0);
        for (a, b) in rgb.into_iter().zip(back) {
            assert!((a - b).abs() <= 0.5 / 63.0 + 1e-6, "{rgb:?} came back as {back:?}");
        }
    }
}

#[test]
fn the_shape_is_built_when_a_cylinder_changes_and_not_on_a_still_frame() {
    let mut all = cylinders();
    let first = drawn(all.clone());
    let n = builds();
    assert!(Arc::ptr_eq(&first.fill, &drawn(all.clone()).fill), "the same cylinders read the same list");
    assert_eq!(builds(), n, "a still frame builds nothing");
    all[0].radius += 0.5;
    let wider = drawn(all.clone());
    assert_eq!(builds(), n + 1, "a changed radius builds once");
    assert_ne!(first.fill, wider.fill);
    all[0].rgb = [0.1, 0.2, 0.3];
    drawn(all);
    assert_eq!(builds(), n + 2, "a changed colour builds once");
}
