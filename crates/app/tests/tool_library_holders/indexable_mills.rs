//! #6120: end-to-end integration tests for built-in indexable mills,
//! `CreateIndexableMill` (one undo step, tool/assembly/number separation,
//! incomplete and incompatible seat refusals), and CAM operation safety
//! guards (APMX stepdown refusal, 45-degree lead angle refusal on square
//! shoulders, non-center-cutting plunge refusal, max ramp angle refusal,
//! and round-insert bull-nose 3D behavior).

use camcraft_app::commands::{
    CreateIndexableMill, CreateOperation, GenerateOperation, History, SetStock, SetToolAssembly,
    SetToolNumber,
};
use camcraft_app::component_geometry::ComponentGeometry;
use camcraft_app::component_library::{LibraryComponent, builtins};
use camcraft_app::links::{Approach, Links};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_assembly::assembly_of;
use camcraft_app::tools::ToolKind;
use flecs_ecs::prelude::World;

fn builtin_by_id(id: &str) -> LibraryComponent {
    builtins()
        .into_iter()
        .find(|c| c.component.id() == id)
        .unwrap_or_else(|| panic!("missing built-in component '{id}'"))
}

fn world_with_stock() -> (World, History) {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    let stock = StockShape::Box {
        dx: 120.0,
        dy: 120.0,
        dz: 20.0,
    };
    h.execute(
        &w,
        SetStock::new(&w, stock, Location::default()).expect("stock"),
    );
    (w, h)
}

fn op_for(tool: &str, params: OpParams) -> Operation {
    Operation {
        tool: tool.into(),
        src: SrcRef::Stock,
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        spindle_rpm: None,
        after: Default::default(),
        suppressed: false,
    }
}

fn seeded(kind: OpType) -> OpParams {
    let idx = operation::KindInfo::ALL
        .iter()
        .position(|k| k.ty == kind)
        .expect("op kind");
    operation::seed_params(idx)
}

#[test]
fn builtins_include_four_indexable_families_and_twelve_inserts() {
    let all = builtins();
    let bodies: Vec<_> = all.iter().filter(|c| c.milling.is_some()).collect();
    let inserts: Vec<_> = all
        .iter()
        .filter(|c| c.component.insert().is_some())
        .collect();
    assert!(
        bodies.len() >= 4,
        "expected at least 4 built-in indexable bodies, got {}",
        bodies.len()
    );
    assert!(
        inserts.len() >= 12,
        "expected at least 12 built-in indexable inserts, got {}",
        inserts.len()
    );
}

#[test]
fn create_indexable_mill_undo_redo_and_refusals() {
    let (w, mut h) = world_with_stock();
    let body = builtin_by_id("builtin:body:face-mill-50-se1204");
    let seht = builtin_by_id("builtin:insert:SEHT120408");
    let apmt = builtin_by_id("builtin:insert:APMT113508");

    // Incomplete seat (no insert) is refused by name.
    let err = CreateIndexableMill::new(&w, "FM50", &body, None, 4, &[])
        .err()
        .expect("refuse empty seats");
    assert!(err.to_string().contains("incomplete"), "{err}");

    // Incompatible insert is refused by name.
    let err = CreateIndexableMill::new(&w, "FM50", &body, Some(&apmt), 4, &[])
        .err()
        .expect("refuse mismatch");
    assert!(err.to_string().contains("does not fit"), "{err}");

    // Valid creation in one undo step; definition, assembly, and machine tool number stay separate.
    let cmd =
        CreateIndexableMill::new(&w, "FM50", &body, Some(&seht), 4, &[]).expect("create FM50");
    h.execute(&w, cmd);
    let e = model::find_by_name(&w, "FM50").expect("FM50 exists");
    let t = model::tool_of(&w, &e).expect("FM50 tool");
    let asm_before = assembly_of(&w, &e).expect("assembled physical instance recorded");
    assert_eq!(
        t.flutes,
        Some(4),
        "4 seats x 4-sided inserts = 4 effective teeth"
    );
    // Changing machine tool number leaves tool definition and physical assembly untouched.
    h.execute(
        &w,
        SetToolNumber::new(&w, "FM50", Some(12)).expect("set tool number"),
    );
    assert_eq!(model::tool_number_of(&w, &e), Some(12));
    assert_eq!(model::tool_of(&w, &e).as_ref(), Some(&t));
    assert_eq!(assembly_of(&w, &e), Some(asm_before));
    assert!(h.undo(&w));
    let facts = t.indexable.as_ref().expect("indexable facts");
    assert!((facts.apmx - 5.0).abs() < 1e-9);
    assert_eq!(facts.lead_angle_deg, Some(45.0));
    assert_eq!(facts.insert_grade.as_deref(), Some("P30 TiAlN carbide"));
    assert_eq!(facts.body_material.as_deref(), Some("alloy steel"));

    // Undo removes tool and components cleanly; redo restores them.
    assert!(h.undo(&w));
    assert!(model::find_by_name(&w, "FM50").is_none());
    assert!(h.redo(&w));
    assert!(model::find_by_name(&w, "FM50").is_some());
}

#[test]
fn create_indexable_mill_refuses_assembly_derive_error() {
    let (w, _h) = world_with_stock();
    let mut broken_body = builtin_by_id("builtin:body:face-mill-50-se1204");
    // Drop the seat frame so assembly resolution fails by name.
    broken_body.geometry = ComponentGeometry::default();
    let seht = builtin_by_id("builtin:insert:SEHT120408");

    let err = CreateIndexableMill::new(&w, "FM50-broken", &broken_body, Some(&seht), 4, &[])
        .err()
        .expect("resolver error must refuse the command");
    let msg = err.to_string();
    assert!(
        msg.contains("FM50-broken") && (msg.contains("frame") || msg.contains("port") || msg.contains("assembly")),
        "expected named resolver refusal, got: {msg}"
    );
    assert!(model::find_by_name(&w, "FM50-broken").is_none());
}

#[test]
fn indexable_operation_guards_enforce_apmx_lead_angle_plunge_and_ramp() {
    let (w, mut h) = world_with_stock();

    // Create 45-degree face mill (APMX 5 mm, KAPR 45 deg, max ramp 0 deg, non-center-cutting).
    let face_body = builtin_by_id("builtin:body:face-mill-50-se1204");
    let seht = builtin_by_id("builtin:insert:SEHT120408");
    h.execute(
        &w,
        CreateIndexableMill::new(&w, "FM45", &face_body, Some(&seht), 4, &[]).expect("FM45"),
    );

    // Create 90-degree square-shoulder mill (APMX 9 mm, KAPR 90 deg, max ramp 3 deg, non-center-cutting).
    let sq_body = builtin_by_id("builtin:body:square-shoulder-25-apmt1135");
    let apmt = builtin_by_id("builtin:insert:APMT113508");
    h.execute(
        &w,
        CreateIndexableMill::new(&w, "SQ90", &sq_body, Some(&apmt), 3, &[]).expect("SQ90"),
    );

    // Create round-insert mill (Ø32, R6.0 BullNose, APMX 5 mm).
    let rnd_body = builtin_by_id("builtin:body:round-insert-32-rpmt1204");
    let rpmt = builtin_by_id("builtin:insert:RPMT1204M0-PM");
    h.execute(
        &w,
        CreateIndexableMill::new(&w, "RND32", &rnd_body, Some(&rpmt), 3, &[]).expect("RND32"),
    );

    // 1. APMX refusal: Face op with stepdown 8 mm > 5 mm APMX is refused by name.
    let deep_face = op_for(
        "FM45",
        OpParams::Face {
            holes: Default::default(),
            tilt: None,
            blend_turns: false,
            blend_radius: None,
            stepover: 30.0,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::fixed(10.0),
            top_z: Some(Height::fixed(20.0)),
            stepdown: Some(8.0),
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
            floor_stock: 0.0,
        },
    );
    let err = operation::generate(&w, &deep_face, "FaceDeep").expect_err("refuse stepdown > APMX");
    let msg = err.to_string();
    assert!(msg.contains("FM45") && msg.contains("APMX"), "{msg}");

    // Face op within APMX (stepdown 4 mm <= 5 mm) succeeds.
    let ok_face = op_for(
        "FM45",
        OpParams::Face {
            holes: Default::default(),
            tilt: None,
            blend_turns: false,
            blend_radius: None,
            stepover: 30.0,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::fixed(16.0),
            top_z: Some(Height::fixed(20.0)),
            stepdown: Some(4.0),
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
            floor_stock: 0.0,
        },
    );
    operation::generate(&w, &ok_face, "FaceOk").expect("face within APMX succeeds");

    // 2. Lead angle refusal: 45-degree face mill on 2D Contour (square wall) is refused by name.
    let mut contour_params = seeded(OpType::Contour);
    if let OpParams::Contour {
        clearance_z,
        top_z,
        bottom_z,
        stepdown,
        ..
    } = &mut contour_params
    {
        *clearance_z = Height::fixed(25.0);
        *top_z = Height::fixed(20.0);
        *bottom_z = Height::fixed(16.0);
        *stepdown = 4.0;
    }
    let contour_45 = op_for("FM45", contour_params);
    let err =
        operation::generate(&w, &contour_45, "Contour45").expect_err("refuse 45 deg on Contour");
    let msg = err.to_string();
    assert!(msg.contains("FM45") && msg.contains("45.0°"), "{msg}");

    // 3. Non-center-cutting plunge refusal: SQ90 with Entry3D::Plunge on Pocket is refused by name.
    let mut pocket_plunge = seeded(OpType::Pocket);
    if let OpParams::Pocket {
        entry,
        stepdown,
        clearance_z,
        top_z,
        bottom_z,
        ..
    } = &mut pocket_plunge
    {
        *clearance_z = Height::fixed(25.0);
        *top_z = Height::fixed(20.0);
        *bottom_z = Height::fixed(16.0);
        *entry = Entry3D::Plunge;
        *stepdown = 4.0;
    }
    let err = operation::generate(&w, &op_for("SQ90", pocket_plunge), "PocketPlunge")
        .expect_err("refuse plunge on non-center-cutting mill");
    let msg = err.to_string();
    assert!(
        msg.contains("SQ90") && msg.contains(camcraft_motion::approach::CENTER_CUT_REFUSAL),
        "{msg}"
    );

    // 4. Max ramp angle refusal: SQ90 (max 3 deg) with 10 deg Ramp is refused by name.
    let mut pocket_steep = seeded(OpType::Pocket);
    if let OpParams::Pocket {
        entry,
        stepdown,
        links,
        clearance_z,
        top_z,
        bottom_z,
        ..
    } = &mut pocket_steep
    {
        *clearance_z = Height::fixed(25.0);
        *top_z = Height::fixed(20.0);
        *bottom_z = Height::fixed(16.0);
        *entry = Entry3D::Ramp;
        *stepdown = 4.0;
        *links = Links {
            approach: Approach {
                ramp_angle: 10.0,
                ..links.approach
            },
            ..*links
        };
    }
    let err = operation::generate(&w, &op_for("SQ90", pocket_steep), "PocketSteepRamp")
        .expect_err("refuse ramp angle > max_ramp_angle_deg");
    let msg = err.to_string();
    assert!(
        msg.contains("SQ90") && msg.contains("maximum ramp angle"),
        "{msg}"
    );

    // 4b. Zero max ramp angle refusal: FM45 (max 0 deg) with Ramp on Pocket3D is refused by name.
    let mut p3d_ramp = seeded(OpType::Pocket3D);
    if let OpParams::Pocket3D {
        entry,
        stepdown,
        clearance_z,
        top_z,
        bottom_z,
        ..
    } = &mut p3d_ramp
    {
        *clearance_z = Height::fixed(25.0);
        *top_z = Height::fixed(20.0);
        *bottom_z = Height::fixed(16.0);
        *entry = Entry3D::Ramp;
        *stepdown = 4.0;
    }
    let err = operation::generate(&w, &op_for("FM45", p3d_ramp), "P3dRampZero")
        .expect_err("refuse ramp when max_ramp_angle_deg == 0");
    let msg = err.to_string();
    assert!(
        msg.contains("FM45") && msg.contains("0° maximum ramp angle"),
        "{msg}"
    );

    // 5. Round-insert mill cuts as BullNose with R6.0 corner radius.
    let rnd_e = model::find_by_name(&w, "RND32").expect("RND32");
    let rnd_t = model::tool_of(&w, &rnd_e).expect("RND32 tool");
    assert_eq!(rnd_t.kind, ToolKind::BullNose);
    assert!((rnd_t.corner_r - 6.0).abs() < 1e-9);
    // #8127: its flat is 32 - 2 x 6 = 20 mm, so the 30 mm of FM45 is refused.
    let mut rnd_params = ok_face.params;
    if let OpParams::Face { stepover, .. } = &mut rnd_params {
        *stepover = 20.0;
    }
    let op_cmd = CreateOperation::new(&w, "FaceRnd", "RND32", SrcRef::Stock, rnd_params)
        .expect("create op");
    h.execute(&w, op_cmd);
    let gen_cmd = GenerateOperation::new(&w, "FaceRnd").expect("generate with round insert");
    h.execute(&w, gen_cmd);
}

#[test]
fn mixed_seats_survive_rederivation() {
    let (w, mut h) = world_with_stock();
    let body = builtin_by_id("builtin:body:face-mill-50-se1204");
    let seht = builtin_by_id("builtin:insert:SEHT120408");
    let wiper = builtin_by_id("builtin:insert:SEKT1204AF");
    let overrides = vec![("CSW1_1".to_owned(), Some(&wiper))];

    let cmd = CreateIndexableMill::new(&w, "MixedProbe", &body, Some(&seht), 4, &overrides)
        .expect("create mixed-seat face mill");
    h.execute(&w, cmd);

    let e = model::find_by_name(&w, "MixedProbe").expect("MixedProbe exists");
    let before = model::tool_of(&w, &e).expect("tool before rederivation");
    assert_eq!(before.corner_r, 0.0, "wiper on CSW1_1 yields 0.0 corner_r");

    let links = assembly_of(&w, &e).expect("assembly recorded").0;
    let rederive =
        SetToolAssembly::new(&w, "MixedProbe", links).expect("reapply unchanged assembly");
    h.execute(&w, rederive);

    let after = model::tool_of(&w, &e).expect("tool after rederivation");
    assert_eq!(after.corner_r, before.corner_r);
    assert_eq!(after.corner_r, 0.0);
}

#[test]
fn fully_overridden_unused_group_is_not_mounted() {
    let (w, mut h) = world_with_stock();
    let body = builtin_by_id("builtin:body:face-mill-50-se1204");
    let seht = builtin_by_id("builtin:insert:SEHT120408");
    let apmt = builtin_by_id("builtin:insert:APMT113508");
    let overrides: Vec<(String, Option<&LibraryComponent>)> = (1..=4)
        .map(|i| (format!("CSW1_{i}"), Some(&seht)))
        .collect();

    let cmd = CreateIndexableMill::new(&w, "AllOverridden", &body, Some(&apmt), 4, &overrides)
        .expect("unused incompatible group insert must not be mounted");
    h.execute(&w, cmd);

    let e = model::find_by_name(&w, "AllOverridden").expect("AllOverridden exists");
    let asm = assembly_of(&w, &e).expect("assembly recorded");
    assert!(
        asm.0.iter().all(|l| l.component != apmt.component.id()),
        "unused group insert must not appear in assembly: {asm:?}"
    );
    let t = model::tool_of(&w, &e).expect("tool derived");
    assert!((t.corner_r - 0.8).abs() < 1e-9);
}
