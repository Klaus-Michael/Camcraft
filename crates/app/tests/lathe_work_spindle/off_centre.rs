//! A drill off centre on the meridian, refused by name (moved out of
//! `lathe_work_spindle.rs` by the 400-line law; a pure move).
//!
//! Provenance: our own tests; that a lathe drills on centre with the
//! work turning is general handbook practice. No vendor material.

use super::*;

#[test]
fn a_drill_off_centre_on_the_meridian_is_refused_by_name() {
    // A hole at X 6 Y 0: on the meridian, so the post's own "milling
    // work" check does not see it - a drill standing still 6 mm off a
    // turning work's axis would cut a ring, not a hole.
    let (world, mut h) = world_with(StockShape::Box { dx: 24.0, dy: 24.0, dz: 40.0 }, -20.0, true);
    let cmd = CreateOperation::new(&world, "D2", "DR-0400", SrcRef::Entity("bar".into()), drill(6.0, 0.0));
    h.execute(&world, cmd.expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "D2").expect("generate"));
    let dir = scratch("offcentre");
    let why = posting::post_script(&world, &dir.join("d.nc"), FANUC_LATHE).expect_err("an off-centre hole on a lathe post");
    assert!(why.starts_with("D2: a Drill operation would be posted on the work spindle with a hole off the spindle axis (X6.000 Y0.000 from the work offset)"), "{why}");
    assert!(why.contains("only right for a hole on the spindle axis"), "{why}");
    assert!(files_in(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
