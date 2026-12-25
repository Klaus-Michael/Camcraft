//! #8105: where an area limits a 3D Finish, the clip keeps the ring arcs
//! that cross its outline on their own circles. It cut them into chords at
//! the finish tolerance, inside the arc: on a convex shape, into the part.
//! A job that is clean without an area was then held at the outline, and a
//! part's own corners were cut by up to the tolerance with no finding.
//! Gate map (#8105): covers app::operation (finish_clip, finish_clip_arcs,
//! finish_picks, avoid, generate: the 3D Finish arm).
//! Provenance: this suite's original fixtures, a dome and a two-sine relief.

use super::*;
use camcraft_app::cl::Move;
use camcraft_app::commands::GenerateOperation;
use camcraft_app::operation::DoNotTouch;

/// The side of the square models (mm).
const SIDE: usize = 24;
const TOL: f64 = 0.05;

fn dome(x: f64, y: f64) -> f64 {
    6.0 + 6.0 * (-((x - 12.0).powi(2) + (y - 12.0).powi(2)) / 30.0).exp()
}

fn waves(x: f64, y: f64) -> f64 {
    8.0 + 1.5 * (x / 3.0).sin() * (y / 4.0).cos()
}

/// The dome of the issue's script: 40 mm square, wide enough that the chords
/// of its rings reach the verdict's grid.
fn wide_dome(x: f64, y: f64) -> f64 {
    6.0 + 6.0 * (-((x - 20.0).powi(2) + (y - 20.0).powi(2)) / 60.0).exp()
}

/// A closed solid under `f` on `n` x `n` cells of `step` mm, its flat base
/// at z 0.
fn solid(f: fn(f64, f64) -> f64, n: usize, step: f64) -> Mesh {
    let at = |i: usize| i as f64 * step;
    let top = |i: usize, j: usize| Point3::new(at(i), at(j), f(at(i), at(j)));
    let low = |i: usize, j: usize| Point3::new(at(i), at(j), 0.0);
    let mut t = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        t.push(Triangle::new(a, b, c));
        t.push(Triangle::new(a, c, d));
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
    Mesh::from_facets(t)
}

/// The model in its stock, plates far below it whose tops are the
/// boundaries.
fn world_of(f: fn(f64, f64) -> f64) -> (World, History) {
    // `north` leaves the ball's centre y < 13, `east` x < 13.
    let plates = [
        ("north", Point3::new(-9.0, 13.0 + BALL_R, -31.0), Point3::new(33.0, 33.0, -30.0)),
        ("east", Point3::new(13.0 + BALL_R, -9.0, -31.0), Point3::new(33.0, 33.0, -30.0)),
    ];
    scene(solid(f, SIDE, 1.0), &plates)
}

fn scene(part: Mesh, plates: &[(&str, Point3, Point3)]) -> (World, History) {
    let world = world_with(Some(ImportModel::from_mesh("part", part)), 0.0, 12.0);
    let mut h = History::default();
    let ball = catalog().into_iter().find(|(n, _)| *n == BALL).map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, BALL, ball).expect("tool"));
    for (name, lo, hi) in plates {
        h.execute(&world, ImportModel::from_mesh(name, cube(*lo, *hi)));
    }
    (world, h)
}

fn exclude(world: &World, name: &str) -> AreaControls {
    let shape = BoundaryShape::Picks(pick(name, top_face(world, name, -30.0)));
    AreaControls { extra: vec![ExtraBoundary { mode: BoundaryMode::Exclude, shape }], ..Default::default() }
}

fn ring_finish(area: AreaControls) -> Operation {
    let mut o = finish(SrcRef::Entity("part".into()));
    let OpParams::Finish3D { direction_angle, stepover, tolerance, top_z, bottom_z, .. } = &mut o.params else { panic!("a finish") };
    (*direction_angle, *stepover, *tolerance) = (0.0, Some(0.8), TOL);
    (*top_z, *bottom_z) = (Height::fixed(12.0), Height::fixed(0.0));
    o.area = area;
    o
}

fn path(world: &World, area: AreaControls) -> Toolpath {
    run(world, &ring_finish(area)).expect("the finish generates").0
}

fn arcs(t: &Toolpath) -> Vec<Move> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_some()).copied().collect()
}

/// The arcs of `cut` that are only a part of an arc of `whole`.
fn cut_arcs(cut: &Toolpath, whole: &Toolpath) -> usize {
    let whole = arcs(whole);
    arcs(cut).iter().filter(|m| !whole.contains(m)).count()
}

/// How far the feed moves of `cut` leave the feed moves of `whole`: each
/// point of a move, 20 to a move, against the nearest whole move's curve.
fn off_the_whole_path(cut: &Toolpath, whole: &Toolpath) -> f64 {
    let feeds: Vec<&Move> = whole.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    let mut worst = 0.0_f64;
    for m in cut.moves.iter().filter(|m| m.kind == MoveKind::Feed && !feeds.contains(m)) {
        let pieces = m.segments3(1e-5);
        for (a, b) in pieces.iter().step_by((pieces.len() / 20).max(1)) {
            let p = Point3::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y), 0.5 * (a.z + b.z));
            worst = worst.max(feeds.iter().map(|w| off_move(p, w)).fold(f64::INFINITY, f64::min));
        }
    }
    worst
}

fn off_move(p: Point3, m: &Move) -> f64 {
    let (lo, hi) = (m.from.z.min(m.to.z) - 0.1, m.from.z.max(m.to.z) + 0.1);
    let reach = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) * 2.0 + 1.0;
    if p.z < lo || p.z > hi || (p.x - m.from.x).hypot(p.y - m.from.y) > reach {
        return f64::INFINITY;
    }
    let of = |(a, b): (Point3, Point3)| {
        let (e, w) = (b - a, p - a);
        let l2 = e.x * e.x + e.y * e.y + e.z * e.z;
        let t = if l2 > 0.0 { ((w.x * e.x + w.y * e.y + w.z * e.z) / l2).clamp(0.0, 1.0) } else { 0.0 };
        ((w.x - e.x * t).powi(2) + (w.y - e.y * t).powi(2) + (w.z - e.z * t).powi(2)).sqrt()
    };
    m.segments3(1e-4).into_iter().map(of).fold(f64::INFINITY, f64::min)
}

#[test]
fn a_clipped_finish_stays_on_the_path_it_clips() {
    let (world, mut h) = world_of(dome);
    let whole = path(&world, AreaControls::default());
    // A post through the flank that the finish must not touch.
    h.execute(&world, ImportModel::from_mesh("post", cube(Point3::new(16.0, 11.0, 0.0), Point3::new(17.0, 12.0, 14.0))));
    let do_not_touch = DoNotTouch { picks: pick("post", top_face(&world, "post", 14.0)), clearance: 0.5 };
    let dnt = AreaControls { do_not_touch, ..Default::default() };
    let inside = AreaControls { containment: Some(Containment::Inside), ..Default::default() };
    for (what, area, crosses) in [
        ("an exclude boundary", exclude(&world, "north"), true),
        ("a second one, along Y", exclude(&world, "east"), true),
        ("containment inside", inside, false),
        ("'Do not touch'", dnt, true),
    ] {
        let cut = path(&world, area);
        assert_ne!(cut.moves, whole.moves, "{what} limits the path");
        let off = off_the_whole_path(&cut, &whole);
        assert!(off < 1e-3, "{what}: a feed move leaves the whole path by {off:.4} mm");
        assert!(!crosses || cut_arcs(&cut, &whole) > 0, "{what}: arcs of the rings cross the outline");
    }
}

#[test]
fn a_dome_cut_by_an_exclude_boundary_has_no_gouge_finding() {
    let plate = ("north", Point3::new(-9.0, 20.0 + BALL_R, -31.0), Point3::new(49.0, 49.0, -30.0));
    let (world, mut h) = scene(solid(wide_dome, 80, 0.5), &[plate]);
    let o = ring_finish(AreaControls::default());
    h.execute(&world, CreateOperation::new(&world, "Finish", BALL, o.src.clone(), o.params.clone()).expect("create"));
    for area in [AreaControls::default(), exclude(&world, "north")] {
        h.execute(&world, EditOperationParams::with_area(&world, "Finish", o.params.clone(), area.clone()).expect("area"));
        h.execute(&world, GenerateOperation::new(&world, "Finish").expect("generate"));
        let sim = camcraft_app::stock_sim::simulate_document(&world).expect("judged");
        let limited = !area.is_default();
        assert_eq!(sim.dev.gouge_cells, 0, "limited {limited}: worst {:?} at {:?}", sim.dev.max_gouge, sim.dev.max_gouge_at);
    }
}

#[test]
fn a_limited_finish_does_not_cut_the_corners_of_the_part() {
    let (world, _) = world_of(waves);
    let whole = path(&world, AreaControls::default());
    let cut = path(&world, exclude(&world, "north"));
    // Below every top edge the ball's centre stands a radius off the square.
    let side = SIDE as f64;
    let off = |v: f64| (-v).max(v - side).max(0.0);
    let deepest = |t: &Toolpath| {
        let low = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).flat_map(|m| m.segments3(1e-6));
        let mids = low.map(|(a, b)| (0.5 * (a.x + b.x), 0.5 * (a.y + b.y), a.z.max(b.z)));
        mids.filter(|p| p.2 + BALL_R < 6.4).map(|p| BALL_R - off(p.0).hypot(off(p.1))).fold(0.0, f64::max)
    };
    let (base, got) = (deepest(&whole), deepest(&cut));
    assert!(base < 0.01, "without an area the ball rides the sides: {base:.4} mm into them");
    assert!(got < 0.01, "with the exclude the ball goes {got:.4} mm into the sides");
    // And the corners that the area holds are still cut: each ring's arc
    // round them is there whole.
    let corner = |t: &Toolpath| arcs(t).into_iter().filter(|m| m.from.y < 0.5 && m.to.y < 0.5 && m.from.z + BALL_R < 6.4).collect::<Vec<_>>();
    assert!(corner(&whole).len() >= 4, "the rings round the two corners in arcs");
    let (kept, all) = (corner(&cut), corner(&whole));
    assert!(kept == all, "an arc round a corner inside the area is lost or cut: {} of {} are left", kept.iter().filter(|m| all.contains(m)).count(), all.len());
}

#[test]
fn nothing_is_cut_nearer_to_the_excluded_zone_than_the_ball_radius() {
    let (world, _) = world_of(dome);
    let t = path(&world, exclude(&world, "north"));
    let far = t.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(|m| m.segments3(1e-6)).map(|(a, b)| a.y.max(b.y)).fold(f64::NEG_INFINITY, f64::max);
    assert!(far <= 13.0 + 0.015, "the ball's centre stands at y {far:.4}, past the limit 13");
    assert!(far > 13.0 - 0.01, "and the finish reaches the limit: y {far:.4}");
}
