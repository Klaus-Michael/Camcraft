//! #8878: Setup2 takes what Setup1 leaves, and it has a block of its own too.
//! The carried box can name no part, or the wrong one. Then the block of Setup2
//! still says which part the operation cuts, or the user is asked.
//! Provenance: the rows of the review of #8898, over the analytic plate of the
//! parent suite.
use super::*;

const NEAR: f64 = 1e-9;

fn made_from(source: &str) -> StockShape {
    StockShape::FromModel { source: source.into() }
}

fn shift(x: f64, y: f64) -> Location {
    Location { pos: Point3::new(x, y, 0.0), ..Default::default() }
}

/// How Setup2 comes to take the carried stock.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Carry {
    Stored,
    /// No choice of the user: Setup2 holds the part turned by 90 degrees.
    Implicit,
}

/// The plate and a second body, Setup1 with its stock (`None`: the box), and
/// Setup2 with a block of its own made from the plate. `Cut` is in Setup2.
fn two_stocks(carry: Carry, first: Option<&str>, second: Mesh, (p, tool): (OpParams, &'static str)) -> (World, History) {
    let (world, mut h) = document(Case::Baked, tool);
    h.execute(&world, ImportModel::from_mesh("other", second));
    if let Some(source) = first {
        h.execute(&world, SetStock::new(&world, made_from(source), Location::default()).expect("the stock of Setup1"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    activate(&world, &mut h, "Setup2");
    h.execute(&world, SetStock::new(&world, made_from("part"), Location::default()).expect("a block of its own"));
    match carry {
        Carry::Stored => h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("what is left")),
        Carry::Implicit => h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).expect("turn the setup")),
    }
    assert!(camcraft_app::setup_stock::uses_carried_stock(&world, Some("Setup2")), "{carry:?}");
    assert!(setup::stock_entity(&world, Some("Setup2")).is_some(), "{carry:?}");
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
    (world, h)
}

fn far() -> Mesh {
    camcraft_app::geometry::cube(Point3::new(300.0, 0.0, 0.0), Point3::new(310.0, 10.0, 10.0))
}

/// A small body in the box of Setup1.
fn inside() -> Mesh {
    camcraft_app::geometry::cube(Point3::new(-2.0, -2.0, -2.0), Point3::new(2.0, 2.0, 2.0))
}

fn start(op: &Operation) -> [f64; 2] {
    let OpParams::Slot { a, .. } = &op.params else { panic!("expected Slot") };
    [a.x, a.y]
}

fn went(before: &Operation, after: &Operation, want: [f64; 2], what: &str) {
    let (a, b) = (start(before), start(after));
    assert!((b[0] - a[0] - want[0]).hypot(b[1] - a[1] - want[1]) < NEAR, "{what}: {a:?} to {b:?}, for {want:?}");
}

/// The box of Setup1 names no part, because there are two bodies.
#[test]
fn a_slot_goes_along_with_the_part_of_the_block_of_its_setup() {
    for (carry, want) in [(Carry::Stored, [4.0, 1.0]), (Carry::Implicit, [-1.0, 4.0])] {
        let (world, mut h) = two_stocks(carry, None, far(), a_slot());
        let before = cut(&world);
        h.execute(&world, MoveModel::new(&world, "part", shift(4.0, 1.0)).expect("move the part"));
        went(&before, &cut(&world), want, &format!("{carry:?}"));
        assert!(h.undo(&world));
        assert!(cut(&world) == before, "{carry:?}: undo");
        h.execute(&world, MoveModel::new(&world, "other", shift(4.0, 1.0)).expect("move the other body"));
        assert!(cut(&world) == before, "{carry:?}: the other body takes nothing along");
    }
}

/// A move of 0.2 mm or of 45 mm passes the gouge check, so only the hold stops
/// the old hole.
#[test]
fn a_drill_on_the_part_of_the_block_of_its_setup_is_held_after_each_move() {
    for x in [0.05, 0.2, 4.0, 45.0] {
        let (world, mut h) = two_stocks(Carry::Stored, None, far(), one_hole());
        posts(&world, &mut h).expect("the hole of the part, before the move");
        h.execute(&world, MoveModel::new(&world, "part", shift(x, 0.0)).expect("move the part"));
        assert_eq!(notes(&world, "Cut"), [REPICK], "X{x}");
        assert!(posts(&world, &mut h).is_err(), "X{x}: held");
    }
}

/// The part has a tag while it turns. The box of Setup1 names the small body in
/// it, and the block of Setup2 names the part: the move of each one asks.
#[test]
fn two_stocks_that_name_different_parts_ask() {
    let (world, mut h) = two_stocks(Carry::Stored, None, inside(), a_slot());
    let before = cut(&world);
    turn_part(&world, &mut h);
    assert_eq!(notes(&world, "Cut"), [LOOSE], "the part of the block of Setup2 turned");
    h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
    assert!(posts(&world, &mut h).is_err(), "held after the tag is gone");
    assert!(cut(&world).params == before.params, "a fixture takes no slot along");

    let (world, mut h) = two_stocks(Carry::Stored, None, inside(), a_slot());
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
    h.execute(&world, MoveModel::new(&world, "other", shift(1.0, 0.0)).expect("the only body without a tag"));
    assert_eq!(notes(&world, "Cut"), [LOOSE], "the body in the box of Setup1 moved");
    assert!(cut(&world).params == before.params, "nothing goes along");
}

/// Setup1 has a stock made from a casting, and the block of Setup2 is made from
/// the part. The carried stock is what is cut, so the slot does not go along with
/// the part, and the user is asked.
#[test]
fn a_part_that_the_carried_stock_is_not_made_from_asks() {
    let (world, mut h) = two_stocks(Carry::Stored, Some("other"), inside(), a_slot());
    let before = cut(&world);
    h.execute(&world, MoveModel::new(&world, "part", shift(4.0, 1.0)).expect("move the part"));
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
    assert!(cut(&world).params == before.params);
    assert!(h.undo(&world) && notes(&world, "Cut").is_empty());
    h.execute(&world, MoveModel::new(&world, "other", shift(4.0, 1.0)).expect("move the casting"));
    went(&before, &cut(&world), [4.0, 1.0], "the casting");
    assert!(notes(&world, "Cut").is_empty(), "the casting is what is cut");

    let (world, mut h) = two_stocks(Carry::Stored, Some("other"), inside(), a_slot());
    turn_part(&world, &mut h);
    assert_eq!(notes(&world, "Cut"), [LOOSE], "the part turned as a fixture");
}

/// An older version turned the part and left the hole behind. A second plate has
/// a hole at that place, and it is not the part of the block of Setup2.
#[test]
fn an_older_file_reads_the_holes_of_the_part_of_the_block_only() {
    let turn = stored_turn();
    let plate = Mesh::from_facets(moved(modelled(), turn.pos, turn.rot));
    let (world, h) = two_stocks(Carry::Stored, None, plate, one_hole());
    let (old, mut h) = turned("older file", world, h);
    assert!(notes(&old, "Cut").contains(&CHECK.to_owned()), "{:?}", notes(&old, "Cut"));
    assert!(posts(&old, &mut h).is_err(), "held");
}

/// The review of the copies covers the carried stock also when the block of
/// Setup2 names the part: the carried stock is what the copies cut.
#[test]
fn a_review_of_the_copies_ends_with_a_new_carried_stock() {
    let (world, mut h) = two_stocks(Carry::Stored, None, far(), a_slot());
    let folder = CreatePatternFolder::new(&world, &row([1.0, 0.0, 0.0], 2), PatternOrder::ByTool, &["Cut".into()]);
    h.execute(&world, folder.expect("folder"));
    h.execute(&world, MoveModel::new(&world, "part", quarter()).expect("turn"));
    assert_eq!(notes(&world, "Cut"), [DIRECTION]);
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
    assert!(notes(&world, "Cut").is_empty());
    activate(&world, &mut h, "Setup1");
    let block = StockShape::Box { dx: 90.0, dy: 90.0, dz: 10.0 };
    h.execute(&world, SetStock::new(&world, block, Location { pos: Point3::new(0.0, 0.0, -HALF_T), ..Default::default() }).expect("a new stock"));
    assert_eq!(notes(&world, "Cut"), [DIRECTION], "a different stock");
}

fn paste(world: &World, places: &Places, op: &Operation, to: &str) -> (Operation, Vec<String>) {
    let (mut pasted, mut said) = (Operation { setup: Some(to.into()), ..op.clone() }, Vec::new());
    places.place(world, "Cut2", &mut pasted, &mut said).expect("a paste");
    (pasted, said)
}

/// A copy in Setup2, with a block of its own or without one: the slot goes with
/// the part that moved before the paste.
#[test]
fn a_copy_in_a_setup_with_carried_stock_goes_along_at_its_paste() {
    let (bare, bare_h) = carried("Setup2", false, a_slot(), false);
    let (both, both_h) = two_stocks(Carry::Stored, None, far(), a_slot());
    for (what, world, mut h) in [("no block", bare, bare_h), ("a block", both, both_h)] {
        let op = cut(&world);
        let places = Places::copy(&world, &op);
        h.execute(&world, MoveModel::new(&world, "part", shift(4.0, 1.0)).expect("move the part"));
        let (pasted, said) = paste(&world, &places, &op, "Setup2");
        went(&op, &pasted, [4.0, 1.0], what);
        assert_eq!(said, [LOOSE], "{what}");
    }
}

/// In Setup1 nothing says which body is the part, and Setup2 says it. The copy
/// does not know its part, so the slot stays where it is, and a move of the part
/// before the paste asks.
#[test]
fn a_copy_with_no_known_part_keeps_its_places_in_the_setup_that_names_it() {
    for moved in [false, true] {
        let (world, mut h) = two_stocks(Carry::Stored, None, far(), a_slot());
        h.execute(&world, MoveModel::new(&world, "part", shift(7.0, 0.0)).expect("before the copy"));
        let op = Operation { setup: Some("Setup1".into()), ..cut(&world) };
        let places = Places::copy(&world, &op);
        if moved {
            h.execute(&world, MoveModel::new(&world, "part", shift(11.0, 1.0)).expect("after the copy"));
        }
        let (pasted, said) = paste(&world, &places, &op, "Setup2");
        went(&op, &pasted, [0.0, 0.0], &format!("moved={moved}"));
        assert!(!moved || said == [LOOSE], "{said:?}");
    }
}

/// Setup1 has no stock, so the block of Setup2 is the only one.
#[test]
fn a_carry_from_a_setup_without_a_stock_reads_the_block_of_the_setup() {
    let (p, tool) = a_slot();
    let world = new_world();
    let mut h = History::default();
    let turn = stored_turn();
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(moved(modelled(), turn.pos, turn.rot))));
    let mill = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, tool, mill).expect("add tool"));
    for _ in 0..2 {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("a setup"));
    }
    activate(&world, &mut h, "Setup2");
    h.execute(&world, SetStock::new(&world, made_from("part"), Location::default()).expect("the block of Setup2"));
    // The operation comes first: a carry of nothing refuses a new one.
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("what is left"));
    assert!(setup::stock_entity(&world, Some("Setup1")).is_none());
    let before = cut(&world);
    h.execute(&world, MoveModel::new(&world, "part", shift(4.0, 1.0)).expect("move the part"));
    went(&before, &cut(&world), [4.0, 1.0], "the block of Setup2");
}
