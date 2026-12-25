//! #8864: a 2D Contour with "Do not touch" items is stamped with the #8864
//! salt, so a path generated before the finer stock reading, which can cut a
//! thin corner rest at the full depth, reads Stale after load and never
//! posts. No other operation's stamp moves.
//! Provenance: our own staleness design (see `stamp`), the #8529 salt
//! pattern and the #8397 scene (`stamp_8397_tests`).

use flecs_ecs::prelude::World;

use super::SKIP_8864;
use super::contour_items_8397_tests::{beside_item, scene};
use crate::commands::{GenerateOperation, History};
use crate::model;
use crate::operation::{AreaControls, GenStamp, OpParams, OpStatus, OpType, op_stamp, seed_params, status_of};
use crate::schema::Operation;

fn before_8864(world: &World, op: &Operation) -> Option<GenStamp> {
    SKIP_8864.with(|c| c.set(true));
    let s = op_stamp(world, op, "C");
    SKIP_8864.with(|c| c.set(false));
    s
}

#[test]
fn only_a_2d_contour_with_a_do_not_touch_item_takes_the_8864_salt() {
    let (world, _) = scene();
    let e = model::find_by_name(&world, "C").expect("the op");
    let mut op = model::operation_of(&world, &e).expect("op");
    let contour = op.params.clone();
    let pocket = seed_params(OpType::Pocket.ordinal());
    let mut moves = |params: &OpParams, area: AreaControls| {
        (op.params, op.area) = (params.clone(), area);
        let (old, now) = (before_8864(&world, &op), op_stamp(&world, &op, "C"));
        assert!(old.is_some() && now.is_some(), "both laws digest");
        old != now
    };
    assert!(moves(&contour, beside_item(&world)), "the cache of the deep corner reads stale");
    assert!(!moves(&contour, AreaControls::default()), "no area control: the stamp is the one it had");
    assert!(!moves(&pocket, beside_item(&world)), "a 2D Pocket: the stamp is the one it had");
}

#[test]
fn a_project_saved_before_8864_reads_stale_never_posts_and_generates_again() {
    let (world, mut h) = scene();
    let e = model::find_by_name(&world, "C").expect("the op");
    let mut op = model::operation_of(&world, &e).expect("op");
    op.area = beside_item(&world);
    e.entity_view(&world).set(op);
    h.execute(&world, GenerateOperation::new(&world, "C").expect("generate"));
    assert_eq!(status_of(&world, &e), OpStatus::Ok, "a fresh path is current");
    let mut op = model::operation_of(&world, &e).expect("op");
    op.stamp = before_8864(&world, &op);
    e.entity_view(&world).set(op);

    let path = std::env::temp_dir().join(format!("camcraft-8864-pre-salt-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("the project opens");
    let _ = std::fs::remove_file(&path);
    let e = model::find_by_name(&back, "C").expect("the op loads");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "the old cache reads stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache never posts");
    assert!(err.contains("C: inputs moved since generation"), "{err}");
    History::default().execute(&back, GenerateOperation::new(&back, "C").expect("it generates again"));
    assert_eq!(status_of(&back, &e), OpStatus::Ok);
}
