//! #8305: what the document cannot judge, the user can check at the machine.
//! The word makes the line go, and a change of the stock, the part or a fixture
//! brings it back.
//! Provenance: our own fixtures over plain bar and vise practice.

use super::*;

use camcraft_app::commands::{ConfirmHang, EditOperationParams, MoveFixture, SetVise};

fn confirm(world: &World, h: &mut History, name: &str) {
    let cmd = ConfirmHang::new(world, name).expect("it can be checked by eye");
    h.execute(world, cmd);
}

#[test]
fn an_imported_vise_is_quiet_after_a_look_until_something_changes() {
    let (world, mut h, plate) = plated(-60.0, 150.0);
    let p = Point3::new;
    import(&world, &mut h, "My vise", &[(p(-40.0, -60.0, -60.0), p(40.0, 60.0, 0.0))]);
    let said = || seat_check::findings(&world);
    assert!(said().len() == 2 && said().iter().all(|f| f.by_eye() && f.text().contains("Compare the model with the machine")), "{:?}", said());
    // One word answers one cause: the plate has a number and its own word.
    confirm(&world, &mut h, "My vise");
    assert!(said().len() == 1 && said()[0].fixture == plate && said()[0].what.contains("60.000 mm lower"), "{:?}", said());
    confirm(&world, &mut h, &plate);
    assert!(said().is_empty(), "{:?}", said());

    // The vise or the plate moves, and a deeper cut ahead: it asks again.
    for name in ["My vise", plate.as_str()] {
        let pos = pose(&world, name);
        let to = Location { pos: Point3::new(pos.x + 1.0, pos.y, pos.z), ..Location::default() };
        h.execute(&world, MoveFixture::new(&world, name, to).expect("move"));
        assert!(!said().is_empty(), "{name} moved");
        assert!(h.undo(&world) && said().is_empty(), "and back: {:?}", said());
    }
    h.execute(&world, EditOperationParams::new(&world, "Top", face(26.0)).expect("edit"));
    h.execute(&world, GenerateOperation::new(&world, "Top").expect("generate"));
    assert!(!said().is_empty(), "the stock changed");
}

/// A bar of 60 that lies, a flat 5 deep cut in Setup1, turned over: the flat is
/// at Z -11.5 and the raw bar ended at Z -16.5. A vise `open` wide at `z`.
pub(super) fn flat_on_a_bar(z: f64, open: f64) -> (World, History, String) {
    let (world, mut h, _) = uncut::lying(60.0, 120.0);
    activate(&world, &mut h, "Setup1");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    op(&world, &mut h, "Flat", SrcRef::Stock, face(38.5));
    activate(&world, &mut h, "Setup2");
    let cmd = InsertVise::new(&world, &low_vise(36.0).with_opening(open), Some("Setup2"), VisePlacement::At(at(0.0, 0.5 * open, z))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Back", SrcRef::Stock, face(38.5));
    (world, h, name)
}

/// #8305's cycle under #8363's law: the lying bar is judged exactly, so a vise
/// that stands wrong is held with its exact measurement, the word covers it,
/// and a look answers. A change asks again.
#[test]
fn a_vise_that_stands_wrong_is_held_with_its_exact_measurement_until_a_look() {
    let (world, mut h, name) = flat_on_a_bar(-16.5, 60.0);
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && found[0].fixture == name && found[0].what.contains("starts 5.000 mm over its floor"), "{found:?}");
    assert!(!found[0].by_eye(), "the measurement is exact, not a look: {found:?}");
    assert!(posting::post_setup_unwritten(&world).is_err(), "held at the post");
    confirm(&world, &mut h, &name);
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    assert!(posting::post_setup_unwritten(&world).is_ok(), "the word made the line go");
    // Its own sizes, and a deeper flat ahead: it asks again.
    let mut narrow = low_vise(36.0).with_opening(60.0);
    narrow.jaw_width *= 0.5;
    h.execute(&world, SetVise::new(&world, &name, narrow).expect("sizes"));
    assert_eq!(of(&world, Level::Hold).len(), 1, "another jaw width");
    assert!(h.undo(&world) && of(&world, Level::Hold).is_empty(), "and back");
    h.execute(&world, EditOperationParams::new(&world, "Flat", face(37.0)).expect("edit"));
    h.execute(&world, GenerateOperation::new(&world, "Flat").expect("generate"));
    assert_eq!(of(&world, Level::Hold).len(), 1, "a deeper flat asks again");
}

/// #8363: the lying bar keeps its exact round shape for the later setup, as a
/// standing bar does, and the flat milled on it is exact too. The vise of the
/// issue's Input stands right at the flat and its jaws reach over the axis of
/// the bar; the document judges it, and the post goes through with no question
/// to the user. (The issue's Input is a bar of 40 by 100 with a flat 6 deep;
/// the law is the same for the bar of this suite.)
#[test]
fn a_vise_at_the_flat_of_a_cut_lying_bar_is_judged_and_the_post_goes_through() {
    let (world, _, _) = flat_on_a_bar(-11.5, 60.0);
    let found = of(&world, Level::Hold);
    assert!(found.is_empty(), "the stock is exact: {:?}", seat_check::findings(&world));
    let post = posting::post_setup_unwritten(&world);
    assert!(post.is_ok(), "the right job posts with no question: {post:?}");
}

/// #8363: what is further off is measured exactly. The word covers the seat
/// only where a gap is under the part and the jaws touch it: there the look
/// at the machine answers it, and the seated vise is judged - no cell reading
/// and no by-eye finding is left for a lying bar. Where the jaws stand off
/// the stock, or the part has no gap under it, the app refuses the word by
/// name and the post stays held: a word there would let a wrong seat post.
#[test]
fn what_is_further_off_is_measured_and_a_word_covers_it() {
    for (what, z, open, words, word) in [
        ("at the raw bar", -16.5, 60.0, "starts 5.000 mm over its floor", true),
        ("30 low", -41.5, 60.0, "starts 30.000 mm over its floor", false),
        ("in the flat", -8.5, 60.0, "reaches 3.000 mm under the top of its floor", false),
        ("jaws 20 off", -11.5, 100.0, "off the stock", false),
    ] {
        let (world, mut h, name) = flat_on_a_bar(z, open);
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && found[0].what.contains(words) && !found[0].by_eye(), "{what}: {found:?}");
        if word {
            assert!(found[0].hang.is_some(), "{what}: the word covers it: {found:?}");
            assert!(ConfirmHang::new(&world, &name).is_ok(), "{what}: a word covers it");
            assert!(posting::post_setup_unwritten(&world).is_err(), "{what}: held at the post");
            // Seated, the document judges the seat exactly: no look is needed.
            let cmd = SeatFixture::new(&world, &name).expect("seats");
            h.execute(&world, cmd);
            assert!((pose(&world, &name).z + 11.5).abs() < 0.7, "{what}: {:?}", pose(&world, &name));
            let left = of(&world, Level::Hold);
            assert!(left.is_empty(), "{what}: the seat is judged exactly: {left:?}");
        } else {
            assert!(found[0].hang.is_none(), "{what}: no word covers it: {found:?}");
            assert!(ConfirmHang::new(&world, &name).is_err(), "{what}: the word is refused by name");
            assert!(posting::post_setup_unwritten(&world).is_err(), "{what}: held at the post");
        }
    }
}

/// #8363: a difference far below a grid cell is judged exactly too: the
/// measurement is the exact one, with no cell estimate and no "Measured:"
/// prefix. The word covers the seat where a gap is under the part and the
/// jaws touch it; where the jaws stand off the stock the app refuses it.
#[test]
fn a_difference_far_below_a_cell_is_judged_exactly() {
    for (z, open, words, word) in [(-11.9, 60.0, "starts 0.400 mm over its floor", true), (-11.5, 61.0, "off the stock", false)] {
        let (world, _, name) = flat_on_a_bar(z, open);
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && !found[0].by_eye() && !found[0].what.contains("Measured: "), "{found:?}");
        assert!(found[0].what.contains(words), "{words}: {found:?}");
        if word {
            assert!(ConfirmHang::new(&world, &name).is_ok(), "{words}: a word covers it");
        } else {
            assert!(found[0].hang.is_none(), "{words}: no word covers it: {found:?}");
            assert!(ConfirmHang::new(&world, &name).is_err(), "{words}: the word is refused by name");
        }
    }
}

#[test]
fn an_imported_table_under_a_low_plate_does_not_excuse_it() {
    let (world, mut h, plate) = plated(-2.0, 150.0);
    let p = Point3::new;
    import(&world, &mut h, "Table", &[(p(-300.0, -200.0, -80.0), p(300.0, 200.0, -21.05))]);
    op(&world, &mut h, "Outline", part(), contour(27.0, -1.0));
    confirm(&world, &mut h, "Table");
    let held = of(&world, Level::Hold);
    assert!(held.len() == 1 && held[0].fixture == plate && near(held[0].up, 2.0), "{:?}", seat_check::findings(&world));
    assert!(posting::post_setup_unwritten(&world).is_err(), "1 mm into the real plate");
}

#[test]
fn another_mesh_with_the_same_box_asks_again() {
    let p = Point3::new;
    let word = |boxes: &[(Point3, Point3)], said: Option<camcraft_app::seat_check::Hang>| {
        let (world, mut h, _) = plated(-60.0, 150.0);
        import(&world, &mut h, "My vise", boxes);
        let mine = |w: &World| seat_check::findings(w).into_iter().find(|f| f.fixture == "My vise");
        let hang = mine(&world).and_then(|f| f.hang).expect("a word");
        said.map_or((hang.clone(), false), |s| (hang.clone(), s.stands_for(&hang)))
    };
    let whole = [(p(-40.0, -60.0, -60.0), p(40.0, 60.0, 0.0))];
    let halves = [(p(-40.0, -60.0, -60.0), p(0.0, 60.0, 0.0)), (p(0.0, -60.0, -60.0), p(40.0, 60.0, 0.0))];
    let (first, _) = word(&whole, None);
    assert!(word(&whole, Some(first.clone())).1, "the same vise keeps it");
    assert!(!word(&halves, Some(first)).1, "another mesh does not");
}

#[test]
fn a_change_over_mcp_asks_again() {
    // #8363: a vise that stands right has nothing to answer; the word covers a
    // vise that stands wrong, and the MCP gives it.
    let (world, _, name) = flat_on_a_bar(-16.5, 60.0);
    let file = std::env::temp_dir().join(format!("seen-8305-{}.camproj", std::process::id()));
    std::fs::write(&file, project::save_text(&world).expect("save")).expect("write");
    let mut server = camcraft_app::mcp::Server::new();
    let mut fails = |tool: &str, args: serde_json::Value| {
        let call = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } });
        server.handle(&call).expect("reply")["result"]["isError"] == serde_json::json!(true)
    };
    let word = || serde_json::json!({ "name": name, "hangs": true });
    assert!(!fails("open_project", serde_json::json!({ "path": file })));
    assert!(!fails("seat_fixture", word()), "the word is given");
    assert!(fails("seat_fixture", word()), "and there is nothing more to answer");
    assert!(!fails("set_vise", serde_json::json!({ "name": name, "dimensions": { "jaw_width": 60.0 } })));
    assert!(!fails("seat_fixture", word()), "another jaw width asks again");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn a_look_does_not_answer_a_gap_that_the_document_knows() {
    let (world, _, plate) = plated(-2.0, 150.0);
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && !found[0].by_eye(), "{found:?}");
    assert!(ConfirmHang::new(&world, &plate).is_ok(), "the word for the height is another one");
}

#[test]
fn the_word_of_one_setup_is_not_the_word_of_another() {
    let word = |setup: &str| camcraft_app::seat_check::Hang { setup: setup.into(), at: vec![1.0, 2.0] };
    assert!(word("Setup1").stands_for(&word("Setup1")) && !word("Setup1").stands_for(&word("Setup2")));
}

/// Each thing that puts a warning on the job, with the vise named `vise`
/// standing at `floor`.
fn warn(world: &World, h: &mut History, what: &str, floor: f64) {
    let p = Point3::new;
    let base = low_vise(36.0).base_height;
    match what {
        "a plate 2 mm under the vise" => {
            let params = plate::preset("12 x 12 in").expect("preset").params();
            let cmd = InsertPlate::new(world, &params, Some("Setup2"), PlatePlacement::At(at(-150.0, -150.0, floor - base - 2.0))).expect("plate");
            h.execute(world, cmd);
        }
        "an imported table under the vise" => {
            import(world, h, "Table", &[(p(-200.0, -200.0, floor - base - 40.0), p(200.0, 200.0, floor - base - 3.0))]);
        }
        "an imported clamp beside the part" => import(world, h, "Clamp", &[(p(90.0, -8.0, -60.0), p(110.0, 8.0, 40.0))]),
        "a block in the air under the vise" => {
            put(world, h, &block(10.0), at(0.0, 0.0, floor - base - 14.0));
        }
        _ => panic!("{what}"),
    }
}

/// A finding that does not hold the post never replaces one that does: each
/// warning together with each hold. #8363: a hold whose part has a gap under
/// it and touching jaws has a word, and the word answers the hold, and only
/// the hold; a hold the app refuses a word for stays held.
#[test]
fn a_warning_never_takes_a_hold_away() {
    for (hold, z, open, word) in [("5 mm low", -16.5, 60.0, true), ("in the flat", -8.5, 60.0, false), ("jaws 20 off", -11.5, 100.0, false)] {
        let kinds = |w: &World, vise: &str| -> Vec<&'static str> {
            of(w, Level::Hold).into_iter().filter(|f| f.fixture == vise).map(|f| f.kind).collect()
        };
        let (world, _, vise) = flat_on_a_bar(z, open);
        let alone = kinds(&world, &vise);
        assert_eq!(alone.len(), 1, "{hold}: {:?}", seat_check::findings(&world));
        for what in ["a plate 2 mm under the vise", "an imported table under the vise", "an imported clamp beside the part", "a block in the air under the vise"] {
            let (world, mut h, vise) = flat_on_a_bar(z, open);
            warn(&world, &mut h, what, z);
            let all = seat_check::findings(&world);
            assert_eq!(kinds(&world, &vise), alone, "{hold}, {what}: {all:?}");
            assert!(posting::post_setup_unwritten(&world).is_err(), "{hold}, {what}: held at the post");
            if word {
                // The word still answers the hold, and only the hold.
                let said = all.iter().filter(|f| f.level != Level::Hold).count();
                assert!(said > 0, "{what}: a warning is there: {all:?}");
                confirm(&world, &mut h, &vise);
                assert!(kinds(&world, &vise).is_empty(), "{what}: {:?}", seat_check::findings(&world));
                assert_eq!(seat_check::findings(&world).len(), said, "{what}: the warnings stay");
            } else {
                // The app refuses the word by name: the hold stays held.
                assert!(ConfirmHang::new(&world, &vise).is_err(), "{hold}, {what}: the word is refused");
            }
        }
    }
}
