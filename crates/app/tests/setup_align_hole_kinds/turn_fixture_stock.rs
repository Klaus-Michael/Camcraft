//! #8605: which tagged body is the part in a stock.
//! Provenance: rows of the reviews of #8726.
use super::*;

/// Small bodies with no tag, away from the stock, do not hide that the tagged
/// part stands in it.
#[test]
fn bodies_beside_the_stock_do_not_hide_the_part_in_it() {
    for others in [1, 2] {
        let (world, mut h) = on_the_stock(false);
        (0..others).for_each(|k| body_beside(&world, &mut h, k));
        h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
        h.execute(&world, TurnFixture::new(&world, "part", 2, -90.0).expect("turn"));
        assert!(notes(&world, "Cut").contains(&LOOSE.to_owned()), "others={others}: {:?}", notes(&world, "Cut"));
    }
}

/// A clamp or a vise is a fixture wherever it stands: in the block, sunk into
/// it, against it, or as large as it. Its move takes no place of an operation on
/// the stock with it, and the program does not post before the user has checked.
#[test]
fn a_fixture_is_never_the_part_of_the_stock_from_where_it_stands() {
    for part_beside in [false, true] {
        for place in ["inside", "overlap", "touching", "equal faces"] {
            the_clamp_leaves_the_slot(place, part_beside);
        }
    }
}

fn the_clamp_leaves_the_slot(place: &str, part_beside: bool) {
    let (p, tool) = a_slot();
    let (world, mut h) = document(Case::Baked, tool);
    let block = model::stock_world_aabb_for(&world, Some("Setup1")).expect("the stock");
    let across = |from: f64, to: f64| (Point3::new(-10.0, from, block.min.z), Point3::new(10.0, to, block.max.z));
    let (lo, hi) = match place {
        "inside" => across(block.max.y - 20.0, block.max.y - 5.0),
        "overlap" => across(block.max.y - 1.0, block.max.y + 30.0),
        "touching" => across(block.max.y, block.max.y + 30.0),
        _ => (block.min, block.max),
    };
    h.execute(&world, ImportModel::from_mesh("clamp", camcraft_app::geometry::cube(lo, hi)));
    let at = |x: f64, y: f64| Location { pos: Point3::new(x, y, 0.0), ..Default::default() };
    if part_beside {
        h.execute(&world, MoveModel::new(&world, "part", at(500.0, 0.0)).expect("the part is not in this stock"));
    } else {
        h.execute(&world, camcraft_app::commands::DeleteEntity::new(&world, "part").expect("no part in the document"));
    }
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
    h.execute(&world, TagFixture::new(&world, "clamp", Some("Setup1")).expect("tag"));
    let slot = || model::operation_of(&world, &model::find_by_name(&world, "Cut").unwrap()).unwrap();
    let before = slot();
    h.execute(&world, MoveFixture::new(&world, "clamp", at(0.0, 8.0)).expect("move the clamp"));
    assert!(slot() == before, "{place}, part_beside={part_beside}: the slot stays where it is");
    assert_eq!(notes(&world, "Cut"), [LOOSE], "{place}, part_beside={part_beside}");
    assert!(posts(&world, &mut h).is_err(), "{place}, part_beside={part_beside}: held");
}
