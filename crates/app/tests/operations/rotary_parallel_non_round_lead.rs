//! #7479 slice A on Rotary Parallel's wrap passes (#7175/#7328: a part
//! that is not a shape of revolution about the stated A line). The wrap
//! links are radial ball drops, so the tangential lead hook reads them
//! as it reads the laid raster's, and proves each lead against the part
//! itself (the swept-ball read and the tool column), not against a
//! cylinder of revolution.
//!
//! What "right" means here, read independently of the kernel:
//!
//! - with a 2 mm lead, on the elliptical bar and the two-lobe cam, with
//!   no stock to leave and with `S`, leads are written, and every ball
//!   centre of every feed or plunge move, at nine points along its
//!   segment, stands at least `R + s` off the part (the independent
//!   closest point of `rotary_contact`, less a micron): the leads keep
//!   the allowance as the passes do;
//! - with the bar's end cap protected ("Do not touch", #7407) the led
//!   program still generates, and the verify blocks nothing (the
//!   generation proves the whole program against the item after the
//!   hook; a lead that comes too near is left out by name).
//!
//! Provenance: our own fixtures over our own commands; no vendor
//! material.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{EditOperationParams, History, SetOperationDoNotTouch};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{DoNotTouch, FeatureSel, GeoSel, OpParams};

use super::{HALF, R, cam, centre, ellipse, generate, parallel, world_of};
use crate::rotary_contact::nearest_point;

/// The stock to leave the second run reads, mm.
const S: f64 = 0.3;

/// The op "RP" on `mesh` with a 2 mm tangential lead and the stock to leave `s`.
fn led(mesh: Vec<Triangle>, s: f64) -> World {
    let world = world_of(mesh, None);
    let mut p = parallel(None);
    if let OpParams::RotaryParallel { pass_lead, stock_to_leave, .. } = &mut p {
        (*pass_lead, *stock_to_leave) = (RotaryLead::Tangential { radius: 2.0 }, s);
    }
    History::default().execute(&world, EditOperationParams::new(&world, "RP", p).expect("edit"));
    world
}

/// The lead summary's lead-in count.
fn lead_ins(path: &Toolpath) -> usize {
    let n = path.notes.iter().find(|n| n.contains("tangential leads of 2.000 mm")).expect("the lead summary");
    n.split(" - ").nth(1).and_then(|t| t.split(' ').next()).and_then(|v| v.parse().ok()).expect("a count")
}

#[test]
fn the_wrap_leads_keep_the_ball_and_the_stock_to_leave_off_the_part() {
    for (name, mesh) in [("ellipse", ellipse()), ("cam", cam())] {
        for s in [0.0, S] {
            let path = generate(&led(mesh.clone(), s)).unwrap_or_else(|e| panic!("{name} s = {s}: {e}"));
            assert!(path.notes.iter().any(|n| n.contains("not a shape of revolution")), "{name}: the wrap passes: {:?}", path.notes);
            assert!(lead_ins(&path) > 0, "{name} s = {s}: leads are written: {:?}", path.notes);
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
                        assert!(d >= R + s - 1e-6, "{name} s = {s}: a swept ball centre {d:.6} mm off the part, inside R + s, at {q:?}");
                    }
                }
                prev = Some(c);
            }
        }
    }
}

#[test]
fn the_wrap_leads_with_a_protected_end_cap_generate_and_verify() {
    for s in [0.0, S] {
        let world = led(ellipse(), s);
        let e = model::find_by_name(&world, "bar").expect("bar");
        let tris = model::facets_of(&world, &e).expect("facets");
        let cap: Vec<GeoSel> = model::features_of(&world, &e)
            .expect("features")
            .faces
            .iter()
            .filter(|f| !f.facets.is_empty() && f.facets.iter().all(|&i| [tris[i as usize].a, tris[i as usize].b, tris[i as usize].c].iter().all(|p| (p.x - HALF).abs() < 1e-6)))
            .map(|f| GeoSel { entity: "bar".into(), feature: FeatureSel::Face(f.id) })
            .collect();
        assert_eq!(cap.len(), 1, "one end cap at x {HALF}");
        let dnt = DoNotTouch { clearance: 0.5, picks: cap };
        History::default().execute(&world, SetOperationDoNotTouch::new(&world, "RP", dnt).expect("the kind takes 'Do not touch'"));
        let path = generate(&world).unwrap_or_else(|e| panic!("s = {s}: the led program keeps clear of the cap: {e}"));
        assert!(lead_ins(&path) > 0, "s = {s}: leads are written: {:?}", path.notes);
        let refused: Vec<_> = path.notes.iter().filter(|n| n.contains("keeps its") && n.contains("Do not touch")).collect();
        assert!(refused.iter().all(|n| n.contains("'Do not touch' bar")), "a refusal names the item: {refused:?}");
    }
}
