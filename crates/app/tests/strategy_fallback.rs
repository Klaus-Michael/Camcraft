//! Issue #3035: an Adaptive operation whose planner hands an area to the
//! Offset rings says so as a toolpath warning, not only in the notes. The
//! op reports `warnings` > 0, the text counts the areas, and the post is
//! not held (the rings are verified like any other path). The fixture is
//! the cheap channel of `shoulder_adaptive`: the band round the user's
//! "Milling-test" part, which the planner refuses as too narrow and long.
//! #3380: the same fallback in a 3+2 setup (a tilt index, the tilted arm
//! of `generate`) warns too, at a move of the returned world path.
//!
//! Gate map: covers app::operation (generate), sim::verify (the
//! StrategyFallback warning).
//! Provenance: our own regression of the QA report; no vendor material
//! consulted.

mod area_support;

use area_support::*;
use camcraft_app::operation::{HeightReference, Tilt};

fn channel_job() -> (Toolpath, Vec<camcraft_app::verify::Warning>) {
    channel_job_tilted(None)
}

fn channel_job_tilted(tilt: Option<Tilt>) -> (Toolpath, Vec<camcraft_app::verify::Warning>) {
    let world = new_world();
    let mut h = History::default();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/Milling-test.step");
    let imp = ImportModel::new(&path).expect("the user's STEP imports");
    let name = imp.name().to_string();
    h.execute(&world, imp);
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    // #5448: the one level is 25 mm deep; a 22 mm flute leaves the shank in the band's wall above it.
    let tool = camcraft_app::tools::Tool { flute_len: 30.0, ..tool };
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let mut p = operation::retype_params(&pocket(20.0, -5.0), OpType::Adaptive2D.ordinal());
    if let OpParams::Adaptive2D { top_z, bottom_z, stepdown, tilt: t, .. } = &mut p {
        *t = tilt;
        *top_z = Height::fixed(20.0);
        *bottom_z = Height { reference: HeightReference::BottomOfSelection, offset: 0.0 };
        *stepdown = 25.0; // one level: the debug lane stays fast
    }
    // #3380: a tilted index takes a whole model, not a picked face
    // ("a tilted plane cannot yet index a picked selection").
    let src = if tilt.is_some() { SrcRef::Entity(name.clone()) } else { sel(&name, top_face(&world, &name, -5.0)) };
    let a = AreaControls { containment: Some(Containment::Outside), extension: 4.0, ..Default::default() };
    operation::generate(&world, &op(src, p, a), "").expect("generates")
}

#[test]
fn an_adaptive_fallback_to_offset_rings_is_a_warning() {
    let (t, warns) = channel_job();
    let fell = t.notes.iter().filter(|n| n.contains(" - Offset rings cut ") && n.ends_with(" instead")).count();
    assert_eq!(fell, 1, "the fixture falls back once: {:?}", t.notes);
    let texts: Vec<String> = warns.iter().map(ToString::to_string).collect();
    let fallback: Vec<&camcraft_app::verify::Warning> =
        warns.iter().filter(|w| w.to_string().contains("Offset rings")).collect();
    assert_eq!(fallback.len(), 1, "one fallback warning: {texts:?}\nnotes {:?}", t.notes);
    let text = fallback[0].to_string();
    assert!(text.contains("1 area") && text.contains("Adaptive"), "{text}");
    // #3542: the Adaptive text does not change, byte for byte.
    let at = t.moves.iter().position(|m| m.kind != camcraft_app::cl::MoveKind::Rapid).unwrap_or(0);
    assert_eq!(
        text,
        format!("Adaptive fell back to Offset rings on 1 area from move {at}: the notes name each one and why (the post is not held: the rings are verified)")
    );
    assert!(!fallback[0].blocks_post(), "the rings are verified; the post is not held: {text}");
    assert_eq!(warns.len(), 1, "no other warning: {texts:?}");
}

/// #3380: an index that keeps the part where it is (A 0, B 0) still takes
/// the tilted arm of `generate` (`Tilt::frame` is `Some`), on the whole
/// model (a tilted index refuses a picked face). Before the fix that arm
/// wrote the rings note but no warning (mutation: without the fix line the
/// warning list is empty). The warning's move index
/// is read on the returned (world) path, whose arcs the tilt chords.
#[test]
fn an_adaptive_fallback_in_a_tilted_setup_is_a_warning_too() {
    let tilt = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3] };
    assert!(tilt.frame().is_some(), "A 0 B 0 is a tilt frame: the job runs the tilted arm");
    let (t, warns) = channel_job_tilted(Some(tilt));
    let fell = t.notes.iter().filter(|n| n.contains(" - Offset rings cut ") && n.ends_with(" instead")).count();
    assert_eq!(fell, 1, "the tilted job falls back once, as the upright one: {:?}", t.notes);
    let texts: Vec<String> = warns.iter().map(ToString::to_string).collect();
    let fallback: Vec<&camcraft_app::verify::Warning> =
        warns.iter().filter(|w| w.to_string().contains("Offset rings")).collect();
    assert_eq!(fallback.len(), 1, "the tilted arm warns once: {texts:?}\nnotes {:?}", t.notes);
    let at = t.moves.iter().position(|m| m.kind != camcraft_app::cl::MoveKind::Rapid).unwrap_or(0);
    assert_eq!(
        fallback[0].to_string(),
        format!("Adaptive fell back to Offset rings on 1 area from move {at}: the notes name each one and why (the post is not held: the rings are verified)")
    );
    assert!(!fallback[0].blocks_post(), "advisory in a tilted setup too");
}
