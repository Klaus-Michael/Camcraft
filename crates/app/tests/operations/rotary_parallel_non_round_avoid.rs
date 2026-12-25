//! #7175 with #7407: "Do not touch" on Rotary Parallel's wrap passes (a
//! part that is not a shape of revolution about the stated A line).
//! The wrap passes are the Rotary Guided kernel's, so they keep clear as
//! Rotary Guided does: a pass stops short of a protected item and goes
//! on after it, and a link that comes too near one is refused by name.
//!
//! What "right" means here, read independently of the kernel, on the
//! elliptical bar with its end cap at x 16 protected:
//!
//! - with no stock to leave and with `S`, no ball centre of the program
//!   (each posed move's end and nine points on the chord to it) comes
//!   within the ball radius plus the clearance plus the stock to leave
//!   of the cap, by the plain point-to-facet distance;
//! - the same op with nothing protected does come inside that distance,
//!   so the pin reads a real trim;
//! - the notes name the item, and the verify blocks nothing.
//!
//! Provenance: our own fixtures over our own commands; no vendor
//! material.

use flecs_ecs::prelude::World;

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{EditOperationParams, History, SetOperationDoNotTouch};
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{DoNotTouch, FeatureSel, GeoSel, OpParams};
use camcraft_app::stock_sim::dist_seg_tri;

use super::{HALF, R, centre, ellipse, generate, parallel, world_of};

/// The clearance of the protected cap, mm.
const CLEAR: f64 = 0.5;
/// The stock to leave the second run reads, mm.
const S: f64 = 0.3;

/// The op "RP" on the elliptical bar with the stock to leave `s`.
fn world_with(s: f64) -> World {
    let world = world_of(ellipse(), None);
    let mut p = parallel(None);
    if let OpParams::RotaryParallel { stock_to_leave, .. } = &mut p {
        *stock_to_leave = s;
    }
    History::default().execute(&world, EditOperationParams::new(&world, "RP", p).expect("edit"));
    world
}

/// The bar's end cap at x 16: its pick and its facets.
fn end_cap(world: &World) -> (GeoSel, Vec<Triangle>) {
    let e = model::find_by_name(world, "bar").expect("bar");
    let tris = model::facets_of(world, &e).expect("facets");
    let feats = model::features_of(world, &e).expect("features");
    let caps: Vec<_> = feats
        .faces
        .iter()
        .filter_map(|f| {
            let ts: Vec<Triangle> = f.facets.iter().map(|&i| tris[i as usize]).collect();
            (!ts.is_empty() && ts.iter().all(|t| [t.a, t.b, t.c].iter().all(|p| (p.x - HALF).abs() < 1e-6)))
                .then(|| (GeoSel { entity: "bar".into(), feature: FeatureSel::Face(f.id) }, ts))
        })
        .collect();
    assert_eq!(caps.len(), 1, "one end cap at x {HALF}");
    caps.into_iter().next().expect("the cap")
}

/// The nearest any ball centre of `path` comes to `cap`: each posed
/// move's end, and nine points on the straight chord from the centre
/// before.
fn nearest(path: &Toolpath, cap: &[Triangle]) -> f64 {
    let d = |c: Point3| cap.iter().map(|t| dist_seg_tri(c, c, t)).fold(f64::INFINITY, f64::min);
    let mut best = f64::INFINITY;
    let mut prev: Option<Point3> = None;
    for m in path.moves.iter().filter(|m| m.axis.is_some()) {
        let c = centre(m.to, m.axis);
        if let Some(p) = prev {
            for i in 1..10 {
                let t = f64::from(i) / 10.0;
                best = best.min(d(Point3::new(p.x + (c.x - p.x) * t, p.y + (c.y - p.y) * t, p.z + (c.z - p.z) * t)));
            }
        }
        best = best.min(d(c));
        prev = Some(c);
    }
    best
}

#[test]
fn the_wrap_passes_keep_clear_of_a_protected_end_cap() {
    for s in [0.0, S] {
        let world = world_with(s);
        let (pick, cap) = end_cap(&world);
        let keep = R + CLEAR + s;
        let plain = generate(&world).unwrap_or_else(|e| panic!("{s}: the plain wrap passes: {e}"));
        assert!(plain.notes.iter().any(|n| n.contains("not a shape of revolution")), "{s}: the wrap passes: {:?}", plain.notes);
        let near = nearest(&plain, &cap);
        assert!(near < keep, "{s}: the plain program must come inside {keep:.3} mm of the cap to make the pin real (nearest {near:.4})");

        let dnt = DoNotTouch { clearance: CLEAR, picks: vec![pick] };
        History::default().execute(&world, SetOperationDoNotTouch::new(&world, "RP", dnt).expect("Rotary Parallel takes 'Do not touch'"));
        let kept = generate(&world).unwrap_or_else(|e| panic!("{s}: the wrap passes kept clear: {e}"));
        assert!(kept.notes.iter().any(|n| n.contains("not a shape of revolution")), "{s}: still the wrap passes: {:?}", kept.notes);
        assert!(kept.notes.iter().any(|n| n.starts_with("Rotary Parallel:") && n.contains("'Do not touch'")), "{s}: the item is named: {:?}", kept.notes);
        let near = nearest(&kept, &cap);
        assert!(near >= keep - 1e-6, "{s}: a ball centre comes {near:.4} mm from the protected cap, inside {keep:.3}");
    }
}
