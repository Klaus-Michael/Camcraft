//! #8906: a part with no tag moves on a box stock, and the document has a second
//! body. The box names no part, so it stays, and so do the places on it. The
//! program posted the old holes, with no message.
//! Provenance: the rows of the issue, over the analytic plate of the parent suite.
use super::*;
use camcraft_app::commands::turn_places::REPICK;
use camcraft_app::schema::Operation;

fn to(x: f64) -> Location {
    Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() }
}

fn cut(world: &World) -> Operation {
    model::operation_of(world, &model::find_by_name(world, "Cut").unwrap()).unwrap()
}

fn cube(world: &World, h: &mut History, name: &str, lo: [f64; 3], hi: [f64; 3]) {
    let mesh = camcraft_app::geometry::cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]));
    h.execute(world, ImportModel::from_mesh(name, mesh));
}

/// The Drill of the hole at X-20 on the box stock, with no pattern folder: its
/// question would hold the post too.
fn drill_on_the_box(by_face: bool) -> (World, History) {
    let (p, tool) = params(OpType::Drill);
    let (world, mut h) = document(Case::Baked, tool);
    let mut found = operation::detect_holes(&world, "Cut", &p, Some("Setup1"), &SrcRef::Entity("part".into())).expect("holes").params;
    let OpParams::Drill { holes, .. } = &mut found else { panic!("expected Drill") };
    holes.retain(|q| q.xy.x < 0.0);
    assert_eq!(holes.len(), 1);
    let src = if by_face { SrcRef::Selection(vec![top_of_stock(&world)]) } else { SrcRef::Stock };
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, src, found).expect("create"));
    (world, h)
}

/// The rows of the issue. The program posts before the move, and never after it
/// until the user has checked the places.
#[test]
fn a_part_that_moves_on_a_box_stock_holds_its_operations_with_any_number_of_bodies() {
    for (others, x, by_face) in [0, 1, 2].into_iter().flat_map(|o| [(o, 0.2, false), (o, 45.0, false), (o, 0.2, true), (o, 45.0, true)]) {
        let row = format!("{others} other bodies, X{x}, by_face={by_face}");
        let (world, mut h) = drill_on_the_box(by_face);
        (0..others).for_each(|k| body_beside(&world, &mut h, k));
        posts(&world, &mut h).unwrap_or_else(|why| panic!("{row}: before the move: {why}"));
        let before = cut(&world);
        h.execute(&world, MoveModel::new(&world, "part", to(x)).expect("move the part"));
        let asked = notes(&world, "Cut");
        // With one part the box goes along, and shows no hole.
        assert_eq!(asked, [if others == 0 { REPICK } else { LOOSE }], "{row}");
        let after = cut(&world);
        assert!(others == 0 || after == before, "{row}: nothing shows where the places go");
        assert!(h.undo(&world) && notes(&world, "Cut").is_empty() && cut(&world) == before, "{row}: undo");
        assert!(h.redo(&world) && notes(&world, "Cut") == asked && cut(&world) == after, "{row}: redo");
        let why = posts(&world, &mut h).expect_err("held");
        assert!(why.contains(&asked[0]), "{row}: {why}");
    }
}

/// The user confirms one time, and the program posts again.
#[test]
fn one_review_of_the_places_frees_the_program() {
    let (world, mut h) = drill_on_the_box(false);
    body_beside(&world, &mut h, 0);
    h.execute(&world, MoveModel::new(&world, "part", to(0.2)).expect("move the part"));
    assert!(posts(&world, &mut h).is_err());
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
    posts(&world, &mut h).expect("confirmed");
}

/// Which body can be the part of the box: each one that has a share of it. With
/// none there, each body can be. A body that is away, or only touches the box,
/// asks nothing while the part is in it.
#[test]
fn only_a_body_that_can_be_the_part_of_the_box_asks() {
    let block = model::stock_world_aabb_for(&drill_on_the_box(false).0, Some("Setup1")).expect("the stock");
    let (lo, hi) = (block.min, block.max);
    let rows: [(&str, [f64; 3], [f64; 3], bool); 4] = [
        ("inside", [-3.0, -3.0, lo.z], [3.0, 3.0, hi.z], true),
        ("stands out", [-3.0, hi.y - 2.0, lo.z], [3.0, hi.y + 20.0, hi.z], true),
        ("touches", [-3.0, hi.y, lo.z], [3.0, hi.y + 20.0, hi.z], false),
        ("away", [300.0, 0.0, 0.0], [310.0, 10.0, 10.0], false),
    ];
    for (place, a, b, asks) in rows {
        let (world, mut h) = drill_on_the_box(false);
        cube(&world, &mut h, "second", a, b);
        let before = cut(&world);
        h.execute(&world, MoveModel::new(&world, "second", to(1.0)).expect("move the second body"));
        assert_eq!(notes(&world, "Cut"), vec![LOOSE; usize::from(asks)], "{place}");
        assert!(cut(&world) == before, "{place}");
    }
    // The part leaves the box, and comes back when no body is in it.
    let (world, mut h) = drill_on_the_box(false);
    body_beside(&world, &mut h, 0);
    h.execute(&world, MoveModel::new(&world, "part", to(500.0)).expect("out of the box"));
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
    h.execute(&world, MoveModel::new(&world, "part", to(0.2)).expect("back"));
    assert_eq!(notes(&world, "Cut"), [LOOSE], "no body was in the box");
}

/// A body that stands out of the box has a share of it from 0.05 mm on, along
/// each axis.
#[test]
fn a_body_that_sinks_less_than_the_tolerance_into_the_box_asks_nothing() {
    let block = model::stock_world_aabb_for(&drill_on_the_box(false).0, Some("Setup1")).expect("the stock");
    let top = [block.max.x, block.max.y, block.max.z];
    for (axis, sink, asks) in (0..3).flat_map(|k| [(k, 0.02, false), (k, 0.08, true)]) {
        let (world, mut h) = drill_on_the_box(false);
        let (mut a, mut b) = ([-3.0; 3], [3.0; 3]);
        (a[axis], b[axis]) = (top[axis] - sink, top[axis] + 20.0);
        cube(&world, &mut h, "second", a, b);
        let before = cut(&world);
        h.execute(&world, MoveModel::new(&world, "second", to(1.0)).expect("move the second body"));
        assert_eq!(notes(&world, "Cut"), vec![LOOSE; usize::from(asks)], "axis {axis}, {sink} mm in the box");
        assert!(cut(&world) == before, "axis {axis}, {sink} mm in the box");
    }
}

/// A review holds for the place that the user checked. The next move asks again,
/// one time, and a move to the same place does not.
#[test]
fn a_second_move_asks_again_after_the_review() {
    let (world, mut h) = drill_on_the_box(false);
    body_beside(&world, &mut h, 0);
    let go = |h: &mut History, x: f64| h.execute(&world, MoveModel::new(&world, "part", to(x)).expect("move the part"));
    go(&mut h, 0.2);
    go(&mut h, 0.4);
    assert_eq!(notes(&world, "Cut"), [LOOSE], "two moves ask one time");
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
    go(&mut h, 0.4);
    assert!(notes(&world, "Cut").is_empty(), "the part did not move");
    posts(&world, &mut h).expect("confirmed");
    go(&mut h, 0.6);
    assert_eq!(notes(&world, "Cut"), [LOOSE], "a new place");
    assert!(h.undo(&world) && notes(&world, "Cut").is_empty(), "undo");
    assert!(h.redo(&world) && notes(&world, "Cut") == [LOOSE], "redo");
    assert!(posts(&world, &mut h).expect_err("held").contains(LOOSE));
}

/// A group moves each member by its own command. The question about the part stays
/// when a body away from the box is the last member, and one undo takes it back.
#[test]
fn a_group_that_moves_the_part_asks_in_each_order_of_its_members() {
    use camcraft_app::commands::{CreateModelGroup, MoveModelGroup, RotateModelGroup};
    for (members, turn) in [["part", "block0"], ["block0", "part"]].into_iter().flat_map(|m| [(m, false), (m, true)]) {
        let row = format!("{members:?}, turn={turn}");
        let (world, mut h) = drill_on_the_box(false);
        body_beside(&world, &mut h, 0);
        let group = CreateModelGroup::new(&world, None, &members.map(str::to_owned)).expect("group");
        let key = group.name().to_owned();
        h.execute(&world, group);
        let before = cut(&world);
        if turn {
            h.execute(&world, RotateModelGroup::new(&world, &key, None, 2, std::f64::consts::FRAC_PI_2).expect("turn the group"));
        } else {
            h.execute(&world, MoveModelGroup::new(&world, &key, None, 0, 0.2).expect("move the group"));
        }
        assert_eq!(notes(&world, "Cut"), [LOOSE], "{row}");
        assert!(cut(&world) == before, "{row}");
        assert!(posts(&world, &mut h).expect_err("held").contains(LOOSE), "{row}");
    }
}

/// A setup that turns the part turns each body that can be the part. So the body
/// is in the box when its turned place is, also when it stands beside the box in
/// the document.
#[test]
fn a_body_that_the_setup_turns_into_the_box_asks() {
    for (y, asks) in [(30.0, true), (60.0, false)] {
        let (p, tool) = a_slot();
        let (world, mut h) = document(Case::Baked, tool);
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn the setup"));
        let shape = StockShape::Box { dx: 80.0, dy: 40.0, dz: 10.0 };
        let at = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
        h.execute(&world, SetStock::new(&world, shape, at).expect("the box in the axes of the setup"));
        let block = model::stock_world_aabb_for(&world, Some("Setup1")).expect("the stock");
        assert!(block.max.y < 30.0 && block.min.x < -34.0, "the body is beside the box as it stands: {block:?}");
        cube(&world, &mut h, "second", [-3.0, y, -3.0], [3.0, y + 4.0, 3.0]);
        h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
        h.execute(&world, MoveModel::new(&world, "second", to(1.0)).expect("move the second body"));
        assert_eq!(notes(&world, "Cut"), vec![LOOSE; usize::from(asks)], "Y{y}");
    }
}

/// The box that Setup1 leaves names no part in the next setups too. Setup2 has no
/// block of its own, a box, or a block that is made from the part. Only that last
/// one names the part, and only in Setup2: Setup3 has no block and asks.
#[test]
fn a_part_that_moves_on_a_carried_box_asks_in_the_next_setups() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupStockSource};
    use camcraft_app::setup_stock::StockSource;
    let own = [("none", None), ("box", Some(StockShape::Box { dx: 90.0, dy: 90.0, dz: 10.0 })), ("part", Some(StockShape::FromModel { source: "part".into() }))];
    for ((what, shape), at) in own.into_iter().flat_map(|o| [(o.clone(), "Setup2"), (o, "Setup3")]) {
        let row = format!("block of Setup2: {what}, operation in {at}");
        let (p, tool) = a_slot();
        let (world, mut h) = document(Case::Baked, tool);
        body_beside(&world, &mut h, 0);
        let activate = |h: &mut History, name: &str| {
            if camcraft_app::setup::active(&world).as_deref() != Some(name) {
                h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("activate"));
            }
        };
        for name in ["Setup2", "Setup3"] {
            h.execute(&world, CreateSetup::new(&world, None, None).expect("a setup"));
            activate(&mut h, name);
            if let Some(shape) = shape.clone().filter(|_| name == "Setup2") {
                h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("a block of its own"));
            }
            h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::FromPrevious).expect("what is left"));
        }
        activate(&mut h, at);
        h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
        assert_eq!(cut(&world).setup.as_deref(), Some(at), "{row}");
        let before = cut(&world);
        h.execute(&world, MoveModel::new(&world, "part", to(0.2)).expect("move the part"));
        let named = what == "part" && at == "Setup2";
        assert_eq!(notes(&world, "Cut"), vec![LOOSE; usize::from(!named)], "{row}");
        assert_eq!(cut(&world) != before, named, "{row}: only a known part takes its places along");
    }
}

/// A clamp with a tag is in the box, and the only part is beside it. The box and
/// the places go with the part, away from the clamp that can be the part: that
/// asks too.
#[test]
fn a_box_that_leaves_a_fixture_in_it_asks() {
    let (p, tool) = a_slot();
    let (world, mut h) = document(Case::Baked, tool);
    let block = model::stock_world_aabb_for(&world, Some("Setup1")).expect("the stock");
    h.execute(&world, MoveModel::new(&world, "part", to(500.0)).expect("the box goes along"));
    cube(&world, &mut h, "clamp", [497.0, -3.0, block.min.z], [503.0, 3.0, block.max.z]);
    h.execute(&world, MoveModel::new(&world, "part", to(900.0)).expect("beside the box"));
    h.execute(&world, TagFixture::new(&world, "clamp", Some("Setup1")).expect("tag"));
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
    assert!(notes(&world, "Cut").is_empty());
    h.execute(&world, MoveModel::new(&world, "part", to(904.0)).expect("move the part"));
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
}

/// A stock that is made from a body names its part. An operation on the body
/// itself goes along. None of them asks.
#[test]
fn a_known_part_goes_along_and_asks_nothing() {
    for made_from in [true, false] {
        let (p, tool) = a_slot();
        let (world, mut h) = document(Case::Baked, tool);
        body_beside(&world, &mut h, 0);
        if made_from {
            let shape = StockShape::FromModel { source: "part".into() };
            h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("a stock made from the part"));
        }
        let src = if made_from { SrcRef::Stock } else { SrcRef::Entity("part".into()) };
        h.execute(&world, CreateOperation::new(&world, "Cut", tool, src, p).expect("create"));
        let start = || match cut(&world).params {
            OpParams::Slot { a, .. } => a.x,
            other => panic!("expected Slot, got {other:?}"),
        };
        let before = start();
        h.execute(&world, MoveModel::new(&world, "part", to(4.0)).expect("move"));
        assert!((start() - before - 4.0).abs() < 1e-9, "made_from={made_from}");
        assert!(notes(&world, "Cut").is_empty(), "made_from={made_from}: {:?}", notes(&world, "Cut"));
    }
}
