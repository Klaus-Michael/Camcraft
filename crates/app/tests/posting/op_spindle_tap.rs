//! #5172: a tapping cycle feeds at the tool's pitch x rpm, fixed in the
//! toolpath at generate. An operation spindle speed would post an S word
//! that does not match that feed, so each command refuses it, and the post
//! refuses a document that carries one.

use camcraft_app::commands::{ChangeOperationKind, EditOperationLinks, EditOperationParams};
use camcraft_app::drilling::Hole;

use super::*;

const REFUSAL: &str = "a tapping cycle feeds at the tool's pitch x rpm";

fn hole_params(cycle: CycleChoice) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: None,
        cycle,
        peck: 0.0,
        dwell: 0.0,
        feed: 100.0,
        plunge_feed: 100.0,
        holes: vec![Hole { xy: Point2::new(30.0, 30.0), radius: 2.5, entry_z: 20.0, floor_z: 12.0, through: false, stepped: false }],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    }
}

/// A document with a box stock, the catalog tap (600 rpm, pitch 1 mm) and
/// a 5 mm drill.
fn tap_world() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    box_stock(&world, &mut history, 60.0, 60.0, 20.0);
    add_tool(&world, &mut history, "TAP-M6");
    add_tool(&world, &mut history, "DR-0500");
    (world, history)
}

fn override_of(world: &World, name: &str) -> Option<f64> {
    model::operation_of(world, &model::find_by_name(world, name).expect("op")).expect("operation").spindle_rpm
}

#[test]
fn the_commands_refuse_a_spindle_override_on_a_tapping_operation() {
    let (world, mut history) = tap_world();

    // Create: the Auto cycle with a tap, and each stated tapping cycle.
    for cycle in [CycleChoice::Auto, CycleChoice::Tap, CycleChoice::FloatingTap] {
        let err = CreateOperation::with_spindle_rpm(&world, "T", "TAP-M6", SrcRef::Stock, hole_params(cycle), Some(1800.0), false)
            .err()
            .unwrap_or_else(|| panic!("{cycle:?} with a tap and an override must be refused"));
        assert!(err.to_string().contains(REFUSAL) && err.to_string().contains("TAP-M6"), "{cycle:?}: {err}");
    }

    // Edit: the override alone, and with the parameters in one step.
    let tap = CreateOperation::new(&world, "Tap1", "TAP-M6", SrcRef::Stock, hole_params(CycleChoice::Auto));
    history.execute(&world, tap.expect("a tap without an override is created"));
    let err = EditOperationParams::with_spindle_rpm(&world, "Tap1", Some(1800.0)).err().expect("edit must refuse");
    assert!(err.to_string().contains(REFUSAL), "{err}");
    let err = EditOperationParams::with_params_and_spindle_rpm(&world, "Tap1", hole_params(CycleChoice::Tap), Some(1800.0), false)
        .err()
        .expect("edit of parameters and override must refuse");
    assert!(err.to_string().contains(REFUSAL), "{err}");
    assert_eq!(override_of(&world, "Tap1"), None);

    // A plain drill takes an override ...
    let drill = CreateOperation::with_spindle_rpm(&world, "Drill1", "DR-0500", SrcRef::Stock, hole_params(CycleChoice::Auto), Some(1800.0), false);
    history.execute(&world, drill.expect("a drill cycle takes an override"));
    assert_eq!(override_of(&world, "Drill1"), Some(1800.0));
    // ... and then cannot be given the tap (retarget) ...
    let err = EditOperationLinks::new(&world, "Drill1", Some("TAP-M6"), None).err().expect("retarget to the tap must refuse");
    assert!(err.to_string().contains(REFUSAL), "{err}");
    // ... nor a tapping cycle while it keeps the override.
    let err = EditOperationParams::new(&world, "Drill1", hole_params(CycleChoice::Tap)).err().expect("a tapping cycle must refuse");
    assert!(err.to_string().contains(REFUSAL) && err.to_string().contains("clear the operation's spindle speed"), "{err}");
    assert_eq!(override_of(&world, "Drill1"), Some(1800.0), "a refused edit changes nothing");

    // Clearing the override opens the tapping cycle again.
    history.execute(&world, EditOperationParams::with_spindle_rpm(&world, "Drill1", None).expect("clear"));
    assert!(EditOperationLinks::new(&world, "Drill1", Some("TAP-M6"), None).is_ok(), "no override, so the tap is accepted");
}

/// A retype keeps the operation's override, so it is judged as an edit is.
#[test]
fn a_retype_into_a_tapping_cycle_keeps_no_override() {
    let (world, mut history) = tap_world();
    let tap = CreateOperation::new(&world, "Tap1", "TAP-M6", SrcRef::Stock, hole_params(CycleChoice::Auto));
    history.execute(&world, tap.expect("tap"));
    // No command puts the tap on another kind with an override, so the
    // document is given that state: a Bore operation that names the tap
    // and carries an override. The retype to Drill would make it a tap.
    let e = model::find_by_name(&world, "Tap1").expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let bore = camcraft_app::operation::retype_params(&op.params, camcraft_app::operation::OpType::Bore.ordinal());
    assert!(matches!(bore, OpParams::Bore { .. }));
    e.entity_view(&world).set(camcraft_app::schema::Operation { params: bore, spindle_rpm: Some(1800.0), ..op });
    let drill_kind = camcraft_app::operation::OpType::Drill.ordinal();
    let err = ChangeOperationKind::new(&world, "Tap1", drill_kind).err().expect("a retype to a tap drill must refuse");
    assert!(err.to_string().contains(REFUSAL) && err.to_string().contains("clear the operation's spindle speed"), "{err}");
    // Without the override the same retype is accepted.
    let op = model::operation_of(&world, &e).expect("operation");
    e.entity_view(&world).set(camcraft_app::schema::Operation { spindle_rpm: None, ..op });
    history.execute(&world, ChangeOperationKind::new(&world, "Tap1", drill_kind).expect("no override, so the retype passes"));
}

fn force_override(world: &World, name: &str, rpm: f64) {
    let e = model::find_by_name(world, name).expect("op");
    let op = model::operation_of(world, &e).expect("operation");
    e.entity_view(world).set(camcraft_app::schema::Operation { spindle_rpm: Some(rpm), ..op });
}

/// Defence in depth: a document that carries an override on a tapping
/// operation (no command makes one) is refused at the post by name, and no
/// file is written. The reviewer's probe: S1800 beside a 600 mm/min feed.
#[test]
fn the_post_refuses_a_document_with_an_override_on_a_tapping_operation() {
    let (world, mut history) = tap_world();
    // The tap needs its hole drilled ahead, deeper than the tap.
    let mut pilot = hole_params(CycleChoice::Drill);
    if let OpParams::Drill { holes, .. } = &mut pilot {
        holes[0].floor_z = 8.0;
    }
    history.execute(&world, CreateOperation::new(&world, "Pilot", "DR-0500", SrcRef::Stock, pilot).expect("pilot"));
    let tap = CreateOperation::new(&world, "Tap1", "TAP-M6", SrcRef::Stock, hole_params(CycleChoice::Auto));
    history.execute(&world, tap.expect("tap"));
    history.execute(&world, GenerateOperation::new(&world, "Pilot").expect("generate the pilot"));
    history.execute(&world, GenerateOperation::new(&world, "Tap1").expect("generate the tap"));
    // The tap feeds at the tool's 600 rpm x 1 mm pitch, whatever the operation says.
    let tap_path = model::toolpath_of(&world, &model::find_by_name(&world, "Tap1").expect("Tap1")).expect("tap path");
    let feeds: Vec<f64> = tap_path.path.moves.iter().filter_map(|m| m.feed).collect();
    assert!(!feeds.is_empty() && feeds.iter().all(|f| (f - 600.0).abs() < 1e-9), "{feeds:?}");
    let path = tmp_nc("op_spindle_tap_refused");
    let _ = std::fs::remove_file(&path);
    posting::post_setup(&world, &path).expect("a tap without an override posts");
    let nc = std::fs::read_to_string(&path).expect("nc");
    assert!(nc.contains("S600") && !nc.contains("S1800"), "{nc}");
    let _ = std::fs::remove_file(&path);
    let clause = |world: &World| -> Vec<String> {
        posting::verification_report(world).problems.into_iter().filter(|p| p.contains(REFUSAL)).collect()
    };
    assert!(clause(&world).is_empty(), "no override, no refusal: {:?}", clause(&world));

    force_override(&world, "Tap1", 1800.0);
    let said = clause(&world);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Tap1:") && said[0].contains("1800 rpm") && said[0].contains("TAP-M6"), "{said:?}");

    let err = posting::post_setup(&world, &path).expect_err("the post must refuse");
    assert!(err.contains(REFUSAL), "the post names the override: {err}");
    assert!(!path.exists(), "a refused post writes no file");

    // The same override on a plain drill is not of this class.
    let drill = CreateOperation::with_spindle_rpm(&world, "Drill1", "DR-0500", SrcRef::Stock, hole_params(CycleChoice::Auto), Some(1800.0), false);
    history.execute(&world, drill.expect("drill"));
    assert_eq!(clause(&world).len(), 1, "only the tap is named: {:?}", clause(&world));
}

/// #3482 with #5172: a chip-break tap is a rigid tap that pecks; it feeds
/// at the tool's pitch x rpm like any tapping cycle, so an operation spindle
/// speed on it is refused by the command, at project load and by the post
/// clause, as it is on `Tap`.
#[test]
fn a_chip_break_tap_takes_no_spindle_override() {
    let (world, mut history) = tap_world();
    let chip_break = || hole_params(CycleChoice::ChipBreakTap);

    // The command.
    let err = CreateOperation::with_spindle_rpm(&world, "T", "TAP-M6", SrcRef::Stock, chip_break(), Some(1800.0), false)
        .err()
        .expect("a chip-break tap with an override must be refused");
    assert!(err.to_string().contains(REFUSAL) && err.to_string().contains("TAP-M6"), "{err}");
    let tap = CreateOperation::new(&world, "Tap1", "TAP-M6", SrcRef::Stock, chip_break());
    history.execute(&world, tap.expect("a chip-break tap without an override is created"));
    let err = EditOperationParams::with_spindle_rpm(&world, "Tap1", Some(1800.0)).err().expect("edit must refuse");
    assert!(err.to_string().contains(REFUSAL), "{err}");

    // The project load: the saved file with the key written in by hand.
    let text = camcraft_app::project::save_text(&world).expect("save");
    let mut doc: serde_json::Value = serde_json::from_str(&text).expect("json");
    let version = doc["version"].as_u64().unwrap_or(0).max(u64::from(camcraft_app::project::OP_SPINDLE_RPM_PROJECT_VERSION));
    doc["version"] = version.into();
    let mut patched = false;
    for e in doc["entities"].as_array_mut().expect("entities") {
        if e.get("kind").and_then(|k| k.as_str()) == Some("operation") && e["name"] == "Tap1" {
            e["operation"]["spindle_rpm"] = 1800.0.into();
            patched = true;
        }
    }
    assert!(patched, "the chip-break tap must be in the saved json");
    match camcraft_app::project::open(&new_world(), &doc.to_string()) {
        Err(camcraft_app::project::ProjectError::Corrupt(why)) => {
            assert!(why.contains("Tap1") && why.contains(REFUSAL), "{why}");
        }
        other => panic!("a chip-break tap with spindle_rpm must be refused as Corrupt, got {:?}", other.map(|_| ())),
    }

    // The post clause.
    force_override(&world, "Tap1", 1800.0);
    let said: Vec<String> = posting::verification_report(&world).problems.into_iter().filter(|p| p.contains(REFUSAL)).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Tap1:") && said[0].contains("1800 rpm") && said[0].contains("TAP-M6"), "{said:?}");
}
