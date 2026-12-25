//! #4895 step b5, law `trochoidal_recipe` (control 3): the T pocket of control
//! 2 by edge walking (`docs/design/path-kernel-k0-rev3.md` 6.3,
//! `docs/decisions/4895-control3-setup.md`): S at X0 Y28 (a pick), the helix
//! D6 at 3 deg, the opening spiral with the cap 20, the corner round R2.
//!
//! The reading on this head (#7646): the distance stage (b1) gives the fronts of the
//! T (its law `distance_gaps`), so the recipe runs the opening, the entry, the
//! distance field and the branch order; then the hairpin stage (b3) refuses the
//! strokes by name, `HAIRPIN_NO_ROOM`, at the place that the refusal gives. Control 3
//! does not pass yet: that is a true rule of the far corner of the bar, not a gap
//! of a stage (`docs/decisions/7656-hairpin-t-room.md`, law `hairpin_t_room`).
//! This law pins the refusal, so a stage that starts to pass the T turns it red
//! and the control 3 laws of the strokes are written then.

use super::boundary_field::p;
use super::finish_lap::t_pocket;
use super::trochoidal_recipe::{recipe, refused, setup};
use camcraft_pathkernel::Stage;
use camcraft_pathkernel::hairpin::HAIRPIN_NO_ROOM;

#[test]
fn trochoidal_recipe_control_3_t_pocket_is_refused_by_the_hairpin_stage_by_name() {
    let s = setup(t_pocket(), vec![], p(0.0, 28.0));
    let e = refused(&recipe(&s, 2.0));
    assert_eq!((e.stage(), e.reason()), (Stage::Hairpin, HAIRPIN_NO_ROOM), "{}", e.text());
    let at = e.refusal().place().expect("the refusal names its place");
    assert!(at.x > 40.0 && (at.y - 45.8).abs() <= 1e-6, "the far corner of the bar: {at:?}");
    // The refusal is the stage's own: the opening, the entry, the fronts and the order ran before it.
    assert!(e.refusal().fix_text().is_some());
}
