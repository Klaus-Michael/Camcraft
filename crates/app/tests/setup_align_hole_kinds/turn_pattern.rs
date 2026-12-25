//! #8412, review 2 of #8431: a turn carries copy 1 of a pattern folder and
//! not the direction of the copies. The simulation judges copy 1 only, so
//! the post waits until the user marks the direction as reviewed.
//! Provenance: the probe of the review, over the plate of the parent suite.
use super::turn::{drill_holes, upright_drill};
use super::*;
use camcraft_app::commands::turn_places::{DIRECTION, Places, review_notes};
use camcraft_app::commands::{
    CreatePatternFolder, CreateSetup, EditPatternFolder, MarkOperationReviewed, MoveModel, PasteOperation, PatternEdit,
    SetOperationSetup, SetPatternInstanceEnabled, SetPatternMembers,
};
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::schema::{PatternKind, PatternOrder};

pub(super) const PITCH: f64 = 2.0 * CELL;
const MILL: &str = "EM-0600-4FL";

pub(super) fn row(dir: [f64; 3], count: u32) -> PatternKind {
    PatternKind::Linear { dir, count, spacing: PITCH }
}

/// A Drill on the hole at X-20 only. The second hole is copy 2.
pub(super) fn patterned(count: u32) -> (World, History, String) {
    let (world, mut h) = upright_drill();
    let entity = model::find_by_name(&world, "Cut").unwrap();
    let mut op = model::operation_of(&world, &entity).unwrap();
    let OpParams::Drill { holes, .. } = &mut op.params else { panic!("expected Drill") };
    holes.retain(|q| q.xy.x < 0.0);
    assert_eq!(holes.len(), 1);
    h.execute(&world, EditOperationParams::new(&world, "Cut", op.params).unwrap());
    let folder = CreatePatternFolder::new(&world, &row([1.0, 0.0, 0.0], count), PatternOrder::ByTool, &["Cut".into()]).expect("folder");
    let key = folder.name().to_owned();
    h.execute(&world, folder);
    (world, h, key)
}

pub(super) fn notes(world: &World, op: &str) -> Vec<String> {
    review_notes(world, &model::find_by_name(world, op).expect("the operation"))
}

fn post(world: &World, h: &mut History) -> Result<String, String> {
    h.execute(world, GenerateOperation::new(world, "Cut").expect("copy 1 generates"));
    posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string())
}

pub(super) fn assert_held(world: &World, h: &mut History, what: &str) {
    assert_eq!(notes(world, "Cut"), [DIRECTION], "{what}");
    let why = post(world, h).expect_err("the copies are not on the part");
    assert!(why.contains("direction of the copies"), "{what}: {why}");
}

/// The two turns of the review. Both posted a hole beside the part.
#[test]
fn a_turn_of_a_patterned_drill_holds_the_post_until_the_direction_is_checked() {
    for angles in [[0.0, 0.0, 90.0], [0.0, 180.0, 0.0]] {
        let (world, mut h, _) = patterned(2);
        post(&world, &mut h).expect("the two holes of the part");
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", angles).expect("turn"));
        assert_held(&world, &mut h, &format!("{angles:?}"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 45.0]).expect("another turn"));
        assert_eq!(notes(&world, "Cut"), [DIRECTION], "one note for each member");
        assert!(h.undo(&world) && h.undo(&world) && h.undo(&world), "the turn, the path and the first turn");
        assert!(notes(&world, "Cut").is_empty(), "undo removes the hold");
        post(&world, &mut h).expect("as before the turn");
    }
}

/// No edit is the answer, also not the right direction: only the user knows
/// that each direction was checked. After that the two holes post.
#[test]
fn no_edit_clears_the_note_and_the_review_does() {
    let (world, mut h, folder) = patterned(2);
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    let at = drill_holes(&world)[0].xy;
    assert!(at.x.abs() < 1e-5 && (at.y + CELL).abs() < 1e-5, "copy 1 is on its hole: {at:?}");
    let edit = |kind| PatternEdit { kind: Some(kind), ..Default::default() };
    h.execute(&world, EditPatternFolder::new(&world, &folder, &edit(row([1.0, 0.0, 0.0], 3))).expect("a new count"));
    assert_eq!(notes(&world, "Cut"), [DIRECTION]);
    h.execute(&world, EditPatternFolder::new(&world, &folder, &edit(row([0.0, 1.0, 0.0], 2))).expect("a new direction"));
    assert_held(&world, &mut h, "the right direction, not reviewed");
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("reviewed"));
    post(&world, &mut h).expect("both holes of the turned part");
    assert!(h.undo(&world) && h.undo(&world), "the path and the review");
    assert_eq!(notes(&world, "Cut"), [DIRECTION]);
    regroup(&world, &mut h, &folder, &[]);
    assert!(MarkOperationReviewed::new(&world, "Cut").is_err(), "outside the folder there is nothing to review");
    regroup(&world, &mut h, &folder, &["Cut"]);
    assert_eq!(notes(&world, "Cut"), [DIRECTION], "it is back with no review");
}

/// Whole parts on the table keep their pitch: the user confirms that.
#[test]
fn the_user_can_confirm_the_direction() {
    let (world, mut h, _) = patterned(2);
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 180.0]).expect("turn"));
    assert_held(&world, &mut h, "half a turn");
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("a note, not a refusal"));
    assert!(notes(&world, "Cut").is_empty());
}

#[test]
fn a_move_with_no_turn_and_a_single_copy_ask_nothing() {
    let shift = Location { pos: Point3::new(4.0, 1.0, 0.0), ..Default::default() };
    let (world, mut h, _) = patterned(2);
    h.execute(&world, MoveModel::new(&world, "part", shift).expect("move"));
    assert!(notes(&world, "Cut").is_empty(), "the copies move with copy 1");
    let (world, mut h, _) = patterned(1);
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    assert!(notes(&world, "Cut").is_empty(), "one copy is the member itself");
}

/// A copy that is off during the turn can be switched on after it.
#[test]
fn a_copy_that_was_off_during_the_turn_is_held_too() {
    let (world, mut h, folder) = patterned(2);
    h.execute(&world, SetPatternInstanceEnabled::new(&world, &folder, 2, false).expect("off"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    h.execute(&world, SetPatternInstanceEnabled::new(&world, &folder, 2, true).expect("on"));
    assert_held(&world, &mut h, "copy 2 is on again");
}

/// A member that goes out of its setup and comes back after a turn there
/// turns against the direction of its folder.
#[test]
fn a_member_that_comes_back_to_a_turned_setup_is_held() {
    let (world, mut h, _) = patterned(2);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup2")).expect("out"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    assert!(notes(&world, "Cut").is_empty(), "Setup2 did not turn");
    h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup1")).expect("back"));
    assert_eq!(notes(&world, "Cut"), [DIRECTION]);
}

/// A member with no stored place cuts the turned part too, and its copies
/// have the same direction. On faces of two parts, a turn of one part says
/// so with the note; it is not refused for places that the member has not.
#[test]
fn a_member_with_no_stored_place_is_held_and_a_saved_file_keeps_the_note() {
    let (world, mut h, _) = patterned(2);
    let plug = moved(target(), Point3::new(200.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
    h.execute(&world, ImportModel::from_mesh("other", Mesh::from_facets(plug)));
    let mill = catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, MILL, mill).expect("add tool"));
    let face = |part: &str| GeoSel { entity: part.into(), feature: FeatureSel::Face(0) };
    let (one, two) = (SrcRef::Entity("part".into()), SrcRef::Selection(vec![face("part"), face("other")]));
    for (name, src) in [("One", one), ("Two", two)] {
        h.execute(&world, CreateOperation::new(&world, name, MILL, src, contour_params()).expect("a contour"));
        let made = CreatePatternFolder::new(&world, &row([1.0, 0.0, 0.0], 2), PatternOrder::ByTool, &[name.into()]);
        h.execute(&world, made.expect("folder"));
    }
    let q = setup_align::rotation_from_angles([0.0, 0.0, 90.0]).expect("turn");
    h.execute(&world, MoveModel::new(&world, "part", Location { rot: q, ..Default::default() }).expect("turn of the part itself"));
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let path = dir.path().join("pattern.camproj");
    camcraft_app::project::save(&world, &path).unwrap();
    let reopened = new_world();
    camcraft_app::project::load(&reopened, &path).unwrap();
    for w in [&world, &reopened] {
        for op in ["Cut", "One", "Two"] {
            assert_eq!(notes(w, op), [DIRECTION], "{op}");
        }
    }
}

pub(super) fn regroup(world: &World, h: &mut History, folder: &str, members: &[&str]) {
    let members: Vec<String> = members.iter().map(|m| (*m).to_owned()).collect();
    h.execute(world, SetPatternMembers::new(world, folder, &members).expect("the members"));
}

/// The folder remembers the turn, so a member that was out of it during the
/// turn is held when it comes back. Without that, the post had the second
/// hole at X40 Y-20 after a quarter turn, and at X60 after half a turn.
#[test]
fn a_member_that_was_out_of_the_folder_during_the_turn_is_held_when_it_is_back() {
    let turns = [([0.0, 0.0, 90.0], [0.0, -CELL]), ([0.0, 0.0, 180.0], [CELL, 0.0]), ([0.0, 180.0, 0.0], [CELL, 0.0])];
    for (by_part, (q, hole)) in turns.into_iter().flat_map(|t| [(false, t), (true, t)]) {
        let (world, mut h, folder) = patterned(2);
        regroup(&world, &mut h, &folder, &[]);
        if by_part {
            let rot = setup_align::rotation_from_angles(q).expect("turn");
            h.execute(&world, MoveModel::new(&world, "part", Location { rot, ..Default::default() }).expect("turn of the part"));
        } else {
            h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", q).expect("turn of the setup"));
        }
        let at = drill_holes(&world)[0].xy;
        assert!((at.x - hole[0]).abs() < 1e-5 && (at.y - hole[1]).abs() < 1e-5, "{q:?}: copy 1 goes with the part: {at:?}");
        assert!(!notes(&world, "Cut").iter().any(|n| n == DIRECTION), "no copies: nothing to ask");
        let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let path = dir.path().join("turned.camproj");
        camcraft_app::project::save(&world, &path).unwrap();
        let reopened = new_world();
        camcraft_app::project::load(&reopened, &path).unwrap();
        for (w, h) in [(&world, &mut h), (&reopened, &mut History::default())] {
            regroup(w, h, &folder, &["Cut"]);
            assert_held(w, h, &format!("back in the folder, {q:?}, by_part {by_part}"));
            assert!(h.undo(w) && h.undo(w), "the path and the members");
            assert!(!notes(w, "Cut").iter().any(|n| n == DIRECTION), "undo removes the note");
        }
        assert!(h.undo(&world), "the turn");
        regroup(&world, &mut h, &folder, &["Cut"]);
        assert!(notes(&world, "Cut").is_empty(), "undo of the turn: the direction is right again");
        post(&world, &mut h).expect("the two holes of the part");
    }
}

/// A folder of one copy asks nothing at the turn. Its second copy does.
#[test]
fn a_copy_that_is_added_after_the_turn_in_the_old_direction_is_held() {
    let edit = |kind| PatternEdit { kind: Some(kind), ..Default::default() };
    let (world, mut h, folder) = patterned(1);
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    assert!(notes(&world, "Cut").is_empty());
    h.execute(&world, EditPatternFolder::new(&world, &folder, &edit(row([1.0, 0.0, 0.0], 2))).expect("copy 2"));
    assert_held(&world, &mut h, "copy 2 in the old direction");
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("confirmed"));
    h.execute(&world, EditPatternFolder::new(&world, &folder, &edit(row([1.0, 0.0, 0.0], 3))).expect("copy 3"));
    assert_eq!(notes(&world, "Cut"), [DIRECTION], "nobody looked at copy 3");
}

/// A review with a row of one copy does not show the direction of that row,
/// so its first copies ask again. The review of the full grid is the last one.
#[test]
fn a_row_that_made_no_copies_at_the_review_asks_again() {
    let edit = |kind| PatternEdit { kind: Some(kind), ..Default::default() };
    let grid = |count1| PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1, spacing1: PITCH, dir2: [0.0, 1.0, 0.0], count2: 2, spacing2: PITCH };
    let (world, mut h, folder) = patterned(1);
    h.execute(&world, EditPatternFolder::new(&world, &folder, &edit(grid(1))).expect("before the turn"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("the second row is right"));
    assert!(notes(&world, "Cut").is_empty());
    h.execute(&world, EditPatternFolder::new(&world, &folder, &edit(grid(2))).expect("copies in the first row"));
    assert_held(&world, &mut h, "the first row was not reviewed");
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("the full grid"));
    regroup(&world, &mut h, &folder, &[]);
    regroup(&world, &mut h, &folder, &["Cut"]);
    assert!(notes(&world, "Cut").is_empty(), "the same state again: the review covers it");
}

/// A copy of the operation from before the turn goes into the folder.
#[test]
fn an_operation_that_is_pasted_into_the_folder_after_the_turn_is_held() {
    let (world, mut h, folder) = patterned(2);
    let mut op = model::operation_of(&world, &model::find_by_name(&world, "Cut").unwrap()).unwrap();
    let places = Places::copy(&world, &op);
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 180.0]).expect("turn"));
    let mut carried = Vec::new();
    places.place(&world, "Pasted", &mut op, &mut carried).expect("the places follow the part");
    h.execute(&world, PasteOperation::new(&world, "Pasted", op, carried).expect("paste"));
    assert!(notes(&world, "Pasted").is_empty(), "not in the folder yet");
    regroup(&world, &mut h, &folder, &["Pasted"]);
    assert_eq!(notes(&world, "Pasted"), [DIRECTION]);
}

/// The two rows of the pre-check of #8431: a direction that stays keeps the
/// note. They posted a copy at X40 Y-20 and at X25.858 Y-14.142.
#[test]
fn a_direction_that_stays_in_a_new_grid_keeps_the_note() {
    let edit = |kind| PatternEdit { kind: Some(kind), ..Default::default() };
    let grid = |count2, dir2| PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 2, spacing1: PITCH, dir2, count2, spacing2: PITCH };
    let (y, slant) = ([0.0, 1.0, 0.0], [-1.0, 1.0, 0.0]);
    for (before, angle, after) in [(row([1.0, 0.0, 0.0], 2), 90.0, grid(1, y)), (grid(2, y), 45.0, grid(2, slant))] {
        let (world, mut h, folder) = patterned(1);
        h.execute(&world, EditPatternFolder::new(&world, &folder, &edit(before)).expect("before the turn"));
        assert!(notes(&world, "Cut").is_empty());
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, angle]).expect("turn"));
        h.execute(&world, EditPatternFolder::new(&world, &folder, &edit(after)).expect("one direction stays"));
        assert_held(&world, &mut h, &format!("{angle} degrees"));
    }
}

/// The folder has only a member of another part when the part turns.
#[test]
fn a_folder_with_a_member_of_another_part_remembers_the_turn() {
    let (world, mut h, folder) = patterned(2);
    let plug = moved(target(), Point3::new(200.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
    h.execute(&world, ImportModel::from_mesh("other", Mesh::from_facets(plug)));
    let mill = catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, MILL, mill).expect("add tool"));
    h.execute(&world, CreateOperation::new(&world, "Other", MILL, SrcRef::Entity("other".into()), contour_params()).expect("a contour"));
    regroup(&world, &mut h, &folder, &["Other"]);
    let rot = setup_align::rotation_from_angles([0.0, 0.0, 90.0]).expect("turn");
    h.execute(&world, MoveModel::new(&world, "part", Location { rot, ..Default::default() }).expect("turn of the first part"));
    assert_eq!(notes(&world, "Other"), [DIRECTION], "a turn of a part asks for each folder: once too many here");
    regroup(&world, &mut h, &folder, &["Other", "Cut"]);
    for op in ["Cut", "Other"] {
        assert_eq!(notes(&world, op), [DIRECTION], "{op}: the turn asks for each member");
    }
}

/// An old direction is old in each row, and also when it comes back from a
/// display with a small difference. Both cases posted a copy at an old place.
#[test]
fn an_old_direction_in_the_other_row_or_read_back_keeps_the_note() {
    let edit = |kind| PatternEdit { kind: Some(kind), ..Default::default() };
    let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let slant = [1.0, 1.0, 0.0];
    let near = [std::f64::consts::FRAC_1_SQRT_2, 0.7068, 0.0];
    let other_row = PatternKind::Grid { dir1: y, count1: 2, spacing1: PITCH, dir2: x, count2: 2, spacing2: PITCH };
    for (before, after) in [(x, other_row), (slant, row(near, 3)), (slant, row([0.707, 0.707, 0.0], 3)), (slant, row([1.0, 1.0 + 1e-15, 0.0], 3))] {
        let (world, mut h, folder) = patterned(1);
        h.execute(&world, EditPatternFolder::new(&world, &folder, &edit(row(before, 2))).expect("before the turn"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
        h.execute(&world, EditPatternFolder::new(&world, &folder, &edit(after.clone())).expect("an old direction stays"));
        assert_held(&world, &mut h, &format!("{after:?}"));
    }
}

/// An older version turned the part and saved. The holes were picked again
/// there, and each place is right, so only this note speaks of the copies.
#[test]
fn a_turned_folder_of_an_older_file_asks_once() {
    use camcraft_app::project::{open, save_text};
    let (world, mut h, _) = patterned(2);
    assert!(!save_text(&world).unwrap().contains("\"direction\""), "no turn: the file has no new key");
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("reviewed"));
    let text = save_text(&world).unwrap();
    let own = new_world();
    open(&own, &text).unwrap();
    assert!(notes(&own, "Cut").is_empty(), "a save of this version keeps the review");
    let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
    let rows = file["entities"].as_array_mut().unwrap().iter_mut().filter_map(|e| e.get_mut("pattern")?.as_object_mut());
    assert_eq!(rows.map(|p| usize::from(p.remove("direction").is_some())).sum::<usize>(), 1);
    let old = new_world();
    open(&old, &file.to_string()).unwrap();
    assert_held(&old, &mut History::default(), "an older file");
    History::default().execute(&old, MarkOperationReviewed::new(&old, "Cut").expect("one review"));
    let done = new_world();
    open(&done, &save_text(&old).unwrap()).unwrap();
    assert!(notes(&done, "Cut").is_empty(), "one review is enough");
}
