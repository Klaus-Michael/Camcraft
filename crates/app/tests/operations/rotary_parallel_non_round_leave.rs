//! #7175 with #7409: Rotary Parallel's stock to leave on a part that is
//! not a shape of revolution about the stated A line (the wrap passes).
//!
//! What "right" means here, read independently of the kernel:
//!
//! - at 0 the user path takes the leave entry's 0 arm, the wrap kernel
//!   itself: the wrap passes' own note and no leave note (every other
//!   way out of the entry states the leave). That arm is
//!   `rotary_parallel_wrap` bit for bit: the motion pin
//!   `rotary_leave::zero_is_the_wrap_passes_themselves` compares the
//!   two in one run, so no host's constant is read;
//! - at `S` every feed move's ball centre, at nine points along its
//!   segment, stands at least the ball radius plus `S` off the part (the
//!   independent closest point of `rotary_contact`, less a micron);
//! - the side wall is finished to `S`: every side-wall facet centroid
//!   has a swept ball centre within `R + S + LEFT`;
//! - the verify, judging against the part grown by `S`, blocks nothing;
//! - a stated stepover past the REAL ball's diameter is refused, though
//!   the grown ball would carry it.
//!
//! Provenance: our own fixtures; the grown-ball reading is #7409's.

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{EditOperationParams, History};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::OpParams;

use crate::rotary_contact::nearest_point;
use super::{HALF, LEFT, R, cam, centre, ellipse, generate, parallel, rounded_square, seg_dist, world_of};

/// The stock to leave the pins read, mm.
const S: f64 = 0.3;

/// The op "RP" on `mesh` with `stepover` and the stock to leave `s`.
fn world_with(mesh: Vec<Triangle>, stepover: Option<f64>, s: f64) -> World {
    let world = world_of(mesh, stepover);
    let mut p = parallel(stepover);
    if let OpParams::RotaryParallel { stock_to_leave, .. } = &mut p {
        *stock_to_leave = s;
    }
    History::default().execute(&world, EditOperationParams::new(&world, "RP", p).expect("edit"));
    world
}

#[test]
fn no_stock_to_leave_takes_the_wrap_passes_as_they_are() {
    for (name, mesh) in [("ellipse", ellipse()), ("cam", cam())] {
        let path = generate(&world_with(mesh, None, 0.0)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(path.notes.iter().any(|n| n.contains("not a shape of revolution")), "{name}: the wrap passes: {:?}", path.notes);
        assert!(!path.notes.iter().any(|n| n.contains("stock to leave")), "{name}: 0 is the kind as it was: {:?}", path.notes);
    }
}

/// The shape's finish with the stock to leave, read independently of
/// the kernel; returns the most stock left past `S` on the side wall.
fn leaves_s_all_round(name: &str, mesh: Vec<Triangle>) -> f64 {
    let path = generate(&world_with(mesh.clone(), None, S)).unwrap_or_else(|e| panic!("{name}: the stated A line must carry the part: {e}"));
    assert!(path.notes.iter().any(|n| n.contains("0.300 mm stock to leave")), "{name}: the leave is stated: {:?}", path.notes);
    let solid = Mesh::from_facets(mesh.clone());
    let mut cuts: Vec<(Point3, Point3)> = Vec::new();
    let mut prev: Option<Point3> = None;
    for m in &path.moves {
        let c = centre(m.to, m.axis);
        if m.kind == MoveKind::Feed {
            let p = prev.unwrap_or(c);
            for k in 0..=8 {
                let t = f64::from(k) / 8.0;
                let q = Point3::new(p.x + (c.x - p.x) * t, p.y + (c.y - p.y) * t, p.z + (c.z - p.z) * t);
                let n = nearest_point(&solid, q);
                let d = ((q.x - n.x).powi(2) + (q.y - n.y).powi(2) + (q.z - n.z).powi(2)).sqrt();
                assert!(d >= R + S - 1e-6, "{name}: a swept ball centre {d:.6} mm off the part, inside R + S, at {q:?}");
            }
            cuts.push((p, c));
        }
        prev = Some(c);
    }
    assert!(cuts.len() > 40, "{name}: only {} cuts", cuts.len());
    let mut worst = 0.0f64;
    for t in &mesh {
        let p = Point3::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0, (t.a.z + t.b.z + t.c.z) / 3.0);
        let on_wall = (t.a.x - t.b.x).abs() > 1e-9 || (t.a.x - t.c.x).abs() > 1e-9;
        if !on_wall || p.x.abs() > HALF - R - S - 0.5 {
            continue;
        }
        let near = cuts.iter().map(|&(a, b)| seg_dist(p, a, b)).fold(f64::INFINITY, f64::min);
        worst = worst.max(near - R - S);
    }
    assert!(worst <= LEFT, "{name}: the finish leaves {worst:.4} mm past the stock to leave on the side wall (over {LEFT})");
    worst
}

#[test]
fn the_wrap_passes_leave_the_stock_on_an_elliptical_bar() {
    let left = leaves_s_all_round("ellipse", ellipse());
    eprintln!("ellipse: the most stock left past {S} mm is {left:.4} mm");
}

#[test]
fn the_wrap_passes_leave_the_stock_on_a_two_lobe_cam() {
    let left = leaves_s_all_round("cam", cam());
    eprintln!("cam: the most stock left past {S} mm is {left:.4} mm");
}

#[test]
fn the_wrap_passes_leave_the_stock_on_a_rounded_square_bar() {
    let left = leaves_s_all_round("rounded square", rounded_square());
    eprintln!("rounded square: the most stock left past {S} mm is {left:.4} mm");
}

#[test]
fn a_stepover_past_the_real_ball_is_refused_with_the_stock_to_leave() {
    // 6.2 mm: past the BN-0600's 6 mm diameter, under the grown 6.6 mm.
    let err = generate(&world_with(ellipse(), Some(6.2), S)).expect_err("a stepover past the real ball's diameter is refused");
    assert!(err.contains("scallop ceiling"), "refused by name: {err}");
}

#[test]
fn the_stock_to_leave_keeps_the_real_balls_stepover() {
    // The wrap passes' default spends the tolerance less the 0.01 mm
    // chord margin on the cusp of the REAL ball (radius R); the ball
    // grown by the leave must not widen the passes.
    let real = camcraft_app::finishing3d::scallop_stepover(R, LEFT - 0.01);
    let by_default = generate(&world_with(ellipse(), None, S)).expect("default stepover");
    let stated = generate(&world_with(ellipse(), Some(real), S)).expect("stated stepover");
    // Both programs of this run, compared whole: no host's constant.
    assert!(by_default == stated, "the default stepover with the stock to leave is the real ball's {real:.4} mm");
}

/// #7472 with #7175: a stepdown on the wrap passes is refused by name -
/// the ladder's levels are proved over a solid of revolution only - and
/// never dropped for the one pass.
#[test]
fn a_stepdown_on_the_wrap_passes_is_refused_by_name() {
    let world = world_of(ellipse(), None);
    let mut p = parallel(None);
    if let OpParams::RotaryParallel { stepdown, .. } = &mut p {
        *stepdown = Some(1.0);
    }
    History::default().execute(&world, EditOperationParams::new(&world, "RP", p).expect("the door takes a stepdown"));
    let why = generate(&world).expect_err("a stepdown on a part that is no revolve is refused");
    assert!(
        why.contains("Rotary Parallel: a stepdown cuts radial levels of a part that turns about its axis, and this part is no revolve"),
        "{why}"
    );
}
