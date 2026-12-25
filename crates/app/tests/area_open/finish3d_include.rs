//! #8063: an include boundary only adds area, and the path of a 3D Finish
//! already covers the whole model, so an include alone limits nothing: the
//! path must be the path without it, move for move. It was clipped to the
//! model's own outline grown by the tool radius instead, and the clip
//! chorded the arcs that round the part's corners: each chord cut the
//! corner by up to the finish tolerance.
//! Gate map (#8063): covers app::operation (boundary_include, area,
//! finish_clip, finish_scope, generate: the 3D Finish arm).
//! Provenance: this suite's original fixture, a wavy relief from two sines.

use super::*;
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::operation::FINISH_INCLUDE_NOTE;

/// How many times the path says that its include limits nothing.
fn said(t: &Toolpath) -> usize {
    t.notes.iter().filter(|n| *n == FINISH_INCLUDE_NOTE).count()
}

const SIDE: usize = 16;

fn height(i: usize, j: usize) -> f64 {
    let (x, y) = (i as f64, j as f64);
    8.0 + 1.5 * (x / 3.0).sin() * (y / 4.0).cos()
}

/// A closed 16 x 16 mm relief on a 1 mm grid, its flat base at z 0.
fn relief() -> Mesh {
    let n = SIDE;
    let top = |i: usize, j: usize| Point3::new(i as f64, j as f64, height(i, j));
    let low = |i: usize, j: usize| Point3::new(i as f64, j as f64, 0.0);
    let mut f = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    for i in 0..n {
        for j in 0..n {
            quad(top(i, j), top(i + 1, j), top(i + 1, j + 1), top(i, j + 1));
            quad(low(i, j), low(i, j + 1), low(i + 1, j + 1), low(i + 1, j));
        }
        quad(low(i, 0), low(i + 1, 0), top(i + 1, 0), top(i, 0));
        quad(low(i + 1, n), low(i, n), top(i, n), top(i + 1, n));
        quad(low(0, i + 1), low(0, i), top(0, i), top(0, i + 1));
        quad(low(n, i), low(n, i + 1), top(n, i + 1), top(n, i));
    }
    Mesh::from_facets(f)
}

/// The relief in its stock, and two thin plates under it whose outlines
/// are the boundaries: `inside` (one quarter) and `past` (over the X edge).
fn relief_world() -> World {
    let world = world_with(Some(ImportModel::from_mesh("part", relief())), 0.0, 10.0);
    let mut h = History::default();
    let ball = catalog().into_iter().find(|(n, _)| *n == BALL).map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, BALL, ball).expect("tool"));
    for (name, x0, x1) in [("inside", 0.0, 8.0), ("past", 10.0, 24.0)] {
        let plate = cube(Point3::new(x0, 0.0, -31.0), Point3::new(x1, 8.0, -30.0));
        h.execute(&world, ImportModel::from_mesh(name, plate));
    }
    world
}

fn relief_finish(pattern: FinishPattern, area: AreaControls) -> Operation {
    let mut o = finish(SrcRef::Entity("part".into()));
    let OpParams::Finish3D { pattern: p, direction_angle, stepover, top_z, bottom_z, .. } = &mut o.params else { panic!("a finish") };
    (*p, *direction_angle, *stepover) = (pattern, 0.0, Some(0.8));
    (*top_z, *bottom_z) = (Height::fixed(10.0), Height::fixed(0.0));
    o.area = area;
    o
}

fn plate(world: &World, mode: BoundaryMode, name: &str) -> ExtraBoundary {
    ExtraBoundary { mode, shape: BoundaryShape::Picks(pick(name, top_face(world, name, -30.0))) }
}

fn with(extra: Vec<ExtraBoundary>) -> AreaControls {
    AreaControls { extra, ..Default::default() }
}

/// How far a cut move brings the ball into the part's own corner columns:
/// the ball centre below the lowest top of the relief stands a radius off
/// the square in XY. Read from the moves alone, 40 samples a move.
fn deepest_into_the_sides(t: &Toolpath) -> f64 {
    let (side, low) = (SIDE as f64, 6.5);
    let mut worst = 0.0_f64;
    for m in t.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        for (a, b) in m.segments3(1e-5) {
            for k in 0..=40 {
                let u = f64::from(k) / 40.0;
                let at = |p: f64, q: f64| p + (q - p) * u;
                if at(a.z, b.z) + BALL_R > low {
                    continue;
                }
                let off = |v: f64| (-v).max(v - side).max(0.0);
                worst = worst.max(BALL_R - off(at(a.x, b.x)).hypot(off(at(a.y, b.y))));
            }
        }
    }
    worst
}

#[test]
fn an_include_that_limits_nothing_leaves_the_finish_path_as_it_is() {
    let world = relief_world();
    let inc = |name: &str| plate(&world, BoundaryMode::Include, name);
    let stock = ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Stock };
    let own = ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Silhouette };
    for pattern in [FinishPattern::Parallel, FinishPattern::Waterline] {
        let (whole, warns) = run(&world, &relief_finish(pattern, AreaControls::default())).expect("no area");
        assert_eq!(said(&whole), 0, "{pattern:?}: no include, no note");
        assert!(whole.moves.iter().any(|m| m.arc.is_some()), "{pattern:?}: the rings round the corners in arcs");
        for (what, area) in [
            ("inside the model", with(vec![inc("inside")])),
            ("past the model's edge", with(vec![inc("past")])),
            ("the stock", with(vec![stock.clone()])),
            ("the model's own outline", with(vec![own.clone()])),
            ("two includes", with(vec![inc("inside"), inc("past")])),
            ("the finish's own containment", AreaControls { containment: Some(Containment::Outside), ..with(vec![inc("inside")]) }),
        ] {
            let (mut path, w) = run(&world, &relief_finish(pattern, area)).unwrap_or_else(|e| panic!("{pattern:?}, {what}: {e}"));
            assert_eq!(said(&path), 1, "{pattern:?}, {what}: {:?}", path.notes);
            path.notes.retain(|n| n != FINISH_INCLUDE_NOTE);
            assert!(path == whole, "{pattern:?}, {what}: the path moved ({} moves, {} without the include)", path.moves.len(), whole.moves.len());
            assert_eq!(w, warns, "{pattern:?}, {what}: the verdict moved");
        }
    }
}

#[test]
fn an_include_does_not_cut_the_corners_of_the_part() {
    let world = relief_world();
    let plain = run(&world, &relief_finish(FinishPattern::Parallel, AreaControls::default())).expect("no area").0;
    let area = with(vec![plate(&world, BoundaryMode::Include, "inside")]);
    let path = run(&world, &relief_finish(FinishPattern::Parallel, area)).expect("include").0;
    // The rings themselves ride within 0.005 mm; the finish tolerance is 0.05.
    let (base, got) = (deepest_into_the_sides(&plain), deepest_into_the_sides(&path));
    assert!(base < 0.01, "without an area the ball rides the sides: {base:.4} mm into them");
    assert!(got < 0.01, "with the include the ball goes {got:.4} mm into the sides");
}

#[test]
fn an_include_beside_a_control_that_limits_still_clips() {
    let world = relief_world();
    let inc = plate(&world, BoundaryMode::Include, "past");
    let whole = run(&world, &relief_finish(FinishPattern::Parallel, AreaControls::default())).expect("no area").0;
    // An exclude over the quarter: the ball stays a radius out of it.
    let cut = with(vec![inc.clone(), plate(&world, BoundaryMode::Exclude, "inside")]);
    let t = run(&world, &relief_finish(FinishPattern::Parallel, cut)).expect("include and exclude").0;
    assert_ne!(t.moves, whole.moves);
    assert_eq!(said(&t), 0, "the exclude limits the path: {:?}", t.notes);
    let off = |v: f64| (-v).max(v - 8.0).max(0.0);
    let near = -max_by(&feeds(&t), |p| -off(p.x).hypot(off(p.y)));
    assert!(near > BALL_R - 0.01, "a feed point stands {near:.3} mm from the excluded quarter");
    // Containment inside: the ball stays inside the model's outline on the
    // side that the include does not widen.
    let held = AreaControls { containment: Some(Containment::Inside), ..with(vec![inc]) };
    let t = run(&world, &relief_finish(FinishPattern::Parallel, held)).expect("include and containment").0;
    let low = max_by(&feeds(&t), |p| -p.x);
    assert!(low <= -BALL_R + 0.01, "the ball centre stands at x {:.3}, inside the outline by less than its radius", -low);
}

/// Beside a "Do not touch" item the include does move the path: it widens the
/// area that the item is taken from. It still limits nothing, so the note is
/// there and does not say that the path is the same.
#[test]
fn the_note_beside_a_protected_item_does_not_promise_the_same_path() {
    let world = relief_world();
    let post = cube(Point3::new(-7.0, 4.0, 0.0), Point3::new(-3.0, 8.0, 12.0));
    History::default().execute(&world, ImportModel::from_mesh("post", post));
    let held = camcraft_app::operation::DoNotTouch { clearance: 0.5, picks: pick("post", top_face(&world, "post", 12.0)) };
    let run = |extra| {
        let area = AreaControls { do_not_touch: held.clone(), ..with(extra) };
        run(&world, &relief_finish(FinishPattern::Parallel, area)).expect("beside the post").0
    };
    let stock = ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Stock };
    let (alone, widened) = (run(vec![]), run(vec![stock]));
    assert_eq!((said(&alone), said(&widened)), (0, 1), "{:?}", widened.notes);
    assert_ne!(alone.moves, widened.moves, "the include moves the path here, so the note must not deny it");
    assert!(!FINISH_INCLUDE_NOTE.contains("same path"), "{FINISH_INCLUDE_NOTE}");
}
