//! The unsafe multi-axis example of the User Guide (#7770, #2078): its post
//! is refused for the collisions that the guide names, and not for a stale
//! machine copy or a shared work offset.
//!
//! Gate map: covers app::posting (the program gate), app::machine,
//! app::model, app::project, app::commands (GenerateOperation).
//!
//! Provenance: our own example project and program gate.

use camcraft_app::commands::{GenerateOperation, History};
use camcraft_app::{machine, model, posting, project};
use std::path::Path;

#[test]
fn the_unsafe_guide_example_is_refused_for_its_collisions() {
    let world = camcraft_app::world::new_world();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/guide-multiaxis.camproj");
    let notes = project::load_noted(&world, &path).expect("the guide project loads");
    assert!(notes.is_empty(), "{notes:?}");

    // The saved machine is the shipped file as it reads today: the example
    // had a copy from before the file reader kept which rotary carries which.
    let text = posting::builtin_machine_text("Tilt-head 5-axis").expect("shipped machine");
    let shipped = machine::parse_mch(text).expect("the shipped machine parses");
    let checks = posting::machine_checks(&world);
    assert!(!checks.is_empty(), "the example mounts a machine");
    for (saved, _) in &checks {
        assert_eq!(saved.axes, shipped.axes, "the saved machine is a stale copy: write the example again");
    }

    let mut h = History::default();
    for name in ["Swarf1", "Indexed Face1"] {
        h.execute(&world, GenerateOperation::new(&world, name).expect("the operation generates"));
        let op = model::find_by_name(&world, name).expect("the operation is in the project");
        let path = model::toolpath_of(&world, &op).expect("the operation has a path");
        assert!(!path.warnings.is_empty(), "{name} is the guide's unsafe example");
    }

    assert_eq!(posting::verification_gate(&world), Vec::<String>::new(), "no refusal hides the collisions");
    let out = std::env::temp_dir().join(format!("camcraft-guide-multiaxis-{}.nc", std::process::id()));
    let why = posting::post_mounts(&world, &out).expect_err("an unsafe example never posts");
    for named in ["Swarf1: shank/holder at moves", "collides with the part", "rapid moves"] {
        assert!(why.contains(named), "the refusal names {named:?}: {why}");
    }
    for hidden in ["limit problem", "G54"] {
        assert!(!why.contains(hidden), "{hidden:?} is not the cause: {why}");
    }
    assert!(!out.exists(), "a refusal writes no program");
}
