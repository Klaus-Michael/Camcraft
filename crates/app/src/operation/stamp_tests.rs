//! The generator-output rule at the salt (#3704): a change of generator
//! output that fixes a defect bumps `GENERATOR_OUTPUT_VERSION`, and every
//! cache a project saved before the bump reads Stale instead of posting the
//! old move. The tabbed-contour case is the one PR #3684 changed: its
//! first tab window used to dive 18 mm into uncut sheet.
//!
//! Provenance: our own staleness design (see `stamp`).

use super::*;

use crate::commands::{AddTool, GenerateOperation, History, SetStock};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::tools::{Tool, catalog};

fn catalog_tool(name: &str) -> Tool {
    catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t)
        .expect("catalog entry")
}

fn repo(rel: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

/// The stamp at the version before the written one: what a document saved
/// before a bump carries.
fn stamp_before(
    world: &World,
    tool_name: &str,
    src: &SrcRef,
    params: &OpParams,
    op_name: &str,
    setup: Option<&str>,
) -> GenStamp {
    stamp_at(
        world,
        tool_name,
        src,
        params,
        op_name,
        setup,
        GENERATOR_OUTPUT_VERSION.checked_sub(1).expect("the version starts at 1"),
    )
    .expect("the old version digests")
}

/// The catalog tabbed contour of #3453, loaded and generated: the case
/// whose first window PR #3684 moved.
fn generated_tabbed_case() -> (World, String, flecs_ecs::prelude::Entity) {
    let world = crate::world::new_world();
    let proj = repo("examples/catalog/2d/contour-tabs/contour-tabs.camproj");
    let notes =
        crate::project::load_noted(&world, &proj).unwrap_or_else(|e| panic!("load {}: {e}", proj.display()));
    assert!(notes.is_empty(), "load notes: {notes:?}");
    let ops = crate::setup::operation_order(&world);
    assert_eq!(ops.len(), 1, "the case holds one contour: {ops:?}");
    let (name, entity) = ops.into_iter().next().expect("one op");
    let mut h = History::default();
    h.execute(&world, GenerateOperation::new(&world, &name).expect("generate"));
    assert_eq!(status_of(&world, &entity), OpStatus::Ok, "the regenerated cache is current");
    (world, name, entity)
}

#[test]
fn a_bump_of_the_generator_output_version_moves_the_stamp() {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default())
            .expect("stock"),
    );
    h.execute(&world, AddTool::new(&world, "EM-0800-4FL", catalog_tool("EM-0800-4FL")).expect("tool"));
    let params = crate::operation::seed_params(crate::operation::OpType::Contour.ordinal());
    let now = GENERATOR_OUTPUT_VERSION;
    let before = now.checked_sub(1).expect("the version starts at 1");
    let at = |v: u64| {
        stamp_at(&world, "EM-0800-4FL", &SrcRef::Stock, &params, "X", None, v)
            .expect("the world digests a stamp")
    };
    assert_eq!(at(now), at(now), "an unchanged version digests the same stamp");
    assert_ne!(at(now), at(before), "a bump moves every stamp made under the old number");
    assert_eq!(
        current_stamp(&world, "EM-0800-4FL", &SrcRef::Stock, &params, "X", None),
        Some(at(now)),
        "current_stamp stamps at the written version"
    );
}

#[test]
fn an_unchanged_generator_output_version_keeps_a_saved_cache_current() {
    let (world, name, _entity) = generated_tabbed_case();
    let path =
        std::env::temp_dir().join(format!("camcraft-3704-unchanged-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("load");
    let _ = std::fs::remove_file(&path);
    let e = crate::model::find_by_name(&back, &name).expect("the op loads");
    assert_eq!(
        status_of(&back, &e),
        OpStatus::Ok,
        "no churn: the cache saved at the written version is current, nothing regenerates"
    );
    let op = crate::model::operation_of(&back, &e).expect("op");
    assert_eq!(
        op.stamp,
        current_stamp(&back, &op.tool, &op.src, &op.params, &name, op.setup.as_deref()),
        "the saved stamp is the stamp the unchanged version digests"
    );
}

#[test]
fn a_tabbed_contour_saved_before_the_bump_reads_stale() {
    let (world, name, entity) = generated_tabbed_case();
    let op = crate::model::operation_of(&world, &entity).expect("op");
    let current = op.stamp.expect("generated").0;
    let old = stamp_before(&world, &op.tool, &op.src, &op.params, &name, op.setup.as_deref()).0;
    assert_ne!(current, old, "the bump separates a saved cache from a fresh one");

    let path =
        std::env::temp_dir().join(format!("camcraft-3704-pre-bump-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    let from = format!("\"stamp\": {current}");
    assert_eq!(text.matches(&from).count(), 1, "one stamp on the contour: {text}");
    std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite");

    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("load the pre-bump file");
    let _ = std::fs::remove_file(&path);
    let e = crate::model::find_by_name(&back, &name).expect("the op loads");
    assert_eq!(
        status_of(&back, &e),
        OpStatus::Stale,
        "the cache saved before the bump reads stale, not current - the old 18 mm plunge can never post"
    );
    assert_eq!(
        stale_reason(&back, &e).as_deref(),
        Some("the geometry or tool inputs changed since it was generated"),
        "the general reason: no own input moved"
    );
}

/// #2443: Auto read the R plane's air as depth and drilled the catalog
/// first-part holes with a full-retract peck (G83 Q6); it now chooses the
/// chip-break peck (G73). A Drill cache saved before the bump reads Stale,
/// the post refuses it by name, and once generated again it posts G73.
#[test]
fn a_drill_cache_saved_before_the_2443_bump_reads_stale_and_does_not_post() {
    let world = crate::world::new_world();
    let proj = repo("examples/catalog/2d/first-part/first-part.camproj");
    let notes =
        crate::project::load_noted(&world, &proj).unwrap_or_else(|e| panic!("load {}: {e}", proj.display()));
    assert!(notes.is_empty(), "load notes: {notes:?}");
    let mut h = History::default();
    for (op, _) in crate::setup::operation_order(&world) {
        h.execute(&world, GenerateOperation::new(&world, &op).expect("generate"));
    }
    let name = "Drill1";
    let e = crate::model::find_by_name(&world, name).expect("the drill op loads");
    assert_eq!(status_of(&world, &e), OpStatus::Ok, "the regenerated cache is current");
    let op = crate::model::operation_of(&world, &e).expect("op");
    let current = op.stamp.expect("cached").0;
    let old = stamp_before(&world, &op.tool, &op.src, &op.params, name, op.setup.as_deref()).0;
    assert_ne!(current, old, "the bump separates a saved cache from a fresh one");

    let path = std::env::temp_dir().join(format!("camcraft-2443-pre-bump-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    let from = format!("\"stamp\": {current}");
    assert_eq!(text.matches(&from).count(), 1, "one stamp on the drill op");
    std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite");

    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("load the pre-bump file");
    let _ = std::fs::remove_file(&path);
    let e = crate::model::find_by_name(&back, name).expect("the drill op loads");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "the cache saved before the bump reads stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache never posts");
    assert!(err.contains("Drill1: inputs moved since generation"), "{err}");

    let mut h = History::default();
    h.execute(&back, GenerateOperation::new(&back, name).expect("generate"));
    assert_eq!(status_of(&back, &e), OpStatus::Ok);
    let posted = crate::posting::post_setup_unwritten(&back).expect("it posts once generated again");
    assert!(posted.program.contains("G73"), "the chip-break peck posts");
    assert!(!posted.program.contains("G83"), "no full-retract peck from the old Auto law");
}

/// The stamp of `params` as a document saved before the #5766 salt wrote it.
fn stamp_before_5766(world: &World, tool: &str, params: &OpParams) -> GenStamp {
    SKIP_R_PLANE_SALT.with(|c| c.set(true));
    let old = current_stamp(world, tool, &SrcRef::Stock, params, "Op", None);
    SKIP_R_PLANE_SALT.with(|c| c.set(false));
    old.expect("digest")
}

/// #5766: only an upright drill's stamp carries the R-plane salt; a cross
/// drill and a Face keep theirs.
#[test]
fn the_5766_salt_moves_an_upright_drill_stamp_only() {
    use crate::commands::AddTool;
    use crate::drilling::{CrossHole, CycleChoice};
    use crate::geometry::Point3;
    use crate::operation::Height;
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 35.0 }, Default::default()).expect("stock"));
    for name in ["EM-0600-4FL", "DR-0600"] {
        h.execute(&world, AddTool::new(&world, name, catalog_tool(name)).expect("tool"));
    }
    let drill = |cross: Vec<CrossHole>| OpParams::Drill {
        clearance_z: Height::fixed(60.0), retract_z: None, top_z: Height::fixed(30.0), bottom_z: None,
        cycle: CycleChoice::Drill, peck: 0.0, dwell: 0.0, feed: 300.0, plunge_feed: 90.0,
        holes: vec![], cross, break_through: None, break_through_from: Default::default(), picks: Default::default(), deep_peck: None,
    };
    let cross = vec![CrossHole { origin: Point3::new(10.0, 0.0, 0.0), dir: Point3::new(-1.0, 0.0, 0.0), radius: 2.0, entry_d: 0.0, floor_d: -6.0, through: false }];
    let face = OpParams::Face {
        holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 4.0,
        floor_stock: 0.0, clearance_z: Height::fixed(60.0), cut_z: Height::fixed(32.0), top_z: None, stepdown: None,
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    let now = |tool: &str, p: &OpParams| current_stamp(&world, tool, &SrcRef::Stock, p, "Op", None).expect("digest");
    let upright = drill(vec![]);
    assert_ne!(now("DR-0600", &upright), stamp_before_5766(&world, "DR-0600", &upright), "an upright drill cache saved before reads Stale");
    let x = drill(cross);
    assert_eq!(now("DR-0600", &x), stamp_before_5766(&world, "DR-0600", &x), "a cross drill keeps its stamp");
    assert_eq!(now("EM-0600-4FL", &face), stamp_before_5766(&world, "EM-0600-4FL", &face), "a Face keeps its stamp");
}

/// #5766: a Drill cache saved before the salt reads Stale and does not post.
#[test]
fn a_drill_cache_saved_before_the_5766_salt_reads_stale_and_does_not_post() {
    let world = crate::world::new_world();
    let proj = repo("examples/catalog/2d/first-part/first-part.camproj");
    crate::project::load_noted(&world, &proj).unwrap_or_else(|e| panic!("load {}: {e}", proj.display()));
    let mut h = History::default();
    for (op, _) in crate::setup::operation_order(&world) {
        h.execute(&world, GenerateOperation::new(&world, &op).expect("generate"));
    }
    let e = crate::model::find_by_name(&world, "Drill1").expect("the drill op loads");
    let op = crate::model::operation_of(&world, &e).expect("op");
    let current = op.stamp.expect("cached").0;
    SKIP_R_PLANE_SALT.with(|c| c.set(true));
    let old = current_stamp(&world, &op.tool, &op.src, &op.params, "Drill1", op.setup.as_deref()).expect("digest").0;
    SKIP_R_PLANE_SALT.with(|c| c.set(false));
    assert_ne!(current, old, "the salt separates a saved cache from a fresh one");

    let path = std::env::temp_dir().join(format!("camcraft-5766-pre-salt-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    let from = format!("\"stamp\": {current}");
    assert_eq!(text.matches(&from).count(), 1, "one stamp on the drill op");
    std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite");
    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("load the pre-salt file");
    let _ = std::fs::remove_file(&path);
    let e = crate::model::find_by_name(&back, "Drill1").expect("the drill op loads");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "the cache saved before the salt reads stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache never posts");
    assert!(err.contains("Drill1: inputs moved since generation"), "{err}");
}

/// The published synthetic caches were written with generator version 2.
/// Fix that version explicitly to isolate the sketch law from a later
/// global output-version bump; never rewrite the recorded fixtures.
#[test]
fn closed_chamfer_fixture_stamps_separate_sketch_law_at_version_two() {
    for (file, sketch) in [
        ("model_chamfer_c274.camproj", false),
        ("sketch_chamfer_c274_whole.camproj", true),
        ("sketch_chamfer_c274_picked.camproj", true),
    ] {
        let world = crate::world::new_world();
        crate::project::load(&world, &repo(&format!("crates/app/tests/fixtures/{file}")))
            .expect("load unchanged published fixture");
        let entity = crate::model::find_by_name(&world, "Break").expect("saved operation");
        let op = crate::model::operation_of(&world, &entity).expect("operation");
        let saved = op.stamp.expect("fixture retains its published stamp");
        let at_two = stamp_at(&world, &op.tool, &op.src, &op.params, "Break", op.setup.as_deref(), 2)
            .expect("fixture inputs digest at their saved generator version");
        if sketch {
            assert_ne!(at_two, saved, "{file}: the sketch law itself moves the saved stamp");
        } else {
            assert_eq!(at_two, saved, "{file}: the model law keeps its saved-version stamp");
        }
    }
}

/// #5640: a pocket whose include lies inside the area it machines now
/// refuses (`INCLUDE_ADDS_NOTHING`); the old law cut the whole area. A
/// cache the old law left - the include on the op, the path over the whole
/// area, the stamp of the version before the bump - reads Stale after a
/// save and load, never posts, and generated again it refuses by name.
/// Version 3 is the cache before #5781, version 4 the cache of #5781 alone
/// (main's bump, the same number #5640 first took): both read Stale.
#[test]
fn a_redundant_include_cache_saved_before_the_5640_bump_reads_stale_and_does_not_post() {
    redundant_include_cache_saved_at_version_reads_stale(3);
}

#[test]
fn a_redundant_include_cache_saved_at_version_4_reads_stale_and_does_not_post() {
    redundant_include_cache_saved_at_version_reads_stale(4);
}

fn redundant_include_cache_saved_at_version_reads_stale(saved_version: u64) {
    use crate::commands::{CreateOperation, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::operation::{AreaControls, BoundaryMode, BoundaryShape, ExtraBoundary, FeatureSel, GeoSel, Height};
    const TOOL: &str = "EM-1000-4FL";
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(60.0, 40.0, 10.0))));
    h.execute(&world, ImportModel::from_mesh("mark", cube(Point3::new(10.0, 10.0, -31.0), Point3::new(30.0, 30.0, -30.0))));
    h.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    let mut params = crate::operation::seed_params(crate::operation::OpType::Pocket.ordinal());
    if let OpParams::Pocket { top_z, bottom_z, clearance_z, retract_z, stepdown, .. } = &mut params {
        *top_z = Height::fixed(10.0);
        *bottom_z = Height::fixed(5.0);
        *clearance_z = Height::fixed(40.0);
        *retract_z = None;
        *stepdown = 5.0;
    }
    h.execute(&world, CreateOperation::new(&world, "P", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "P").expect("generate"));
    let e = crate::model::find_by_name(&world, "P").expect("the op");
    assert_eq!(status_of(&world, &e), OpStatus::Ok, "the whole-area path is current");

    let mark = crate::model::find_by_name(&world, "mark").expect("mark");
    let features = crate::model::features_of(&world, &mark).expect("features");
    let face = features.faces.iter().find(|f| f.normal[2].abs() > 0.99).map(|f| f.id).expect("a flat face");
    let mut op = crate::model::operation_of(&world, &e).expect("op");
    op.area = AreaControls {
        extra: vec![ExtraBoundary {
            mode: BoundaryMode::Include,
            shape: BoundaryShape::Picks(vec![GeoSel { entity: "mark".into(), feature: FeatureSel::Face(face) }]),
        }],
        ..Default::default()
    };
    // The cache the old law left carries the stamp of an older version; the
    // #5640 bump (5, above #5781's 4) must stand above it.
    const { assert!(GENERATOR_OUTPUT_VERSION >= 5, "#5640 bumped the generator-output version to 5") };
    op.stamp = op_stamp_at(&world, &op, "P", saved_version);
    assert!(op.stamp.is_some(), "the old version digests");
    assert_ne!(op.stamp, op_stamp(&world, &op, "P"), "the bump separates the old cache from a fresh one");
    e.entity_view(&world).set(op);

    // #6050: one file per saved version. The version 3 and version 4 tests
    // run in parallel in one process; with one shared name, one test removed
    // or overwrote the file between the save and the load of the other.
    let path = std::env::temp_dir()
        .join(format!("camcraft-5640-pre-bump-v{saved_version}-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("load the pre-bump file");
    let _ = std::fs::remove_file(&path);
    let e = crate::model::find_by_name(&back, "P").expect("the op loads");
    assert!(crate::model::toolpath_nonempty(&back, &e), "the old whole-area path came back with the file");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "the cache saved before the bump reads stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache never posts");
    assert!(err.contains("P: inputs moved since generation"), "{err}");
    let op = crate::model::operation_of(&back, &e).expect("op");
    let err = crate::operation::generate(&back, &op, "P").map(|_| ()).expect_err("generated again it refuses");
    assert!(err.to_string().contains(crate::operation::INCLUDE_ADDS_NOTHING), "{err}");
}

/// #5678 (PR #5997 quick pass): a 3D Pocket on picked faces whose one
/// Boundary edit is a positive offset now grows the picked footprint. A
/// path cached before that read the footprint ungrown, so its stamp must
/// not match a fresh one (it reads Stale). Every other operation keeps the
/// stamp it had: no other saved project churns.
#[test]
fn a_picked_3d_pocket_under_a_positive_offset_alone_takes_the_5678_salt() {
    use crate::commands::{CreateOperation, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::operation::{AreaControls, FeatureSel, GeoSel};
    const TOOL: &str = "EM-1000-4FL";
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(60.0, 40.0, 10.0))));
    h.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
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
        let (old, now) = (op_stamp_before_5678(&world, &op, "P"), op_stamp(&world, &op, "P"));
        assert!(old.is_some() && now.is_some(), "both laws digest");
        (old, now)
    };
    let grow = AreaControls { offset: 3.0, ..Default::default() };
    let (old, now) = stamps(&picks, &base.params, grow.clone());
    assert_ne!(old, now, "the cache of the ungrown picks reads stale");
    for (what, src, params, area) in [
        ("no offset", &picks, &base.params, AreaControls::default()),
        ("a negative offset", &picks, &base.params, AreaControls { offset: -3.0, ..Default::default() }),
        ("an offset with an extension", &picks, &base.params, AreaControls { offset: 3.0, extension: 1.0, ..Default::default() }),
        ("the whole entity", &SrcRef::Entity("part".into()), &base.params, grow.clone()),
        ("a 2D Pocket", &picks, &pocket2d, grow.clone()),
    ] {
        let (old, now) = stamps(src, params, area);
        assert_eq!(old, now, "{what}: the stamp is the one it had");
    }
}
