//! #7251: the Tormach PCNC 770 and PCNC 1100 files state the published
//! spindle nose (3 3/8 in across; from the spindle face to the lower edge
//! of the head) with `spindle.body_nose_only`. The fixture check judges
//! the nose, and names the wider head above it as not checked - never a
//! clean pass that hides it.
//! Provenance: our own tests over our own machine files; the figures are
//! Tormach's manuals 31725 / 32426 / 30625 / 31138 (page 9-2) and the
//! spindle head drawings D40284 (31758) and D40283 Rev A (31757).
//! Gate map (M4.4): covers app::fixture_housing, post::machine
//! (spindle.body_nose_only), app::posting (verification report).

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, SetSetupMachine, SetStock, TagFixture,
};
use camcraft_app::fixture_housing::{self, HousingGap, HEAD_NOT_JUDGED, HOUSING_NOT_JUDGED};
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::machine::{parse_mch, Kind, Machine};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const IN: f64 = 25.4;

fn shipped(name: &str) -> Machine {
    let text = posting::builtin_machine_text(name).unwrap_or_else(|why| panic!("{name} is not shipped: {why}"));
    parse_mch(text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A closed, outward box: 12 facets on 8 exact corners.
fn cube(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: usize| {
        p(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z })
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads.iter().flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))]).collect()
}

fn face_params() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// A face pass over a 60x60x20 stock on `machine`, and a tall clamp
/// standing `gap` mm off the pass's high-x edge (to z 400, beside the
/// nose and the head alike).
fn mounted(machine: Machine, gap: f64) -> World {
    let world = new_world();
    let mut history = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    history.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    history.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let mch = Some((format!("{}.mch", machine.model), Some(machine)));
    history.execute(&world, SetSetupMachine::new(&world, "Setup1", mch).expect("machine"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
    history.execute(&world, stock.expect("stock"));
    history.execute(&world, CreateOperation::new(&world, "Face", "EM-0400-2FL", SrcRef::Stock, face_params()).expect("op"));
    history.execute(&world, GenerateOperation::new(&world, "Face").expect("generate"));
    let e = model::find_by_name(&world, "Face").expect("op");
    let path = model::toolpath_of(&world, &e).expect("generated").path;
    let x1 = path.moves.iter().flat_map(|m| [m.from.x, m.to.x]).fold(f64::MIN, f64::max);
    let c = model::spawn(&world, "Clamp");
    model::set_facets(&world, &c, cube(p(x1 + gap, -200.0, -5.0), p(x1 + gap + 20.0, 200.0, 400.0)).into());
    model::set_rev(&world, &c, 1);
    history.execute(&world, TagFixture::new(&world, "Clamp", Some("Setup1")).expect("tagged"));
    history.execute(&world, GenerateOperation::new(&world, "Face").expect("regenerate"));
    world
}

fn strikes(world: &World) -> bool {
    posting::verification_report(world).problems.iter().any(|p| p.starts_with("Face:") && p.contains("strikes a fixture"))
}

fn not_judged(world: &World) -> String {
    posting::verification_report(world).not_judged.unwrap_or_default()
}

/// The four files with a published nose state it: Ø3 3/8 in, from the
/// spindle face to the head (68 mm on the 770, 32 mm on the 1100), and
/// say that the head above it is not stated.
#[test]
fn the_pcnc_770_and_1100_files_state_the_published_nose_only() {
    for (name, len) in [
        ("Tormach PCNC 770", 68.0),
        ("Tormach PCNC 770 (Series 3)", 68.0),
        ("Tormach PCNC 1100 (Series I)", 32.0),
        ("Tormach PCNC 1100 (Series II)", 32.0),
    ] {
        let m = shipped(name);
        let d = m.spindle_d.unwrap_or_else(|| panic!("{name}: no nose diameter"));
        let l = m.spindle_len.unwrap_or_else(|| panic!("{name}: no nose length"));
        assert!((d - 3.375 * IN).abs() < 0.01, "{name}: nose diameter {d}");
        assert!((l - len).abs() < 0.01, "{name}: nose length {l}");
        assert!(m.spindle_nose_only, "{name}: the head above the nose must stay named as not checked");
    }
}

/// No Tormach mill file states a spindle body without the nose-only
/// word, and no file without a published source states one (#7251:
/// the PCNC values are not copied to the other mills).
#[test]
fn no_tormach_mill_states_a_body_as_if_it_were_the_whole_housing() {
    let mut stated = Vec::new();
    for (name, text) in posting::shipped_machines().expect("the shipped machines read").iter().filter(|(n, _)| n.starts_with("Tormach")) {
        let m = parse_mch(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        if !matches!(camcraft_app::machine::kind(Some(&m)), Kind::Mill | Kind::MillTurn) {
            continue;
        }
        if m.spindle_d.is_some() || m.spindle_len.is_some() {
            assert!(m.spindle_nose_only, "{name}: a stated Tormach body is its nose only");
            stated.push(name.to_string());
        }
    }
    stated.sort();
    assert_eq!(
        stated,
        ["Tormach PCNC 1100 (Series I)", "Tormach PCNC 1100 (Series II)", "Tormach PCNC 770", "Tormach PCNC 770 (Series 3)"]
    );
}

/// Done means (1): a clamp 30 mm off the pass, inside the nose's 42.9 mm
/// radius, is refused on the PCNC 770 file; the same machine without the
/// nose (the file as it was) only names the housing as not checked.
#[test]
fn a_fixture_that_touches_the_pcnc_770_nose_is_refused() {
    let world = mounted(shipped("Tormach PCNC 770"), 30.0);
    assert!(strikes(&world), "the nose strikes the clamp: {:?}", posting::verification_report(&world).problems);

    let bare = Machine { spindle_d: None, spindle_len: None, spindle_nose_only: false, ..shipped("Tormach PCNC 770") };
    let world = mounted(bare, 30.0);
    assert!(!strikes(&world), "the tool and holder alone clear the clamp");
    assert!(not_judged(&world).contains(HOUSING_NOT_JUDGED), "{}", not_judged(&world));
}

/// Done means (2): a clamp 60 mm off the pass - past the nose, inside the
/// 200 mm head - is not struck by anything judged, and the report, the
/// fixture findings and the NC simulation note name the head above the
/// nose as not checked.
#[test]
fn a_fixture_beside_only_the_pcnc_770_head_is_named_as_not_checked() {
    let m = shipped("Tormach PCNC 770");
    let world = mounted(m.clone(), 60.0);
    assert!(!strikes(&world), "the nose clears a clamp 60 mm off");
    let line = not_judged(&world);
    assert!(line.contains(HEAD_NOT_JUDGED), "the head is named: {line}");
    assert!(line.contains("machine 'Tormach PCNC 770' states the spindle nose only (Face)"), "{line}");
    assert!(line.contains("spindle nose were checked"), "{line}");
    assert!(!line.contains(HOUSING_NOT_JUDGED), "the nose was judged: {line}");
    let gaps = fixture_housing::housing_gaps(&world);
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert_eq!((gaps[0].0, gaps[0].0.check()), (HousingGap::Head, "spindle head above the nose"));
    assert_eq!(gaps[0].2, vec!["Face".to_owned()]);

    let note = fixture_housing::sim_note(Some(&m), true).unwrap_or_default();
    assert!(note.starts_with(HEAD_NOT_JUDGED) && note.contains("spindle nose only"), "{note}");
    assert_eq!(fixture_housing::sim_note(Some(&m), false), None, "no steel, nothing to say");
}

/// A whole stated body (no nose-only word) still needs no coverage line.
#[test]
fn a_whole_stated_body_needs_no_head_line() {
    let whole = Machine { spindle_nose_only: false, ..shipped("Tormach PCNC 770") };
    assert_eq!(fixture_housing::gap_of(Some(&whole)), None);
    assert_eq!(fixture_housing::sim_note(Some(&whole), true), None);
}

/// The word is read strictly: a value the reader cannot read refuses the
/// file by name, never a silent "the whole body is stated".
#[test]
fn body_nose_only_refuses_a_word_it_cannot_read() {
    let text = posting::builtin_machine_text("Tormach PCNC 770").expect("shipped");
    let bad = text.replace("\"body_nose_only\": true", "\"body_nose_only\": \"yes\"");
    assert_ne!(bad, text, "the file states the word");
    let err = parse_mch(&bad).expect_err("refused");
    assert!(err.contains("spindle.body_nose_only must be true or false"), "{err}");
    let unstated = text.replace("\"body_nose_only\": true", "\"body_nose_only\": null");
    assert!(!parse_mch(&unstated).expect("null reads as unstated").spindle_nose_only);
}
