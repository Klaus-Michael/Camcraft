//! #6645: setup "Probe work offset" choice adds/removes a leading Probe
//! operation in one undo step, derives stock-top target and clearance,
//! stays in sync with `SetSetupWorkOffset`, and never captures user-made probes.
//! Provenance: our own setup command tests over RS-274 / ISO 6983 G54..G59 probing.

use super::{
    add_tool, box_stock, catalog_tool, model, new_world, refused, setup, CreateOperation,
    CreateSetup, GenerateOperation, History, Location, OpParams, OpStatus, Point3, SetOperationSetup,
    SetStock, SrcRef, StockShape,
};
use camcraft_app::commands::{
    AddTool, CommandError, EditOperationParams, SetSetupPost, SetSetupProbeWorkOffset,
    SetSetupWorkOffset,
};
use camcraft_app::operation::{Height, HeightReference};
use camcraft_app::posting::{self, builtin_post_text};
use camcraft_app::probing::{ProbeDir, ProbeMode};
use camcraft_app::project;
use camcraft_app::schema::PostRef;
use camcraft_app::tools::{Tool, ToolKind};

fn tmp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-setup-probe-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn add_probe_tool(world: &flecs_ecs::prelude::World, h: &mut History) {
    let probe: Tool = catalog_tool("PRB-0400");
    assert_eq!(probe.kind, ToolKind::Probe);
    h.execute(world, AddTool::new(world, "PRB-0400", probe).expect("probe tool"));
}

fn stock_face_params() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 25.0),
        cut_z: Height::of(HeightReference::TopOfStock, -0.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn manual_probe_params(set_wcs: Option<u8>, target_z: f64) -> OpParams {
    OpParams::Probe {
        clearance_z: Height::of(HeightReference::TopOfStock, 25.0),
        mode: ProbeMode::Face,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [0.0, 0.0, target_z],
        radius: 0.0,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs,
        tolerance: 0.5,
    }
}

#[test]
fn probe_work_offset_adds_first_op_and_removes_in_one_undo_step() {
    let world = new_world();
    let mut h = History::default();
    box_stock(&world, &mut h, 60.0, 60.0, 20.0);
    add_probe_tool(&world, &mut h);
    add_tool(&world, &mut h, "EM-0400-2FL");
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(2)).expect("G56"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, stock_face_params())
            .expect("face"),
    );

    assert!(!SetSetupProbeWorkOffset::is_enabled(&world, Some("Setup1")));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable"));
    assert!(SetSetupProbeWorkOffset::is_enabled(&world, Some("Setup1")));

    let order = setup::operation_order(&world);
    assert_eq!(order.len(), 2);
    assert_eq!(order[0].0, "ProbeWCS1");
    assert_eq!(order[1].0, "Face1");
    let probe_op = model::operation_of(&world, &order[0].1).expect("op");
    assert!(matches!(probe_op.params, OpParams::Probe { set_wcs: Some(2), size: [0.0, 0.0], .. }));

    // One undo removes it and restores order.
    assert!(h.undo(&world));
    assert!(!SetSetupProbeWorkOffset::is_enabled(&world, Some("Setup1")));
    assert_eq!(setup::operation_order(&world).into_iter().map(|(n, _)| n).collect::<Vec<_>>(), vec!["Face1"]);

    // Redo restores it; disabling removes it in one undo step.
    assert!(h.redo(&world));
    assert!(SetSetupProbeWorkOffset::is_enabled(&world, Some("Setup1")));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), false).expect("disable"));
    assert!(!SetSetupProbeWorkOffset::is_enabled(&world, Some("Setup1")));
    assert!(h.undo(&world));
    assert!(SetSetupProbeWorkOffset::is_enabled(&world, Some("Setup1")));
}

#[test]
fn probe_work_offset_generates_and_posts_cleanly_on_plain_box_stock() {
    let dir = tmp_dir("plain-box");
    let fanuc = builtin_post_text("Fanuc").expect("fanuc");
    let linuxcnc = builtin_post_text("LinuxCNC").expect("linuxcnc");

    for (tag, dx, dy, dz, offset) in [
        ("dz13", 100.0, 60.0, 13.0, Point3::new(0.0, 0.0, 0.0)),
        ("dz5", 40.0, 40.0, 5.0, Point3::new(0.0, 0.0, 0.0)),
        ("shifted", 80.0, 50.0, 12.0, Point3::new(10.0, 20.0, 5.0)),
    ] {
        let world = new_world();
        let mut h = History::default();
        h.execute(
            &world,
            SetStock::new(
                &world,
                StockShape::Box { dx, dy, dz },
                Location { pos: offset, ..Location::default() },
            )
            .expect("stock"),
        );
        add_probe_tool(&world, &mut h);
        add_tool(&world, &mut h, "EM-0400-2FL");
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(2)).expect("G56"));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable"));
        h.execute(
            &world,
            CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, stock_face_params())
                .expect("face"),
        );

        let probe_e = model::find_by_name(&world, "ProbeWCS1").expect("probe entity");
        let probe_op = model::operation_of(&world, &probe_e).expect("probe op");
        match probe_op.params {
            OpParams::Probe { clearance_z, target, size, set_wcs, .. } => {
                assert_eq!(clearance_z, Height::of(HeightReference::TopOfStock, 25.0), "{tag}");
                assert_eq!(target, [offset.x, offset.y, offset.z + dz], "{tag}");
                assert_eq!(size, [0.0, 0.0], "{tag}");
                assert_eq!(set_wcs, Some(2), "{tag}");
            }
            other => panic!("expected Probe, got {other:?}"),
        }

        h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("gen probe"));
        h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen face"));
        assert_eq!(super::status(&world, "ProbeWCS1"), OpStatus::Ok, "{tag}");
        let report = posting::verification_report(&world);
        assert!(report.problems.is_empty(), "{tag}: {:?}", report.problems);

        let fanuc_nc = dir.join(format!("{tag}_fanuc.nc"));
        let posted_fanuc = posting::post_script(&world, &fanuc_nc, fanuc).expect("fanuc post");
        assert!(posted_fanuc.warnings.is_empty(), "{tag}: {:?}", posted_fanuc.warnings);
        assert!(posted_fanuc.program.contains("G56"), "{tag}:\n{}", posted_fanuc.program);
        assert!(posted_fanuc.program.contains("G10 L2 P3"), "{tag}:\n{}", posted_fanuc.program);

        let linuxcnc_nc = dir.join(format!("{tag}_linuxcnc.nc"));
        let posted_lc = posting::post_script(&world, &linuxcnc_nc, linuxcnc).expect("linuxcnc post");
        assert!(posted_lc.warnings.is_empty(), "{tag}: {:?}", posted_lc.warnings);
        assert!(posted_lc.program.contains("G56"), "{tag}:\n{}", posted_lc.program);
        assert!(posted_lc.program.contains("G10 L20 P3"), "{tag}:\n{}", posted_lc.program);
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn changing_setup_work_offset_keeps_setup_probe_in_sync_and_undoes() {
    let dir = tmp_dir("sync");
    let fanuc = builtin_post_text("Fanuc").expect("fanuc");
    let linuxcnc = builtin_post_text("LinuxCNC").expect("linuxcnc");

    let world = new_world();
    let mut h = History::default();
    box_stock(&world, &mut h, 100.0, 60.0, 13.0);
    add_probe_tool(&world, &mut h);
    add_tool(&world, &mut h, "EM-0400-2FL");
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(2)).expect("G56"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, stock_face_params())
            .expect("face"),
    );
    h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("gen probe"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen face"));

    let nc1 = dir.join("g56.nc");
    let p1 = posting::post_script(&world, &nc1, fanuc).expect("post G56");
    assert!(p1.program.contains("G10 L2 P3"), "{}", p1.program);

    // Changing setup offset to G57 updates ProbeWCS1's set_wcs and marks it Stale.
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(3)).expect("G57"));
    let probe_e = model::find_by_name(&world, "ProbeWCS1").expect("probe");
    assert!(matches!(
        model::operation_of(&world, &probe_e).expect("op").params,
        OpParams::Probe { set_wcs: Some(3), .. }
    ));
    assert_eq!(super::status(&world, "ProbeWCS1"), OpStatus::Stale);

    // Posting before regenerating is refused by name.
    let stale_nc = dir.join("stale.nc");
    let err = posting::post_script(&world, &stale_nc, fanuc).expect_err("stale must refuse");
    assert!(err.contains("ProbeWCS1"), "{err}");
    assert!(!stale_nc.exists());

    // Regenerate and post: now both Fanuc and LinuxCNC write P4 (G57), never P3.
    h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("regen probe"));
    assert_eq!(super::status(&world, "ProbeWCS1"), OpStatus::Ok);
    let nc2 = dir.join("g57_fanuc.nc");
    let p2 = posting::post_script(&world, &nc2, fanuc).expect("post G57 fanuc");
    assert!(p2.program.contains("G57") && p2.program.contains("G10 L2 P4"), "{}", p2.program);
    assert!(!p2.program.contains("G10 L2 P3"), "{}", p2.program);

    let nc3 = dir.join("g57_lc.nc");
    let p3 = posting::post_script(&world, &nc3, linuxcnc).expect("post G57 linuxcnc");
    assert!(p3.program.contains("G57") && p3.program.contains("G10 L20 P4"), "{}", p3.program);

    // Undo of regen + SetSetupWorkOffset restores G56 (Some(2)) and Ok status in one undo of offset.
    assert!(h.undo(&world)); // undo regen
    assert!(h.undo(&world)); // undo SetSetupWorkOffset -> G57
    assert_eq!(setup::work_offset(&world, "Setup1"), Some(2));
    assert!(matches!(
        model::operation_of(&world, &probe_e).expect("op").params,
        OpParams::Probe { set_wcs: Some(2), .. }
    ));
    assert_eq!(super::status(&world, "ProbeWCS1"), OpStatus::Ok);

    // Direct edit of set_wcs on the setup probe op is refused, and moving it to another setup is refused.
    let mut tampered = model::operation_of(&world, &probe_e).expect("op").params;
    if let OpParams::Probe { set_wcs, .. } = &mut tampered {
        *set_wcs = Some(0);
    }
    let err = refused(EditOperationParams::new(&world, "ProbeWCS1", tampered));
    assert!(err.to_string().contains("set_wcs"), "{err}");

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    let err = refused(SetOperationSetup::new(&world, "ProbeWCS1", Some("Setup2")));
    assert!(err.to_string().contains("ProbeWCS1"), "{err}");

    // Clearing setup offset back to None (G54) updates set_wcs to Some(0).
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", None).expect("clear to G54"));
    assert!(matches!(
        model::operation_of(&world, &probe_e).expect("op").params,
        OpParams::Probe { set_wcs: Some(0), .. }
    ));

    // Setting an offset > G59 while setup probing is enabled is refused with G54..G59 message.
    h.execute(
        &world,
        SetSetupPost::new(&world, "Setup1", Some(PostRef::Named("Tormach PathPilot".into())))
            .expect("tormach"),
    );
    let err = refused(SetSetupWorkOffset::new(&world, "Setup1", Some(6)));
    assert!(err.to_string().contains("the work offset to set must be one of G54..G59"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn user_made_probe_is_never_blocked_or_deleted_and_project_roundtrips() {
    let world = new_world();
    let mut h = History::default();
    box_stock(&world, &mut h, 100.0, 60.0, 13.0);
    add_probe_tool(&world, &mut h);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));

    // User creates their own G54 probe op and a confirm-only probe op.
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "MyProbe",
            "PRB-0400",
            SrcRef::Stock,
            manual_probe_params(Some(0), 13.0),
        )
        .expect("user probe"),
    );
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "ConfirmProbe",
            "PRB-0400",
            SrcRef::Stock,
            manual_probe_params(None, 13.0),
        )
        .expect("confirm probe"),
    );

    assert!(!SetSetupProbeWorkOffset::is_enabled(&world, Some("Setup1")));
    let err = refused(SetSetupProbeWorkOffset::new(&world, Some("Setup1"), false));
    assert!(err.to_string().contains("has no work-offset probe operation"), "{err}");
    assert!(model::find_by_name(&world, "MyProbe").is_some(), "user probe must survive");

    // Enabling still succeeds and places ProbeWCS1 first without touching MyProbe.
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable"));
    assert!(SetSetupProbeWorkOffset::is_enabled(&world, Some("Setup1")));
    let names: Vec<String> = setup::operation_order(&world).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, vec!["ProbeWCS1", "MyProbe", "ConfirmProbe"]);

    // Disabling removes only ProbeWCS1; user probes remain untouched.
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), false).expect("disable"));
    assert!(!SetSetupProbeWorkOffset::is_enabled(&world, Some("Setup1")));
    assert!(model::find_by_name(&world, "ProbeWCS1").is_none());
    assert!(model::find_by_name(&world, "MyProbe").is_some());
    assert!(model::find_by_name(&world, "ConfirmProbe").is_some());

    // Unmarked / user-made probe keeps PROJECT_VERSION and omits setup_work_offset_probe.
    let unmarked_saved = project::save_text(&world).expect("save unmarked");
    let unmarked_json: serde_json::Value = serde_json::from_str(&unmarked_saved).expect("json");
    assert_eq!(unmarked_json["version"].as_u64(), Some(u64::from(project::PROJECT_VERSION)));
    assert!(!unmarked_saved.contains("setup_work_offset_probe"));

    // Re-enable, save project, and reopen into a fresh World: ownership flag and v110 persist.
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("re-enable"));
    let saved = project::save_text(&world).expect("save");
    let saved_json: serde_json::Value = serde_json::from_str(&saved).expect("json");
    assert_eq!(
        saved_json["version"].as_u64(),
        Some(u64::from(project::SETUP_PROBE_PROJECT_VERSION))
    );
    assert!(saved.contains("\"setup_work_offset_probe\":true") || saved.contains("\"setup_work_offset_probe\": true"));
    let reopened = new_world();
    project::open(&reopened, &saved).expect("open");
    assert_eq!(project::save_text(&reopened).expect("resave"), saved, "byte-identical v110 round trip");
    assert!(SetSetupProbeWorkOffset::is_enabled(&reopened, Some("Setup1")));
    let mut h2 = History::default();
    h2.execute(&reopened, SetSetupWorkOffset::new(&reopened, "Setup1", Some(1)).expect("G55"));
    let probe_e = model::find_by_name(&reopened, "ProbeWCS1").expect("reopened probe");
    assert!(matches!(
        model::operation_of(&reopened, &probe_e).expect("op").params,
        OpParams::Probe { set_wcs: Some(1), .. }
    ));
    // User probe was not altered by setup work-offset change.
    let my_e = model::find_by_name(&reopened, "MyProbe").expect("reopened user probe");
    assert!(matches!(
        model::operation_of(&reopened, &my_e).expect("op").params,
        OpParams::Probe { set_wcs: Some(0), .. }
    ));
}

#[test]
fn setup_probe_work_offset_refusals_and_two_setups() {
    let world = new_world();
    let mut h = History::default();

    // M5: no setup in document.
    let err = refused(SetSetupProbeWorkOffset::new(&world, None, true));
    assert!(err.to_string().contains("no setup in document"), "{err}");
    let err = refused(SetSetupProbeWorkOffset::new(&world, None, false));
    assert!(err.to_string().contains("no setup in document"), "{err}");

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    add_tool(&world, &mut h, "EM-0400-2FL");

    // M3: no probe tool in library (must not fall back to endmill).
    let err = refused(SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true));
    assert!(err.to_string().contains("no probe tool in library"), "{err}");

    add_probe_tool(&world, &mut h);
    // No stock in Setup1 yet.
    let err = refused(SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true));
    assert!(err.to_string().contains("no stock"), "{err}");

    box_stock(&world, &mut h, 60.0, 60.0, 20.0);
    // M4: disabling when no probe op exists refuses even with another op present.
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, stock_face_params())
            .expect("face"),
    );
    let err = refused(SetSetupProbeWorkOffset::new(&world, Some("Setup1"), false));
    assert!(err.to_string().contains("has no work-offset probe operation"), "{err}");
    assert!(model::find_by_name(&world, "Face1").is_some());

    // slot > 5 (G59.1 on Tormach) is refused at command creation with the G54..G59 sentence.
    h.execute(
        &world,
        SetSetupPost::new(&world, "Setup1", Some(PostRef::Named("Tormach PathPilot".into())))
            .expect("tormach"),
    );
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(6)).expect("G59.1"));
    let err = refused(SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true));
    assert!(
        matches!(err, CommandError::Invalid(ref msg) if msg == "the work offset to set must be one of G54..G59"),
        "{err}"
    );
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(1)).expect("G55"));

    // Setup2 becomes active with its own 50x50x10 stock and Face2;
    // toggling Setup1 still targets Setup1 (using Setup1's 20 mm stock and order).
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    box_stock(&world, &mut h, 50.0, 50.0, 10.0);
    h.execute(
        &world,
        CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, stock_face_params())
            .expect("face2"),
    );
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable Setup1"));

    // M2: second enable on Setup1 is refused by name.
    let err = refused(SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true));
    assert!(err.to_string().contains("already has a work-offset probe operation"), "{err}");

    let order: Vec<String> = setup::operation_order(&world).into_iter().map(|(n, _)| n).collect();
    assert_eq!(order, vec!["ProbeWCS1", "Face1", "Face2"]);
    let probe_e = model::find_by_name(&world, "ProbeWCS1").expect("probe");
    let probe_op = model::operation_of(&world, &probe_e).expect("op");
    assert_eq!(probe_op.setup.as_deref(), Some("Setup1"));
    // Target used Setup1's 20 mm stock, not Setup2's 10 mm stock.
    assert!(matches!(
        probe_op.params,
        OpParams::Probe { target: [_, _, z], set_wcs: Some(1), .. } if (z - 20.0).abs() < 1e-9
    ));
}

#[test]
fn setup_probe_project_version_is_conditional_and_refuses_newer_or_corrupt() {
    const { assert!(project::SETUP_PROBE_PROJECT_VERSION > project::MANUAL_LOAD_PROJECT_VERSION) };
    assert_eq!(project::SETUP_PROBE_PROJECT_VERSION, 110);
    // #5447's ramp-limit step (v112) stands above it and is the newest step.
    const { assert!(project::NEWEST_PROJECT_VERSION > project::SETUP_PROBE_PROJECT_VERSION) };

    let world = new_world();
    let mut h = History::default();
    box_stock(&world, &mut h, 80.0, 60.0, 15.0);
    add_probe_tool(&world, &mut h);
    add_tool(&world, &mut h, "EM-0400-2FL");
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, stock_face_params())
            .expect("face"),
    );

    // Without a setup-managed probe, version stays at PROJECT_VERSION.
    let without = project::save_text(&world).expect("save without");
    let without_json: serde_json::Value = serde_json::from_str(&without).expect("json");
    assert_eq!(without_json["version"].as_u64(), Some(u64::from(project::PROJECT_VERSION)));

    // Enabling steps to SETUP_PROBE_PROJECT_VERSION (v110).
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable"));
    let with_probe = project::save_text(&world).expect("save with");
    let mut doc: serde_json::Value = serde_json::from_str(&with_probe).expect("json");
    assert_eq!(doc["version"].as_u64(), Some(u64::from(project::SETUP_PROBE_PROJECT_VERSION)));

    // Future version above NEWEST_PROJECT_VERSION is refused instead of silently dropping binding state.
    let future = project::NEWEST_PROJECT_VERSION + 1;
    doc["version"] = serde_json::json!(future);
    match project::open(&new_world(), &doc.to_string()) {
        Err(project::ProjectError::UnsupportedVersion(v)) if v == future => {}
        other => panic!("expected UnsupportedVersion({future}), got {other:?}"),
    }

    // Corrupt: setup_work_offset_probe on a non-Probe operation is refused.
    let mut bad_kind: serde_json::Value = serde_json::from_str(&with_probe).expect("json");
    let entities = bad_kind["entities"].as_array_mut().expect("entities");
    for ent in entities.iter_mut() {
        if ent["name"] == "Face1" {
            ent["operation"]["setup_work_offset_probe"] = serde_json::json!(true);
        }
    }
    match project::open(&new_world(), &bad_kind.to_string()) {
        Err(project::ProjectError::Corrupt(msg)) => {
            assert!(msg.contains("not a Probe operation"), "{msg}");
        }
        other => panic!("expected Corrupt for non-Probe flag, got {other:?}"),
    }

    // Corrupt: setup_work_offset_probe without a valid G54..G59 set_wcs is refused.
    for (bad_wcs, expect_substr) in [
        (serde_json::Value::Null, "without a G54..G59 set_wcs"),
        (serde_json::json!(6), "not usable for a Probe operation"),
    ] {
        let mut bad_slot: serde_json::Value = serde_json::from_str(&with_probe).expect("json");
        let entities = bad_slot["entities"].as_array_mut().expect("entities");
        for ent in entities.iter_mut() {
            if ent["name"] == "ProbeWCS1" {
                let obj = ent["operation"]["params"]["probe"]
                    .as_object_mut()
                    .expect("probe params");
                if bad_wcs.is_null() {
                    obj.remove("set_wcs");
                } else {
                    obj.insert("set_wcs".to_owned(), bad_wcs.clone());
                }
            }
        }
        match project::open(&new_world(), &bad_slot.to_string()) {
            Err(project::ProjectError::Corrupt(msg)) => {
                assert!(msg.contains(expect_substr), "expected {expect_substr:?} in {msg:?}");
            }
            other => panic!("expected Corrupt for set_wcs={bad_wcs}, got {other:?}"),
        }
    }

    // Disabling returns the saved version to PROJECT_VERSION.
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), false).expect("disable"));
    let after_disable = project::save_text(&world).expect("save disabled");
    let after_json: serde_json::Value = serde_json::from_str(&after_disable).expect("json");
    assert_eq!(after_json["version"].as_u64(), Some(u64::from(project::PROJECT_VERSION)));
    assert!(!after_disable.contains("setup_work_offset_probe"));
}

#[test]
fn lowering_stock_top_updates_regenerated_setup_probe_target() {
    let dir = tmp_dir("lower-stock");
    let fanuc = builtin_post_text("Fanuc").expect("fanuc");
    let world = new_world();
    let mut h = History::default();
    box_stock(&world, &mut h, 100.0, 60.0, 13.0);
    add_probe_tool(&world, &mut h);
    add_tool(&world, &mut h, "EM-0400-2FL");
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(2)).expect("G56"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, stock_face_params())
            .expect("face"),
    );
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable"));
    h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("gen probe"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen face"));

    // Lower stock top from 13.0 to 12.75 mm and regenerate both.
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box { dx: 100.0, dy: 60.0, dz: 12.75 },
            Location::default(),
        )
        .expect("lower stock"),
    );
    h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("regen probe"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("regen face"));

    let out = posting::post_script(&world, &dir.join("lowered.nc"), fanuc).expect("post");
    let prog = out.program;
    assert!(prog.contains("Z37.75"), "expected clearance Z37.75 in:\n{prog}");
    assert!(prog.contains("Z11.75"), "expected seek Z11.75 (12.75 - 1.0) in:\n{prog}");
    assert!(prog.contains("#190=#102-12.75"), "expected expected contact 12.75 in:\n{prog}");
    assert!(!prog.contains("#190=#102-13"), "must not use stale expected contact 13 in:\n{prog}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn posting_refuses_when_setup_probe_is_suppressed_or_not_first() {
    use camcraft_app::commands::ReorderOperation;

    let dir = tmp_dir("probe-order");
    let fanuc = builtin_post_text("Fanuc").expect("fanuc");
    let world = new_world();
    let mut h = History::default();
    box_stock(&world, &mut h, 80.0, 60.0, 15.0);
    add_probe_tool(&world, &mut h);
    add_tool(&world, &mut h, "EM-0400-2FL");
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(2)).expect("G56"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, stock_face_params())
            .expect("face"),
    );
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable"));
    h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("gen probe"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen face"));

    // 1. Suppressing ProbeWCS1 while Face1 is active must refuse posting.
    h.execute(&world, EditOperationParams::with_suppressed(&world, "ProbeWCS1", true).expect("suppress"));
    let err = posting::post_script(&world, &dir.join("suppressed.nc"), fanuc)
        .expect_err("suppressed probe must refuse");
    assert!(err.contains("ProbeWCS1") && err.contains("suppressed"), "{err}");
    h.undo(&world);

    // 2. Reordering Face1 ahead of ProbeWCS1 must refuse posting.
    h.execute(
        &world,
        ReorderOperation::new(&world, "Face1", "ProbeWCS1", false).expect("reorder"),
    );
    let err = posting::post_script(&world, &dir.join("reordered.nc"), fanuc)
        .expect_err("out-of-order probe must refuse");
    assert!(err.contains("Face1") && err.contains("ProbeWCS1"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn enabling_setup_probe_preserves_pause_position_relative_to_operations() {
    use camcraft_app::commands::AddProgramEntry;
    use camcraft_app::operation::AfterOperation;
    use camcraft_app::program_entry;

    let world = new_world();
    let mut h = History::default();
    box_stock(&world, &mut h, 80.0, 60.0, 15.0);
    add_probe_tool(&world, &mut h);
    add_tool(&world, &mut h, "EM-0400-2FL");
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Rough1", "EM-0400-2FL", SrcRef::Stock, stock_face_params())
            .expect("rough"),
    );
    h.execute(
        &world,
        AddProgramEntry::new(&world, AfterOperation::ProgramStop, Some("Rough1"))
            .expect("pause"),
    );
    h.execute(
        &world,
        CreateOperation::new(&world, "Finish1", "EM-0400-2FL", SrcRef::Stock, stock_face_params())
            .expect("finish"),
    );

    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable"));
    let seq: Vec<String> = program_entry::sequence(&world).into_iter().map(|(n, _)| n).collect();
    assert_eq!(seq[0], "ProbeWCS1");
    assert_eq!(seq[1], "Rough1");
    assert!(program_entry::entry_of(&world, &model::find_by_name(&world, &seq[2]).expect("entry")).is_some());
    assert_eq!(seq[3], "Finish1");

    h.undo(&world);
    let seq_undo: Vec<String> = program_entry::sequence(&world).into_iter().map(|(n, _)| n).collect();
    assert_eq!(seq_undo[0], "Rough1");
    assert_eq!(seq_undo[2], "Finish1");
}

#[test]
fn conditional_v102_manual_load_and_spindle_rpm_round_trip_with_v110_setup_probe() {
    let world = new_world();
    let mut h = History::default();
    box_stock(&world, &mut h, 80.0, 60.0, 15.0);
    add_probe_tool(&world, &mut h);
    let mut manual_tool = catalog_tool("EM-0400-2FL");
    manual_tool.manual_load = true;
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", manual_tool).expect("manual tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(
        &world,
        CreateOperation::with_spindle_rpm(
            &world,
            "Face1",
            "EM-0400-2FL",
            SrcRef::Stock,
            stock_face_params(),
            Some(4500.0),
            false,
        )
        .expect("face with rpm"),
    );

    // Without setup probe, manual_load + spindle_rpm writes v102 and round-trips.
    let v102_text = project::save_text(&world).expect("save v102");
    let v102_json: serde_json::Value = serde_json::from_str(&v102_text).expect("json");
    assert_eq!(v102_json["version"].as_u64(), Some(u64::from(project::MANUAL_LOAD_PROJECT_VERSION)));
    let reopened_102 = new_world();
    project::open(&reopened_102, &v102_text).expect("open v102");

    // Enabling setup probe steps to v110 while keeping manual_load and spindle_rpm intact.
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable"));
    let v110_text = project::save_text(&world).expect("save v110");
    let v110_json: serde_json::Value = serde_json::from_str(&v110_text).expect("json");
    assert_eq!(v110_json["version"].as_u64(), Some(u64::from(project::SETUP_PROBE_PROJECT_VERSION)));

    let reopened_110 = new_world();
    project::open(&reopened_110, &v110_text).expect("open v110");
    let tool_e = model::find_by_name(&reopened_110, "EM-0400-2FL").expect("tool");
    assert!(model::tool_of(&reopened_110, &tool_e).expect("tool").manual_load);
    let face_e = model::find_by_name(&reopened_110, "Face1").expect("face");
    assert_eq!(model::operation_of(&reopened_110, &face_e).expect("op").spindle_rpm, Some(4500.0));
    assert!(SetSetupProbeWorkOffset::is_enabled(&reopened_110, Some("Setup1")));
}
