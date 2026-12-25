//! #7148: a job kept in one spindle belt range. The Tormach post option
//! `spindleRange` is set by the post-options command; verify warns,
//! without blocking, for each operation whose speed falls outside the
//! chosen range of the setup's machine, and the post still writes.

use std::collections::BTreeMap;

use camcraft_app::commands::{EditOperationParams, SetPostScriptOptions};
use camcraft_app::post::options::OptionValue;

use super::*;

const TORMACH: &str = "Tormach PathPilot";

fn belt_warnings(world: &World) -> Vec<String> {
    posting::verification_report(world)
        .warnings
        .into_iter()
        .filter(|w| w.kind == posting::belt_range::KIND)
        .map(|w| format!("{}: {}", w.op, w.message))
        .collect()
}

#[test]
fn a_speed_below_the_chosen_belt_range_is_a_verify_warning() {
    let world = new_world();
    let mut history = History::default();
    box_stock(&world, &mut history, 60.0, 60.0, 20.0);
    add_tool(&world, &mut history, "EM-0400-2FL");
    history.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let mch = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/machines/tormach-770mx.mch"))
        .expect("the 770MX file");
    let m = camcraft_app::machine::parse_mch(&mch).expect("parses");
    assert_eq!(m.spindle_ranges, [(175.0, 3250.0), (525.0, 10000.0)]);
    history.execute(&world, LoadMachine::new(&world, "tormach-770mx.mch".into(), Some(m)).expect("loads"));
    history.execute(&world, SelectPost::new(&world, PostRef::Named(TORMACH.into())).expect("selects"));
    history.execute(
        &world,
        CreateOperation::with_spindle_rpm(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params(), Some(400.0), false)
            .expect("create Face1"),
    );
    history.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen"));
    // No range chosen: 400 rpm is inside the machine's 175-10000, no warning (the issue's repro).
    assert!(belt_warnings(&world).is_empty(), "{:?}", belt_warnings(&world));

    let post = PostRef::Named(TORMACH.into());
    let high = BTreeMap::from([("spindleRange".to_owned(), OptionValue::Str("high".into()))]);
    history.execute(&world, SetPostScriptOptions::for_post(&world, &post, high).expect("the option is declared"));
    let report = posting::verification_report(&world);
    assert_eq!(
        belt_warnings(&world),
        ["Face1: spindle 400 rpm is below the HIGH belt range minimum of 525 rpm"],
        "{report:?}"
    );
    assert!(!report.problems.iter().any(|p| p.contains("belt range")), "a warning, never a problem: {:?}", report.problems);

    // Inside the chosen range: no warning.
    history.execute(&world, EditOperationParams::with_spindle_rpm(&world, "Face1", Some(2500.0)).expect("rpm"));
    assert!(belt_warnings(&world).is_empty(), "{:?}", belt_warnings(&world));

    // A value outside the declared choices is refused by the command.
    let odd = BTreeMap::from([("spindleRange".to_owned(), OptionValue::Str("middle".into()))]);
    assert!(SetPostScriptOptions::for_post(&world, &post, odd).is_err());
}

#[test]
fn the_chosen_range_is_the_lowest_or_the_highest_by_name() {
    use posting::belt_range::{chosen, outside};
    let two = [(175.0, 3250.0), (525.0, 10000.0)];
    assert_eq!(chosen(&two, "high"), Some(((525.0, 10000.0), "HIGH".to_owned())));
    assert_eq!(chosen(&two, "low"), Some(((175.0, 3250.0), "LOW".to_owned())));
    assert_eq!(chosen(&two, "any"), None);
    assert_eq!(chosen(&two[..1], "high"), None, "one range has no belt");
    let three = [(500.0, 2000.0), (100.0, 900.0), (1500.0, 6000.0)];
    assert_eq!(chosen(&three, "low"), Some(((100.0, 900.0), "100-900 rpm".to_owned())));
    assert_eq!(
        outside(8000.0, (175.0, 3250.0), "LOW").as_deref(),
        Some("spindle 8000 rpm is above the LOW belt range maximum of 3250 rpm")
    );
    assert_eq!(outside(0.0, (175.0, 3250.0), "LOW"), None, "a probe is not spun");
}
