//! #5998: a 3D Pocket on picked faces whose one Boundary edit is a
//! negative offset is stamped with the #5998 salt, so a path cached before
//! the picked footprint shrank reads Stale. No other operation's stamp
//! moves. Provenance: our own staleness design (see `stamp`), the #5678
//! salt pattern (`stamp_tests`).

use super::*;

use crate::commands::{AddTool, CreateOperation, History, ImportModel};
use crate::geometry::{Point3, cube};
use crate::operation::{AreaControls, FeatureSel, GeoSel};
use crate::tools::catalog;

/// #5998: a 3D Pocket on picked faces whose one Boundary edit is a
/// negative offset now shrinks the picked footprint. A path cached before
/// that cleared the unshrunk picks (the defect), so its stamp must not
/// match a fresh one (it reads Stale and never posts). Every other
/// operation keeps the stamp it had: no other saved project churns.
#[test]
fn a_picked_3d_pocket_under_a_negative_offset_alone_takes_the_5998_salt() {
    const TOOL: &str = "EM-1000-4FL";
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(60.0, 40.0, 10.0))));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let pocket3d = crate::operation::seed_params(crate::operation::OpType::Pocket3D.ordinal());
    h.execute(&world, CreateOperation::new(&world, "P", TOOL, SrcRef::Entity("part".into()), pocket3d).expect("create"));
    let part = crate::model::find_by_name(&world, "part").expect("part");
    let features = crate::model::features_of(&world, &part).expect("features");
    let top = features.faces.iter().find(|f| f.normal[2] > 0.99).map(|f| f.id).expect("the top face");
    let e = crate::model::find_by_name(&world, "P").expect("the op");
    let base = crate::model::operation_of(&world, &e).expect("op");
    let picks = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(top) }]);
    let pocket2d = crate::operation::seed_params(crate::operation::OpType::Pocket.ordinal());
    let stamps = |src: &SrcRef, params: &OpParams, area: AreaControls| {
        let mut op = base.clone();
        op.src = src.clone();
        op.params = params.clone();
        op.area = area;
        let (old, now) = (op_stamp_before_5998(&world, &op, "P"), op_stamp(&world, &op, "P"));
        assert!(old.is_some() && now.is_some(), "both laws digest");
        (old, now)
    };
    let shrink = AreaControls { offset: -3.0, ..Default::default() };
    let (old, now) = stamps(&picks, &base.params, shrink.clone());
    assert_ne!(old, now, "the cache of the unshrunk picks reads stale");
    let sharp = AreaControls { offset: -3.0, corner: crate::operation::CornerStyle::Sharp, ..Default::default() };
    let (old, now) = stamps(&picks, &base.params, sharp);
    assert_ne!(old, now, "with sharp corners too");
    for (what, src, params, area) in [
        ("no offset", &picks, &base.params, AreaControls::default()),
        ("a positive offset", &picks, &base.params, AreaControls { offset: 3.0, ..Default::default() }),
        ("a negative offset with an extension", &picks, &base.params, AreaControls { offset: -3.0, extension: 1.0, ..Default::default() }),
        ("the whole entity", &SrcRef::Entity("part".into()), &base.params, shrink.clone()),
        ("a 2D Pocket", &picks, &pocket2d, shrink.clone()),
    ] {
        let (old, now) = stamps(src, params, area);
        assert_eq!(old, now, "{what}: the stamp is the one it had");
    }
}
