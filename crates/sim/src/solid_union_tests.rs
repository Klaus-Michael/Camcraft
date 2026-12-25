//! Unit tests for `solid_union` (#8129).
//! Provenance: our own box and revolve fixtures; no vendor material.

use super::*;
use crate::geometry::{Point3, Triangle};
use crate::solid_rest::{column_crossings, crossings_from_claims, plane_claim};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// Closed box `[-s, s]^2 x [z0, z1]` with outward facets.
fn closed_box(s: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let quad = |q: [Point3; 4]| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
    let mut f = Vec::new();
    f.extend(quad([p(-s, -s, z1), p(s, -s, z1), p(s, s, z1), p(-s, s, z1)]));
    f.extend(quad([p(-s, -s, z0), p(-s, s, z0), p(s, s, z0), p(s, -s, z0)]));
    f.extend(quad([p(-s, -s, z0), p(s, -s, z0), p(s, -s, z1), p(-s, -s, z1)]));
    f.extend(quad([p(s, -s, z0), p(s, s, z0), p(s, s, z1), p(s, -s, z1)]));
    f.extend(quad([p(s, s, z0), p(-s, s, z0), p(-s, s, z1), p(s, s, z1)]));
    f.extend(quad([p(-s, s, z0), p(-s, -s, z0), p(-s, -s, z1), p(-s, s, z1)]));
    f
}

fn flip(f: &[Triangle]) -> Vec<Triangle> {
    f.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect()
}

fn union_at(f: &[Triangle], x: f64, y: f64) -> Crossings {
    let claims: Vec<Claim> = f.iter().filter_map(|t| plane_claim(&t.a, &t.b, &t.c, x, y)).collect();
    union_crossings(&claims, oriented_closed(f))
}

/// Closed revolve of a `(radius, z)` meridian about Z, `segs` sides.
fn revolve(meridian: &[(f64, f64)], segs: usize) -> Vec<Triangle> {
    let v = |j: usize, r: f64, z: f64| {
        let th = std::f64::consts::TAU * j as f64 / segs as f64;
        p(r * th.cos(), r * th.sin(), z)
    };
    let mut f = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..segs {
            let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra <= 1e-12 {
                f.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                f.push(Triangle::new(a1, a2, b2));
            } else {
                f.push(Triangle::new(a1, a2, b2));
                f.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    f
}

#[test]
fn one_body_reads_as_parity_on_faces_edges_and_vertices() {
    let f = closed_box(1.0, 0.0, 10.0);
    for (x, y) in [(0.3, 0.2), (0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, -1.0), (0.5, -1.0), (2.0, 0.0)] {
        for g in [f.clone(), flip(&f)] {
            assert_eq!(union_at(&g, x, y), column_crossings(&g, x, y), "({x}, {y})");
        }
    }
}

#[test]
fn a_body_inside_a_body_is_one_interval() {
    let mut f = closed_box(1.0, 0.0, 10.0);
    f.extend(closed_box(0.5, 2.0, 6.0));
    assert_eq!(column_crossings(&f, 0.2, 0.1), Crossings::Paired(vec![0.0, 2.0, 6.0, 10.0]), "parity's gap");
    assert_eq!(union_at(&f, 0.2, 0.1), Crossings::Paired(vec![0.0, 10.0]));
    assert_eq!(union_at(&flip(&f), 0.2, 0.1), Crossings::Paired(vec![0.0, 10.0]), "law (b): all inward");
    // On the inner body's own edge and corner, too.
    assert_eq!(union_at(&f, 0.5, 0.0), Crossings::Paired(vec![0.0, 10.0]));
    assert_eq!(union_at(&f, 0.5, 0.5), Crossings::Paired(vec![0.0, 10.0]));
}

#[test]
fn coincident_and_flush_stacked_bodies_are_one_interval() {
    let mut f = closed_box(1.0, 0.0, 4.0);
    f.extend(closed_box(1.0, 0.0, 4.0));
    f.extend(closed_box(1.0, 4.0, 6.0));
    for (x, y) in [(0.4, 0.1), (0.0, 0.0), (1.0, 0.0), (1.0, 1.0)] {
        assert_eq!(union_at(&f, x, y), Crossings::Paired(vec![0.0, 6.0]), "({x}, {y})");
    }
}

#[test]
fn an_inward_inner_shell_is_a_cavity() {
    let mut f = closed_box(1.0, 0.0, 10.0);
    f.extend(flip(&closed_box(0.5, 2.0, 6.0)));
    assert_eq!(union_at(&f, 0.2, 0.1), Crossings::Paired(vec![0.0, 2.0, 6.0, 10.0]));
}

#[test]
fn facets_that_disagree_keep_the_parity_reading() {
    // Two disjoint bodies, one turned inward: the count is +1 over one and
    // -1 over the other (law c).
    let mut f = closed_box(1.0, 0.0, 2.0);
    f.extend(flip(&closed_box(1.0, 9.0, 10.0)));
    assert_eq!(union_at(&f, 0.2, 0.1), column_crossings(&f, 0.2, 0.1));
    assert_eq!(union_at(&f, 0.2, 0.1), Crossings::Paired(vec![0.0, 2.0, 9.0, 10.0]));
}

#[test]
fn an_open_shell_stays_unknown() {
    let f: Vec<Triangle> = closed_box(1.0, 0.0, 10.0).into_iter().skip(2).collect(); // no top
    assert!(matches!(union_at(&f, 0.2, 0.1), Crossings::Open { .. }));
    assert_eq!(union_at(&[], 0.0, 0.0), Crossings::Paired(Vec::new()));
}

#[test]
fn revolved_edges_apex_and_v_root_read_as_parity() {
    // #2880's columns: a facet met on its edge or at the apex counts by the
    // angle it covers, and a grazing V-root adds nothing.
    let cone = revolve(&[(0.0, 0.0), (10.0, 0.0), (5.0, 40.0), (0.0, 40.0)], 64);
    for (x, y) in [(5.0, 5.0), (-5.0, -5.0), (7.0, 0.0), (0.0, 0.0)] {
        assert_eq!(union_at(&cone, x, y), column_crossings(&cone, x, y), "cone ({x}, {y})");
    }
    let half = 0.92 * 30.0_f64.to_radians().tan();
    let vbar = revolve(
        &[(0.0, 0.0), (5.0, 0.0), (5.0, 5.0 - half), (4.08, 5.0), (5.0, 5.0 + half), (5.0, 10.0), (0.0, 10.0)],
        64,
    );
    for (x, y) in [(-2.95, -2.95), (4.08, 0.0), (0.0, 0.0)] {
        let (u, c) = (union_at(&vbar, x, y), column_crossings(&vbar, x, y));
        let (Crossings::Paired(u), Crossings::Paired(c)) = (u, c) else { panic!("vbar ({x}, {y}) is closed") };
        assert_eq!(u.len(), c.len(), "vbar ({x}, {y}): {u:?} vs {c:?}");
        for (a, b) in u.iter().zip(&c) {
            assert!((a - b).abs() < 1e-9, "vbar ({x}, {y}): {u:?} vs {c:?}");
        }
    }
}

#[test]
fn the_edges_say_whether_the_facets_agree() {
    let one = closed_box(1.0, 0.0, 10.0);
    assert!(oriented_closed(&one));
    assert!(oriented_closed(&flip(&one)));
    let mut two = one.clone();
    two.extend(closed_box(0.5, 2.0, 6.0));
    assert!(oriented_closed(&two), "overlapping bodies, each closed and outward");
    two.extend(one.clone());
    assert!(oriented_closed(&two), "a coincident copy shares its edges both ways");
    let open: Vec<Triangle> = one.iter().copied().skip(2).collect();
    assert!(!oriented_closed(&open), "no top");
    let mut turned = one.clone();
    turned[0] = Triangle::new(one[0].a, one[0].c, one[0].b);
    assert!(!oriented_closed(&turned), "one facet against its neighbours");
    assert!(!oriented_closed(&[]));
    assert!(!oriented_closed(&[Triangle::new(p(f64::NAN, 0., 0.), p(1., 0., 0.), p(0., 1., 0.))]));
}

#[test]
fn a_mesh_whose_facets_disagree_keeps_the_parity_reading() {
    // A body inside a body, where the inner one has a facet turned against
    // its neighbours: the edges disagree, so the column keeps parity even
    // though its own count would read one interval.
    let mut f = closed_box(1.0, 0.0, 10.0);
    let mut inner = closed_box(0.5, 2.0, 6.0);
    inner[4] = Triangle::new(inner[4].a, inner[4].c, inner[4].b);
    f.extend(inner);
    assert_eq!(union_at(&f, 0.2, 0.1), column_crossings(&f, 0.2, 0.1));
}

/// A wedge whose apex edge is the column: its lower face meets the column
/// in three facets and its upper face in four, each face over the same
/// half plane. The ray grazes the wedge; weighted by the angle each facet
/// covers, the two faces add nothing.
fn wedge(x: f64, y: f64, z: f64) -> Vec<Triangle> {
    let (ya, yb) = (y - 0.4, y + 0.4);
    let a = |y: f64| p(x, y, z);
    let l = |y: f64| p(x - 1.0, y, z - 1.0);
    let u = |y: f64| p(x - 1.0, y, z + 1.0);
    let raw = [
        [a(y), a(ya), l(ya)], [a(y), l(ya), l(yb)], [a(y), l(yb), a(yb)],
        [a(y), a(yb), u(yb)], [a(y), u(yb), u(y)], [a(y), u(y), u(ya)], [a(y), u(ya), a(ya)],
        [l(ya), l(yb), u(yb)], [l(ya), u(yb), u(y)], [l(ya), u(y), u(ya)],
        [a(ya), l(ya), u(ya)], [a(yb), l(yb), u(yb)],
    ];
    let mid = p(x - 2.0 / 3.0, y, z);
    raw.iter()
        .map(|&[a, b, c]| {
            let n = (b - a).cross(c - a);
            let g = p((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0, (a.z + b.z + c.z) / 3.0);
            if n.dot(g - mid) >= 0.0 { Triangle::new(a, b, c) } else { Triangle::new(a, c, b) }
        })
        .collect()
}

#[test]
fn a_grazing_wedge_inside_overlapping_bodies_adds_nothing() {
    let w = wedge(0.2, 0.1, 4.0);
    assert!(oriented_closed(&w), "the wedge is closed and outward");
    let mut f = closed_box(1.0, 0.0, 10.0);
    f.extend(closed_box(0.5, 2.0, 6.0));
    f.extend(w);
    assert!(oriented_closed(&f));
    assert_eq!(union_at(&f, 0.2, 0.1), Crossings::Paired(vec![0.0, 10.0]));
}

#[test]
fn a_count_that_does_not_return_to_zero_keeps_the_parity_reading() {
    // On an oriented mesh a column can still miss a claim (the scan keeps
    // some wall-sliver facets out of its bins). A count left at -1 or at
    // -0.5 is no union: the column reads as parity, an honest `Open`.
    let up = Point3::new(0.0, 0.0, 1.0);
    let interior = Claim { z: 1.0, n: up, sector: [f32::NAN, f32::NAN] };
    let half = Claim { z: 2.0, n: up, sector: [0.0, std::f32::consts::PI] };
    for claims in [vec![interior], vec![half]] {
        let parity = crossings_from_claims(&claims);
        assert!(matches!(parity, Crossings::Open { .. }), "{parity:?}");
        assert_eq!(union_crossings(&claims, true), parity);
    }
    // Count -1.5 over two levels: parity pairs them, and that is the reading.
    let both = [interior, half];
    assert_eq!(union_crossings(&both, true), Crossings::Paired(vec![1.0, 2.0]));
}

/// The stated limit of law (c), in the unsafe direction: a fully enclosed
/// void whose own shell is wound outward is, by its facets, a body inside
/// a body. Its shell is closed on its own, so the edge check passes, and
/// the column reads solid where parity read the void 2..6. This pins the
/// reading so that a change to it is seen; see the decision file of #8129.
#[test]
fn an_enclosed_void_wound_outward_reads_as_solid() {
    let mut f = closed_box(1.0, 0.0, 10.0);
    f.extend(closed_box(0.5, 2.0, 6.0)); // meant as a void, wound as a body
    assert!(oriented_closed(&f));
    assert_eq!(column_crossings(&f, 0.2, 0.1), Crossings::Paired(vec![0.0, 2.0, 6.0, 10.0]));
    assert_eq!(union_at(&f, 0.2, 0.1), Crossings::Paired(vec![0.0, 10.0]));
}

#[test]
fn degenerate_claims_are_total() {
    let junk = vec![
        Triangle::new(p(f64::NAN, 0., 0.), p(1., 0., 0.), p(0., 1., 0.)),
        Triangle::new(p(0., 0., 0.), p(0., 0., 0.), p(0., 0., 0.)),
    ];
    let _ = union_at(&junk, 0.0, 0.0);
    let _ = union_at(&junk, f64::NAN, 0.0);
}
