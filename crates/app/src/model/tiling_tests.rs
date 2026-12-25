//! Gate map: app::model::tiling, brep_faces and source_faces.
//! Provenance: CamCraft's source record tiling and mesh allocation rules.

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use crate::geometry::source_faces::{FaceName, SourceFaces};
use super::valid;

fn faces() -> Arc<SourceFaces> {
    let name = FaceName { name: "floor".into(), verified: true, former: None };
    Arc::new(SourceFaces::from_tri_face(&[0, 0, 0], vec![name]).expect("single face"))
}

#[test]
fn two_handles_to_the_same_table_check_it_once() {
    let cache = RefCell::default();
    let table = faces();
    let calls = Cell::new(0);
    for record in [&table, &Arc::clone(&table)] {
        assert!(valid(&cache, record, 3, |r, len| {
            calls.set(calls.get() + 1);
            r.tiles(len)
        }));
    }
    assert_eq!(calls.get(), 1);
}

#[test]
fn a_new_facet_count_needs_its_own_validation() {
    let cache = RefCell::default();
    let table = faces();
    assert!(valid(&cache, &table, 3, SourceFaces::tiles));
    assert!(!valid(&cache, &table, 2, SourceFaces::tiles));
    assert!(!valid(&cache, &table, 4, SourceFaces::tiles));
    assert!(valid(&cache, &table, 3, SourceFaces::tiles));
}

#[test]
fn a_malformed_replacement_of_the_same_size_does_not_inherit_the_pass() {
    let cache = RefCell::default();
    let a = faces();
    let mut b = Arc::clone(&a);
    Arc::make_mut(&mut b).ranges[0].face = 1;
    assert!(valid(&cache, &a, 3, SourceFaces::tiles));
    let calls = Cell::new(0);
    for _ in 0..2 {
        assert!(!valid(&cache, &b, 3, |r, len| {
            calls.set(calls.get() + 1);
            r.tiles(len)
        }));
    }
    assert_eq!(calls.get(), 1);
    assert!(valid(&cache, &a, 3, SourceFaces::tiles));
}

#[test]
fn validation_does_not_keep_a_replaced_table_alive() {
    let cache = RefCell::default();
    let mut a = faces();
    let old = Arc::downgrade(&a);
    assert!(valid(&cache, &a, 3, SourceFaces::tiles));
    Arc::make_mut(&mut a).names.clear();
    assert!(old.upgrade().is_none());
    assert!(!valid(&cache, &a, 3, SourceFaces::tiles));
    assert!(cache.borrow().iter().all(|(record, _, _)| record.strong_count() > 0));
}

#[test]
fn a_second_round_over_forty_tables_checks_none_again() {
    let cache = RefCell::default();
    let mut tables: Vec<_> = (0..40).map(|_| faces()).collect();
    let calls = Cell::new(0);
    let round = |tables: &[Arc<SourceFaces>]| {
        for table in tables {
            assert!(valid(&cache, table, 3, |r, len| {
                calls.set(calls.get() + 1);
                r.tiles(len)
            }));
        }
        (calls.get(), cache.borrow().len())
    };
    assert_eq!(round(&tables), (40, 40));
    assert_eq!(round(&tables), (40, 40), "each table was checked one time");
    tables.truncate(2);
    assert_eq!(round(&tables), (40, 2), "a verdict goes with its table");
}
