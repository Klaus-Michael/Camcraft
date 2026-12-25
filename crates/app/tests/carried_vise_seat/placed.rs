//! #8305: steel that was placed before. What the post and the Issues say
//! about it, and the one command that seats it again.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

#[test]
fn a_vise_on_the_raw_block_holds_the_post_and_one_command_seats_it() {
    let (world, mut h) = job(true, Some(AlignPreset::FlipX));
    let name = vise_on_raw(&world, &mut h, 12.0);
    op(&world, &mut h, "Outline", part(), contour(27.0, 14.0));
    let lines = held_lines(&world);
    assert!(lines.len() == 1 && lines[0].contains(&name) && lines[0].contains("2.000 mm up") && lines[0].contains("53.720 to 48.000"), "{lines:?}");
    assert!(posting::post_setup_unwritten(&world).is_err_and(|e| e.contains("seat it on the stock again")));
    // Nothing moved, also not over a save and an open.
    let saved = project::save_text(&world).expect("save");
    let again = new_world();
    project::open(&again, &saved).expect("open");
    assert!(near(pose(&again, &name).z, -2.0) && near(opening(&again, &name), 53.72));
    assert_eq!(held_lines(&again), lines, "an older project says it when it opens");

    let cmd = SeatFixture::new(&world, &name).expect("seats");
    assert!(near(pose(&world, &name).z, -2.0) && near(opening(&world, &name), 53.72), "planning changes nothing");
    h.execute(&world, cmd);
    let p = pose(&world, &name);
    assert!(near(p.z, 0.0) && near(p.y, 24.0) && near(opening(&world, &name), 48.0), "{p:?}");
    let gate = posting::verification_report(&world);
    assert!(gate.problems.is_empty() && gate.warnings.is_empty(), "{:?} {:?}", gate.problems, gate.warnings);
    let why = SeatFixture::new(&world, &name).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("stands at its stock already"), "{why}");
    assert!(h.undo(&world));
    assert!(near(pose(&world, &name).z, -2.0) && near(opening(&world, &name), 53.72), "one undo step");
    assert_eq!(held_lines(&world), lines);
    assert!(h.redo(&world));
    assert!(held_lines(&world).is_empty());
}

#[test]
fn a_vise_and_its_parallels_go_up_together() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let vise = vise_on_raw(&world, &mut h, 25.0);
    let pair = Accessory::Parallels { height: 5.0, thickness: 3.0, length: 100.0, spacing: 47.72 };
    // As the old fit left them: the pair's tops at the raw block's Z -2.
    h.execute(&world, camcraft_app::commands::MoveFixture::new(&world, &vise, at(0.0, 26.86, -7.0)).expect("drop"));
    let cmd = InsertAccessory::new(&world, &pair, Some("Setup2"), AccessoryPlacement::At(at(0.0, 0.0, -7.0))).expect("pair");
    let rails = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 21.0));
    let lines = held_lines(&world);
    assert!(lines.len() == 1 && lines[0].contains("2.000 mm up"), "one line for the stack: {lines:?}");
    let cmd = SeatFixture::new(&world, &vise).expect("seats");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &vise).z, -5.0) && near(pose(&world, &rails).z, -5.0));
    // The real jaw top is Z 20 now, 18 before.
    assert!(posting::verification_gate(&world).is_empty(), "{:?}", posting::verification_gate(&world));
}

#[test]
fn parallels_that_no_longer_reach_the_milled_part_are_found_and_close_with_the_jaws() {
    let (world, mut h) = job(true, Some(AlignPreset::FlipX));
    let vise = vise_on_raw(&world, &mut h, 25.0);
    // 2 mm bars against the raw faces: outside the 48 mm part altogether.
    let pair = Accessory::Parallels { height: 5.0, thickness: 2.0, length: 100.0, spacing: 49.72 };
    h.execute(&world, camcraft_app::commands::MoveFixture::new(&world, &vise, at(0.0, 26.86, -7.0)).expect("drop"));
    let cmd = InsertAccessory::new(&world, &pair, Some("Setup2"), AccessoryPlacement::At(at(0.0, 0.0, -7.0))).expect("pair");
    let rails = cmd.name().to_owned();
    h.execute(&world, cmd);
    let cmd = SeatFixture::new(&world, &vise).expect("seats");
    assert!(near(cmd.finding().up, 2.0), "{:?}", cmd.finding());
    h.execute(&world, cmd);
    assert!(near(opening(&world, &vise), 48.0) && near(pose(&world, &vise).z, -5.0));
    let def = fixture::def_of(&world, &model::find_by_name(&world, &rails).expect("pair")).and_then(|d| d.accessory);
    let Some(Accessory::Parallels { height, spacing, .. }) = def else { panic!("{def:?}") };
    assert!(near(height, 5.0) && near(spacing, 44.0), "real bars keep their height: {height} {spacing}");
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
}

#[test]
fn facing_after_the_vise_was_placed_is_found() {
    let (world, mut h) = bare(None, Some(AlignPreset::FlipX), RAW);
    let cmd = fit(&world, 0.0).expect("no cut yet: the raw block is the stock");
    let name = cmd.name().to_owned();
    assert!(near(seat(&cmd).0, -2.0));
    h.execute(&world, cmd);
    assert!(seat_check::findings(&world).is_empty());
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    let found = seat_check::findings(&world);
    assert!(found.len() == 1 && found[0].fixture == name && found[0].level == Level::Hold && near(found[0].up, 2.0), "{found:?}");
    assert!(held_lines(&world).is_empty(), "no operation of Setup2 posts yet");
    let cmd = SeatFixture::new(&world, &name).expect("seats");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &name).z, 0.0));
}

#[test]
fn a_self_centering_vise_closes_on_the_milled_sides() {
    let (world, mut h) = job(true, Some(AlignPreset::FlipX));
    let p = vise::size("80 mm self-centering").expect("size").params(53.72);
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::FitStock).expect("fits");
    let (z, open) = seat(&cmd);
    assert!(near(z, 0.0) && near(open, 48.0) && near(cmd.location().pos.y, 0.0), "{z} {open}");
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(at(0.0, 0.0, -2.0))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let cmd = SeatFixture::new(&world, &name).expect("seats");
    assert!(near(cmd.finding().up, 2.0), "{:?}", cmd.finding());
    h.execute(&world, cmd);
    assert!(near(pose(&world, &name).z, 0.0) && near(opening(&world, &name), 48.0));
}

#[test]
fn a_chuck_closes_at_the_faced_side_of_a_bar() {
    let (world, mut h) = bare(
        Some(cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 27.0))),
        Some(AlignPreset::FlipX),
        StockShape::Cylinder { diameter: 50.0, height: 29.0 },
    );
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    let chuck = Accessory::default_of("three_jaw_chuck").expect("chuck");
    let place = |z: f64| AccessoryPlacement::At(at(0.0, 0.0, z));
    let cmd = InsertAccessory::new(&world, &chuck, Some("Setup2"), AccessoryPlacement::OnStock).expect("fits");
    let Some(Accessory::ThreeJawChuck(c)) = cmd.params().cloned() else { panic!("chuck") };
    assert!(near(cmd.location().pos.z, 0.0) && (c.grip_diameter - 50.0).abs() < 0.02, "{:?} {c:?}", cmd.location());
    let old = Accessory::ThreeJawChuck(c);
    let cmd = InsertAccessory::new(&world, &old, Some("Setup2"), place(-2.0)).expect("old place");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let cmd = SeatFixture::new(&world, &name).expect("seats");
    assert!(near(cmd.finding().up, 2.0), "{:?}", cmd.finding());
    h.execute(&world, cmd);
    assert!(near(pose(&world, &name).z, 0.0));
    assert!(seat_check::findings(&world).is_empty());
}

#[test]
fn a_mod_vise_closes_on_the_milled_sides_once_its_plate_is_seated() {
    let (world, mut h) = job(true, Some(AlignPreset::FlipX));
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    // C3 stands (2.5 in, 2.5 in) in from the corner; its face touches Y -24.
    let inch = 25.4;
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let corner = at(-3.5 * inch, -24.0 - fixed.face_offset - 2.5 * inch, -2.0);
    let cmd = InsertPlate::new(&world, &params, Some("Setup2"), PlatePlacement::At(corner)).expect("plate");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let why = PlaceModVisePair::new(&world, &name, &fixed, &adj, "C3", 0.0).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("2.000 mm higher"), "the plate is at the raw block: {why}");
    let cmd = SeatFixture::new(&world, &name).expect("seats the plate");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &name).z, 0.0));
    let cmd = PlaceModVisePair::new(&world, &name, &fixed, &adj, "C3", 0.0).expect("fits");
    assert!(near(cmd.fit().opening, 48.0) && near(cmd.fit().fixed_gap, 0.0), "{:?}", cmd.fit());
    h.execute(&world, cmd);
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
}

#[test]
fn a_mod_vise_that_was_placed_before_goes_up_with_its_plate_and_slides_to_the_stock() {
    // The part touches the raw block at Y -21, where the fixed block holds
    // it; Setup1 mills the other side 5.86 mm in, after the pair was placed.
    let mesh = cube(Point3::new(-30.0, -21.0, 0.0), Point3::new(30.0, 26.86, 27.0));
    let (world, mut h) = bare(Some(mesh), Some(AlignPreset::FlipX), RAW);
    activate(&world, &mut h, "Setup2");
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let corner = at(-3.5 * 25.4, -21.0 - fixed.face_offset - 2.5 * 25.4, -2.0);
    let cmd = InsertPlate::new(&world, &params, Some("Setup2"), PlatePlacement::At(corner)).expect("plate");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let cmd = PlaceModVisePair::new(&world, &name, &fixed, &adj, "C3", 0.0).expect("on the raw block");
    assert!(near(cmd.fit().opening, 53.72), "{:?}", cmd.fit());
    let block = cmd.names().1.to_owned();
    h.execute(&world, cmd);
    let reach = |world: &World| {
        let d = fixture::def_of(world, &model::find_by_name(world, &block).expect("block")).and_then(|d| d.mod_jaw).expect("jaw");
        pose(world, &block).y - d.face_y()
    };
    let before = reach(&world);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    op(&world, &mut h, "Sides", part(), contour(27.0, 0.0));
    let cmd = SeatFixture::new(&world, &name).expect("seats");
    assert!(near(cmd.finding().up, 2.0), "{:?}", cmd.finding());
    assert!(near(pose(&world, &name).z, -2.0) && near(reach(&world), before), "planning changes nothing");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &name).z, 0.0) && near(pose(&world, &block).z, 0.0));
    assert!(near(before - reach(&world), 5.86), "the jaw face came to the milled side: {before} {}", reach(&world));
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    assert!(h.undo(&world));
    assert!(near(pose(&world, &name).z, -2.0) && near(reach(&world), before), "one undo step");
}

#[test]
fn mcp_verify_names_the_vise_and_seat_fixture_seats_it() {
    let (world, mut h) = job(true, Some(AlignPreset::FlipX));
    let name = vise_on_raw(&world, &mut h, 12.0);
    let mut server = camcraft_app::mcp::Server::new();
    let dir = std::env::temp_dir().join(format!("camcraft-seat-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("seat.camproj");
    std::fs::write(&file, project::save_text(&world).expect("save")).expect("write");
    let mut call = |tool: &str, args: serde_json::Value| {
        let msg = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } });
        server.handle(&msg).expect("a reply")["result"].clone()
    };
    let opened = call("open_project", serde_json::json!({ "path": file }));
    assert_ne!(opened["isError"], serde_json::json!(true), "{opened}");
    let got = call("seat_fixture", serde_json::json!({ "name": name }));
    let body = &got["structuredContent"];
    assert!(near(body["up"].as_f64().unwrap_or_default(), 2.0) && near(body["grip"].as_f64().unwrap_or_default(), 48.0), "{got}");
    let hangs = call("seat_fixture", serde_json::json!({ "name": name, "hangs": true }));
    assert_eq!(hangs["isError"], serde_json::json!(true), "nothing to answer: {hangs}");
    let again = call("seat_fixture", serde_json::json!({ "name": name }));
    assert_eq!(again["isError"], serde_json::json!(true), "{again}");
    let _ = std::fs::remove_dir_all(&dir);
}
