//! #8878: an operation on the stock, in a setup that takes what the setup
//! before it leaves and has no stock entity of its own. Its places belong to
//! the part in the carried stock, so it goes along or asks as an operation in
//! Setup1 does. It posted the old holes, with no message.
//! Provenance: the rows of the issue, over the analytic plate of the parent suite.
use super::*;
use camcraft_app::commands::turn_places::{Places, REPICK};
use camcraft_app::commands::{ActivateSetup, CreateSetup, MarkOperationReviewed, SetSetupMachine, SetSetupStockSource};
use camcraft_app::project::{open, save_text};
use camcraft_app::schema::Operation;
use camcraft_app::{setup, setup_stock::StockSource};

const MILL: &str = "EM-0600-4FL";
const SETUPS: [&str; 3] = ["Setup1", "Setup2", "Setup3"];

/// The plate in the stock of Setup1. Setup2 and Setup3 take what is left. The
/// operation `Cut` on the stock is in `at`. No pattern folder: its question would
/// hold the post too.
fn carried(at: &str, from_part: bool, op: (OpParams, &'static str), first: bool) -> (World, History) {
    let (p, tool) = op;
    let (world, mut h) = document(Case::Baked, tool);
    if from_part {
        let shape = StockShape::FromModel { source: "part".into() };
        h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("a stock made from the part"));
    }
    for name in &SETUPS[1..] {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("a setup"));
        h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::FromPrevious).expect("what is left"));
        assert!(setup::stock_entity(&world, Some(name)).is_none(), "{name} has no stock of its own");
    }
    if first {
        activate(&world, &mut h, "Setup1");
        let mill = catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, MILL, mill).expect("add tool"));
        h.execute(&world, CreateOperation::new(&world, "First", MILL, SrcRef::Stock, contour_params()).expect("an operation before it"));
        h.execute(&world, GenerateOperation::new(&world, "First").expect("its path"));
    }
    activate(&world, &mut h, at);
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
    assert_eq!(cut(&world).setup.as_deref(), Some(at));
    (world, h)
}

fn activate(world: &World, h: &mut History, name: &str) {
    if setup::active(world).as_deref() != Some(name) {
        h.execute(world, ActivateSetup::new(world, Some(name)).expect("activate"));
    }
}

fn cut(world: &World) -> Operation {
    model::operation_of(world, &model::find_by_name(world, "Cut").unwrap()).unwrap()
}

/// The Drill of the hole at X-20.
fn one_hole() -> (OpParams, &'static str) {
    let (p, tool) = params(OpType::Drill);
    let (world, _) = document(Case::Baked, tool);
    let mut found = operation::detect_holes(&world, "Cut", &p, Some("Setup1"), &SrcRef::Entity("part".into())).expect("holes").params;
    let OpParams::Drill { holes, .. } = &mut found else { panic!("expected Drill") };
    holes.retain(|q| q.xy.x < 0.0);
    assert_eq!(holes.len(), 1);
    (found, tool)
}

fn quarter() -> Location {
    Location { rot: setup_align::rotation_from_angles([0.0, 0.0, -90.0]).expect("finite"), ..Default::default() }
}

/// Each way in which the part turns, and the older file that does not say it.
fn turned(way: &str, world: World, mut h: History) -> (World, History) {
    let read = |w: &World| serde_json::from_str::<serde_json::Value>(&save_text(w).unwrap()).unwrap();
    let row_of = |file: &serde_json::Value| file["entities"].as_array().unwrap().iter().position(|e| e["name"] == "part").expect("the part");
    let mut file = read(&world);
    if way == "fixture" {
        turn_part(&world, &mut h);
        h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
        return (world, h);
    }
    h.execute(&world, MoveModel::new(&world, "part", quarter()).expect("turn"));
    if way == "model" {
        return (world, h);
    }
    let (at, after) = (row_of(&file), read(&world));
    file["entities"][at] = after["entities"][row_of(&after)].clone();
    let old = new_world();
    open(&old, &file.to_string()).unwrap();
    (old, History::default())
}

/// The hole at X-20 after a quarter turn to the right.
fn on_the_part_at_y(holes: &[camcraft_app::drilling::Hole], y: f64) {
    assert!(holes.len() == 1 && holes[0].xy.x.hypot(holes[0].xy.y - y) < 1e-6, "{holes:?}");
}

/// The rows of the issue. The operation in Setup2 and in Setup3 has the same
/// holes and the same questions as in Setup1, or a harder one. The old hole never
/// posts.
#[test]
fn a_drill_on_the_carried_stock_goes_along_or_asks_as_in_the_first_setup() {
    for (way, question) in [("model", None), ("fixture", Some(LOOSE)), ("older file", Some(CHECK))] {
        for (from_part, first) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut seen = Vec::new();
            for at in SETUPS {
                let (world, h) = carried(at, from_part, one_hole(), first);
                let before = drill_holes(&world);
                let (world, mut h) = turned(way, world, h);
                let (after, asked) = (drill_holes(&world), notes(&world, "Cut"));
                let row = format!("{way}, from_part={from_part}, first={first}, {at}");
                assert!(after != before || !asked.is_empty(), "{row}: the old hole and no question");
                if let Some(question) = question {
                    assert!(asked.contains(&question.to_owned()), "{row}: {asked:?}");
                }
                let program = posts(&world, &mut h);
                if asked.is_empty() {
                    assert!(from_part && way == "model" && at == "Setup1", "{row}: no question");
                    on_the_part_at_y(&after, 20.0);
                } else {
                    assert!(program.is_err(), "{row}: it posts, {asked:?}");
                }
                seen.push((after, asked));
            }
            // The generation reads a carried stock as its box, which shows no
            // hole: a hole of the part is then not proven, and needs a new pick.
            if way == "model" && from_part {
                assert!(seen[0].1.is_empty() && seen[1].1 == [REPICK], "{seen:?}");
                seen.remove(0);
            }
            assert!(seen.iter().all(|s| s == &seen[0]), "{way}, from_part={from_part}, first={first}: {seen:?}");
        }
    }
}

/// One review is the answer to an older file, and the next save keeps it.
#[test]
fn an_older_file_with_a_drill_on_the_carried_stock_asks_once() {
    let (world, h) = carried("Setup2", false, one_hole(), false);
    let (old, mut h) = turned("older file", world, h);
    assert_eq!(notes(&old, "Cut"), [CHECK]);
    h.execute(&old, MarkOperationReviewed::new(&old, "Cut").expect("one review"));
    let done = new_world();
    open(&done, &save_text(&old).unwrap()).unwrap();
    assert!(notes(&done, "Cut").is_empty(), "{:?}", notes(&done, "Cut"));
}

/// A part that did not turn: no file asks, and the program posts.
#[test]
fn a_drill_on_the_carried_stock_of_a_part_that_lies_still_asks_nothing() {
    let (world, _) = carried("Setup2", false, one_hole(), false);
    let again = new_world();
    open(&again, &save_text(&world).unwrap()).unwrap();
    assert!(notes(&again, "Cut").is_empty(), "{:?}", notes(&again, "Cut"));
    posts(&again, &mut History::default()).expect("the hole of the part");
}

/// The start of a Slot on the carried stock, before and after a move of the
/// part by X4 Y1.
fn slot_after_a_move(at: &str, prepare: impl Fn(&World, &mut History)) -> [f64; 2] {
    let (world, mut h) = carried(at, false, a_slot(), false);
    prepare(&world, &mut h);
    let start = |world: &World| match cut(world).params {
        OpParams::Slot { a, .. } => a,
        other => panic!("expected Slot, got {other:?}"),
    };
    let before = start(&world);
    let to = Location { pos: Point3::new(4.0, 1.0, 0.0), ..Default::default() };
    h.execute(&world, MoveModel::new(&world, "part", to).expect("move the part"));
    let after = start(&world);
    assert!(h.undo(&world));
    assert_eq!(start(&world), before, "undo");
    assert!(h.redo(&world));
    assert_eq!(start(&world), after, "redo");
    [after.x - before.x, after.y - before.y]
}

/// The move goes along the axes of the setup of the operation. A carry that the
/// simulation refuses changes nothing of that: the places are still on the part.
#[test]
fn a_slot_on_the_carried_stock_goes_along_in_the_axes_of_its_setup() {
    let near = |got: [f64; 2], want: [f64; 2], what: &str| {
        assert!((got[0] - want[0]).hypot(got[1] - want[1]) < 1e-9, "{what}: {got:?} for {want:?}");
    };
    for at in SETUPS {
        near(slot_after_a_move(at, |_, _| {}), [4.0, 1.0], at);
        let turn = |world: &World, h: &mut History| {
            h.execute(world, AlignPartToSetup::angles(world, at, [0.0, 0.0, 90.0]).expect("turn the setup"));
        };
        near(slot_after_a_move(at, turn), [-1.0, 4.0], &format!("{at}, turned"));
    }
    let refused = |world: &World, h: &mut History| {
        h.execute(world, SetSetupMachine::builtin(world, "Setup2", "Tormach 770M").expect("a different machine"));
        assert!(camcraft_app::setup_stock::carry_refusal(world, "Setup2").is_some());
    };
    near(slot_after_a_move("Setup2", refused), [4.0, 1.0], "a refused carry");
}

/// Setup2 has a block of its own from before, made from a different body. It
/// takes what Setup1 leaves now, so that block says nothing of its part.
#[test]
fn an_unused_block_of_the_setup_does_not_hide_the_part_in_the_carried_stock() {
    for (body, goes) in [("part", true), ("block0", false)] {
        let (p, tool) = a_slot();
        let (world, mut h) = document(Case::Baked, tool);
        body_beside(&world, &mut h, 0);
        let made_from = |source: &str| StockShape::FromModel { source: source.into() };
        h.execute(&world, SetStock::new(&world, made_from("part"), Location::default()).expect("the stock of Setup1"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
        activate(&world, &mut h, "Setup2");
        h.execute(&world, SetStock::new(&world, made_from("block0"), Location::default()).expect("a block of its own"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("what is left"));
        assert!(setup::stock_entity(&world, Some("Setup2")).is_some());
        h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
        let before = cut(&world);
        let to = Location { pos: Point3::new(4.0, 1.0, 0.0), ..Default::default() };
        h.execute(&world, MoveModel::new(&world, body, to).expect("move"));
        assert_eq!(cut(&world) != before, goes, "{body} moves");
    }
}

/// A copy from Setup1 to Setup2 stays on the same stock: no question, until
/// the part moves as a fixture.
#[test]
fn a_paste_onto_the_carried_stock_asks_only_after_a_move() {
    for moved in [false, true] {
        let (world, mut h) = carried("Setup1", false, a_slot(), false);
        let op = cut(&world);
        let (places, mut said) = (Places::copy(&world, &op), Vec::new());
        if moved {
            turn_part(&world, &mut h);
        }
        let mut pasted = Operation { setup: Some("Setup2".into()), ..op.clone() };
        places.place(&world, "Cut2", &mut pasted, &mut said).expect("a paste");
        assert!(pasted.params == op.params, "moved={moved}: the slot stays");
        assert_eq!(said, vec![LOOSE; usize::from(moved)], "moved={moved}");
    }
}

/// A review of the copies covers the stock that they are on. A new stock asks
/// again, as in Setup1.
#[test]
fn a_review_of_the_copies_on_the_carried_stock_ends_with_that_stock() {
    for at in SETUPS {
        let (world, mut h) = carried(at, false, a_slot(), false);
        let folder = CreatePatternFolder::new(&world, &row([1.0, 0.0, 0.0], 2), PatternOrder::ByTool, &["Cut".into()]);
        h.execute(&world, folder.expect("folder"));
        h.execute(&world, MoveModel::new(&world, "part", quarter()).expect("turn"));
        assert_eq!(notes(&world, "Cut"), [DIRECTION], "{at}");
        h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
        assert!(notes(&world, "Cut").is_empty(), "{at}");
        activate(&world, &mut h, "Setup1");
        let block = StockShape::Box { dx: 90.0, dy: 90.0, dz: 10.0 };
        let below = Location { pos: Point3::new(0.0, 0.0, -HALF_T), ..Default::default() };
        h.execute(&world, SetStock::new(&world, block, below).expect("a new stock"));
        assert_eq!(notes(&world, "Cut"), [DIRECTION], "{at}: a different stock");
    }
}

#[path = "turn_two_stocks.rs"]
mod two_stocks;
