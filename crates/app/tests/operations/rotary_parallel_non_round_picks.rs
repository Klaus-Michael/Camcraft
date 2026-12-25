//! #7912 (review follow-ups of #7328): two seams of Rotary Parallel on a
//! part that is not a shape of revolution, each pinned through the
//! command that runs it.
//!
//! - Picked faces on the wrap passes are not read yet, so they are
//!   refused by name (`rotary_stated::wrap_picks`); the wrap passes would
//!   otherwise cut the whole part and ignore the picks. A round bar's
//!   picks still pass through to the laid raster.
//! - The radial heights resolver reads Rotary Parallel's own judge
//!   (`rotary_stated::judged_parallel`), not the whole-model gate alone:
//!   stated clearance and retract radii on the elliptical bar resolve as
//!   stated and the program rides them.
//!
//! Provenance: our own fixtures (`rotary_parallel_non_round`) and
//! commands. No vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{CreateOperation, EditOperationParams, History};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, OpParams, RadialHeight, SrcRef, resolve_radial};

use super::{HALF, ellipse, generate, parallel, round, world_of};

/// The refusal's own words (`rotary_stated::wrap_picks`).
const NOT_READ: &str = "picked faces are not read yet";

/// Every face of "bar" off both end caps: the turned wall, one
/// connected group.
fn wall_picks(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "bar").expect("bar");
    let tris = model::facets_of(world, &e).expect("facets");
    let feats = model::features_of(world, &e).expect("features");
    let wall: Vec<GeoSel> = feats
        .faces
        .iter()
        .filter(|f| {
            !f.facets.is_empty()
                && f.facets.iter().all(|&i| {
                    let t = tris[i as usize];
                    [t.a, t.b, t.c].iter().any(|p| (p.x.abs() - HALF).abs() > 1e-6)
                })
        })
        .map(|f| GeoSel { entity: "bar".into(), feature: FeatureSel::Face(f.id) })
        .collect();
    assert!(!wall.is_empty(), "the bar has a wall");
    wall
}

/// The op "RPP" on `world`'s bar, kept to the picked wall faces.
fn picked_op(world: &World, stepover: Option<f64>) {
    let op = CreateOperation::new(world, "RPP", "BN-0600", SrcRef::Selection(wall_picks(world)), parallel(stepover)).expect("create");
    History::default().execute(world, op);
}

/// The generation of op `name`; Err is the refusal.
fn run(world: &World, name: &str) -> Result<(), String> {
    let cmd = camcraft_app::commands::GenerateOperation::new(world, name).map_err(|e| e.to_string())?;
    History::default().execute(world, cmd);
    Ok(())
}

#[test]
fn picked_faces_on_the_wrap_passes_are_refused_by_name() {
    let world = world_of(ellipse(), None);
    picked_op(&world, None);
    let err = run(&world, "RPP").expect_err("the wrap passes cannot keep to picked faces yet");
    assert!(err.contains(NOT_READ) && err.contains("Rotary Parallel"), "the refusal names the kind and the picks: {err}");
}

#[test]
fn a_round_bars_picked_faces_still_pass_through() {
    let world = world_of(round(), Some(1.0));
    picked_op(&world, Some(1.0));
    run(&world, "RPP").unwrap_or_else(|e| panic!("a round bar keeps its picked faces on the laid raster: {e}"));
    let e = model::find_by_name(&world, "RPP").expect("op");
    let path = model::toolpath_of(&world, &e).expect("a cached path").path;
    assert!(!path.notes.iter().any(|n| n.contains("not a shape of revolution")), "the round bar keeps the whole-model judge: {:?}", path.notes);
    assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed), "the picked faces are cut");
}

/// The stated clearance and retract radii, mm from the A line: well
/// clear of the bar's 8 mm reach.
const CLEAR_R: f64 = 20.0;
const RETRACT_R: f64 = 15.0;

#[test]
fn stated_radii_on_an_elliptical_bar_resolve_through_rotary_parallels_judge() {
    let world = world_of(ellipse(), None);
    let mut p = parallel(None);
    if let OpParams::RotaryParallel { clearance_r, retract_r, .. } = &mut p {
        *clearance_r = Some(RadialHeight::absolute(CLEAR_R));
        *retract_r = Some(RadialHeight::absolute(RETRACT_R));
    }
    History::default().execute(&world, EditOperationParams::new(&world, "RP", p.clone()).expect("the radial gate takes the radii"));

    // The resolver the job reads (`job.rs`), on the part the whole-model
    // judge refuses.
    let r = resolve_radial(&world, None, Some(&SrcRef::Entity("bar".into())), &p)
        .unwrap_or_else(|e| panic!("the radii resolve about the stated A line: {e}"));
    assert_eq!((r.clearance, r.retract), (Some(CLEAR_R), Some(RETRACT_R)), "the radii as stated");

    // The posted program rides them: the wrap passes, and no tip stands
    // past the clearance radius while one reaches it.
    let path = generate(&world).unwrap_or_else(|e| panic!("the elliptical bar with stated radii: {e}"));
    assert!(path.notes.iter().any(|n| n.contains("not a shape of revolution")), "the wrap passes: {:?}", path.notes);
    let far = path.moves.iter().map(|m| m.to.y.hypot(m.to.z)).fold(0.0f64, f64::max);
    assert!((far - CLEAR_R).abs() < 1e-6, "the farthest tip stands on the clearance radius {CLEAR_R}: {far:.6}");
}
