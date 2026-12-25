//! #8605: a part that is a fixture while it turns keeps its holes and asks
//! for the direction of its pattern folder. The post had a hole beside the
//! part, with no message.
//! Provenance: the probe of a review of #8431, over the parent suite.
use super::turn::{drill_holes, upright_drill};
use super::turn_carried::on_the_part;
use super::turn_pattern::{notes, row};
use super::*;
use camcraft_app::commands::turn_places::{CHECK, DIRECTION, LOOSE};
use camcraft_app::commands::{
    CreatePatternFolder, InsertPlate, MarkOperationReviewed, MoveFixture, MoveModel, PlaceOnPlate, PlatePlacement, TagFixture,
    TurnFixture, UntagFixture,
};
use camcraft_app::plate::{self, MountAt};
use camcraft_app::schema::PatternOrder;

/// The two-hole Drill in a folder, on a part that is a fixture now.
fn tagged() -> (World, History) {
    let (world, mut h) = upright_drill();
    let folder = CreatePatternFolder::new(&world, &row([1.0, 0.0, 0.0], 2), PatternOrder::ByTool, &["Cut".into()]);
    h.execute(&world, folder.expect("folder"));
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
    (world, h)
}

fn on_plate(world: &World, h: &mut History) -> String {
    let p = plate::preset("300 x 300 mm").expect("preset").params();
    let at = Location { pos: Point3::new(-150.0, -150.0, -50.0), ..Default::default() };
    let cmd = InsertPlate::new(world, &p, None, PlatePlacement::At(at)).expect("plate");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

fn place(world: &World, h: &mut History, plate: &str, yaw: f64) {
    h.execute(world, PlaceOnPlate::new(world, "part", plate, MountAt::Hole("C3".into()), yaw).expect("on the plate"));
}

/// The question on the places and the one on the copies: the post waits.
fn asks_both(world: &World, h: &mut History, what: &str) {
    assert_eq!(notes(world, "Cut"), [LOOSE, DIRECTION], "{what}");
    assert!(posts(world, h).is_err_and(|why| why.contains("direction of the copies")), "{what}: held");
}

/// Each fixture command that turns the part, or what it stands on.
#[test]
fn a_part_that_turns_as_a_fixture_keeps_its_holes_and_asks_for_the_direction() {
    for route in ["turn", "place", "plate"] {
        let (world, mut h) = tagged();
        let plate = on_plate(&world, &mut h);
        if route == "plate" {
            place(&world, &mut h, &plate, 0.0);
            assert_eq!(notes(&world, "Cut"), [LOOSE], "no turn yet");
            h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
        }
        let before = drill_holes(&world);
        match route {
            "turn" => h.execute(&world, TurnFixture::new(&world, "part", 2, -90.0).expect("turn")),
            "place" => place(&world, &mut h, &plate, 90.0),
            _ => h.execute(&world, TurnFixture::new(&world, &plate, 2, 90.0).expect("turn of the plate")),
        }
        assert_eq!(notes(&world, "Cut"), [LOOSE, DIRECTION], "{route}: held while it is a fixture");
        let after = drill_holes(&world);
        assert_ne!(after, before, "{route}");
        h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
        on_the_part(&world);
        asks_both(&world, &mut h, route);
        assert!(h.undo(&world) && h.undo(&world) && h.undo(&world), "the path, the tag and the turn");
        assert_eq!(drill_holes(&world), before, "{route}: undo");
        assert!(notes(&world, "Cut").is_empty(), "{route}: undo");
    }
}

/// A move with no turn takes the holes along, asks for one check, and asks
/// nothing of the copies. The turn of a fixture that no operation cuts asks
/// nothing.
#[test]
fn a_shift_asks_for_one_check_and_a_different_fixture_asks_nothing() {
    let (world, mut h) = tagged();
    let at = Location { pos: Point3::new(7.0, 3.0, 0.0), ..Default::default() };
    h.execute(&world, MoveFixture::new(&world, "part", at).expect("move"));
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
    let plate = on_plate(&world, &mut h);
    h.execute(&world, TurnFixture::new(&world, &plate, 2, 90.0).expect("a plate with nothing on it"));
    assert!(notes(&world, "Cut").is_empty());
    assert!(MarkOperationReviewed::new(&world, "Cut").is_err(), "nothing to review");
    h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
    on_the_part(&world);
}

/// The Drill of the hole at X-20 in a folder of two, that cuts the stock: a
/// block, or a stock made from the part.
fn on_the_stock(from_part: bool) -> (World, History) {
    on_the_stock_by(from_part, false)
}

/// The Drill with the stock as its source, or with the top face of the stock.
fn on_the_stock_by(from_part: bool, by_face: bool) -> (World, History) {
    let (p, tool) = params(OpType::Drill);
    let (world, mut h) = document(Case::Baked, tool);
    if from_part {
        let shape = StockShape::FromModel { source: "part".into() };
        h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("a stock made from the part"));
    }
    let found = operation::detect_holes(&world, "Cut", &p, Some("Setup1"), &SrcRef::Entity("part".into())).expect("holes");
    let src = if by_face { SrcRef::Selection(vec![top_of_stock(&world)]) } else { SrcRef::Stock };
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, src, p).expect("create"));
    let OpParams::Drill { mut holes, .. } = found.params.clone() else { panic!("expected Drill") };
    holes.retain(|q| q.xy.x < 0.0);
    let mut one = found.params;
    let OpParams::Drill { holes: list, .. } = &mut one else { panic!("expected Drill") };
    *list = holes;
    h.execute(&world, EditOperationParams::new(&world, "Cut", one).expect("one hole"));
    let folder = CreatePatternFolder::new(&world, &row([1.0, 0.0, 0.0], 2), PatternOrder::ByTool, &["Cut".into()]);
    h.execute(&world, folder.expect("folder"));
    (world, h)
}

fn top_of_stock(world: &World) -> operation::GeoSel {
    let name = camcraft_app::setup::stock_entity_name(world, Some("Setup1"));
    let found = model::features_of(world, &model::find_by_name(world, &name).expect("the stock")).expect("its faces");
    let up = found.faces.iter().filter(|f| f.normal[2].abs() > 0.9).max_by(|a, b| a.offset.total_cmp(&b.offset)).expect("a top");
    operation::GeoSel { entity: name, feature: operation::FeatureSel::Face(up.id) }
}

fn posts(world: &World, h: &mut History) -> Result<String, String> {
    h.execute(world, GenerateOperation::new(world, "Cut").map_err(|e| e.to_string())?);
    posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string())
}

/// #8605: a tagged body is a fixture. Its turn moves no hole of an operation on
/// the stock, and the user is asked, also when the stock was made from it.
#[test]
fn a_part_that_turns_as_a_fixture_holds_the_operations_on_its_stock() {
    for from_part in [false, true] {
        let (world, mut h) = on_the_stock(from_part);
        let before = drill_holes(&world);
        h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
        h.execute(&world, TurnFixture::new(&world, "part", 2, -90.0).expect("turn"));
        assert_eq!(notes(&world, "Cut"), [LOOSE, DIRECTION], "from_part={from_part}");
        assert_eq!(drill_holes(&world), before, "from_part={from_part}");
        h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
        assert!(posts(&world, &mut h).is_err(), "from_part={from_part}: held after the tag is gone");
    }
    let (world, mut h) = on_the_stock(false);
    let before = drill_holes(&world);
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
    h.execute(&world, TurnFixture::new(&world, "part", 2, -90.0).expect("turn"));
    assert!(h.undo(&world) && notes(&world, "Cut").is_empty(), "undo takes the notes away");
    assert_eq!(drill_holes(&world), before);
}

/// A jaw touches the stock from outside, and the part has a tag too: nothing
/// shows which one is the part. Each hole stays, and the user is asked.
#[test]
fn a_jaw_that_turns_beside_the_stock_moves_no_hole_of_the_operations_on_it() {
    let (world, mut h) = on_the_stock(false);
    // Beside the plate, on its side at +Y.
    let jaw = camcraft_app::geometry::cube(Point3::new(-10.0, CELL, -HALF_T), Point3::new(10.0, CELL + 10.0, HALF_T));
    h.execute(&world, ImportModel::from_mesh("jaw", jaw));
    for name in ["part", "jaw"] {
        h.execute(&world, TagFixture::new(&world, name, Some("Setup1")).expect("tag"));
    }
    let before = drill_holes(&world);
    h.execute(&world, TurnFixture::new(&world, "jaw", 2, 180.0).expect("turn the jaw"));
    assert_eq!(notes(&world, "Cut"), [LOOSE, DIRECTION], "a question, and no place to pick again");
    assert_eq!(drill_holes(&world), before);
}

/// The Drill is on the clipboard while its part turns as a fixture, and it
/// comes back to its folder. The folder remembers the turn, as for `MoveModel`.
#[test]
fn an_operation_on_the_clipboard_during_the_turn_is_held_when_it_is_back() {
    use camcraft_app::commands::turn_places::Places;
    use camcraft_app::commands::{DeleteOperation, PasteOperation};
    let (world, mut h, folder) = super::turn_pattern::patterned(2);
    let mut op = model::operation_of(&world, &model::find_by_name(&world, "Cut").unwrap()).unwrap();
    let places = Places::copy(&world, &op);
    h.execute(&world, DeleteOperation::new(&world, "Cut").expect("cut"));
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
    h.execute(&world, TurnFixture::new(&world, "part", 2, -90.0).expect("turn"));
    h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
    let mut carried = Vec::new();
    places.place(&world, "Cut", &mut op, &mut carried).expect("the places follow");
    h.execute(&world, PasteOperation::new(&world, "Cut", op, carried).expect("paste"));
    super::turn_pattern::regroup(&world, &mut h, &folder, &["Cut"]);
    asks_both(&world, &mut h, "back in the folder");
}

/// An older version turned the part and left the holes where they were. The
/// file does not say it, and the holes are on no hole of the part.
#[test]
fn an_older_file_with_holes_beside_a_turned_part_asks_once() {
    use camcraft_app::project::{open, save_text};
    let row_of = |file: &serde_json::Value, name: &str| file["entities"].as_array().unwrap().iter().position(|e| e["name"] == name).expect("the entity");
    for on_stock in [false, true] {
        let (world, mut h) = if on_stock { on_the_stock(false) } else { let (w, h, _) = super::turn_pattern::patterned(2); (w, h) };
        let before: serde_json::Value = serde_json::from_str(&save_text(&world).unwrap()).unwrap();
        assert!(!before.to_string().contains("places_follow"), "nothing moved: the file has no new key");
        let quarter = Location { rot: setup_align::rotation_from_angles([0.0, 0.0, -90.0]).expect("finite"), ..Default::default() };
        h.execute(&world, MoveModel::new(&world, "part", quarter).expect("turn"));
        let after: serde_json::Value = serde_json::from_str(&save_text(&world).unwrap()).unwrap();
        let mut file = before.clone();
        file["entities"][row_of(&before, "part")] = after["entities"][row_of(&after, "part")].clone();

        let old = new_world();
        open(&old, &file.to_string()).unwrap();
        assert_eq!(notes(&old, "Cut"), [CHECK, DIRECTION], "on_stock={on_stock}");
        assert!(posts(&old, &mut History::default()).is_err(), "on_stock={on_stock}: held");
        History::default().execute(&old, MarkOperationReviewed::new(&old, "Cut").expect("one review"));
        let done = new_world();
        open(&done, &save_text(&old).unwrap()).unwrap();
        assert!(notes(&done, "Cut").is_empty(), "on_stock={on_stock}: one review is enough: {:?}", notes(&done, "Cut"));
    }
}

/// The holes were stated after the part was turned: each is on its hole, so
/// an older file asks nothing.
#[test]
fn an_older_file_with_holes_on_a_turned_part_asks_nothing() {
    use camcraft_app::project::{open, save_text};
    let (world, mut h) = upright_drill();
    let quarter = Location { rot: setup_align::rotation_from_angles([0.0, 0.0, -90.0]).expect("finite"), ..Default::default() };
    h.execute(&world, MoveModel::new(&world, "part", quarter).expect("turn"));
    on_the_part(&world);
    let mut file: serde_json::Value = serde_json::from_str(&save_text(&world).unwrap()).unwrap();
    let mut keys = 0;
    for op in file["entities"].as_array_mut().unwrap().iter_mut().filter_map(|e| e.get_mut("operation")?.as_object_mut()) {
        keys += usize::from(op.remove("places_follow").is_some());
    }
    assert_eq!(keys, 1, "this version states that the holes went along");
    let old = new_world();
    open(&old, &file.to_string()).unwrap();
    assert!(notes(&old, "Cut").is_empty(), "{:?}", notes(&old, "Cut"));
}

fn turn_part(world: &World, h: &mut History) {
    h.execute(world, TagFixture::new(world, "part", Some("Setup1")).expect("tag"));
    h.execute(world, TurnFixture::new(world, "part", 2, -90.0).expect("turn"));
}

/// The part keeps its tag through the paste. The copy knows its part, so the
/// Drill on the stock is held, and the untag after it does not free it.
#[test]
fn a_drill_on_the_stock_that_is_pasted_while_its_part_is_a_fixture_is_held() {
    use camcraft_app::commands::turn_places::Places;
    use camcraft_app::commands::{DeleteOperation, PasteOperation};
    let rows = [(false, false, false), (true, false, false), (false, true, false), (true, true, false), (false, false, true)];
    for ((from_part, tagged_first, second_body), by_face) in rows.into_iter().flat_map(|r| [(r, false), (r, true)]) {
        let (world, mut h) = on_the_stock_by(from_part, by_face);
        if tagged_first {
            h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag before the copy"));
        }
        let mut op = model::operation_of(&world, &model::find_by_name(&world, "Cut").unwrap()).unwrap();
        let (places, before) = (Places::copy(&world, &op), drill_holes(&world));
        h.execute(&world, DeleteOperation::new(&world, "Cut").expect("cut"));
        if !tagged_first {
            h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag after the copy"));
        }
        h.execute(&world, TurnFixture::new(&world, "part", 2, -90.0).expect("turn"));
        if second_body {
            // The only body without a tag now, and not the part of the copy.
            let block = camcraft_app::geometry::cube(Point3::new(300.0, 0.0, 0.0), Point3::new(310.0, 10.0, 10.0));
            h.execute(&world, ImportModel::from_mesh("block", block));
        }
        let mut said = Vec::new();
        places.place(&world, "Cut", &mut op, &mut said).expect("the places follow, or are held");
        h.execute(&world, PasteOperation::new(&world, "Cut", op, said).expect("paste"));
        let (holes, asked) = (drill_holes(&world), notes(&world, "Cut"));
        assert_eq!(asked, [LOOSE], "from_part={from_part} by_face={by_face}");
        assert_eq!(holes, before, "no hole moves");
        assert!(h.undo(&world) && model::find_by_name(&world, "Cut").is_none());
        assert!(h.redo(&world));
        assert_eq!((drill_holes(&world), notes(&world, "Cut")), (holes, asked), "undo and redo");
        h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
        assert!(posts(&world, &mut h).is_err(), "from_part={from_part} tagged_first={tagged_first} second_body={second_body} by_face={by_face}");
    }
}

/// An older file whose turned part still has its tag, and an untag after it.
#[test]
fn an_older_file_with_a_turned_part_that_is_still_a_fixture_asks() {
    use camcraft_app::project::{open, save_text};
    let row_of = |file: &serde_json::Value, name: &str| file["entities"].as_array().unwrap().iter().position(|e| e["name"] == name).expect("the entity");
    for (away, by_face) in [(0.0, false), (200.0, false), (0.0, true), (200.0, true)] {
        let (world, mut h) = on_the_stock_by(false, by_face);
        let before: serde_json::Value = serde_json::from_str(&save_text(&world).unwrap()).unwrap();
        turn_part(&world, &mut h);
        let at = Location { pos: Point3::new(away, 0.0, 0.0), ..model::transform_of(&world, &model::find_by_name(&world, "part").unwrap()).unwrap() };
        h.execute(&world, MoveFixture::new(&world, "part", at).expect("move"));
        let after: serde_json::Value = serde_json::from_str(&save_text(&world).unwrap()).unwrap();
        let mut file = before.clone();
        file["entities"][row_of(&before, "part")] = after["entities"][row_of(&after, "part")].clone();
        let old = new_world();
        open(&old, &file.to_string()).unwrap();
        assert!(notes(&old, "Cut").contains(&CHECK.to_owned()), "away={away} by_face={by_face}: {:?}", notes(&old, "Cut"));
        let mut h = History::default();
        h.execute(&old, UntagFixture::new(&old, "part").expect("untag"));
        assert!(posts(&old, &mut h).is_err(), "away={away} by_face={by_face}: held");
    }
}

/// A tagged part in its stock, and then out of it: each move asks for a check of a slot on the stock, and so does a paste.
#[test]
fn a_fixture_that_can_be_the_part_asks_for_a_check_of_the_places_on_the_stock() {
    for others in [0, 1] {
        the_moved_fixture_asks(others);
    }
}

fn the_moved_fixture_asks(others: i32) {
    use camcraft_app::commands::turn_places::Places;
    let (p, tool) = a_slot();
    let (world, mut h) = document(Case::Baked, tool);
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
    (0..others).for_each(|k| body_beside(&world, &mut h, k));
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
    let to = |x: f64| Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() };
    let slot = |world: &World| model::operation_of(world, &model::find_by_name(world, "Cut").unwrap()).unwrap();
    let first = slot(&world);
    h.execute(&world, MoveFixture::new(&world, "part", to(500.0)).expect("out of the stock"));
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
    assert!(slot(&world) == first, "a fixture takes no slot with it");
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("the user confirms"));
    let (mut copy, places) = (slot(&world), Places::copy(&world, &slot(&world)));
    h.execute(&world, MoveFixture::new(&world, "part", to(520.0)).expect("again"));
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
    let mut said = Vec::new();
    places.place(&world, "Cut2", &mut copy, &mut said).expect("a check");
    assert_eq!(said, [LOOSE]);
    assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "held until the user checks it");
    assert!(MarkOperationReviewed::new(&world, "Cut").is_ok(), "the user can confirm");
}

/// An older file can show a hole at the place, and it is not the hole that the
/// operation drilled: it lies at a different height, or a half turn put the
/// other hole of the part there, which has a different size.
#[test]
fn an_older_file_asks_when_the_hole_at_the_place_is_a_different_one() {
    use camcraft_app::project::{open, save_text};
    let half = setup_align::rotation_from_angles([0.0, 0.0, 180.0]).expect("finite");
    let up = Location { pos: Point3::new(0.0, 0.0, 3.0), ..Default::default() };
    let rows = [("height", up), ("size", Location { rot: half, ..Default::default() })];
    for ((what, at), on_stock) in rows.into_iter().flat_map(|r| [(r, false), (r, true)]) {
        let (world, mut h) = if on_stock { on_the_stock(false) } else { upright_drill() };
        let mut file: serde_json::Value = serde_json::from_str(&save_text(&world).unwrap()).unwrap();
        h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
        h.execute(&world, MoveFixture::new(&world, "part", at).expect("move"));
        let after: serde_json::Value = serde_json::from_str(&save_text(&world).unwrap()).unwrap();
        let part = |file: &serde_json::Value| file["entities"].as_array().unwrap().iter().position(|e| e["name"] == "part").expect("the part");
        let row = part(&file);
        file["entities"][row] = after["entities"][part(&after)].clone();
        let old = new_world();
        open(&old, &file.to_string()).unwrap();
        assert!(notes(&old, "Cut").contains(&CHECK.to_owned()), "{what} on_stock={on_stock}: {:?}", notes(&old, "Cut"));
    }
}

fn a_slot() -> (OpParams, &'static str) {
    let mut p = retype_params(&contour_params(), OpType::Slot as usize);
    let OpParams::Slot { width, .. } = &mut p else { panic!("expected Slot") };
    *width = 6.0;
    (p, "EM-0400-2FL")
}

fn body_beside(world: &World, h: &mut History, k: i32) {
    let x = 300.0 + 50.0 * f64::from(k);
    let block = camcraft_app::geometry::cube(Point3::new(x, 0.0, 0.0), Point3::new(x + 10.0, 10.0, 10.0));
    h.execute(world, ImportModel::from_mesh(&format!("block{k}"), block));
}

#[path = "turn_fixture_stock.rs"]
mod stock;
#[path = "turn_fixture_fields.rs"]
mod fields;
#[path = "turn_fixture_setups.rs"]
mod setups;
#[path = "turn_from_previous.rs"]
mod from_previous;
#[path = "turn_box_stock.rs"]
mod box_stock;
