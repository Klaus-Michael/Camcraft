//! #8725: Undo of a deleted stock, WCS or setup gives the pose back bit for
//! bit. `DeleteEntity::invert` writes it with `model::restore_transform`;
//! `set_transform` would re-normalize a rotation that is already unit and
//! move it by one bit, and the stamps digest the bits (#5787).
//! Provenance: our own fixtures; no vendor material consulted.
//!
//! Part of the `commands_undo` suite; its Gate map is in
//! `tests/commands_undo.rs`. All tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    ActivateSetup, CreateSetup, DeleteEntity, DeleteSetup, History, SetStock, SetWcsOrigin,
};
use camcraft_app::geometry::{Point3, is_unit_quat, normalize_quat};
use camcraft_app::model;
use camcraft_app::schema::Location;
use camcraft_app::setup;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

/// Rotations about the axis (0.6, 0.8, 0), as `set_transform` stores them
/// (normalized once, so unit to rounding), that a second normalize moves by a bit: the poses of
/// the issue (1.021 rad first). Found, not hard-coded, so the pin cannot go
/// stale. Each entry is the stored pose, and `set_transform` of it stores
/// a different one.
fn poses() -> Vec<Location> {
    let found: Vec<Location> = (0..400)
        .map(|i| 1.021 + f64::from(i) * 0.0137)
        .filter_map(|a| {
            let (s, c) = (a / 2.0).sin_cos();
            let rot = [0.6 * s, 0.8 * s, 0.0, c];
            let stored = normalize_quat(rot)?;
            let moved = normalize_quat(stored)
                .is_some_and(|q| q.map(f64::to_bits) != stored.map(f64::to_bits));
            (is_unit_quat(stored) && moved).then_some(Location {
                pos: Point3::new(12.5, -7.25, 3.0),
                rot: stored,
            })
        })
        .take(4)
        .collect();
    assert_eq!(
        found.len(),
        4,
        "the sweep finds poses that a normalize would move"
    );
    found
}

fn bits(l: Location) -> [u64; 7] {
    [
        l.pos.x, l.pos.y, l.pos.z, l.rot[0], l.rot[1], l.rot[2], l.rot[3],
    ]
    .map(f64::to_bits)
}

fn pose_of(world: &World, name: &str) -> [u64; 7] {
    let e = model::find_by_name(world, name).expect("entity");
    bits(model::transform_of(world, &e).expect("a pose"))
}

/// Setup1 and Setup2 with an own box stock each; Setup2's WCS and stock
/// carry `pose`, written with its exact bits.
fn document(pose: Location) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let at = Location {
        pos: Point3::new(0.0, 0.0, 0.0),
        ..Default::default()
    };
    let shape = StockShape::Box {
        dx: 40.0,
        dy: 30.0,
        dz: 20.0,
    };
    h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
    h.execute(
        &world,
        CreateSetup::new(&world, None, None).expect("Setup1"),
    );
    h.execute(
        &world,
        CreateSetup::new(&world, None, None).expect("Setup2"),
    );
    h.execute(
        &world,
        ActivateSetup::new(&world, Some("Setup2")).expect("activate"),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 40.0,
                dy: 30.0,
                dz: 20.0,
            },
            at,
        )
        .expect("stock"),
    );
    h.execute(&world, SetWcsOrigin::new(&world, at).expect("wcs"));
    for e in [
        setup::wcs_entity(&world, Some("Setup2")),
        setup::stock_entity(&world, Some("Setup2")),
    ] {
        model::restore_transform(&world, &e.expect("Setup2 furniture"), pose);
    }
    (world, h)
}

#[test]
fn undo_of_a_deleted_stock_or_wcs_restores_the_pose_bit_for_bit() {
    for pose in poses() {
        for wcs in [false, true] {
            let (world, mut h) = document(pose);
            let name = if wcs {
                setup::wcs_entity_name(&world, Some("Setup2"))
            } else {
                setup::stock_entity_name(&world, Some("Setup2"))
            };
            let before = pose_of(&world, &name);
            assert_eq!(before, bits(pose), "the fixture holds the pose");
            h.execute(&world, DeleteEntity::new(&world, &name).expect("delete"));
            assert!(model::find_by_name(&world, &name).is_none());
            assert!(h.undo(&world));
            assert_eq!(
                pose_of(&world, &name),
                before,
                "wcs={wcs} rot={:?}",
                pose.rot
            );
        }
    }
}

#[test]
fn undo_of_a_deleted_setup_restores_its_stock_and_wcs_poses_bit_for_bit() {
    for pose in poses() {
        let (world, mut h) = document(pose);
        let names = [
            setup::wcs_entity_name(&world, Some("Setup2")),
            setup::stock_entity_name(&world, Some("Setup2")),
        ];
        let before = names.clone().map(|n| pose_of(&world, &n));
        h.execute(
            &world,
            DeleteSetup::new(&world, "Setup2").expect("delete the setup"),
        );
        assert!(h.undo(&world));
        assert_eq!(
            names.map(|n| pose_of(&world, &n)),
            before,
            "rot={:?}",
            pose.rot
        );
    }
}
