//! #2597 pins for whole-model 2D Contour: an outline that grows below Top Z
//! is cut from Top Z down in steps no deeper than the stepdown - never with a
//! first pass buried at the level where the outline appeared. Each test reads
//! the Z of every cutting pass, outline by outline. The #2672 pins read the
//! note for stock that stays between the sweeps of two outlines.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_whole, contour_whole_reach, contour_whole_fence, contour_whole_gap).
//!
//! Provenance: our own extruded manifold test meshes; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::Region;
use camcraft_motion::geometry::{Point3, Triangle, slice};
use camcraft_motion::machining2d::{
    ContourFinish, ContourParams, Lead, Side, contour_finish_whole, contour_whole_bodies,
    contour_whole_bodies_with_avoid,
};
use camcraft_motion::machining3d::Entry3D;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter, Mode, ToolGeom, VerifyContext, Warning, verify};

fn quad(f: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3) {
    f.push(Triangle::new(a, b, c));
    f.push(Triangle::new(a, c, d));
}

/// Cap `outer` at `z` (with the ring to `inner` when given), facing up or down.
fn cap(f: &mut Vec<Triangle>, outer: &[(f64, f64); 4], inner: Option<&[(f64, f64); 4]>, z: f64, up: bool) {
    let p = |q: (f64, f64)| Point3::new(q.0, q.1, z);
    let mut push = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        if up {
            f.push(Triangle::new(p(a), p(b), p(c)));
        } else {
            f.push(Triangle::new(p(a), p(c), p(b)));
        }
    };
    match inner {
        None => {
            push(outer[0], outer[1], outer[2]);
            push(outer[0], outer[2], outer[3]);
        }
        Some(inn) => {
            for k in 0..4 {
                let n = (k + 1) % 4;
                push(outer[k], outer[n], inn[n]);
                push(outer[k], inn[n], inn[k]);
            }
        }
    }
}

fn walls(f: &mut Vec<Triangle>, xy: &[(f64, f64); 4], z0: f64, z1: f64) {
    for k in 0..4 {
        let (a, b) = (xy[k], xy[(k + 1) % 4]);
        quad(f, Point3::new(a.0, a.1, z0), Point3::new(b.0, b.1, z0), Point3::new(b.0, b.1, z1), Point3::new(a.0, a.1, z1));
    }
}

fn square(h: f64) -> [(f64, f64); 4] {
    [(-h, -h), (h, -h), (h, h), (-h, h)]
}

/// A centred stack of square steps, `(half width, top Z)` from the bottom up;
/// the lowest step stands on Z 0.
fn stepped(steps: &[(f64, f64)]) -> Vec<Triangle> {
    let mut f = Vec::new();
    let mut z0 = 0.0;
    cap(&mut f, &square(steps[0].0), None, 0.0, false);
    for (k, &(h, top)) in steps.iter().enumerate() {
        walls(&mut f, &square(h), z0, top);
        match steps.get(k + 1) {
            Some(&(inner, _)) => cap(&mut f, &square(h), Some(&square(inner)), top, true),
            None => cap(&mut f, &square(h), None, top, true),
        }
        z0 = top;
    }
    f
}

fn params(top: f64, stepdown: f64, tool_diameter: f64) -> ContourParams {
    ContourParams {
        tool_diameter,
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

fn depth_verify(path: &Toolpath, region: &Region, f: &[Triangle], top: f64, r: f64) -> Vec<Warning> {
    let tool = ToolGeom {
        radius: r,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: r,
        shank_len: 40.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    };
    verify(
        path,
        &VerifyContext {
            region,
            stock: None,
            model: Some(f),
            tool: &tool,
            cutter: None,
            mode: Mode::Boundary,
            stock_top_z: top,
            clearance_z: top + 10.0,
            stock_to_leave: 0.0,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            finish_tol: None,
            fixtures: &[],
            spindle: None,
            ..Default::default()
        },
    )
}

/// The Z of every level-plane cutting pass on the ring around the square of
/// half width `h` (its straight sides sit at `h + r`), descending.
fn ring_levels(path: &Toolpath, h: f64, r: f64) -> Vec<f64> {
    let side = h + r;
    let mut zs: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9)
        .filter(|m| {
            let on = |x: f64, y: f64| (x.abs() - side).abs() < 1e-3 || (y.abs() - side).abs() < 1e-3;
            let inside = |x: f64, y: f64| x.abs() <= side + 1e-3 && y.abs() <= side + 1e-3;
            on(m.from.x, m.from.y) && on(m.to.x, m.to.y) && inside(m.from.x, m.from.y) && inside(m.to.x, m.to.y)
        })
        .map(|m| m.to.z)
        .collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    zs
}

/// Every pass of the ring is at most one stepdown under the one before it,
/// the first at most one stepdown under Top Z; the ring reaches `floor`.
fn assert_stepped(levels: &[f64], top: f64, stepdown: f64, floor: f64, what: &str) {
    assert!(!levels.is_empty(), "{what}: no pass");
    let mut above = top;
    for &z in levels {
        assert!(above - z <= stepdown + 1e-6, "{what}: pass at Z {z} is {:.3} under Z {above} (levels {levels:?})", above - z);
        above = z;
    }
    assert!((above - floor).abs() < 1e-6, "{what}: ends at Z {above}, not Z {floor} (levels {levels:?})");
}

#[test]
fn new_larger_outline_below_top_z_steps_down_from_top_z() {
    // The #2597 part: base 60 x 60 Z 0..10, boss 30 x 30 Z 10..25; D10,
    // stepdown 5, Top Z 25. The base outline appears at Z 10 - its first
    // pass must not be 20 mm under Top Z.
    let f = stepped(&[(30.0, 10.0), (15.0, 25.0)]);
    let (top, step, r) = (25.0, 5.0, 5.0);
    let top_reg = slice::slice(&f, top - 1e-3).expect("top slice");
    let path = contour_whole_bodies(&top_reg, &f, &[], &params(top, step, 2.0 * r)).expect("whole contour");
    assert!(path.all_finite() && path.is_chained());
    let boss = ring_levels(&path, 15.0, r);
    let base = ring_levels(&path, 30.0, r);
    assert_stepped(&boss, top, step, 10.0, "boss ring");
    assert_stepped(&base, top, step, 0.0, "base ring");
    assert_eq!(depth_verify(&path, &top_reg, &f, top, r), Vec::new(), "{:?}", path.notes);
}

#[test]
fn every_new_outline_of_three_steps_steps_down_from_top_z() {
    // Three outlines: the middle one appears between flat levels (its floor
    // pass at Z 10), the base at Z 10. Each steps down from Top Z 30.
    let f = stepped(&[(40.0, 10.0), (25.0, 20.0), (10.0, 30.0)]);
    let (top, step, r) = (30.0, 4.0, 3.0);
    let top_reg = slice::slice(&f, top - 1e-3).expect("top slice");
    let path = contour_whole_bodies(&top_reg, &f, &[], &params(top, step, 2.0 * r)).expect("whole contour");
    assert!(path.all_finite() && path.is_chained());
    for (h, floor, what) in [(10.0, 20.0, "boss ring"), (25.0, 10.0, "middle ring"), (40.0, 0.0, "base ring")] {
        assert_stepped(&ring_levels(&path, h, r), top, step, floor, what);
    }
    assert_eq!(depth_verify(&path, &top_reg, &f, top, r), Vec::new(), "{:?}", path.notes);
}

#[test]
fn new_outline_steps_down_from_a_stock_top_over_top_z() {
    // The #2597 part with the stock top 3 mm over Top Z: Top Z then cuts
    // material, so a new outline takes a pass at Top Z too - its first pass
    // is at most one stepdown under the stock top, not 8 mm.
    let f = stepped(&[(30.0, 10.0), (15.0, 25.0)]);
    let (top, step, r, stock) = (25.0, 5.0, 5.0, 28.0);
    let top_reg = slice::slice(&f, top - 1e-3).expect("top slice");
    let mut p = params(top, step, 2.0 * r);
    p.links.approach.stock_top = Some(stock);
    let path = contour_whole_bodies(&top_reg, &f, &[], &p).expect("whole contour");
    assert!(path.all_finite() && path.is_chained());
    assert_stepped(&ring_levels(&path, 15.0, r), stock, step, 10.0, "boss ring");
    assert_stepped(&ring_levels(&path, 30.0, r), stock, step, 0.0, "base ring");
    assert_eq!(depth_verify(&path, &top_reg, &f, stock, r), Vec::new(), "{:?}", path.notes);
}

#[test]
fn new_outline_takes_top_z_when_the_stock_stands_a_stepdown_over_it() {
    // Stock top 31, 6 mm over Top Z 25 (stepdown 5): band 0 bites 6 mm at
    // Top Z, and only a pass at Top Z keeps the base ring's first bite as
    // small - so the base ring takes Top Z and the flat levels under it.
    let f = stepped(&[(30.0, 10.0), (15.0, 25.0)]);
    let (top, step, r) = (25.0, 5.0, 5.0);
    let top_reg = slice::slice(&f, top - 1e-3).expect("top slice");
    let mut p = params(top, step, 2.0 * r);
    p.links.approach.stock_top = Some(31.0);
    let path = contour_whole_bodies(&top_reg, &f, &[], &p).expect("whole contour");
    assert_eq!(ring_levels(&path, 15.0, r), vec![25.0, 20.0, 15.0, 10.0], "boss ring");
    assert_eq!(ring_levels(&path, 30.0, r), vec![25.0, 20.0, 15.0, 10.0, 5.0, 0.0], "base ring");
    assert_eq!(depth_verify(&path, &top_reg, &f, 31.0, r), Vec::new(), "{:?}", path.notes);
}

#[test]
fn leads_of_one_outline_do_not_cross_a_grown_outline_on_the_same_level() {
    // #2677: the base grows 1 mm out of the boss, so the base ring cuts the
    // boss ring's levels from the top down, 1 mm outside it. An 8 mm linear
    // lead of either ring must not cross the other ring on a level that
    // they share (the verifier's Crossing law blocks the post). With the
    // stock top 31 (a stepdown and more over Top Z 25) the base ring takes
    // Top Z, as in `contour_whole_step` case 1 at stock top 18.5.
    let f = stepped(&[(16.0, 10.0), (15.0, 25.0)]);
    let (top, step, r) = (25.0, 5.0, 5.0);
    let top_reg = slice::slice(&f, top - 1e-3).expect("top slice");
    for stock in [None, Some(31.0)] {
        let mut p = params(top, step, 2.0 * r);
        p.lead = Lead::Linear { length: 8.0 };
        p.links.approach.stock_top = stock;
        let path = contour_whole_bodies(&top_reg, &f, &[], &p).expect("whole contour");
        assert!(path.all_finite() && path.is_chained());
        let from = stock.unwrap_or(top);
        assert_stepped(&ring_levels(&path, 15.0, r), from, step.max(from - top), 10.0, "boss ring");
        assert_stepped(&ring_levels(&path, 16.0, r), from, step.max(from - top), 0.0, "base ring");
        let warns = depth_verify(&path, &top_reg, &f, from, r);
        assert_eq!(warns, Vec::new(), "stock {stock:?}: {:?}", path.notes);
    }
}

#[test]
fn an_outline_that_does_not_grow_is_not_walked_again_above() {
    // A plain 40 x 40 block: one outline at every level, so every ring keeps
    // one pass per flat level - nothing is re-cut from Top Z.
    let f = stepped(&[(20.0, 20.0)]);
    let (top, step, r) = (20.0, 5.0, 3.0);
    let top_reg = slice::slice(&f, top - 1e-3).expect("top slice");
    let path = contour_whole_bodies(&top_reg, &f, &[], &params(top, step, 2.0 * r)).expect("whole contour");
    assert_eq!(ring_levels(&path, 20.0, r), vec![15.0, 10.0, 5.0, 0.0]);
}

/// The notes that name stock between the sweeps of two outlines (#2672).
fn gap_notes(path: &Toolpath) -> Vec<&String> {
    path.notes.iter().filter(|n| n.contains("stock stays") && n.contains("between the sweeps of two outlines")).collect()
}

/// The XY named by a gap note, as the largest of |x| and |y|.
fn gap_reach(note: &str) -> f64 {
    let at = note.split_once('(').and_then(|(_, t)| t.split_once(')')).expect("a point").0;
    at.split(',').map(|v| v.trim().parse::<f64>().expect("a number").abs()).fold(0.0, f64::max)
}

#[test]
fn stock_left_between_two_sweeps_is_named_once() {
    // #2672 on the #2597 part: the boss sweep covers 15..25 and the base
    // sweep 30..40, so a 5 mm wall stands over the shoulder from 25 to 30.
    let f = stepped(&[(30.0, 10.0), (15.0, 25.0)]);
    let (top, step, r) = (25.0, 5.0, 5.0);
    let top_reg = slice::slice(&f, top - 1e-3).expect("top slice");
    for leave in [0.0, 0.5] {
        let mut p = params(top, step, 2.0 * r);
        p.stock_to_leave = leave;
        let path = contour_whole_bodies(&top_reg, &f, &[], &p).expect("whole contour");
        let notes = gap_notes(&path);
        assert_eq!(notes.len(), 1, "leave {leave}: {:?}", path.notes);
        assert!(notes[0].contains("up to Top Z 25.000"), "{}", notes[0]);
        let reach = gap_reach(notes[0]);
        assert!(reach > 25.0 + leave - 0.1 && reach <= 30.0 + 0.1, "leave {leave}: the point is in the wall: {}", notes[0]);
    }
}

#[test]
fn a_shoulder_inside_the_sweeps_has_no_gap_note() {
    // The base grows 6 mm out of the boss: the 10 mm sweep of the boss ring
    // cuts the whole shoulder, its corners too (8.49 mm on the diagonal). A
    // plain block has one outline.
    for (steps, top) in [(&[(21.0, 10.0), (15.0, 25.0)][..], 25.0), (&[(20.0, 20.0)][..], 20.0)] {
        let f = stepped(steps);
        let top_reg = slice::slice(&f, top - 1e-3).expect("top slice");
        for leave in [0.0, 1.0] {
            let mut p = params(top, 5.0, 10.0);
            p.stock_to_leave = leave;
            let path = contour_whole_bodies(&top_reg, &f, &[], &p).expect("whole contour");
            assert!(gap_notes(&path).is_empty(), "leave {leave}: {:?}", path.notes);
        }
    }
}

#[test]
fn a_corner_column_outside_the_rounded_sweep_is_named() {
    // The base grows 8 mm out of the boss: the sides are inside the 10 mm
    // sweep of the boss ring, but each square corner is 11.31 mm away on the
    // diagonal, so a thin column of stock stands there.
    let f = stepped(&[(23.0, 10.0), (15.0, 25.0)]);
    let top_reg = slice::slice(&f, 25.0 - 1e-3).expect("top slice");
    let path = contour_whole_bodies(&top_reg, &f, &[], &params(25.0, 5.0, 10.0)).expect("whole contour");
    let notes = gap_notes(&path);
    assert_eq!(notes.len(), 1, "{:?}", path.notes);
    assert!(gap_reach(notes[0]) > 22.0, "the point is at a corner: {}", notes[0]);
}

#[test]
fn the_finish_sequence_names_the_left_stock_once() {
    let f = stepped(&[(30.0, 10.0), (15.0, 25.0)]);
    let top_reg = slice::slice(&f, 25.0 - 1e-3).expect("top slice");
    let finish = ContourFinish { allowance: 0.5, passes: 1, spring_passes: 1 };
    let (path, _) = contour_finish_whole(&top_reg, &f, &[], &params(25.0, 5.0, 10.0), &finish, None, &mut Ok)
        .expect("finish sequence");
    assert_eq!(gap_notes(&path).len(), 1, "{:?}", path.notes);
}

#[test]
fn the_protected_contour_names_the_left_stock_too() {
    // "Do not touch" takes its own planner: a protected face far from the
    // part leaves the same wall over the shoulder.
    let f = stepped(&[(30.0, 10.0), (15.0, 25.0)]);
    let top_reg = slice::slice(&f, 25.0 - 1e-3).expect("top slice");
    let far = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let spec = AvoidSpec {
        items: vec![AvoidItem {
            label: "far face".into(),
            tris: vec![Triangle::new(far(200.0, 200.0), far(210.0, 200.0), far(200.0, 210.0))],
            edges: vec![],
        }],
        cutter: Cutter::flat(&ToolGeom {
            radius: 5.0,
            nose_radius: 0.0,
            flute_len: 30.0,
            shank_radius: 5.0,
            shank_len: 40.0,
            holder_radius: 20.0,
            holder_len: 60.0,
        }),
        clearance: 1.0,
    };
    let (path, _) = contour_whole_bodies_with_avoid(&top_reg, &f, &[], &params(25.0, 5.0, 10.0), &spec, &mut Ok)
        .expect("protected contour");
    assert_eq!(gap_notes(&path).len(), 1, "{:?}", path.notes);
}
