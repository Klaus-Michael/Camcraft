//! Tests of the feature-kind door. Provenance: our own rule over this crate's selection model; no vendor material.

use flecs_ecs::prelude::World;

use super::feature_kind_refusal;
use crate::commands::{AddTool, CreateOperation, History, ImportModel, SetOperationGeometry};
use crate::geo2d::Point2;
use crate::geometry::{Mesh, Point3};
use crate::operation::{Carried, FeatureSel, GeoSel, Height, HeightReference, KindInfo, OpParams, OpType, SrcRef};

fn seeded(ty: OpType) -> OpParams {
    let c = Carried {
        feed: 500.0,
        plunge: 100.0,
        climb: true,
        clearance: Height::fixed(30.0),
        stepover: 1.0,
        stepdown: 2.0,
        top: Height::fixed(20.0),
        bottom: Height::fixed(10.0),
        retract: Height::fixed(25.0),
        tilt: None,
    };
    let row = KindInfo::ALL.iter().find(|r| r.ty == ty).expect("a catalog row");
    (row.seed)(&c)
}

fn one_hole() -> crate::drilling::Hole {
    crate::drilling::Hole {
        xy: Point2::new(10.0, 10.0),
        radius: 3.0,
        entry_z: 20.0,
        floor_z: 0.0,
        through: true,
        stepped: false,
    }
}

/// One hole, and the top measured From: Selection. The face is then
/// a height source, not a hole.
fn hold_one_hole(params: &mut OpParams) {
    let top = Height::of(HeightReference::TopOfSelection, 2.0);
    match params {
        OpParams::Drill { holes, top_z, .. }
        | OpParams::Bore { holes, top_z, .. }
        | OpParams::Thread { holes, top_z, .. } => {
            holes.push(one_hole());
            *top_z = top;
        }
        _ => panic!("not a hole kind"),
    }
}

fn clear_selection_heights(params: &mut OpParams) {
    match params {
        OpParams::Drill { top_z, .. } | OpParams::Bore { top_z, .. } | OpParams::Thread { top_z, .. } => {
            *top_z = Height::fixed(20.0);
        }
        _ => panic!("not a hole kind"),
    }
}

/// A 40 x 30 x 20 block, a drill, an end mill, and a Drill and a Bore
/// on the block - the viewport's own door is `SetOperationGeometry`.
fn hole_job() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    let block = crate::accessory::mesh::cuboid(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 30.0, 20.0));
    h.execute(&world, ImportModel::from_mesh("block", Mesh::from_facets(block)));
    for name in ["DR-0500", "EM-0200-2FL"] {
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let src = || SrcRef::Entity("block".into());
    h.execute(&world, CreateOperation::new(&world, "D1", "DR-0500", src(), seeded(OpType::Drill)).expect("drill op"));
    h.execute(&world, CreateOperation::new(&world, "B1", "EM-0200-2FL", src(), seeded(OpType::Bore)).expect("bore op"));
    world
}

#[test]
fn a_flat_face_on_drill_or_bore_is_refused_at_the_pick() {
    let world = hole_job();
    let e = crate::model::find_by_name(&world, "block").expect("the block");
    let features = crate::model::features_of(&world, &e).expect("features");
    let face = features.faces.first().expect("a face").id;
    let pick = vec![GeoSel { entity: "block".into(), feature: FeatureSel::Face(face) }];
    for (op, label) in [("D1", "Drill"), ("B1", "Bore")] {
        let Err(err) = SetOperationGeometry::new(&world, op, pick.clone()) else {
            panic!("{op}: a flat face was taken as a {label} pick");
        };
        let msg = err.to_string();
        assert!(msg.contains("is a flat face") && msg.contains(&format!("a {label} operation machines holes")), "{op}: {msg}");
        assert!(msg.contains("of 'block'"), "the pick is named: {msg}");
    }
}

/// #7650 audit: a Drill that already lists a hole, with top From:
/// Selection, takes the block's flat face. The face sets the height.
#[test]
fn a_flat_face_measures_a_selection_height_when_the_hole_list_is_held() {
    let world = hole_job();
    let mut params = seeded(OpType::Drill);
    hold_one_hole(&mut params);
    let mut h = History::default();
    let src = || SrcRef::Entity("block".into());
    h.execute(
        &world,
        CreateOperation::new(&world, "D2", "DR-0500", src(), params).expect("drill with a hole"),
    );
    let e = crate::model::find_by_name(&world, "block").expect("the block");
    let features = crate::model::features_of(&world, &e).expect("features");
    let face = features.faces.first().expect("a face").id;
    let pick = vec![GeoSel { entity: "block".into(), feature: FeatureSel::Face(face) }];
    h.execute(
        &world,
        SetOperationGeometry::new(&world, "D2", pick).expect("the face is the height source"),
    );
}

/// A Deburr face pick names the model. The generator does not refuse
/// it, so the door must not either (#7751 review).
#[test]
fn a_face_on_deburr_is_taken_at_the_pick() {
    let world = crate::world::new_world();
    let mut h = History::default();
    let block = crate::accessory::mesh::cuboid(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 30.0, 20.0));
    h.execute(&world, ImportModel::from_mesh("block", Mesh::from_facets(block)));
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "CM-0600-90").map(|(_, t)| t).expect("catalog cone");
    h.execute(&world, AddTool::new(&world, "CM-0600-90", tool).expect("tool"));
    let src = || SrcRef::Entity("block".into());
    h.execute(
        &world,
        CreateOperation::new(&world, "DB", "CM-0600-90", src(), seeded(OpType::Deburr)).expect("deburr op"),
    );
    let e = crate::model::find_by_name(&world, "block").expect("the block");
    let features = crate::model::features_of(&world, &e).expect("features");
    let face = features.faces.first().expect("a face").id;
    let pick = vec![GeoSel { entity: "block".into(), feature: FeatureSel::Face(face) }];
    h.execute(
        &world,
        SetOperationGeometry::new(&world, "DB", pick).expect("a face names the model the ride reads"),
    );
}

#[test]
fn the_hole_kinds_refuse_faces_and_points_but_not_round_features() {
    let world = crate::world::new_world();
    let sel = |feature| vec![GeoSel { entity: "block".into(), feature }];
    let face = sel(FeatureSel::Face(Default::default()));
    let point = sel(FeatureSel::Vertex(Default::default()));
    let wall = sel(FeatureSel::Patch(Default::default()));
    let edge = sel(FeatureSel::Chain(Default::default()));
    for ty in [OpType::Drill, OpType::Bore, OpType::Thread] {
        let p = seeded(ty);
        let flat = feature_kind_refusal(&world, &p, &face).expect("a flat face is refused");
        assert!(flat.contains("is a flat face"), "{flat}");
        let dot = feature_kind_refusal(&world, &p, &point).expect("a point is refused");
        assert!(dot.contains("is a point"), "{dot}");
        assert_eq!(feature_kind_refusal(&world, &p, &wall), None, "{ty:?}: a round wall can be a hole");
        assert_eq!(feature_kind_refusal(&world, &p, &edge), None, "{ty:?}: a round edge can be a hole");
        let sketch = feature_kind_refusal(&world, &p, &sel(FeatureSel::SketchLayer("marks".into()))).expect("a sketch is not a hole");
        assert!(sketch.contains("not a round wall or a round edge"), "{sketch}");
    }
    // A height that reads the selection may use the face, and only
    // while the list already holds a hole. Either condition alone
    // leaves the refusal.
    for ty in [OpType::Drill, OpType::Bore, OpType::Thread] {
        let mut held = seeded(ty);
        hold_one_hole(&mut held);
        assert_eq!(feature_kind_refusal(&world, &held, &face), None, "{ty:?}: the face measures the height");
        assert_eq!(feature_kind_refusal(&world, &held, &point), None, "{ty:?}: the point measures the height");
        let sketch = feature_kind_refusal(&world, &held, &sel(FeatureSel::SketchLayer("marks".into()))).expect("a sketch is not a height");
        assert!(sketch.contains("not a round wall or a round edge"), "{sketch}");
        let mut fixed = held.clone();
        clear_selection_heights(&mut fixed);
        assert!(feature_kind_refusal(&world, &fixed, &face).is_some(), "{ty:?}: a fixed height does not need the face");
    }
    // A pocket's area still takes a face. A point bounds no region.
    let pocket = seeded(OpType::Pocket);
    assert_eq!(feature_kind_refusal(&world, &pocket, &face), None);
    let point = feature_kind_refusal(&world, &pocket, &sel(FeatureSel::Vertex(Default::default()))).expect("a point");
    assert!(point.contains("is a point") && point.contains("area needs faces or edge chains"), "{point}");
}

fn sel(feature: FeatureSel) -> Vec<GeoSel> {
    vec![GeoSel { entity: "block".into(), feature }]
}

fn expect(world: &World, params: &OpParams, feature: FeatureSel, needle: Option<&str>) {
    let msg = feature_kind_refusal(world, params, &sel(feature));
    match needle {
        None => assert!(msg.is_none(), "{:?} should take the pick, got {msg:?}", params.kind()),
        Some(needle) => {
            let msg = msg.unwrap_or_else(|| panic!("{:?} should refuse", params.kind()));
            assert!(msg.contains(needle), "{:?}: {msg}", params.kind());
            assert!(msg.contains("of 'block'"), "the pick is named: {msg}");
        }
    }
}

/// #7644: one pinning case for each new rule. The words are the
/// generator's or the older MCP door's, said at the pick.
#[test]
fn each_new_rule_refuses_the_feature_type_at_the_pick() {
    let world = crate::world::new_world();
    let face = FeatureSel::Face(Default::default());
    let patch = FeatureSel::Patch(Default::default());
    let chain = FeatureSel::Chain(Default::default());
    let point = FeatureSel::Vertex(Default::default());
    let sketch = FeatureSel::SketchLayer("marks".into());

    // Chain-only kinds. Deburr is not one of them: a face names the model.
    for ty in [OpType::MultiAxisContour, OpType::RotaryFlow, OpType::RotaryGuided] {
        let p = seeded(ty);
        expect(&world, &p, chain.clone(), None);
        expect(&world, &p, face.clone(), Some("is not an edge chain"));
        expect(&world, &p, point.clone(), Some("is not an edge chain"));
    }
    for ty in [OpType::Deburr, OpType::MultiAxisDeburr] {
        let p = seeded(ty);
        expect(&world, &p, chain.clone(), None);
        expect(&world, &p, face.clone(), None);
        expect(&world, &p, patch.clone(), None);
        expect(&world, &p, point.clone(), None);
    }
    let mut follow = seeded(OpType::Trace);
    if let OpParams::Trace { edge, .. } = &mut follow {
        *edge = Some(crate::operation::EdgeFollow::default());
    }
    expect(&world, &follow, chain.clone(), None);
    expect(&world, &follow, face.clone(), Some("is not an edge chain"));
    let planar = seeded(OpType::Trace);
    expect(&world, &planar, face.clone(), None);
    expect(&world, &planar, point.clone(), Some("is a point"));

    // Slot: edges, a floor face, or a DXF outline. Not a point or a wall.
    for ty in [OpType::Slot, OpType::TrochoidalSlot] {
        let p = seeded(ty);
        expect(&world, &p, face.clone(), None);
        expect(&world, &p, chain.clone(), None);
        expect(&world, &p, sketch.clone(), None);
        expect(&world, &p, point.clone(), Some("is not an edge or a face"));
        expect(&world, &p, patch.clone(), Some("is not an edge or a face"));
    }

    // Kept to picked faces. A fixed height does not make an edge a source.
    for ty in [OpType::Pocket3D, OpType::Finish3D, OpType::RotaryParallel, OpType::SinkerBurn, OpType::SinkerSideBurn] {
        let p = seeded(ty);
        expect(&world, &p, face.clone(), None);
        expect(&world, &p, patch.clone(), None);
        expect(&world, &p, chain.clone(), Some("is not a face"));
        expect(&world, &p, point.clone(), Some("is not a face"));
    }
    // A height From: Selection may use an edge or a point. 3D Pocket
    // still needs a face in the list. A sketch is not a height source.
    for ty in [OpType::Pocket3D, OpType::Finish3D] {
        let mut p = seeded(ty);
        let top = Height::of(HeightReference::TopOfSelection, 0.0);
        match &mut p {
            OpParams::Pocket3D { top_z, .. } | OpParams::Finish3D { top_z, .. } => *top_z = top,
            _ => panic!("not a 3D pocket or finish"),
        }
        expect(&world, &p, sketch.clone(), Some("is not a face"));
        if matches!(ty, OpType::Finish3D) {
            expect(&world, &p, point.clone(), None);
            expect(&world, &p, chain.clone(), None);
        } else {
            expect(&world, &p, point.clone(), Some("is not a face"));
            let beside = |extra: FeatureSel| {
                vec![
                    GeoSel { entity: "block".into(), feature: face.clone() },
                    GeoSel { entity: "block".into(), feature: extra },
                ]
            };
            assert_eq!(
                feature_kind_refusal(&world, &p, &beside(point.clone())),
                None,
                "the corner measures the height beside a face"
            );
            assert_eq!(
                feature_kind_refusal(&world, &p, &beside(chain.clone())),
                None,
                "the edge measures the height beside a face"
            );
        }
    }

    // No selection yet.
    for ty in [OpType::RotaryContour, OpType::RotaryOffset] {
        let p = seeded(ty);
        expect(&world, &p, face.clone(), Some("cannot yet keep to picked faces"));
        expect(&world, &p, chain.clone(), Some("cannot yet keep to picked faces"));
    }

    // Probe: a corner is a pick. A DXF sketch is not a surface.
    let probe = seeded(OpType::Probe);
    expect(&world, &probe, point.clone(), None);
    expect(&world, &probe, face.clone(), None);
    expect(&world, &probe, patch.clone(), None);
    expect(&world, &probe, chain.clone(), None);
    expect(&world, &probe, sketch.clone(), Some("DXF sketch pick"));

    // A region kind refuses a point and keeps a face. A mesh-driven
    // kind that does not read the selection still stores either.
    let pocket = seeded(OpType::Pocket);
    expect(&world, &pocket, face.clone(), None);
    expect(&world, &pocket, point.clone(), Some("is a point"));
    let face_op = seeded(OpType::Face);
    expect(&world, &face_op, point, Some("is a point"));
    let facing = seeded(OpType::Facing);
    expect(&world, &facing, face, None);
    expect(&world, &facing, FeatureSel::Vertex(Default::default()), None);

    // Every seeded kind can be asked. A refusal names the pick.
    for row in KindInfo::ALL {
        let params = seeded(row.ty);
        if let Some(msg) = feature_kind_refusal(&world, &params, &sel(FeatureSel::Vertex(Default::default()))) {
            assert!(msg.contains("of 'block'"), "{}: {msg}", row.label);
        }
    }
}
