//! Owed kernel pins for whole-model 2D Contour (#2539, after PR #2460): the
//! note of an in-between band with no floor level reads as one line, a band
//! that walks flat levels and then splits leads into an in-between band
//! (the `Some(j)` arm), and the upper bore of a counterbore does not say
//! "levels below skipped" when the next band cuts those levels in the
//! narrower bore (a blind bore still says it). A start pick that no ring of
//! one band takes waits for a later band; one that no band takes is refused.
//! The protected planner laps the deeper of two islands once per level: it
//! grows its cover only from the ladder it emits (#2674, `plan_band`).
//!
//! Gate map: covers camcraft_motion::machining2d (contour_whole, contour_avoid_whole, contour_whole_reach,
//! contour_whole_say, contour_whole_slice).
//!
//! Provenance: our own extruded and tapered manifold test meshes; no vendor
//! material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle, slice};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour_whole_bodies, contour_whole_bodies_with_avoid};
use camcraft_motion::machining3d::Entry3D;
use camcraft_motion::path_picks::{PathPick, PathPicks};
use camcraft_motion::geo2d::Point2;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter, ToolGeom};

type Ring = [(f64, f64); 4];

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Ring {
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

/// The same loop clockwise: the wall of a bore faces into the bore.
fn cw(r: &Ring) -> Ring {
    [r[0], r[3], r[2], r[1]]
}

fn tri(f: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, up: bool) {
    f.push(if up { Triangle::new(a, b, c) } else { Triangle::new(a, c, b) });
}

/// A flat cap at `z`: the whole of `outer`, or the ring between `outer` and `inner`.
fn cap(f: &mut Vec<Triangle>, outer: &Ring, inner: Option<&Ring>, z: f64, up: bool) {
    let p = |q: (f64, f64)| Point3::new(q.0, q.1, z);
    match inner {
        None => {
            tri(f, p(outer[0]), p(outer[1]), p(outer[2]), up);
            tri(f, p(outer[0]), p(outer[2]), p(outer[3]), up);
        }
        Some(inn) => {
            for k in 0..4 {
                let n = (k + 1) % 4;
                tri(f, p(outer[k]), p(outer[n]), p(inn[n]), up);
                tri(f, p(outer[k]), p(inn[n]), p(inn[k]), up);
            }
        }
    }
}

/// Walls from the loop `lo` at `z0` up to the loop `hi` at `z1`: outward for
/// a counter-clockwise loop, into the bore for a clockwise one.
fn walls(f: &mut Vec<Triangle>, lo: &Ring, z0: f64, hi: &Ring, z1: f64) {
    for k in 0..4 {
        let n = (k + 1) % 4;
        let (a, b) = (Point3::new(lo[k].0, lo[k].1, z0), Point3::new(lo[n].0, lo[n].1, z0));
        let (c, d) = (Point3::new(hi[n].0, hi[n].1, z1), Point3::new(hi[k].0, hi[k].1, z1));
        tri(f, a, b, c, true);
        tri(f, a, c, d, true);
    }
}

/// A stack of square steps `(half width, top Z)` from Z 0 up.
fn stack(f: &mut Vec<Triangle>, steps: &[(f64, f64)]) {
    let sq = |h: f64| rect(-h, -h, h, h);
    cap(f, &sq(steps[0].0), None, 0.0, false);
    let mut z0 = 0.0;
    for (k, &(h, top)) in steps.iter().enumerate() {
        walls(f, &sq(h), z0, &sq(h), top);
        cap(f, &sq(h), steps.get(k + 1).map(|s| sq(s.0)).as_ref(), top, true);
        z0 = top;
    }
}

fn params(top: f64, stepdown: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: top + 10.0,
        retract_z: top + 5.0,
        top_z: top,
        bottom_z: 0.0,
        stepdown,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn whole(f: &[Triangle], top: f64, stepdown: f64) -> Toolpath {
    let top_reg = slice::slice(f, top - 1e-3).expect("top slice");
    let path = contour_whole_bodies(&top_reg, f, &[], &params(top, stepdown)).expect("whole contour");
    assert!(path.all_finite() && path.is_chained());
    path
}

/// The Z of each level pass on the centred square ring at `extent`, descending.
fn laps(path: &Toolpath, extent: f64) -> Vec<f64> {
    let ext = |p: Point3| p.x.abs().max(p.y.abs());
    let mut zs: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9)
        .filter(|m| (ext(m.from) - extent).abs() < 0.05 && (ext(m.to) - extent).abs() < 0.05)
        .map(|m| m.to.z)
        .collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    zs
}

#[test]
fn an_in_between_band_with_no_floor_level_says_so_in_one_line() {
    // Plate z [0..10], a tapered middle step z [10..20] (foot 25, head 20),
    // boss z [20..30]. The boss ends at its floor Z 20; the outline under it
    // (the taper's head) has no legal floor above the next flat level Z 5.
    let mut f = Vec::new();
    let (plate, foot, head, boss) = (rect(-40.0, -40.0, 40.0, 40.0), rect(-25.0, -25.0, 25.0, 25.0), rect(-20.0, -20.0, 20.0, 20.0), rect(-10.0, -10.0, 10.0, 10.0));
    cap(&mut f, &plate, None, 0.0, false);
    walls(&mut f, &plate, 0.0, &plate, 10.0);
    cap(&mut f, &plate, Some(&foot), 10.0, true);
    walls(&mut f, &foot, 10.0, &head, 20.0);
    cap(&mut f, &head, Some(&boss), 20.0, true);
    walls(&mut f, &boss, 20.0, &boss, 30.0);
    cap(&mut f, &boss, None, 30.0, true);
    let path = whole(&f, 30.0, 25.0);
    let said: Vec<&String> = path.notes.iter().filter(|n| n.contains("outline changes between")).collect();
    assert_eq!(said.len(), 1, "{:?}", path.notes);
    let n = said[0];
    assert!(!n.contains("  "), "one space between words: {n:?}");
    assert!(n.contains("between Z 5.000 and Z 20.000 but has no floor level there - that wall is not cut"), "{n}");
    assert_eq!(laps(&path, 13.0).last().copied(), Some(20.0), "the boss keeps its floor pass: {:?}", path.notes);
    assert_eq!(laps(&path, 43.0).last().copied(), Some(0.0), "the plate is cut to Z 0");
}

#[test]
fn a_band_that_walks_flat_levels_then_splits_leads_into_an_in_between_band() {
    // Boss z [20..30] on a 1 mm middle step z [19..20] on a plate z [0..19].
    // Stepdown 4: the boss walks the flat levels above Z 20 and stops at the
    // next one (the `Some(j)` arm, j >= 1); its floor is Z 20. The middle
    // step stands between Z 20 and the next flat level Z 18 with no flat
    // level of its own: an in-between band cuts it at its floor Z 19.
    let mut f = Vec::new();
    stack(&mut f, &[(40.0, 19.0), (25.0, 20.0), (10.0, 30.0)]);
    let path = whole(&f, 30.0, 4.0);
    let boss = laps(&path, 13.0);
    assert!(boss.len() >= 2 && boss[0] > 20.0 + 1e-6, "the boss walks flat levels first: {boss:?}");
    assert_eq!(boss.last().copied(), Some(20.0), "boss floor: {boss:?} {:?}", path.notes);
    // The middle step's outline is new, so it steps down from Top Z (#2597)
    // and ends with its in-between floor pass.
    assert_eq!(laps(&path, 28.0), vec![26.0, 22.0, 19.0], "middle step: {:?}", path.notes);
    let plate = laps(&path, 43.0);
    assert_eq!(plate.last().copied(), Some(0.0), "the plate is cut to Z 0: {plate:?}");
    assert!(plate.iter().all(|&z| z < 19.0 + 1e-6 || z > 20.0), "no plate pass inside the middle step: {plate:?}");
}

/// The first X of the ring that each "levels below skipped" note names.
fn skipped_rings(path: &Toolpath) -> Vec<f64> {
    path.notes
        .iter()
        .filter(|n| n.contains("levels below skipped"))
        .filter_map(|n| n.split("ring at (").nth(1)?.split(',').next()?.parse().ok())
        .collect()
}

#[test]
fn the_upper_bore_of_a_counterbore_does_not_say_levels_below_skipped() {
    let mut f = Vec::new();
    // Block [-40..40]^2 z [0..20]: bore [-15..15]^2 z [10..20] narrowing to
    // [-10..10]^2 z [0..10]. The lower bore band cuts Z 8, 4 and 0.
    let (outer, upper, lower) = (rect(-40.0, -40.0, 40.0, 40.0), rect(-15.0, -15.0, 15.0, 15.0), rect(-10.0, -10.0, 10.0, 10.0));
    walls(&mut f, &outer, 0.0, &outer, 20.0);
    cap(&mut f, &outer, Some(&upper), 20.0, true);
    walls(&mut f, &cw(&upper), 10.0, &cw(&upper), 20.0);
    cap(&mut f, &upper, Some(&lower), 10.0, true);
    walls(&mut f, &cw(&lower), 0.0, &cw(&lower), 10.0);
    cap(&mut f, &outer, Some(&lower), 0.0, false);
    // Block [100..160] x [-30..30] z [0..20]: a blind bore z [14..20]; its
    // levels below are skipped, and the note says so.
    let (block, blind) = (rect(100.0, -30.0, 160.0, 30.0), rect(115.0, -15.0, 145.0, 15.0));
    cap(&mut f, &block, None, 0.0, false);
    walls(&mut f, &block, 0.0, &block, 20.0);
    cap(&mut f, &block, Some(&blind), 20.0, true);
    walls(&mut f, &cw(&blind), 14.0, &cw(&blind), 20.0);
    cap(&mut f, &blind, None, 14.0, true);

    let path = whole(&f, 20.0, 4.0);
    assert_eq!(laps(&path, 12.0).last().copied(), Some(10.0), "upper bore floor: {:?}", path.notes);
    assert_eq!(laps(&path, 7.0).last().copied(), Some(0.0), "lower bore to Z 0: {:?}", path.notes);
    let rings = skipped_rings(&path);
    assert_eq!(rings.len(), 1, "only the blind bore says levels below skipped: {:?}", path.notes);
    assert!(rings[0] > 100.0, "the note names the blind bore: {:?}", path.notes);
}

/// A whole-model contour of a boss on a plate with a start pick at `(x, y)`.
fn picked(x: f64, y: f64) -> Result<Toolpath, String> {
    let mut f = Vec::new();
    stack(&mut f, &[(40.0, 10.0), (10.0, 30.0)]);
    let top_reg = slice::slice(&f, 30.0 - 1e-3).expect("top slice");
    let mut p = params(30.0, 5.0);
    p.picks = PathPicks { start: vec![PathPick::xy(Point2::new(x, y))], exit: Vec::new(), tabs: Vec::new() };
    contour_whole_bodies(&top_reg, &f, &[], &p).map_err(|e| e.to_string())
}

#[test]
fn a_start_pick_beside_a_lower_outline_waits_for_its_band() {
    // The pick is 0.5 mm off the plate's ring (x 43) and 30 mm off the
    // boss's ring: the first band misses it, the plate's band takes it.
    let path = picked(43.5, 0.0).expect("the plate's band takes the pick");
    let starts_there = path.moves.iter().any(|m| {
        m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9 && (m.from.x - 43.0).abs() < 1e-6 && m.from.y.abs() < 1e-6
    });
    assert!(starts_there, "a plate lap starts at the pick: {:?}", path.notes);
    // A pick that no band's ring takes is refused by name.
    let err = picked(100.0, 0.0).expect_err("no ring takes the pick");
    assert!(err.contains("start point (100.000, 0.000)") && err.contains("farther than"), "{err}");
}

#[test]
fn the_protected_contour_laps_the_deeper_island_once_per_level() {
    // A far "Do not touch" face takes the protected planner. Emitting a
    // band's untrimmed ladder (the ladder its cover grows from) cuts the
    // deeper island twice on the levels the next band cuts again.
    let f = super::contour_whole::two_islands_part();
    let top_reg = slice::slice(&f, 15.0 - 1e-3).expect("top slice");
    let far = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 20.0, holder_len: 60.0 };
    let tris = vec![Triangle::new(far(200.0, 200.0), far(210.0, 200.0), far(200.0, 210.0))];
    let spec = AvoidSpec { items: vec![AvoidItem { label: "far face".into(), tris, edges: vec![] }], cutter: Cutter::flat(&tool), clearance: 1.0 };
    let p = super::contour_whole::params(15.0, 0.0, 2.0);
    let (path, _) = contour_whole_bodies_with_avoid(&top_reg, &f, &[], &p, &spec, &mut Ok).expect("protected contour");
    for z in [13.0, 11.0, 9.0, 7.0, 5.0, 3.0, 1.0, 0.0] {
        let on_b = |m: &&camcraft_motion::cl::Move| {
            m.kind == MoveKind::Feed && (m.from.z - z).abs() < 1e-6 && (m.to.z - z).abs() < 1e-6 && m.from.x > 10.0 && m.to.x > 10.0
        };
        let len_b: f64 = path.moves.iter().filter(on_b).map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y)).sum();
        assert!((94.0..=102.0).contains(&len_b), "z {z}: one lap around B (~98.8 mm), got {len_b:.3}: {:?}", path.notes);
    }
}
