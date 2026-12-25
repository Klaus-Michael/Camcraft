//! #6374 (S4): the thread note on operations, scenes and model updates (split of detect_threads.rs by size).
//! Provenance: our own pins over the repo's own plate fixture.

use super::*;

/// `v` with every `modeled_thread_notes` key removed, at any depth.
fn without_notes(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(m.iter().filter(|(k, _)| k.as_str() != "modeled_thread_notes").map(|(k, x)| (k.clone(), without_notes(x))).collect()),
        Value::Array(a) => Value::Array(a.iter().map(without_notes).collect()),
        other => other.clone(),
    }
}

/// A Drill and a Thread operation on the group of the plate that holds the
/// threaded holes, a 1 mm block fixture in the drill's way, then generate
/// and verify. Everything that the calls answered.
fn run_scene(world: &World, h: &mut History, group: u64) -> Value {
    fn ok(world: &World, h: &mut History, name: &str, args: Value) -> Value {
        let (failed, body) = call(world, h, name, args);
        assert!(!failed, "{name}: {body}");
        body
    }
    ok(world, h, "set_stock", json!({ "from_model": "part" }));
    ok(world, h, "add_tool", json!({ "catalog": "DR-0680" }));
    ok(world, h, "add_tool", json!({ "catalog": "TM-0600-P125" }));
    ok(world, h, "detect_holes", json!({ "model": "part", "create": [group], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    ok(world, h, "detect_holes", json!({ "model": "part", "create": [group], "operations": [{ "kind": "Thread", "tool": "TM-0600-P125", "name": "Mill" }] }));
    h.execute(world, ImportModel::from_mesh("block", cube(Point3::ZERO, Point3::new(1.0, 1.0, 1.0))));
    ok(world, h, "add_fixture", json!({ "model": "block" }));
    ok(world, h, "move_fixture", json!({ "name": "block", "position": [5.8, 130.7, -2.5] }));
    let generated = ok(world, h, "generate", json!({}));
    let verified = ok(world, h, "verify", json!({}));
    let job = ok(world, h, "get_job", json!({}));
    json!({ "generated": generated, "verified": verified, "job": job })
}

fn strings_of(v: &Value, key: &str) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|f| f[key].as_str().map(str::to_owned)).collect()
}

#[test]
fn the_thread_note_changes_nothing_but_itself() {
    let (world_a, mut ha) = plate_with_ready_threads();
    let (_, d) = call(&world_a, &mut ha, "detect_holes", json!({ "model": "part" }));
    let group = d["groups"].as_array().into_iter().flatten().position(|g| g["holes"].as_array().is_some_and(|hs| hs.iter().any(|x| x.get("modeled_thread").is_some()))).expect("a group with a thread");
    let with = run_scene(&world_a, &mut ha, u64::try_from(group).expect("index"));
    // The same geometry with the thread record cleared.
    let (world_b, mut hb) = plate_without_record();
    let without = run_scene(&world_b, &mut hb, u64::try_from(group).expect("index"));
    let notes_in = |v: &Value| v.to_string().matches("modeled_thread_notes").count();
    assert!(notes_in(&with) >= 4, "generate and verify rows of both operations carry the note: {}", notes_in(&with));
    assert_eq!(without_notes(&with), without_notes(&without), "no field but the notes differs from the run with no record");
    let kinds = strings_of(&with["verified"]["findings"], "kind");
    for k in ["gouge", "shank_hit", "fixture_hit"] {
        assert!(kinds.iter().any(|x| x == k), "the run has a {k} finding: {kinds:?}");
    }
    assert_eq!(with["verified"]["ok"], json!(false));
    for row in with["verified"]["operations"].as_array().expect("rows") {
        let text = row.to_string();
        if text.contains("this hole holds modeled thread") {
            assert!(text.contains("M8x1.25, not replaced yet\""), "the note states the fact and no cause: {row}");
            assert!(!text.contains("can cause"), "{row}");
        }
    }
    let fixture_rows: Vec<&Value> = with["verified"]["findings"].as_array().expect("findings").iter().filter(|f| f["kind"] == json!("fixture_hit")).collect();
    assert!(fixture_rows.iter().all(|f| f["blocks_post"] == json!(true)), "{fixture_rows:?}");
}

/// A setup that moves the part: the threads are named in the frame of that
/// setup, where the holes are found too. A name taken from the document pose
/// would put each axis 30 mm off its hole and name no hole.
#[test]
fn a_setup_alignment_that_moves_the_part_still_names_the_threads_on_their_holes() {
    let (world, mut h) = plate_with_ready_threads();
    let e = model::find_by_name(&world, "part").expect("the model");
    let (failed, why) = call(&world, &mut h, "add_setup", json!({ "name": "Moved" }));
    assert!(!failed, "{why}");
    let moved = Location { pos: Point3::new(30.0, -12.0, 5.0), ..Location::default() };
    h.execute(&world, AlignPartToSetup::new(&world, "Moved", Some(moved)).expect("align"));
    let Read::Record { record, .. } = read(&world, &e) else { panic!("a record") };
    let Named::Checked { threads } = named(&world, &e, Some("Moved")) else { panic!("checked") };
    let first = &record.threads[0].found.axis_origin;
    let at = threads.iter().find(|t| t.id == record.threads[0].id).and_then(|t| t.xy).expect("an upright axis");
    assert!((at[0] - (first[0] + 30.0)).abs() < 1e-6 && (at[1] - (first[1] - 12.0)).abs() < 1e-6, "the axis is moved with the part: {at:?} from {first:?}");
    let (failed, d) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert!(!failed, "{d}");
    assert_eq!(tag_states(&d), vec![("ready".to_owned(), String::new()); 2], "the holes of the moved part name their threads: {d}");
}

/// The step that the "not checked" reason names: import the file again. It
/// works where the facets of the update equal the facets of the STEP text, and
/// where they do not (see the repair test).
#[test]
fn the_step_named_for_a_changed_model_works_when_the_facets_are_the_same() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, plate_import("part"));
    let e = model::find_by_name(&world, "part").expect("the model");
    let same = Mesh::from_shared(model::facets_of(&world, &e).expect("facets"));
    h.execute(&world, UpdateModel::new(&world, "part", same).expect("update").keeping_fidelity());
    let (_, d) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    let why = d["threads_reason"].as_str().unwrap_or("");
    assert!(why.contains("import the file again") && !why.contains("run detect_threads"), "{d}");
    import_again(&world, &mut h);
    let (_, after) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert_eq!(after["threads_checked"], json!("complete"), "{after}");
    assert_eq!(tag_states(&after).len(), 2, "{after}");
}

/// The real sequence: repair_model, detect_holes, then the step that the
/// reason names. detect_threads refuses on repaired facets, so the reason says
/// "import the file again", and that step brings the names back.
#[test]
fn after_repair_model_the_step_named_is_the_import_and_it_works() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, plate_import("part"));
    // One facet is gone: an open edge, so that the repair has something to close.
    let e = model::find_by_name(&world, "part").expect("the model");
    let mut facets = model::facets_of(&world, &e).expect("facets").to_vec();
    facets.pop();
    h.execute(&world, UpdateModel::new(&world, "part", Mesh::from_shared(Arc::from(facets))).expect("update").keeping_fidelity());
    let (failed, rep) = call(&world, &mut h, "repair_model", json!({ "name": "part" }));
    assert!(!failed, "{rep}");
    let (_, d) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    let why = d["threads_reason"].as_str().unwrap_or("").to_owned();
    assert_eq!(d["threads_checked"], json!("not_checked"), "{d}");
    assert!(why.contains("import the file again") && !why.contains("run detect_threads"), "{d}");
    let (failed, out) = call(&world, &mut h, "detect_threads", json!({ "model": "part" }));
    assert!(failed, "detect_threads cannot work on repaired facets: {out}");
    import_again(&world, &mut h);
    let (_, after) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert_eq!(after["threads_checked"], json!("complete"), "{after}");
}

/// A repaired mesh whose facets differ from the STEP text: `detect_threads`
/// refuses and says "import the file again", as the reason promises.
#[test]
fn a_changed_mesh_makes_detect_threads_refuse_with_import_again() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, plate_import("part"));
    let e = model::find_by_name(&world, "part").expect("the model");
    let mut facets = model::facets_of(&world, &e).expect("facets").to_vec();
    facets.push(facets[0]);
    h.execute(&world, UpdateModel::new(&world, "part", Mesh::from_shared(Arc::from(facets))).expect("update").keeping_fidelity());
    let (_, d) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert_eq!(d["threads_checked"], json!("not_checked"), "{d}");
    let (failed, out) = call(&world, &mut h, "detect_threads", json!({ "model": "part" }));
    assert!(failed && out.as_str().is_some_and(|t| t.contains("import the file again")), "{out}");
}
