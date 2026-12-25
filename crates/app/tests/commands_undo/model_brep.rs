//! #6594: the B-rep face table of a STEP model rides the commands that land
//! facets: the import lands it, a move leaves it, an update replaces or
//! drops it and the undo brings the old one back, a delete and its undo and
//! a duplicate keep it, and facets landed any other way make it stale. A
//! table never speaks for facets it was not landed with.
//! Provenance: our own pins over our own laws; the fixture is `box.step`.

use std::path::Path;
use std::sync::Arc;

use camcraft_app::brep_faces;
use camcraft_app::commands::{DeleteEntity, DuplicateModel, History, ImportModel, MoveModel, UpdateModel};
use camcraft_app::geometry::{Point3, cube, quat_from_yaw};
use camcraft_app::model;
use camcraft_app::schema::Location;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn box_import(name: &str) -> ImportModel {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/box.step");
    ImportModel::new(&path).expect("box.step imports").renamed(name)
}

fn table(world: &World, name: &str) -> Option<Arc<camcraft_app::geometry::brep_faces::BrepFaces>> {
    let entity = model::find_by_name(world, name)?;
    brep_faces::of(world, &entity)
}

#[test]
fn the_import_lands_the_table_beside_the_facets_in_order() {
    let world = new_world();
    let mut history = History::default();
    let import = box_import("part");
    let parsed = import.mesh().facets.clone();
    assert!(import.brep_faces().is_some(), "a STEP import carries its table");
    history.execute(&world, import);
    let entity = model::find_by_name(&world, "part").expect("part");
    let facets = model::facets_of(&world, &entity).expect("facets");
    assert_eq!(&facets[..], &parsed[..], "the facets landed equal the facets parsed, in order");
    let t = table(&world, "part").expect("the table landed");
    assert!(t.tiles(facets.len()), "the table tiles the landed facets");
    assert_eq!(t.faces.len(), 6);
    assert_eq!(t.vertex_check(&facets), Ok(()));
}

#[test]
fn a_move_leaves_the_table_and_the_undo_of_the_import_removes_it() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, box_import("part"));
    let before = table(&world, "part").expect("table");
    let to = Location { pos: Point3::new(5.0, -2.0, 8.0), rot: quat_from_yaw(0.5) };
    history.execute(&world, MoveModel::new(&world, "part", to).expect("move"));
    let moved = table(&world, "part").expect("a move changes the pose only, never the facets");
    assert!(Arc::ptr_eq(&before, &moved));
    assert!(history.undo(&world));
    assert!(history.undo(&world));
    assert!(table(&world, "part").is_none(), "the undone import leaves no model and no table");
    assert!(history.redo(&world));
    let again = table(&world, "part").expect("the redo lands the table again");
    assert!(Arc::ptr_eq(&before, &again));
}

#[test]
fn a_later_landing_makes_the_table_stale() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, box_import("part"));
    let entity = model::find_by_name(&world, "part").expect("part");
    let same = model::facets_of(&world, &entity).expect("facets");
    assert!(table(&world, "part").is_some());
    // The same facets landed again: the revision moved, so the table is stale.
    model::set_facets(&world, &entity, same);
    assert!(table(&world, "part").is_none(), "other landing, no table");
}

#[test]
fn an_update_drops_or_replaces_the_table_and_its_undo_brings_the_old_one_back() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, box_import("part"));
    let first = table(&world, "part").expect("table");
    let plain = cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0));
    history.execute(&world, UpdateModel::new(&world, "part", plain).expect("update"));
    assert!(table(&world, "part").is_none(), "a mesh from another source never keeps the old table");
    assert!(history.undo(&world));
    let back = table(&world, "part").expect("undo brings the table back");
    assert!(Arc::ptr_eq(&first, &back));
    let fresh = box_import("part");
    let (mesh, new_table) = (fresh.mesh().clone(), fresh.brep_faces());
    history.execute(&world, UpdateModel::new(&world, "part", mesh).expect("update").with_brep_faces(new_table));
    let replaced = table(&world, "part").expect("the update lands the new table");
    assert!(!Arc::ptr_eq(&first, &replaced), "a new table for the new landing");
    assert!(history.undo(&world));
    assert!(Arc::ptr_eq(&first, &table(&world, "part").expect("old table")));
}

#[test]
fn a_delete_and_its_undo_and_a_duplicate_keep_the_table() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, box_import("part"));
    let first = table(&world, "part").expect("table");
    history.execute(&world, DeleteEntity::new(&world, "part").expect("delete"));
    assert!(table(&world, "part").is_none());
    assert!(history.undo(&world));
    let back = table(&world, "part").expect("the undo of a delete brings the table back");
    assert!(Arc::ptr_eq(&first, &back));
    history.execute(&world, DuplicateModel::new(&world, "part", Some("copy")).expect("duplicate"));
    let copy = table(&world, "copy").expect("the copy has the table of its source");
    assert!(Arc::ptr_eq(&first, &copy));
    assert!(history.undo(&world));
    assert!(table(&world, "copy").is_none());
}

#[test]
fn a_table_that_does_not_tile_the_facets_is_never_stored() {
    let world = new_world();
    let mut history = History::default();
    let step = box_import("other");
    // 12 facets of a plain cube, but the table of the 12-facet box with one range cut short.
    let mut short = (*step.brep_faces().expect("table")).clone();
    short.ranges.pop();
    let import = ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0)))
        .with_brep_faces(Some(Arc::new(short)));
    history.execute(&world, import);
    assert!(table(&world, "part").is_none(), "a table that does not tile is dropped, not kept");
}
