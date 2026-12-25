//! #8583: the ring ramp onto a vertical wall starts at the level that the
//! ring above already cut, and its points post as fitted helical arcs.
//! Gate map: covers camcraft_motion::finishing3d (rings_ramp_along).
//! Provenance: synthetic solids with the dimensions of the issue.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::finishing3d::{Finish3DParams, GapLink, center_cut_guard_shaped, parallel, waterline};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::plunge_law::Solid;
use camcraft_motion::stock_sim::dist_seg_tri;

use crate::ramp_outer_wall_entry::{prism, ramp_params, revolved_solid};

/// The issue's tool and tolerance on a part `top` high.
fn params(top: f64, angle: f64) -> Finish3DParams {
    let mut p = ramp_params(top, 0.0);
    p.tool_diameter = 4.0;
    p.tolerance = 0.02;
    p.ramp_angle = angle;
    p
}

/// The waterline as a non-centre-cutting tool posts it.
fn ramped(facets: &[Triangle], p: &Finish3DParams) -> Toolpath {
    let solid = Solid { top: f64::INFINITY, footprint: None };
    center_cut_guard_shaped("3D Finish", true, &solid, true, p, |q| waterline(facets, q))
        .expect("the waterline generates")
}

fn xy_len(m: &Move) -> f64 {
    m.segments3(1e-4).iter().map(|(a, b)| (b.x - a.x).hypot(b.y - a.y)).sum()
}

/// No ring ramp move goes down steeper than the ramp angle. A ramp runs at the
/// plunge feed, and a raster move does not. The one diagonal
/// after a plunge that does not end on a cut is the entry along the contact
/// normal at a top edge (M8.2 B), which has its own angle.
fn assert_slopes(path: &Toolpath, angle: f64) {
    let slope = angle.to_radians().tan();
    let down = |m: &Move| m.kind == MoveKind::Feed && m.feed == Some(300.0) && m.to.z < m.from.z;
    for (i, m) in path.moves.iter().enumerate().filter(|(_, m)| down(m)) {
        if i > 0 && path.moves[i - 1].kind == MoveKind::Plunge && to_cut(path, i, m.from) > 5e-3 {
            continue;
        }
        let (drop, len) = (m.from.z - m.to.z, xy_len(m));
        assert!(
            drop <= slope * len * 1.001 + 2e-5,
            "a drop of {drop} over {len} is steeper than {angle} degrees: {m:?}"
        );
    }
}

/// Distance in XY from `q` to the level moves cut at `q.z` before `before`.
fn to_cut(path: &Toolpath, before: usize, q: Point3) -> f64 {
    path.moves[..before]
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && (m.from.z - q.z).abs() < 1e-9 && (m.to.z - q.z).abs() < 1e-9)
        .flat_map(|m| m.segments3(1e-5))
        .map(|(a, b)| {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let dd = dx * dx + dy * dy;
            let t = if dd > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
            (a.x + dx * t - q.x).hypot(a.y + dy * t - q.y)
        })
        .fold(f64::INFINITY, f64::min)
}

/// Each axial entry at a height on a vertical wall (`wall`) stands on a cut
/// that an earlier level made at its depth. Returns how many there are.
fn assert_entries_on_cut(path: &Toolpath, wall: impl Fn(Point3) -> bool) -> usize {
    let mut n = 0;
    for (i, m) in path.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Plunge && wall(m.to)) {
        let d = to_cut(path, i, m.to);
        assert!(d < 5e-3, "the entry at {:?} stands {d} mm from the cut above it", m.to);
        n += 1;
    }
    n
}

/// Exact swept-ball clearance of every move against every facet. A facet
/// whose box is more than the ball radius from the chord's box is clear.
fn assert_no_gouge(path: &Toolpath, facets: &[Triangle], r: f64, tol: f64) {
    let span = |pts: &[Point3], f: fn(&Point3) -> f64| {
        pts.iter().map(f).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let axes: [fn(&Point3) -> f64; 3] = [|q| q.x, |q| q.y, |q| q.z];
    let boxes: Vec<[(f64, f64); 3]> = facets.iter().map(|f| axes.map(|g| span(&[f.a, f.b, f.c], g))).collect();
    let limit = r - tol - 1e-4;
    for m in &path.moves {
        for (a, b) in m.segments3(0.01) {
            let (a, b) = (Point3::new(a.x, a.y, a.z + r), Point3::new(b.x, b.y, b.z + r));
            let own = axes.map(|g| span(&[a, b], g));
            for (f, fb) in facets.iter().zip(&boxes) {
                if (0..3).any(|k| fb[k].0 > own[k].1 + r || fb[k].1 < own[k].0 - r) {
                    continue;
                }
                let d = dist_seg_tri(a, b, f);
                assert!(d >= limit, "{:?} {a:?} -> {b:?} gouges by {:.4} mm", m.kind, r - d);
            }
        }
    }
}

/// The issue's cylinder: 87,488 moves at 15 degrees and 669,382 at 2 degrees
/// before the fix.
fn cylinder_at(angle: f64, most: usize) {
    let facets = revolved_solid(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)], 800);
    let p = params(20.0, angle);
    let path = ramped(&facets, &p);
    assert!(path.moves.len() <= most, "{angle} degrees: {} moves, expected at most {most}", path.moves.len());
    assert!(assert_entries_on_cut(&path, |q| q.z < 18.0) > 10, "the lower rings start at the ring above");
    assert_slopes(&path, angle);
    assert_no_gouge(&path, &facets, 2.0, p.tolerance);
}

#[test]
fn a_cylinder_posts_few_moves_at_15_degrees() {
    cylinder_at(15.0, 1000);
}

#[test]
fn a_cylinder_posts_few_moves_at_2_degrees() {
    cylinder_at(2.0, 1000);
}

#[test]
fn a_block_ramps_from_the_ring_above() {
    let facets = prism(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)], 20.0);
    let p = params(10.0, 15.0);
    let path = ramped(&facets, &p);
    assert!(assert_entries_on_cut(&path, |q| q.z < 8.0) > 5);
    assert_slopes(&path, 15.0);
    assert_no_gouge(&path, &facets, 2.0, p.tolerance);
}

/// The first level of a ladder that starts part way down a wall has no cut
/// above it: its ramp starts at the approach plane, and only that one.
#[test]
fn the_first_level_ramps_from_the_approach_plane() {
    let facets = prism(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)], 20.0);
    let mut p = params(10.0, 15.0);
    p.top_z = 5.0;
    let path = ramped(&facets, &p);
    let from_plane = path.moves.windows(2).filter(|w| {
        w[0].kind == MoveKind::Rapid
            && w[1].kind == MoveKind::Feed
            && w[1].to.z < w[1].from.z
            && (w[1].from.z - p.clearance_z).abs() < 1e-6
    });
    assert_eq!(from_plane.count(), 1);
    assert!(assert_entries_on_cut(&path, |_| true) > 2);
    assert_slopes(&path, 15.0);
    assert_no_gouge(&path, &facets, 2.0, p.tolerance);
}

/// A wider base under a boss: no ramp of the base starts on a cut of the boss
/// that does not hold its own column.
#[test]
fn a_wider_step_does_not_start_on_the_boss() {
    let facets = revolved_solid(
        &[(0.0, 0.0), (20.0, 0.0), (20.0, 8.0), (10.0, 8.0), (10.0, 16.0), (0.0, 16.0)],
        96,
    );
    let p = params(16.0, 10.0);
    let path = ramped(&facets, &p);
    assert!(assert_entries_on_cut(&path, |q| q.z < 6.0 || (q.x.hypot(q.y) < 13.0 && q.z < 14.0)) > 3);
    assert_slopes(&path, 10.0);
    assert_no_gouge(&path, &facets, 2.0, p.tolerance);
}

/// #8584, first case: sides that lean out by 0.1 degrees.
#[test]
fn sides_that_lean_out_a_little_generate() {
    let lean = 10.0 * 0.1_f64.to_radians().tan();
    let quad = |z: f64, o: f64| {
        [(-o, -o), (20.0 + o, -o), (20.0 + o, 20.0 + o), (-o, 20.0 + o)].map(|(x, y)| Point3::new(x, y, z))
    };
    let (lo, hi) = (quad(0.0, 0.0), quad(10.0, lean));
    let mut facets = vec![
        Triangle::new(hi[0], hi[1], hi[2]),
        Triangle::new(hi[0], hi[2], hi[3]),
        Triangle::new(lo[0], lo[2], lo[1]),
        Triangle::new(lo[0], lo[3], lo[2]),
    ];
    for i in 0..4 {
        let j = (i + 1) % 4;
        facets.push(Triangle::new(lo[i], lo[j], hi[j]));
        facets.push(Triangle::new(lo[i], hi[j], hi[i]));
    }
    let mut p = params(10.0, 15.0);
    p.tolerance = 0.03;
    let path = ramped(&facets, &p);
    assert_slopes(&path, 15.0);
    assert_no_gouge(&path, &facets, 2.0, p.tolerance);
}

/// The half cylinder with end caps of the #5618 operation test, whose lap cap
/// refused the whole finish before the ramps started at the cut above.
#[test]
fn a_ridge_with_end_caps_ramps_clear() {
    let mut facets = Vec::new();
    for i in 0..50 {
        let point = |j: usize, y: f64| {
            let angle = std::f64::consts::PI * j as f64 / 50.0;
            Point3::new(10.0 * angle.cos(), y, 10.0 + 10.0 * angle.sin())
        };
        let (a, b, c, d) = (point(i, -10.0), point(i, 10.0), point(i + 1, 10.0), point(i + 1, -10.0));
        facets.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
        facets.push(Triangle::new(Point3::new(0.0, -10.0, 10.0), a, d));
        facets.push(Triangle::new(Point3::new(0.0, 10.0, 10.0), c, b));
    }
    let base = [(-10.0, -10.0), (-10.0, 10.0), (10.0, 10.0), (10.0, -10.0)].map(|(x, y)| Point3::new(x, y, 10.0));
    facets.extend([Triangle::new(base[0], base[1], base[2]), Triangle::new(base[0], base[2], base[3])]);
    let mut p = params(20.5, 15.0);
    p.tool_diameter = 6.0;
    p.tolerance = 0.025;
    p.stepover = Some(0.25);
    p.bottom_z = 10.5;
    p.clearance_z = 30.0;
    p.retract_z = Some(22.5);
    p.gap_link = GapLink::Straight;
    let solid = Solid { top: f64::INFINITY, footprint: None };
    let path = center_cut_guard_shaped("3D Finish", true, &solid, true, &p, |q| parallel(&facets, q))
        .expect("the ridge generates");
    // Each plunge ends on an earlier cut, or one radius out along the contact
    // normal, where the diagonal of a tilted wall starts (M8.2 B).
    let mut on_cut = 0;
    for (i, m) in path.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Plunge) {
        if to_cut(&path, i, m.to) < 5e-3 {
            on_cut += 1;
            continue;
        }
        let n = path.moves.get(i + 1).expect("a move after the plunge");
        if n.feed != Some(300.0) {
            continue; // a raster pass or a gentle face: the plunge is its entry
        }
        let d = n.to - n.from;
        assert!((d.dot(d).sqrt() - 3.0).abs() < 1e-4, "the plunge to {:?} is on no cut and no normal", m.to);
    }
    assert!(on_cut > 3, "{on_cut} entries start at the cut above");
    assert_slopes(&path, 15.0);
    assert_no_gouge(&path, &facets, 3.0, p.tolerance);
}
