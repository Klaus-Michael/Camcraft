//! A bore that would cross a feature between the two end faces is refused by
//! name (#6374). The feature is in no end loop and touches no thread facet, so
//! only the facets themselves show it. Bodies that stand on the part do not.

use camcraft_geometry::geometry::{Point3, Triangle};
use camcraft_geometry::thread_plug::{crossing, plug, PlugCause, PlugOptions, PlugThread};

use crate::fixture::{assert_watertight, facets, finds, plug_thread, tube};
use crate::thread_util::{Model, CREST};

fn m8() -> (Model, Vec<Triangle>, PlugThread) {
    let m = tube(8.0, 1.25, 12.0, 8.0);
    let t = plug_thread(&m, &finds(&m)[0], 7, 3.4);
    let f = facets(&m);
    (m, f, t)
}

/// A closed box about `c`, along `u` (a unit vector in XY), `v` square to it
/// and Z; `half` are its half sides. A `void` is wound as a hole in a solid.
fn block(c: Point3, u: [f64; 2], half: [f64; 3], void: bool) -> Vec<Triangle> {
    let at = |i: usize| {
        let s = [(i & 1), (i >> 1) & 1, (i >> 2) & 1].map(|b| if b == 1 { 1.0 } else { -1.0 });
        let (a, b) = (s[0] * half[0], s[1] * half[1]);
        Point3::new(c.x + a * u[0] - b * u[1], c.y + a * u[1] + b * u[0], c.z + s[2] * half[2])
    };
    [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]
        .iter()
        .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
        .map(|[a, b, c]| if void { Triangle::new(at(a), at(c), at(b)) } else { Triangle::new(at(a), at(b), at(c)) })
        .collect()
}

/// The end of a small radial hole that stops at radius `r`, under the middle of a crest.
fn radial_hole(m: &Model, orig: &[Triangle], r: f64) -> Vec<Triangle> {
    let mid = orig
        .iter()
        .zip(&m.tri_face)
        .filter(|(_, f)| **f == CREST)
        .map(|(t, _)| Point3::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0, (t.a.z + t.b.z + t.c.z) / 3.0))
        .min_by(|p, q| (p.z - 6.0).abs().total_cmp(&(q.z - 6.0).abs()))
        .expect("a crest facet");
    let rho = mid.x.hypot(mid.y);
    let u = [mid.x / rho, mid.y / rho];
    let half = (5.0 - r) / 2.0;
    block(Point3::new(u[0] * (r + half), u[1] * (r + half), mid.z), u, [half, 0.03, 0.03], true)
}

#[test]
fn a_hole_that_stops_inside_the_crest_is_refused_by_name() {
    let (m, orig, t) = m8();
    let with = |r: f64| {
        let mut f = orig.clone();
        f.extend(radial_hole(&m, &orig, r));
        assert_watertight(&f);
        plug(&f, std::slice::from_ref(&t), PlugOptions::default())
    };
    // The crest stands at 3.323 and the bore at 3.4: the hole touches neither the thread nor an end.
    let err = with(3.36).expect_err("the bore opens into the hole");
    assert_eq!((err.thread, err.cause.clone()), (Some(7), PlugCause::PostCrossing), "{err}");
    assert!(err.to_string().contains("cross another face"), "{err}");
    let out = with(3.45).expect("the hole stops behind the bore wall");
    assert_watertight(&out.facets);
}

#[test]
fn a_body_that_stands_on_the_end_face_is_contact_and_a_body_in_the_bore_wall_is_not() {
    let (_, orig, t) = m8();
    let with = |b: Vec<Triangle>| {
        let f: Vec<Triangle> = orig.iter().copied().chain(b).collect();
        plug(&f, std::slice::from_ref(&t), PlugOptions::default()).map_err(|e| e.cause)
    };
    let o = |z: f64| Point3::new(0.0, 0.0, z);
    // Its top lies in the bottom end face, and its sides end on the new facets of that face.
    // Round-off puts it a hair inside.
    with(block(o(-2.0 + 1e-9), [1.0, 0.0], [3.6, 3.6, 2.0], false)).expect("contact");
    with(block(o(6.0), [1.0, 0.0], [1.0, 1.0, 9.0], false)).expect("a pin that the bore clears");
    assert_eq!(with(block(o(6.0), [0.6, 0.8], [3.5, 1.0, 9.0], false)), Err(PlugCause::PostCrossing));
}

/// A bar whose edge meets the bore wall exactly on a side that two of its facets share.
#[test]
fn an_edge_through_a_common_side_is_still_a_crossing() {
    let (_, orig, t) = m8();
    let out = plug(&orig, std::slice::from_ref(&t), PlugOptions::default()).expect("plugged");
    let new = &out.facets[out.map.iter().flatten().count()..];
    // A corner of the bore polygon: the line up from it is the side of two wall facets.
    let c = new.iter().flat_map(|f| [f.a, f.b, f.c]).find(|p| (p.x.hypot(p.y) - 3.4).abs() < 1e-9).expect("a corner");
    let u = [c.x / 3.4, c.y / 3.4];
    let bar = block(Point3::new(c.x - 0.1 * u[1], c.y + 0.1 * u[0], 6.0), u, [0.5, 0.1, 0.1], false);
    assert_eq!(crossing(std::slice::from_ref(&t), new, &bar), Some(7));
}

/// A facet so wide that none of its own edges comes near the bore: only the
/// edges of the bore wall go through it.
#[test]
fn a_wide_facet_across_the_whole_bore_is_a_crossing() {
    let (_, orig, t) = m8();
    let out = plug(&orig, std::slice::from_ref(&t), PlugOptions::default()).expect("plugged");
    let new = &out.facets[out.map.iter().flatten().count()..];
    let at = |z: f64| Triangle::new(Point3::new(30.0, 0.0, z), Point3::new(-15.0, 26.0, z), Point3::new(-15.0, -26.0, z));
    assert_eq!(crossing(std::slice::from_ref(&t), new, &[at(6.0)]), Some(7));
    assert_eq!(crossing(std::slice::from_ref(&t), new, &[at(0.0), at(12.0), at(13.0)]), None, "on the end faces it is contact");
}

#[test]
fn the_crossing_names_the_thread_whose_bore_it_is() {
    let (_, orig, t) = m8();
    let out = plug(&orig, std::slice::from_ref(&t), PlugOptions::default()).expect("plugged");
    let new = &out.facets[out.map.iter().flatten().count()..];
    let far = PlugThread { id: 1, axis_origin: Point3::new(30.0, 0.0, 0.0), ..t.clone() };
    let rod = block(Point3::new(3.4, 0.0, 6.0), [1.0, 0.0], [0.2, 0.2, 0.2], false);
    assert_eq!(crossing(&[far.clone(), t.clone()], new, &rod), Some(7));
    assert_eq!(crossing(&[far, t], new, &block(Point3::new(0.0, 0.0, 6.0), [1.0, 0.0], [1.0, 1.0, 1.0], false)), None);
}

/// Each new facet against each kept facet, on a part of half a million facets:
/// the hierarchy keeps it far under a second in release. The bound is wide,
/// for a busy host and a debug build; all pairs would take minutes.
#[test]
fn a_big_model_is_searched_by_the_hierarchy() {
    let (_, orig, t) = m8();
    let out = plug(&orig, std::slice::from_ref(&t), PlugOptions::default()).expect("plugged");
    let new = &out.facets[out.map.iter().flatten().count()..];
    // Small facets all round the bore, between radius 4.5 and 7.5.
    let many: Vec<Triangle> = (0..500_000u32)
        .map(|i| {
            let (a, r, z) = (f64::from(i) * 0.618, 4.5 + 3.0 * f64::from(i % 997) / 997.0, 12.0 * f64::from(i % 991) / 991.0);
            let p = Point3::new(r * a.cos(), r * a.sin(), z.clamp(0.1, 11.9));
            Triangle::new(p, Point3::new(p.x + 0.01, p.y, p.z), Point3::new(p.x, p.y + 0.01, p.z + 0.01))
        })
        .collect();
    let start = std::time::Instant::now();
    assert_eq!(crossing(std::slice::from_ref(&t), new, &many), None);
    let took = start.elapsed();
    eprintln!("crossing: {} new facets, {} others: {took:?}", new.len(), many.len());
    assert!(took.as_secs() < 20, "{took:?}");
}
