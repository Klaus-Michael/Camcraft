//! #8412, reviews of #8431: a review of a turned pattern folder covers the
//! state that the user looked at, and no other one.
//! Provenance: the probes of the reviews, over the plate of the parent suite.
use super::turn_pattern::{PITCH, assert_held, notes, patterned, regroup, row};
use super::*;
use camcraft_app::commands::turn_places::DIRECTION;
use camcraft_app::commands::{
    CreateSetup, DeletePatternFolder, EditPatternFolder, MarkOperationReviewed, MoveModel, PasteOperation, PatternEdit,
    SetOperationSetup, SetPatternInstanceEnabled, UpdateModel,
};
use camcraft_app::project::{open, save_text};
use camcraft_app::schema::{PatternKind, PatternOrder, SetupDef};
use flecs_ecs::core::EntityViewGet;

const X: [f64; 3] = [1.0, 0.0, 0.0];

fn turn(world: &World, h: &mut History, z: f64) {
    h.execute(world, AlignPartToSetup::angles(world, "Setup1", [0.0, 0.0, z]).expect("turn"));
}

fn review(world: &World, h: &mut History) {
    h.execute(world, MarkOperationReviewed::new(world, "Cut").expect("the copies are there"));
    assert!(notes(world, "Cut").is_empty(), "reviewed");
}

fn kind(world: &World, h: &mut History, folder: &str, kind: PatternKind) {
    let edit = PatternEdit { kind: Some(kind), ..Default::default() };
    h.execute(world, EditPatternFolder::new(world, folder, &edit).expect("the pattern"));
}

/// A second drill of the same hole, in Setup1 and in no folder.
fn second(world: &World, h: &mut History) {
    let op = model::operation_of(world, &model::find_by_name(world, "Cut").unwrap()).unwrap();
    h.execute(world, PasteOperation::new(world, "B", op, Vec::new()).expect("paste"));
}

fn suppress(world: &World, h: &mut History, op: &str, off: bool) {
    h.execute(world, EditOperationParams::with_suppressed(world, op, off).expect("the operation"));
}

/// Switch off one thing that the copies need, or switch it on again.
fn switch(world: &World, h: &mut History, folder: &str, what: &str, off: bool) {
    match what {
        "copy" => h.execute(world, SetPatternInstanceEnabled::new(world, folder, 2, !off).expect("copy 2")),
        "folder" => {
            let edit = PatternEdit { suppressed: Some(off), ..Default::default() };
            h.execute(world, EditPatternFolder::new(world, folder, &edit).expect("the folder"));
        }
        _ => h.execute(world, SetOperationSetup::new(world, "Cut", Some(if off { "Setup2" } else { "Setup1" })).expect("the setup")),
    }
}

/// There is nothing to review while the program writes no copy. It cleared
/// the folder, and the copy that came back posted at X40 Y-20 with no note.
#[test]
fn there_is_no_review_while_no_copy_is_there() {
    for (what, before) in ["copy", "folder", "setup"].into_iter().flat_map(|w| [(w, true), (w, false)]) {
        let (world, mut h, folder) = patterned(2);
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
        if before {
            switch(&world, &mut h, &folder, what, true);
        }
        turn(&world, &mut h, 90.0);
        if !before {
            switch(&world, &mut h, &folder, what, true);
        }
        assert!(!notes(&world, "Cut").iter().any(|n| n == DIRECTION), "{what}: no copy");
        // A review for a different reason says nothing of the direction.
        let cut = model::find_by_name(&world, "Cut").unwrap();
        let mut meta = model::operation_meta_of(&world, &cut);
        if meta.needs_review.is_empty() {
            assert!(MarkOperationReviewed::new(&world, "Cut").is_err(), "{what}: nothing to review");
            meta.needs_review = vec!["a pick to check".to_owned()];
            cut.entity_view(&world).set(meta);
            review(&world, &mut h);
        }
        switch(&world, &mut h, &folder, what, false);
        let mut meta = model::operation_meta_of(&world, &cut);
        meta.needs_review.clear();
        cut.entity_view(&world).set(meta);
        assert_eq!(notes(&world, "Cut"), [DIRECTION], "{what} is back, off before the turn: {before}");
        review(&world, &mut h);
    }
}

/// After a review, each field that places a copy asks again, whatever
/// command writes it, also in a file that was read again. The way back to
/// the reviewed state does not ask.
#[test]
fn each_change_of_a_reviewed_folder_asks_again() {
    type Change = fn(&World, &mut History, &str);
    let cases: [(&str, Change); 12] = [
        ("the direction", |w, h, f| kind(w, h, f, row([0.0, 1.0, 0.0], 3))),
        ("a small turn of the direction", |w, h, f| kind(w, h, f, row([1.0, 1e-6, 0.0], 3))),
        ("the count", |w, h, f| kind(w, h, f, row(X, 4))),
        ("the spacing", |w, h, f| kind(w, h, f, PatternKind::Linear { dir: X, count: 3, spacing: PITCH + 0.001 })),
        ("a grid", |w, h, f| kind(w, h, f, grid(X, 3, PITCH, [0.0, 1.0, 0.0], 1, PITCH))),
        ("a copy off", |w, h, f| h.execute(w, SetPatternInstanceEnabled::new(w, f, 3, false).expect("copy 3"))),
        ("a new member", |w, h, f| {
            second(w, h);
            regroup(w, h, f, &["Cut", "B"]);
        }),
        ("the turn again", |w, h, _| turn(w, h, 180.0)),
        ("a turn of the part itself", |w, h, _| {
            let rot = setup_align::rotation_from_angles([0.0, 0.0, 90.0]).expect("turn");
            h.execute(w, MoveModel::new(w, "part", Location { rot, ..Default::default() }).expect("the part"));
        }),
        ("a new version of the part that is turned", |w, h, _| {
            let half = moved(target(), Point3::new(0.0, 0.0, 0.0), [0.0, 0.0, 1.0, 0.0]);
            h.execute(w, UpdateModel::new(w, "part", Mesh::from_facets(half)).expect("the new version"));
        }),
        // No command does these two without a mark on the folder. The state
        // has them too, so that a new command cannot miss them.
        ("no command: the part", |w, _, _| {
            let rot = setup_align::rotation_from_angles([0.0, 0.0, 45.0]).unwrap();
            model::set_transform(w, &model::find_by_name(w, "part").unwrap(), Location { rot, ..Default::default() });
        }),
        ("no command: the setup", |w, _, _| {
            let e = model::find_by_name(w, "Setup1").unwrap();
            let mut def = e.entity_view(w).try_get::<&SetupDef>(Clone::clone).unwrap();
            def.part_alignment = Some(Location { rot: setup_align::rotation_from_angles([0.0, 0.0, 45.0]).unwrap(), ..Default::default() });
            e.entity_view(w).set(def);
        }),
    ];
    for (what, change) in cases {
        let (world, mut h, folder) = patterned(3);
        turn(&world, &mut h, 90.0);
        review(&world, &mut h);
        let text = save_text(&world).unwrap();
        let read = new_world();
        open(&read, &text).unwrap();
        for w in [&world, &read] {
            let mut h = History::default();
            assert!(notes(w, "Cut").is_empty(), "{what}: the review is there");
            change(w, &mut h, &folder);
            assert!(notes(w, "Cut").iter().any(|n| n == DIRECTION), "{what} asks again");
            if !what.starts_with("no command") {
                while h.undo(w) {}
                assert!(notes(w, "Cut").is_empty(), "{what}: undo brings the reviewed state back");
            }
        }
    }
}

fn grid(dir1: [f64; 3], count1: u32, spacing1: f64, dir2: [f64; 3], count2: u32, spacing2: f64) -> PatternKind {
    PatternKind::Grid { dir1, count1, spacing1, dir2, count2, spacing2 }
}

/// Each number of a grid is a part of the state.
#[test]
fn each_number_of_a_reviewed_grid_asks_again() {
    let y = [0.0, 1.0, 0.0];
    let changed = [
        grid([1.0, 0.1, 0.0], 2, PITCH, y, 2, PITCH), grid(X, 3, PITCH, y, 2, PITCH), grid(X, 2, PITCH + 0.001, y, 2, PITCH),
        grid(X, 2, PITCH, [0.1, 1.0, 0.0], 2, PITCH), grid(X, 2, PITCH, y, 3, PITCH), grid(X, 2, PITCH, y, 2, PITCH + 0.001),
    ];
    let (world, mut h, folder) = patterned(2);
    kind(&world, &mut h, &folder, grid(X, 2, PITCH, y, 2, PITCH));
    turn(&world, &mut h, 90.0);
    review(&world, &mut h);
    for next in changed {
        kind(&world, &mut h, &folder, next.clone());
        assert_eq!(notes(&world, "Cut"), [DIRECTION], "{next:?}");
        assert!(h.undo(&world) && notes(&world, "Cut").is_empty(), "{next:?}");
    }
}

/// A member with no copies at the review of its folder asks when it has them.
#[test]
fn a_member_that_the_review_did_not_show_asks_when_it_is_back() {
    for by_setup in [true, false] {
        let (world, mut h, folder) = patterned(2);
        second(&world, &mut h);
        regroup(&world, &mut h, &folder, &["Cut", "B"]);
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2 as Setup1"));
        let off = |h: &mut History, off: bool| {
            if by_setup {
                h.execute(&world, SetOperationSetup::new(&world, "B", Some(if off { "Setup2" } else { "Setup1" })).expect("the setup"));
            } else {
                suppress(&world, h, "B", off);
            }
        };
        turn(&world, &mut h, 90.0);
        off(&mut h, true);
        review(&world, &mut h);
        off(&mut h, false);
        assert!(notes(&world, "B").iter().any(|n| n == DIRECTION), "by_setup {by_setup}");
        assert_held(&world, &mut h, "the folder is not in the reviewed state");
    }
}

/// What does not place a copy keeps the review, and the end of a folder does
/// not lose the turn at its undo.
#[test]
fn the_order_keeps_the_review_and_undo_of_a_delete_keeps_the_turn() {
    let (world, mut h, folder) = patterned(2);
    turn(&world, &mut h, 90.0);
    h.execute(&world, DeletePatternFolder::new(&world, &folder).expect("delete"));
    assert!(notes(&world, "Cut").is_empty(), "no folder, no copies");
    assert!(h.undo(&world));
    assert_held(&world, &mut h, "the folder is back");
    review(&world, &mut h);
    let edit = PatternEdit { order_mode: Some(PatternOrder::ByPart), ..Default::default() };
    h.execute(&world, EditPatternFolder::new(&world, &folder, &edit).expect("by part"));
    assert!(notes(&world, "Cut").is_empty(), "the copies stand where they stood");
}

/// A pattern can be 100 km long. There a direction that differs by less
/// than 1e-9 puts the last copy 0.09 mm off, so the compare is in mm.
#[test]
fn a_small_turn_of_a_long_row_asks_again() {
    let long = |y: f64| PatternKind::Linear { dir: [1.0, y, 0.0], count: 1000, spacing: 100_000.0 };
    let wide = |y: f64| grid([0.0, 1.0, 0.0], 2, PITCH, [1.0, y, 0.0], 1000, 100_000.0);
    for (before, after) in [(long(0.0), long(9e-10)), (wide(0.0), wide(9e-10))] {
        let (world, mut h, folder) = patterned(2);
        kind(&world, &mut h, &folder, before);
        turn(&world, &mut h, 90.0);
        review(&world, &mut h);
        kind(&world, &mut h, &folder, after);
        assert_eq!(notes(&world, "Cut"), [DIRECTION], "the last copy moved 0.09 mm");
    }
}

/// A slanted direction is not exact after a load. It does not ask again,
/// also not in the longest row.
#[test]
fn a_review_of_a_slanted_direction_survives_each_save() {
    for i in 1..40 {
        let (world, mut h, folder) = patterned(2);
        kind(&world, &mut h, &folder, PatternKind::Linear {
            dir: [f64::from(i) * 0.37, f64::from(i * i) * 0.011 + 0.3, 0.0], count: 1000, spacing: 100_000.0,
        });
        turn(&world, &mut h, 7.0 * f64::from(i));
        review(&world, &mut h);
        let mut text = save_text(&world).unwrap();
        for _ in 0..3 {
            let read = new_world();
            open(&read, &text).unwrap();
            assert!(notes(&read, "Cut").is_empty(), "{i}");
            text = save_text(&read).unwrap();
        }
    }
}

/// Each new turn deletes the stored review, also when the way back ends in
/// the state that was reviewed.
#[test]
fn a_turn_and_the_way_back_ask_again() {
    let (world, mut h, _) = patterned(2);
    turn(&world, &mut h, 90.0);
    review(&world, &mut h);
    turn(&world, &mut h, 180.0);
    turn(&world, &mut h, 90.0);
    assert_eq!(notes(&world, "Cut"), [DIRECTION], "each new turn deletes the stored review");
}

/// A member on the stock: the stored state does not have the turn of the part.
#[test]
fn a_stock_member_asks_when_the_part_turns_after_the_review() {
    let (world, mut h, folder) = patterned(2);
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, "EM-0600-4FL", mill).expect("add tool"));
    h.execute(&world, CreateOperation::new(&world, "C", "EM-0600-4FL", SrcRef::Stock, contour_params()).unwrap_or_else(|e| panic!("{e}")));
    regroup(&world, &mut h, &folder, &["C"]);
    turn(&world, &mut h, 90.0);
    h.execute(&world, MarkOperationReviewed::new(&world, "C").expect("reviewed"));
    assert!(notes(&world, "C").is_empty());
    let rot = setup_align::rotation_from_angles([0.0, 0.0, 180.0]).expect("turn");
    h.execute(&world, MoveModel::new(&world, "part", Location { rot, ..Default::default() }).expect("the part turns"));
    assert_eq!(notes(&world, "C"), [DIRECTION]);
}

/// A damaged file: a stored review whose rotation is all zeros is no review.
/// It read as "no turn" against each state of the part.
#[test]
fn a_stored_review_with_no_rotation_in_it_asks_again() {
    let (world, mut h, _) = patterned(2);
    turn(&world, &mut h, 90.0);
    review(&world, &mut h);
    let text = save_text(&world).unwrap();
    for (what, count) in [("", 0), ("/rot", 1), ("/members/0/sources/0/0", 1)] {
        let mut doc: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut hits = 0;
        zero(&mut doc, what, &mut hits);
        assert_eq!(hits, count, "{what}");
        let read = new_world();
        open(&read, &doc.to_string()).unwrap();
        assert_eq!(notes(&read, "Cut").is_empty(), count == 0, "{what}");
    }
}

/// Write zeros at `at` in each stored review of the file.
fn zero(v: &mut serde_json::Value, at: &str, hits: &mut usize) {
    if let Some(rot) = v.get_mut("reviewed").filter(|_| !at.is_empty()).and_then(|r| r.pointer_mut(at)) {
        *rot = serde_json::json!([0.0, 0.0, 0.0, 0.0]);
        *hits += 1;
    }
    match v {
        serde_json::Value::Object(map) => map.values_mut().for_each(|v| zero(v, at, hits)),
        serde_json::Value::Array(all) => all.iter_mut().for_each(|v| zero(v, at, hits)),
        _ => {}
    }
}
