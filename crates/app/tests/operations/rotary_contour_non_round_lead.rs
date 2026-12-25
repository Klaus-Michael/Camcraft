//! #7479 slice A on Rotary Contour's rings (#7175 slice 2, merged to
//! main beside this PR: a part that is not a shape of revolution about
//! the stated A line). The ring links are radial ball drops, so the
//! tangential lead hook reads them as it reads the wrap passes, and
//! proves each lead against the part itself (the swept-ball read and the
//! tool column).
//!
//! What "right" means here, read independently of the kernel:
//!
//! - with a 2 mm lead, on the elliptical bar and the two-lobe cam, the
//!   program generates with no blocking warning, the lead summary is
//!   stated, and every ball centre of every feed or plunge move, at nine
//!   points along its segment, stands at least the ball radius off the
//!   part (the independent closest point of `rotary_contact`, less a
//!   micron): the leads keep off the part as the rings do;
//! - with the lead off (the default) the rings state no lead summary:
//!   the hook hands the path back untouched.
//!
//! Provenance: our own fixtures over our own commands; no vendor
//! material.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{EditOperationParams, History};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::OpParams;

use super::{R, cam, centre, contour, ellipse, generate, world_of};
use crate::rotary_contact::nearest_point;

/// The op "RC" on `mesh` with a 2 mm tangential lead.
fn led(mesh: Vec<Triangle>) -> World {
    let world = world_of(mesh);
    let mut p = contour();
    if let OpParams::RotaryContour { pass_lead, .. } = &mut p {
        *pass_lead = RotaryLead::Tangential { radius: 2.0 };
    }
    History::default().execute(&world, EditOperationParams::new(&world, "RC", p).expect("edit"));
    world
}

/// The lead summary's lead-in count.
fn lead_ins(path: &Toolpath) -> usize {
    let n = path.notes.iter().find(|n| n.contains("tangential leads of 2.000 mm")).expect("the lead summary");
    n.split(" - ").nth(1).and_then(|t| t.split(' ').next()).and_then(|v| v.parse().ok()).expect("a count")
}

#[test]
fn the_ring_leads_keep_the_ball_off_the_part() {
    for (name, mesh) in [("ellipse", ellipse()), ("cam", cam())] {
        let path = generate(&led(mesh.clone())).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(path.notes.iter().any(|n| n.contains("not a shape of revolution")), "{name}: the rings: {:?}", path.notes);
        assert!(lead_ins(&path) > 0, "{name}: leads are written: {:?}", path.notes);
        let solid = Mesh::from_facets(mesh.clone());
        let mut prev: Option<Point3> = None;
        for m in &path.moves {
            let c = centre(m.to, m.axis);
            if matches!(m.kind, MoveKind::Feed | MoveKind::Plunge) {
                let p = prev.unwrap_or(c);
                for k in 0..=8 {
                    let t = f64::from(k) / 8.0;
                    let q = Point3::new(p.x + (c.x - p.x) * t, p.y + (c.y - p.y) * t, p.z + (c.z - p.z) * t);
                    let n = nearest_point(&solid, q);
                    let d = ((q.x - n.x).powi(2) + (q.y - n.y).powi(2) + (q.z - n.z).powi(2)).sqrt();
                    assert!(d >= R - 1e-6, "{name}: a swept ball centre {d:.6} mm off the part, inside R, at {q:?}");
                }
            }
            prev = Some(c);
        }
    }
}

#[test]
fn the_rings_with_the_lead_off_keep_their_program() {
    let off = generate(&world_of(ellipse())).expect("off");
    assert!(off.notes.iter().all(|n| !n.contains("tangential leads")), "{:?}", off.notes);
}
