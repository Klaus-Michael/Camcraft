//! #1449, the open part read on #6483: a 2D Pocket whose end mill is not
//! centre-cutting goes straight down a hole that a Drill ahead proved
//! open, as a centre-cutting one does. The proof opens the tool's whole
//! disc plus its clearance to the hole's floor, so the plunge cuts no
//! material. The checks stay on: the stock simulation sees the drilled
//! hole and stays silent, and the program posts the plunge.
//!
//! Gate map (#1449): covers camcraft_motion::machining2d (predrilled,
//! descent) through app::operation (the Pocket arm of generate).
//! Provenance: our own fixtures; no vendor material consulted.

use super::super::*;

/// The world of the parent suite with `EM-0400-NC`: the Ø4 end mill of
/// the catalog, not centre-cutting.
fn world_nc() -> (World, History) {
    let (world, mut h) = world();
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    tool.center_cutting = false;
    h.execute(&world, AddTool::new(&world, "EM-0400-NC", tool).expect("tool"));
    (world, h)
}

#[test]
fn a_tool_that_is_not_centre_cutting_plunges_down_a_drilled_hole_and_posts() {
    let (world, mut h) = world_nc();
    // DR-0600 to Z 5: full Ø6 by Z 6.8, far under the floor at Z 12.
    create(&world, &mut h, "D1", "DR-0600", drill(5.0, 3.0));
    generate(&world, &mut h, "D1");
    create(&world, &mut h, "P1", "EM-0400-NC", pocket(true));
    // `generate` asserts the verification is silent.
    let t = generate(&world, &mut h, "P1");
    assert_eq!(centre_plunges(&t), vec![16.0, FLOOR], "{:?}", t.notes);
    assert!([16.0, FLOOR].iter().all(|&z| first_entry_is_plunge(&t, z)), "{:?}", t.notes);
    assert_eq!(helix_moves(&t), 0, "no helix where the hole serves: {:?}", t.notes);
    assert!(noted(&t, "down the pre-drilled hole at (0.000, 0.000)"), "{:?}", t.notes);
    assert!(!noted(&t, "not centre-cutting"), "{:?}", t.notes);
    let nc = std::env::temp_dir().join(format!("camcraft-predrilled-nc-{}.nc", std::process::id()));
    let text = posting::post_script(&world, &nc, FANUC).map(|p| p.program).unwrap_or_else(|e| panic!("posts: {e}"));
    let _ = std::fs::remove_file(&nc);
    assert!(text.lines().map(str::trim).any(|l| l == "G01 X0. Y0. Z12. F200."), "the plunge down the hole to the floor\n{text}");
}

#[test]
fn without_the_drill_a_tool_that_is_not_centre_cutting_never_plunges() {
    // The control: no hole ahead, so nothing opens the column - the helix.
    let (world, mut h) = world_nc();
    create(&world, &mut h, "P1", "EM-0400-NC", pocket(true));
    let t = generate(&world, &mut h, "P1");
    assert!(centre_plunges(&t).is_empty(), "{:?}", t.notes);
    assert!(helix_moves(&t) > 0, "{:?}", t.notes);
    assert!(noted(&t, "no drilling operation ahead"), "{:?}", t.notes);
}
