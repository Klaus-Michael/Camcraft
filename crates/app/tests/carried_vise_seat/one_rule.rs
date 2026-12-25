//! #8305: the one rule of the seat check. The geometry as it stands is
//! judged, whatever put the steel there; what cannot be judged holds the
//! post; a part can hang in the jaws only by the user's word, for the
//! numbers of that word; the piece with the part is held.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

use camcraft_app::commands::{ConfirmHang, MoveFixture};
use camcraft_app::geometry::quat_from_axis_angle;

fn insert_vise(world: &World, h: &mut History, p: &ViseParams, to: Location) -> String {
    let cmd = InsertVise::new(world, p, Some("Setup2"), VisePlacement::At(to)).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

fn holds(world: &World) -> Vec<seat_check::Finding> {
    seat_check::findings(world).into_iter().filter(|f| f.level == Level::Hold).collect()
}

fn refusal<T>(r: Result<T, camcraft_app::commands::CommandError>) -> String {
    r.err().map(|e| e.to_string()).unwrap_or_default()
}

#[test]
fn parallels_that_are_lifted_off_the_vise_floor_do_not_hide_the_gap() {
    // Reader's case A: the pair moved up 2 mm touches the part, and hangs
    // over the floor. On the machine it lies on the floor.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let vise = vise_on_raw(&world, &mut h, 25.0);
    h.execute(&world, MoveFixture::new(&world, &vise, at(0.0, 26.86, -7.0)).expect("drop"));
    let pair = Accessory::Parallels { height: 5.0, thickness: 3.0, length: 100.0, spacing: 47.72 };
    let cmd = InsertAccessory::new(&world, &pair, Some("Setup2"), AccessoryPlacement::At(at(0.0, 0.0, -5.0))).expect("pair");
    let rails = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 19.0));
    let lines = held_lines(&world);
    // #8329: the stack check holds the gap by name beside the seat check.
    let stack = lines.iter().any(|l| l.contains("stands on nothing"));
    let seat = lines.iter().any(|l| l.contains("2.000 mm off its floor"));
    assert!(lines.len() == 2 && stack && seat, "{lines:?}");
    assert!(posting::post_setup_unwritten(&world).is_err());
    let why = refusal(ConfirmHang::new(&world, &vise));
    assert!(why.contains("covers only a gap"), "loose parallels are no height: {why}");
    let cmd = SeatFixture::new(&world, &vise).expect("seats");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &vise).z, -5.0) && near(pose(&world, &rails).z, -5.0));
    // The real jaw top is Z 20: the cut to Z 19 is a strike.
    assert!(posting::verification_gate(&world).iter().any(|p| p.contains("strikes a fixture")));
}

#[test]
fn a_vise_a_hair_off_the_stock_holds_and_so_does_a_deeper_setup1() {
    // Reader's case C: no match with the raw block is needed.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = fit(&world, 0.0).expect("fits");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 13.0));
    assert!(held_lines(&world).is_empty());
    h.execute(&world, MoveFixture::new(&world, &name, at(0.0, 26.86, -0.03)).expect("a hair"));
    assert!(held_lines(&world).len() == 1, "{:?}", held_lines(&world));
    h.execute(&world, MoveFixture::new(&world, &name, at(0.0, 26.86, -0.01)).expect("contact"));
    assert!(held_lines(&world).is_empty());
    h.execute(&world, EditOperationParams::new(&world, "Top", face(26.0)).expect("deeper"));
    let waits = seat_check::findings(&world);
    assert!(waits.len() == 1 && waits[0].level == Level::Note && waits[0].what.contains("not known yet"), "the open operation holds the post itself: {waits:?}");
    h.execute(&world, GenerateOperation::new(&world, "Top").expect("again"));
    let found = holds(&world);
    assert!(found.len() == 1 && near(found[0].up, 1.01), "{found:?}");
}

#[test]
fn a_part_hangs_in_the_jaws_by_the_users_word_for_these_numbers_only() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let name = insert_vise(&world, &mut h, &low_vise(20.0).with_opening(53.72), at(0.0, 26.86, -6.0));
    op(&world, &mut h, "Outline", part(), contour(27.0, 16.0));
    let lines = held_lines(&world);
    assert!(lines.len() == 1 && lines[0].contains("6.000 mm over its floor") && lines[0].contains("confirm that the part is held at this height"), "{lines:?}");
    let cmd = ConfirmHang::new(&world, &name).expect("the jaws touch");
    h.execute(&world, cmd);
    let gate = posting::verification_report(&world);
    assert!(gate.problems.is_empty() && gate.warnings.is_empty(), "{:?} {:?}", gate.problems, gate.warnings);
    assert!(h.undo(&world));
    assert_eq!(held_lines(&world), lines, "one undo step");
    assert!(h.redo(&world));
    // The word is in the file.
    let again = new_world();
    project::open(&again, &project::save_text(&world).expect("save")).expect("open");
    assert!(held_lines(&again).is_empty(), "{:?}", held_lines(&again));
    // Another pose, another jaw, another stock, another setup: asked again.
    h.execute(&world, MoveFixture::new(&world, &name, at(0.0, 26.86, -5.0)).expect("move"));
    assert_eq!(held_lines(&world).len(), 1, "the pose");
    assert!(h.undo(&world));
    assert!(held_lines(&world).is_empty());
    h.execute(&world, SetVise::new(&world, &name, low_vise(21.0).with_opening(53.72)).expect("jaw"));
    assert_eq!(held_lines(&world).len(), 1, "the jaw height");
    assert!(h.undo(&world));
    let mut slim = low_vise(20.0).with_opening(53.72);
    slim.jaw_width *= 0.5;
    h.execute(&world, SetVise::new(&world, &name, slim).expect("jaw"));
    assert_eq!(held_lines(&world).len(), 1, "the jaw width");
    assert!(h.undo(&world));
    h.execute(&world, TagFixture::new(&world, &name, Some("Setup1")).expect("bind"));
    h.execute(&world, TagFixture::new(&world, &name, Some("Setup2")).expect("bind back"));
    assert_eq!(held_lines(&world).len(), 1, "another setup");
    assert!(h.undo(&world) && h.undo(&world));
    h.execute(&world, EditOperationParams::new(&world, "Top", face(26.0)).expect("deeper"));
    h.execute(&world, camcraft_app::commands::RegenerateProgram::new(&world));
    assert_eq!(held_lines(&world).len(), 1, "a deeper Setup1");
}

#[test]
fn the_word_never_covers_a_jaw_that_does_not_touch() {
    let (world, mut h) = job(true, Some(AlignPreset::FlipX));
    let name = insert_vise(&world, &mut h, &low_vise(20.0).with_opening(53.72), at(0.0, 26.86, -6.0));
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].hang.is_none() && found[0].what.contains("2.860 mm off the stock"), "{found:?}");
    let why = refusal(ConfirmHang::new(&world, &name));
    assert!(why.contains("covers only a gap under the part"), "{why}");
}

#[test]
fn jaws_that_end_under_the_stock_hold_and_are_no_spare_vise() {
    // Setup1 takes 15 mm off: the 12 mm jaws end 3 mm under the part.
    let mesh = cube(Point3::new(-30.0, -24.0, 0.0), Point3::new(30.0, 24.0, 14.0));
    let (world, mut h) = bare(Some(mesh), Some(AlignPreset::FlipX), RAW);
    let cmd = fit(&world, 0.0).expect("on the raw block");
    let name = cmd.name().to_owned();
    assert!(near(cmd.location().pos.z, -15.0));
    h.execute(&world, cmd);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(14.0));
    activate(&world, &mut h, "Setup2");
    op(&world, &mut h, "Outline", part(), contour(14.0, 13.0));
    let lines = held_lines(&world);
    assert!(lines.len() == 1 && lines[0].contains("15.000 mm up"), "{lines:?}");
    let cmd = SeatFixture::new(&world, &name).expect("seats");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &name).z, 0.0) && held_lines(&world).is_empty());
}

#[test]
fn a_spare_vise_does_not_hold_the_post_and_goes_up_with_the_one_that_holds() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let main = vise_on_raw(&world, &mut h, 12.0);
    let spare = insert_vise(&world, &mut h, &low_vise(12.0), at(400.0, 26.86, -2.0));
    op(&world, &mut h, "Outline", part(), contour(27.0, 13.0));
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].fixture == main, "{found:?}");
    let cmd = SeatFixture::new(&world, &main).expect("seats");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &main).z, 0.0) && near(pose(&world, &spare).z, 0.0), "one table");
    let gate = posting::verification_report(&world);
    assert!(gate.problems.is_empty() && gate.warnings.is_empty(), "{:?} {:?}", gate.problems, gate.warnings);
    let note = seat_check::findings(&world);
    assert!(note.len() == 1 && note[0].level == Level::Note && note[0].fixture == spare && !note[0].seats(), "{note:?}");
}

/// The only vise of a setup, beside the part: it is held, and one command puts it
/// under the part. On main it posted with no word.
#[test]
fn a_vise_beside_the_part_alone_is_held_and_seated() {
    for (x, y) in [(300.0, 26.86), (0.0, 250.0)] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        let vise = insert_vise(&world, &mut h, &low_vise(12.0), at(x, y, 0.0));
        op(&world, &mut h, "Outline", part(), contour(27.0, 13.0));
        let found = holds(&world);
        assert!(found.len() == 1 && found[0].seats() && found[0].hang.is_none(), "{found:?}");
        assert!(!posting::verification_report(&world).problems.is_empty());
        let cmd = SeatFixture::new(&world, &vise).expect("seats");
        h.execute(&world, cmd);
        assert!(seat_check::findings(&world).is_empty(), "{x} {y}: {:?}", seat_check::findings(&world));
    }
}

#[test]
fn a_tilted_vise_and_a_part_that_tips_are_not_passed_over() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let tilt = Location { pos: Point3::new(0.0, 26.86, 0.0), rot: quat_from_axis_angle(0, 0.1) };
    insert_vise(&world, &mut h, &low_vise(12.0), tilt);
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].what.contains("tilted") && !found[0].seats(), "{found:?}");
    // The flat test of the fit is the one of "seat again".
    let (world, mut h) = on_a_strip(false);
    let all = held_stock::box_to_hold(&world, Some("Setup2"), "the vise to").expect("known");
    let name = insert_vise(&world, &mut h, &low_vise(12.0).with_opening(53.72), at(0.0, 26.86, all.min.z - 2.0));
    let why = refusal(SeatFixture::new(&world, &name));
    assert!(why.contains("does not lie flat"), "{why}");
}

#[test]
fn a_suppressed_operation_cut_nothing() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    vise_on_raw(&world, &mut h, 12.0);
    assert_eq!(holds(&world).len(), 1);
    h.execute(&world, EditOperationParams::with_suppressed(&world, "Top", true).expect("suppress"));
    assert!(holds(&world).is_empty(), "the raw block is the stock again: {:?}", holds(&world));
}

const WIDE: StockShape = StockShape::Box { dx: 100.0, dy: 100.0, dz: 29.0 };

/// The part cut free from a 100 x 100 frame, or held in it by tabs.
fn framed(mesh: Option<Mesh>, tabs: u32) -> (World, History) {
    let (world, mut h) = bare(mesh, Some(AlignPreset::FlipX), WIDE);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    let mut p = contour(27.0, 0.0);
    if let OpParams::Contour { tab_count, tab_width, tab_height, .. } = &mut p {
        (*tab_count, *tab_width, *tab_height) = (tabs, if tabs > 0 { 6.0 } else { 0.0 }, if tabs > 0 { 3.0 } else { 0.0 });
    }
    op(&world, &mut h, "Free", part(), p);
    activate(&world, &mut h, "Setup2");
    (world, h)
}

#[test]
fn the_piece_with_the_part_is_held_not_its_loose_frame() {
    // Reader's case B.
    let (world, mut h) = framed(None, 0);
    let (z, open) = seat(&fit(&world, 0.0).expect("fits"));
    assert!(near(z, 0.0) && near(open, 48.0), "{z} {open}");
    let wide = vise::size("8 in").expect("8 in").params(100.0);
    insert_vise(&world, &mut h, &wide, at(0.0, 50.0, 0.0));
    op(&world, &mut h, "Outline", part(), contour(27.0, 20.0));
    let gate = posting::verification_report(&world);
    assert!(gate.problems.iter().any(|p| p.contains("26.000 mm off the stock")), "{:?}", gate.problems);
    assert!(gate.warnings.iter().any(|w| w.message.contains("in 2 pieces") && w.message.contains("give 'Setup2' its own stock")), "{:?}", gate.warnings);
}

#[test]
fn a_frame_on_tabs_is_one_piece_with_the_part() {
    let (world, _) = framed(None, 4);
    let held = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried");
    assert_eq!(held.pieces, 1);
    let wide = vise::size("8 in").expect("8 in").half_open();
    let cmd = InsertVise::new(&world, &wide, Some("Setup2"), VisePlacement::FitStock).expect("fits");
    assert!(near(seat(&cmd).1, 100.0), "{:?}", cmd.params());
}

#[test]
fn a_piece_that_cannot_be_told_is_refused_and_holds() {
    // A second model that stands in the part and in the frame.
    let (world, mut h) = framed(None, 0);
    insert_vise(&world, &mut h, &low_vise(12.0).with_opening(48.0), at(0.0, 24.0, 0.0));
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
    h.execute(&world, ImportModel::from_mesh("whole", cube(Point3::new(-48.0, -48.0, 0.0), Point3::new(48.0, 48.0, 27.0))));
    h.execute(&world, camcraft_app::commands::RegenerateProgram::new(&world));
    let why = fit(&world, 0.0).err().expect("not one piece");
    assert!(why.contains("in 2 pieces") && why.contains("more than one of them") && why.contains("its own stock"), "{why}");
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].what.contains("cannot be judged"), "{found:?}");
}

#[test]
fn two_parts_cut_free_from_one_block_are_refused_by_name() {
    let left = cube(Point3::new(-40.0, -20.0, 0.0), Point3::new(-15.0, 20.0, 27.0));
    let (world, mut h) = framed(Some(left), 0);
    h.execute(&world, ImportModel::from_mesh("right", cube(Point3::new(15.0, -20.0, 0.0), Point3::new(40.0, 20.0, 27.0))));
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Free2", SrcRef::Entity("right".into()), contour(27.0, 0.0));
    h.execute(&world, camcraft_app::commands::RegenerateProgram::new(&world));
    let why = fit(&world, 0.0).err().expect("two parts");
    assert!(why.contains("in 3 pieces") && why.contains("stand in different ones"), "{why}");
}

#[test]
fn a_vise_at_any_angle_is_judged() {
    // The part stands 30 degrees turned in its block; Flip X turns it to -30.
    let (s, c) = 30.0_f64.to_radians().sin_cos();
    let turn = |p: Point3| Point3::new(p.x * c - p.y * s, p.x * s + p.y * c, p.z);
    let straight = cube(Point3::new(-30.0, -24.0, 0.0), Point3::new(30.0, 24.0, 27.0));
    let mesh = Mesh::from_facets(straight.facets.iter().map(|t| Triangle::new(turn(t.a), turn(t.b), turn(t.c))).collect::<Vec<_>>());
    let (world, mut h) = framed(Some(mesh), 0);
    let rot = quat_from_axis_angle(2, -30.0_f64.to_radians());
    // The fixed jaw's face: 24 mm along the vise's +Y from the middle.
    let to = Location { pos: Point3::new(24.0 * s, 24.0 * c, 0.0), rot };
    let name = insert_vise(&world, &mut h, &low_vise(12.0).with_opening(48.0), to);
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
    h.execute(&world, SetVise::opening(&world, &name, 50.0).expect("open"));
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].what.contains("2.000 mm off the stock"), "{found:?}");
    let cmd = SetVise::opening_from_stock(&world, &name).expect("to the stock");
    h.execute(&world, cmd);
    assert!(near(opening(&world, &name), 48.0) && holds(&world).is_empty());
}

#[test]
fn an_imported_vise_is_said_and_does_not_hold() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    h.execute(&world, ImportModel::from_mesh("My vise", cube(Point3::new(-40.0, 26.86, -30.0), Point3::new(40.0, 60.0, 10.0))));
    h.execute(&world, TagFixture::new(&world, "My vise", Some("Setup2")).expect("tag"));
    op(&world, &mut h, "Outline", part(), contour(27.0, 11.0));
    let gate = posting::verification_report(&world);
    assert!(gate.problems.is_empty(), "{:?}", gate.problems);
    assert!(gate.warnings.len() == 1 && gate.warnings[0].message.contains("its seat is not checked"), "{:?}", gate.warnings);
    // The written program says it too.
    let posted = posting::post_setup_unwritten(&world).expect("posts");
    assert!(posted.warnings.iter().any(|w| w.contains("My vise") && w.contains("its seat is not checked")), "{:?}", posted.warnings);
}

#[test]
fn a_vise_lifted_without_its_parallels_is_found_and_they_follow() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let vise = insert_vise(&world, &mut h, &low_vise(25.0).with_opening(53.72), at(0.0, 26.86, -5.0));
    let pair = Accessory::Parallels { height: 5.0, thickness: 3.0, length: 100.0, spacing: 47.72 };
    let cmd = InsertAccessory::new(&world, &pair, Some("Setup2"), AccessoryPlacement::At(at(0.0, 0.0, -5.0))).expect("pair");
    let rails = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
    h.execute(&world, MoveFixture::new(&world, &vise, at(0.0, 26.86, 0.0)).expect("lift"));
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].what.contains("5.000 mm off its floor"), "{found:?}");
    let cmd = SeatFixture::new(&world, &vise).expect("seats");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &vise).z, -5.0) && near(pose(&world, &rails).z, -5.0) && holds(&world).is_empty());
}

#[test]
fn a_plate_beside_the_part_does_not_hold_and_one_under_it_does() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let cmd = InsertPlate::new(&world, &params, Some("Setup2"), PlatePlacement::At(at(400.0, 0.0, -2.0))).expect("plate");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
    h.execute(&world, MoveFixture::new(&world, &name, at(-150.0, -150.0, -2.0)).expect("under"));
    assert!(holds(&world).len() == 1, "{:?}", seat_check::findings(&world));
}

#[test]
fn a_part_that_stands_on_an_island_is_one_piece_and_is_held_above_it() {
    let core = cube(Point3::new(-17.0, -13.0, 0.0), Point3::new(17.0, 13.0, 27.0));
    let (world, mut h) = bare(Some(core), Some(AlignPreset::FlipX), RAW);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    op(&world, &mut h, "Island", part(), contour(27.0, 22.0));
    let held = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried");
    assert_eq!(held.pieces, 1);
    // Turned over it stands on the core; the 12 mm jaws close on the block above.
    let (z, open) = seat(&fit(&world, 0.0).expect("stands on the island"));
    assert!(near(z, 0.0) && near(open, 53.72), "{z} {open}");
}

#[test]
fn a_stock_that_knows_its_sides_to_a_grid_cell_is_refused_by_name() {
    use camcraft_app::stock_sim::{Backend, FIELD_BAND, with_carry_engine};
    let fitted = |engine: Backend| {
        with_carry_engine(engine, || {
            let (world, mut h) = job(true, Some(AlignPreset::FlipX));
            insert_vise(&world, &mut h, &low_vise(12.0).with_opening(48.0), at(0.0, 24.0, 0.0));
            (fit(&world, 0.0).map(|c| seat(&c)), holds(&world))
        })
    };
    // The column engine reads the exact faces: a right vise is right.
    let (right, held) = fitted(Backend::Column);
    let (z, open) = right.expect("fits");
    assert!(near(z, 0.0) && near(open, 48.0) && held.is_empty(), "{z} {open} {held:?}");
    // The field engine does not: no fit, and the placed vise is not judged right or wrong.
    let (refused, held) = fitted(Backend::Field { band: FIELD_BAND });
    let why = refused.expect_err("no exact faces");
    assert!(why.contains("not known") && why.contains("side faces are read to"), "{why}");
    assert!(held.len() == 1 && held[0].by_eye() && !held[0].seats(), "{held:?}");
}

#[test]
fn the_low_one_of_two_vises_is_seated_though_the_part_tips_on_it_alone() {
    // Two narrow vises near the ends of the part; one stands 2 mm low.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let mut narrow = low_vise(12.0).with_opening(53.72);
    (narrow.jaw_width, narrow.width) = (10.0, 10.0);
    insert_vise(&world, &mut h, &narrow, at(-22.0, 26.86, 0.0));
    let low = insert_vise(&world, &mut h, &narrow, at(22.0, 26.86, -2.0));
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].fixture == low && found[0].seats(), "{found:?}");
    let cmd = SeatFixture::new(&world, &low).expect("on both the part lies flat");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &low).z, 0.0) && holds(&world).is_empty(), "{:?}", holds(&world));
}
