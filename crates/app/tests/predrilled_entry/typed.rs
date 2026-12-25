//! #1449 (typed entry point): a 2-D Pocket takes one typed pre-drilled
//! entry point (X, Y, diameter, bottom Z) that no drilling operation of
//! the program made. The point is refused by name at the door unless the
//! explicit choice "the hole exists" is set. With the choice the pocket
//! plunges down the point; a hole too narrow, too shallow or outside the
//! region refuses the generation with the numbers and stores no path.
//! The verification is not changed: the stock simulation shows no hole,
//! so each plunge down the typed point is judged as a feed plunge of a
//! centre-cutting tool into solid, never as a move through air.
//!
//! Gate map (#1449): covers app::operation (predrilled_typed, the Pocket
//! arm of generate, the stamp's 0xDB bytes, sane's door), app::project
//! (approach DTO), app::mcp (edit), camcraft_motion::approach (typed_hole).
//! Provenance: our own fixtures; no vendor material consulted.

use super::*;

use camcraft_app::operation::OpStatus;
use camcraft_app::links::TypedHole;

/// A Ø6 hole at the pocket's centre, open to the pocket's floor.
fn hole() -> TypedHole {
    TypedHole { x: 0.0, y: 0.0, diameter: 6.0, bottom_z: FLOOR, exists: true }
}

fn typed(h: TypedHole) -> OpParams {
    let mut p = pocket(true);
    if let Some(l) = p.links_mut() {
        l.approach.typed_hole = Some(h);
    }
    p
}

fn read(w: &World) -> Option<TypedHole> {
    let e = model::find_by_name(w, "P1").expect("op");
    model::operation_of(w, &e).and_then(|o| o.params.links().and_then(|l| l.approach.typed_hole))
}

/// The refusal of the generation of a pocket with the typed hole `h`.
fn refused(h: TypedHole) -> String {
    let (world, mut h_) = world();
    create(&world, &mut h_, "P1", "EM-0400-2FL", typed(h));
    let why = GenerateOperation::new(&world, "P1").err().map(|e| e.to_string()).unwrap_or_default();
    let e = model::find_by_name(&world, "P1").expect("op");
    assert!(model::toolpath_of(&world, &e).is_none(), "a refused pocket stores no path");
    why
}

#[test]
fn a_typed_point_without_the_choice_is_refused_at_the_door() {
    let (world, mut h) = world();
    let unset = TypedHole { exists: false, ..hole() };
    let why = CreateOperation::new(&world, "P1", "EM-0400-2FL", SrcRef::Entity("block".into()), typed(unset))
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(why.contains("the typed entry point at (0.000, 0.000) has no drilling operation behind it"), "{why}");
    assert!(why.contains("\"the hole exists\" (hole_exists)"), "{why}");
    // The same door on an edit; the operation keeps what it had.
    create(&world, &mut h, "P1", "EM-0400-2FL", pocket(true));
    let why = EditOperationParams::new(&world, "P1", typed(unset)).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("has no drilling operation behind it"), "{why}");
    assert_eq!(read(&world), None);
    // A point without pre-drilled entry, or on another kind, is never a
    // silently dropped choice.
    let mut alone = pocket(false);
    if let Some(l) = alone.links_mut() {
        l.approach.typed_hole = Some(hole());
    }
    let why = EditOperationParams::new(&world, "P1", alone).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains(camcraft_app::operation::TYPED_HOLE_NEEDS_ENTRY), "{why}");
    let mut off = camcraft_app::operation::seed_params(kind_of("Contour"));
    if let Some(l) = off.links_mut() {
        l.approach.typed_hole = Some(hole());
    }
    let why = CreateOperation::new(&world, "C1", "EM-0400-2FL", SrcRef::Entity("block".into()), off)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(why.contains(camcraft_app::operation::TYPED_HOLE_POCKET_ONLY), "{why}");
    // A number that is not usable is refused before the choice is read.
    let why = EditOperationParams::new(&world, "P1", typed(TypedHole { diameter: 0.0, ..hole() }))
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(why.contains("must have a diameter above 0 mm"), "{why}");
}

#[test]
fn with_the_choice_the_pocket_plunges_down_the_typed_hole_at_the_plunge_feed() {
    let (world, mut h) = world();
    create(&world, &mut h, "P1", "EM-0400-2FL", typed(hole()));
    h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));
    let e = model::find_by_name(&world, "P1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("a path");
    let t = &tp.path;
    assert_eq!(centre_plunges(t), vec![16.0, FLOOR], "{:?}", t.notes);
    assert!([16.0, FLOOR].iter().all(|&z| first_entry_is_plunge(t, z)));
    assert_eq!(helix_moves(t), 0, "no helix where the typed hole serves: {:?}", t.notes);
    assert!(noted(t, "down the pre-drilled hole at (0.000, 0.000)"), "{:?}", t.notes);
    assert!(noted(t, "the typed entry point at (0.000, 0.000) - 6.000 mm across, open to Z 12.000"), "{:?}", t.notes);
    assert!(noted(t, "rides the user's choice \"the hole exists\"; no drilling operation ahead proves it"), "{:?}", t.notes);
    assert!(!noted(t, "the asked entry stands"), "{:?}", t.notes);
    // The checks stay on and are not changed. No drill made this hole, so
    // nothing acquits the plunge by the stock ahead: the verification
    // reads it as each other feed plunge of a centre-cutting tool, one
    // stepdown into what it holds as solid. That is legal, so it is silent.
    assert!(tp.warnings.is_empty(), "{:?}", tp.warnings);
    let nc = std::env::temp_dir().join(format!("camcraft-predrilled-typed-{}.nc", std::process::id()));
    let text = posting::post_script(&world, &nc, FANUC).map(|p| p.program).unwrap_or_else(|e| panic!("posts: {e}"));
    let _ = std::fs::remove_file(&nc);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let at = lines.iter().position(|l| *l == "G01 X0. Y0. Z12. F200.").unwrap_or_else(|| panic!("no plunge to Z12 at X0 Y0\n{text}"));
    assert!(at > 0 && lines[at - 1].starts_with("G00 X0. Y0. Z"), "the rapid over the hole, then the feed plunge: {:?}", &lines[at.saturating_sub(2)..=at]);
}

#[test]
fn a_tool_that_cannot_cut_at_its_centre_keeps_the_asked_helix_over_a_typed_hole() {
    // The same Ø4 end mill, but not centre-cutting: a wrong "the hole
    // exists" would feed it into solid, so only a hole a drill ahead
    // proves carries it down (#1449) - the typed hole is not plunged.
    let (world, mut h) = world();
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    tool.center_cutting = false;
    h.execute(&world, AddTool::new(&world, "EM-0400-NC", tool.clone()).expect("tool"));
    create(&world, &mut h, "P1", "EM-0400-NC", typed(hole()));
    h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));
    let e = model::find_by_name(&world, "P1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("a path");
    let t = &tp.path;
    assert!(centre_plunges(t).is_empty(), "no plunge down the typed point: {:?}", t.notes);
    assert!(![16.0, FLOOR].iter().any(|&z| first_entry_is_plunge(t, z)), "{:?}", t.notes);
    assert!(helix_moves(t) > 0, "the asked helix stands: {:?}", t.notes);
    assert!(noted(t, "the typed entry point at (0.000, 0.000) is not used"), "{:?}", t.notes);
    assert!(noted(t, camcraft_app::operation::TYPED_HOLE_NOT_CENTER_CUTTING), "{:?}", t.notes);
    assert!(noted(t, "the asked entry stands"), "{:?}", t.notes);
    assert!(!noted(t, "down the pre-drilled hole"), "{:?}", t.notes);
    assert!(!noted(t, "rides the user's choice"), "{:?}", t.notes);
    assert!(tp.warnings.iter().all(|w| !w.blocks_post()), "{:?}", tp.warnings);
    // Under "pre-drilled only" the typed point never stands in for a drill:
    // with no drill ahead the pocket is refused, never plunged.
    let (world, mut h) = super::world();
    h.execute(&world, AddTool::new(&world, "EM-0400-NC", tool).expect("tool"));
    let mut p = typed(hole());
    if let Some(l) = p.links_mut() {
        l.approach.predrilled_only = true;
    }
    create(&world, &mut h, "P1", "EM-0400-NC", p);
    let why = GenerateOperation::new(&world, "P1").err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains(camcraft_motion::approach::PREDRILLED_ONLY_REFUSAL), "{why}");
    let e = model::find_by_name(&world, "P1").expect("op");
    assert!(model::toolpath_of(&world, &e).is_none(), "a refused pocket stores no path");
}

#[test]
fn a_typed_point_under_do_not_touch_is_refused_by_name() {
    use camcraft_app::commands::SetOperationDoNotTouch;
    use camcraft_app::operation::{DoNotTouch, FeatureSel, GeoSel};
    // A guard block on the pocket floor, over the typed point at the
    // centre. Its keep-out (the Ø4 tool, 0.5 mm clearance) covers the
    // plunge column there; it leaves the point at X 7 clear.
    let protect = |world: &World, h: &mut History| {
        let guard = cube(Point3::new(-1.5, -1.5, FLOOR), Point3::new(1.5, 1.5, FLOOR + 3.0));
        h.execute(world, ImportModel::from_mesh("guard", guard));
        let entity = model::find_by_name(world, "guard").expect("guard model");
        let picks = model::features_of(world, &entity)
            .expect("guard faces")
            .faces
            .iter()
            .map(|f| GeoSel { entity: "guard".into(), feature: FeatureSel::Face(f.id) })
            .collect();
        let dnt = DoNotTouch { clearance: 0.5, picks };
        h.execute(world, SetOperationDoNotTouch::new(world, "P1", dnt).expect("protect the guard"));
    };
    let (world, mut h) = world();
    create(&world, &mut h, "P1", "EM-0400-2FL", typed(hole()));
    protect(&world, &mut h);
    let why = GenerateOperation::new(&world, "P1").err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("the typed entry point at (0.000, 0.000) lies inside the keep-out of 'Do not touch' guard"), "{why}");
    let e = model::find_by_name(&world, "P1").expect("op");
    assert!(model::toolpath_of(&world, &e).is_none(), "a refused pocket stores no path");
    // The check is the keep-out, not the whole pocket: a point clear of it
    // is taken.
    let (clear, mut h) = super::world();
    create(&clear, &mut h, "P1", "EM-0400-2FL", typed(TypedHole { x: 7.0, ..hole() }));
    protect(&clear, &mut h);
    let ok = GenerateOperation::new(&clear, "P1");
    assert!(ok.is_ok(), "{:?}", ok.err().map(|e| e.to_string()));
}

#[test]
fn a_typed_hole_too_narrow_too_shallow_or_outside_is_refused_with_the_numbers() {
    // Ø4.1 into a Ø4 end mill: 4.2 needed.
    let why = refused(TypedHole { diameter: 4.1, ..hole() });
    assert!(
        why.contains("the typed entry point at (0.000, 0.000) is 4.100 mm across - under the 4.200 mm the 4.000 mm tool needs with 0.100 mm clearance a side"),
        "{why}"
    );
    // Open to Z 14 only: the deepest cut is the floor at Z 12.
    let why = refused(TypedHole { bottom_z: 14.0, ..hole() });
    assert!(why.contains("is open only to Z 14.000 - above the deepest cut at Z 12.000"), "{why}");
    // The pocket is the 20 x 20 square about the origin.
    let why = refused(TypedHole { x: 15.0, ..hole() });
    assert!(why.contains("the typed entry point at (15.000, 0.000) lies outside the region this pocket cuts"), "{why}");
}

#[test]
fn the_typed_point_is_a_world_point_that_the_wcs_origin_shifts_in_the_program() {
    // The WCS origin at world (5, 0, 20): the typed point X0 Y0, open to
    // world Z 12, posts as X-5. Y0. Z-8. The numbers are world numbers,
    // as the field docs say; they are not read as WCS values.
    let (world, mut h) = world();
    let origin = camcraft_app::schema::Location { pos: Point3::new(5.0, 0.0, 20.0), rot: camcraft_app::geometry::IDENTITY_Q };
    h.execute(&world, camcraft_app::commands::SetWcsOrigin::new(&world, origin).expect("a plain origin"));
    create(&world, &mut h, "P1", "EM-0400-2FL", typed(hole()));
    let t = generate(&world, &mut h, "P1");
    assert!(noted(&t, "down the pre-drilled hole at (0.000, 0.000)"), "{:?}", t.notes);
    let nc = std::env::temp_dir().join(format!("camcraft-predrilled-typed-wcs-{}.nc", std::process::id()));
    let text = posting::post_script(&world, &nc, FANUC).map(|p| p.program).unwrap_or_else(|e| panic!("posts: {e}"));
    let _ = std::fs::remove_file(&nc);
    assert!(text.lines().map(str::trim).any(|l| l == "G01 X-5. Y0. Z-8. F200."), "the plunge at the world point, in WCS numbers\n{text}");
}

#[test]
fn a_posed_pocket_refuses_the_typed_point_by_name() {
    let (world, mut h) = world();
    let mut p = typed(hole());
    if let OpParams::Pocket { tilt, .. } = &mut p {
        *tilt = Some(camcraft_app::operation::Tilt { basis_version: 1, a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    create(&world, &mut h, "P1", "EM-0400-2FL", p);
    let why = GenerateOperation::new(&world, "P1").err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains(camcraft_app::operation::TYPED_HOLE_POSED), "{why}");
    let e = model::find_by_name(&world, "P1").expect("op");
    assert!(model::toolpath_of(&world, &e).is_none(), "a refused pocket stores no path");
}

#[test]
fn the_typed_point_is_an_undoable_edit_that_the_file_and_the_stamp_keep() {
    let (world, mut h) = world();
    create(&world, &mut h, "P1", "EM-0400-2FL", pocket(true));
    h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));
    h.execute(&world, EditOperationParams::new(&world, "P1", typed(hole())).expect("edit"));
    assert_eq!(read(&world), Some(hole()));
    // The stamp reads the point: the cached path is stale at once.
    let e = model::find_by_name(&world, "P1").expect("op");
    assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Stale);
    // The file keeps the point and the choice.
    let p = model::operation_of(&world, &e).expect("op").params;
    let json = camcraft_app::project::params_to_json(&p);
    assert_eq!(
        json.pointer("/pocket/links/approach/predrilled_point"),
        Some(&json!({ "x": 0.0, "y": 0.0, "diameter": 6.0, "bottom_z": FLOOR, "hole_exists": true })),
        "{json}"
    );
    let back = camcraft_app::project::params_from_json(&json).expect("round trip");
    assert_eq!(back.links().and_then(|l| l.approach.typed_hole), Some(hole()));
    h.undo(&world);
    assert_eq!(read(&world), None);
    h.redo(&world);
    assert_eq!(read(&world), Some(hole()));
}

#[test]
fn mcp_sets_refuses_and_undoes_the_typed_point() {
    let mut s = Server::new();
    let mut id = 0;
    let mut call = |name: &str, args: Value| -> (bool, Value) {
        id += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = s.handle(&msg).expect("a reply");
        let r = &reply["result"];
        let err = r["isError"] == json!(true);
        (err, if err { r["content"][0]["text"].clone() } else { r["structuredContent"].clone() })
    };
    let model = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/Milling-test.step");
    for (name, args) in [
        ("import_model", json!({ "path": model.to_string_lossy(), "name": "part" })),
        ("set_stock", json!({ "from_model": "part" })),
        ("add_tool", json!({ "catalog": "EM-0400-2FL" })),
        ("add_operation", json!({ "kind": "pocket", "tool": "EM-0400-2FL", "source": "part", "name": "P" })),
    ] {
        let (err, body) = call(name, args);
        assert!(!err, "{name}: {body}");
    }
    let edit = |point: Value| json!({ "name": "P", "params": { "links": { "approach": { "predrilled": true, "predrilled_point": point } } } });
    // Without the choice - absent or false - the point is refused by name.
    for point in [
        json!({ "x": 1.0, "y": 2.0, "diameter": 6.0, "bottom_z": -3.0 }),
        json!({ "x": 1.0, "y": 2.0, "diameter": 6.0, "bottom_z": -3.0, "hole_exists": false }),
    ] {
        let (err, body) = call("edit_operation", edit(point));
        assert!(err && body.to_string().contains("(1.000, 2.000) has no drilling operation behind it"), "{body}");
    }
    // A misspelt field of the point is never silently dropped.
    let (err, body) = call("edit_operation", edit(json!({ "x": 1.0, "y": 2.0, "diameter": 6.0, "bottom_z": -3.0, "exists": true })));
    assert!(err, "{body}");
    let (_, job) = call("get_job", json!({}));
    assert!(!job.to_string().contains("predrilled"), "each refused edit stored nothing: {job}");
    // With the choice the point is stored and read back; undo removes it.
    let point = json!({ "x": 1.0, "y": 2.0, "diameter": 6.0, "bottom_z": -3.0, "hole_exists": true });
    let (err, body) = call("edit_operation", edit(point.clone()));
    assert!(!err, "{body}");
    assert_eq!(body["params"].pointer("/pocket/links/approach/predrilled_point"), Some(&point), "{body}");
    let (err, body) = call("undo", json!({}));
    assert!(!err, "{body}");
    let (_, job) = call("get_job", json!({}));
    assert!(!job.to_string().contains("predrilled"), "undone: {job}");
}

/// A pocket with the typed hole `h` under a WCS placed at `(ox, oy, TOP)`
/// and turned `deg` degrees about Z.
fn yawed(ox: f64, oy: f64, deg: f64, h: TypedHole) -> (World, History) {
    let (world, mut hist) = world();
    let rot = camcraft_app::geometry::quat_from_euler(0.0, 0.0, deg.to_radians());
    let at = Location { pos: Point3::new(ox, oy, TOP), rot };
    hist.execute(&world, camcraft_app::commands::SetWcsOrigin::new(&world, at).expect("yaw the WCS"));
    create(&world, &mut hist, "P1", "EM-0400-2FL", typed(h));
    (world, hist)
}

/// #5781: the typed point is a world point. Under a pure WCS yaw the
/// pocket is planned in the turned frame, but the plunge column stays
/// where the user typed it, for each origin and angle, and posts there.
#[test]
fn a_typed_point_keeps_its_world_place_under_a_wcs_yaw() {
    for (ox, oy, deg) in [(0.0, 0.0, 90.0), (5.0, -3.0, 90.0), (2.0, 1.0, -30.0)] {
        let (world, mut h) = yawed(ox, oy, deg, TypedHole { x: 4.0, y: 0.0, ..hole() });
        let t = generate(&world, &mut h, "P1");
        let at_floor: Vec<(f64, f64)> = t
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Plunge && (m.to.z - FLOOR).abs() < 1e-6)
            .map(|m| (m.to.x, m.to.y))
            .collect();
        let world_x4_y0 = |&(x, y): &(f64, f64)| (x - 4.0).abs() < 1e-6 && y.abs() < 1e-6;
        // The first descent to the floor is the entry: down the hole.
        assert!(at_floor.first().is_some_and(world_x4_y0), "origin ({ox}, {oy}) yaw {deg}: the hole is world X4 Y0: {at_floor:?}");
        assert!(noted(&t, "the typed entry point at (4.000, 0.000)"), "the note keeps the typed numbers: {:?}", t.notes);
        // The descent note names the same world place, never the turned one.
        assert!(noted(&t, "down the pre-drilled hole at (4.000, 0.000)"), "{:?}", t.notes);
        assert_eq!(t.notes.iter().filter(|n| n.contains("down the pre-drilled hole at (")).count(), 1, "{:?}", t.notes);
        if (ox, oy, deg) == (0.0, 0.0, 90.0) {
            let nc = std::env::temp_dir().join(format!("camcraft-typed-yaw-{}.nc", std::process::id()));
            let text = posting::post_script(&world, &nc, FANUC).map(|p| p.program).unwrap_or_else(|e| panic!("posts: {e}"));
            let _ = std::fs::remove_file(&nc);
            let lines: Vec<&str> = text.lines().map(str::trim).collect();
            assert!(lines.contains(&"G01 X4. Y0. Z-8. F200."), "the feed plunge down the hole posts at X4 Y0\n{text}");
            assert!(!lines.contains(&"G01 X0. Y4. Z-8. F200."), "never at the turned place\n{text}");
        }
    }
}

/// #5781: a refusal under a WCS yaw names the point the user typed, not
/// its place in the turned planning frame.
#[test]
fn under_a_wcs_yaw_a_typed_point_outside_the_pocket_is_refused_with_its_own_numbers() {
    let (world, _h) = yawed(5.0, -3.0, 90.0, TypedHole { x: 15.0, y: 0.0, ..hole() });
    let why = GenerateOperation::new(&world, "P1").err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("the typed entry point at (15.000, 0.000) lies outside the region this pocket cuts"), "{why}");
    let e = model::find_by_name(&world, "P1").expect("op");
    assert!(model::toolpath_of(&world, &e).is_none(), "a refused pocket stores no path");
}

/// #5781: a project saved before the fix reads Stale and regenerates.
#[path = "typed_reopen.rs"]
mod reopen;
#[path = "not_centre_cutting.rs"]
mod not_centre_cutting;
