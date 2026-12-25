//! #8305: a part that lies on a plate, blocks or parallels with no vise. One
//! that touches it carries it; when none does, the post is held.
//! Provenance: our own fixtures over plain clamping practice.

use super::*;

use camcraft_app::commands::{ConfirmFixtureGap, ConfirmHang, MoveFixture};
use camcraft_app::geometry::quat_from_axis_angle;

fn holds(world: &World) -> Vec<seat_check::Finding> {
    seat_check::findings(world).into_iter().filter(|f| f.level == Level::Hold).collect()
}

fn plate_at(world: &World, h: &mut History, z: f64) -> String {
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let cmd = InsertPlate::new(world, &params, Some("Setup2"), PlatePlacement::At(at(-150.0, -150.0, z))).expect("plate");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

fn accessory(world: &World, h: &mut History, a: &Accessory, to: Location) -> String {
    let cmd = InsertAccessory::new(world, a, Some("Setup2"), AccessoryPlacement::At(to)).expect("accessory");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

fn block(height: f64) -> Accessory {
    Accessory::Block { length: 30.0, width: 30.0, height }
}

#[test]
fn a_plate_at_the_raw_floor_holds_also_with_a_block_beside_the_part() {
    // Reader's D1.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let name = plate_at(&world, &mut h, -2.0);
    let beside = accessory(&world, &mut h, &block(20.0), at(90.0, 0.0, -2.0));
    op(&world, &mut h, "Outline", part(), contour(27.0, -1.0));
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].fixture == name && near(found[0].up, 2.0), "{found:?}");
    assert!(posting::post_setup_unwritten(&world).is_err_and(|e| e.contains("nothing else carries it")));
    let cmd = SeatFixture::new(&world, &name).expect("seats");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &name).z, 0.0) && near(pose(&world, &beside).z, -2.0), "the block beside plays no part");
    assert!(posting::verification_gate(&world).iter().any(|p| p.contains("strikes a fixture")), "the cut goes into the plate");
}

#[test]
fn parallels_or_a_block_without_a_vise_hold_at_the_raw_floor() {
    // Reader's D2.
    let bars = Accessory::Parallels { height: 25.0, thickness: 3.0, length: 100.0, spacing: 30.0 };
    for a in [bars, block(25.0)] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        let name = accessory(&world, &mut h, &a, at(0.0, 0.0, -27.0));
        op(&world, &mut h, "Outline", part(), contour(27.0, 1.0));
        let found = holds(&world);
        assert!(found.len() == 1 && found[0].fixture == name && near(found[0].up, 2.0), "{a:?}: {found:?}");
        assert!(posting::post_setup_unwritten(&world).is_err(), "{a:?}");
        let cmd = SeatFixture::new(&world, &name).expect("seats");
        h.execute(&world, cmd);
        assert!(near(pose(&world, &name).z, -25.0) && seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
        let gate = posting::verification_gate(&world);
        assert!(gate.is_empty(), "{a:?}: {gate:?}");
        assert!(h.undo(&world));
        assert_eq!(holds(&world).len(), 1, "one undo step");
    }
}

#[test]
fn a_carrier_that_touches_excuses_a_plate_far_below() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let low = plate_at(&world, &mut h, -30.0);
    assert!(near(holds(&world)[0].up, 30.0));
    let bar = accessory(&world, &mut h, &block(30.0), at(0.0, 0.0, -30.0));
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    // Neither touches: the nearer one is named, and the stack goes up as one.
    h.execute(&world, MoveFixture::new(&world, &bar, at(0.0, 0.0, -31.0)).expect("down"));
    h.execute(&world, MoveFixture::new(&world, &low, at(-150.0, -150.0, -31.0)).expect("down"));
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].fixture == bar && near(found[0].up, 1.0), "{found:?}");
    let cmd = SeatFixture::new(&world, &bar).expect("seats");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &bar).z, -30.0) && near(pose(&world, &low).z, -30.0));
}

#[test]
fn each_carrier_is_measured_over_its_own_footprint() {
    // Sides milled 15 mm deep: turned over, the rim hangs at Z 15.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Sides", part(), contour(27.0, 12.0));
    activate(&world, &mut h, "Setup2");
    let rim = Accessory::Block { length: 60.0, width: 2.0, height: 20.0 };
    accessory(&world, &mut h, &rim, at(0.0, 25.8, -5.0));
    assert!(seat_check::findings(&world).is_empty(), "its top touches the rim: {:?}", seat_check::findings(&world));
}

#[test]
fn a_vise_that_has_the_part_is_excused_by_nothing() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let vise = vise_on_raw(&world, &mut h, 12.0);
    accessory(&world, &mut h, &Accessory::Block { length: 10.0, width: 10.0, height: 1.0 }, at(0.0, 0.0, -1.0));
    // The block belongs on the vise floor, and the part on the block.
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].fixture == vise && near(found[0].up, 1.0), "{found:?}");
    assert!(found[0].what.contains("off its floor"), "{found:?}");
}

#[test]
fn a_carrier_with_an_unknown_top_is_said_and_a_tilted_one_holds() {
    // An imported vise on a plate: the plate below it does not hold.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    plate_at(&world, &mut h, -60.0);
    h.execute(&world, ImportModel::from_mesh("My vise", cube(Point3::new(-20.0, -20.0, -60.0), Point3::new(20.0, 20.0, 0.0))));
    h.execute(&world, TagFixture::new(&world, "My vise", Some("Setup2")).expect("tag"));
    let found = seat_check::findings(&world);
    assert!(found.len() == 2 && found.iter().all(|f| f.level == Level::Unchecked), "{found:?}");
    assert!(found.iter().any(|f| f.fixture != "My vise" && f.what.contains("'My vise' can carry") && f.what.contains("60.000 mm lower")), "the plate and its gap: {found:?}");
    // A step block has several tops.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let step = Accessory::default_of("step_block").expect("kind");
    let name = accessory(&world, &mut h, &step, at(0.0, -20.0, -80.0));
    let found = seat_check::findings(&world);
    assert!(found.len() == 1 && found[0].level == Level::Unchecked && found[0].fixture == name, "{found:?}");
    // A tilted block carries nothing that can be read.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let tilt = Location { pos: Point3::new(0.0, 0.0, -25.0), rot: quat_from_axis_angle(0, 0.2) };
    let name = accessory(&world, &mut h, &block(20.0), tilt);
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].fixture == name && found[0].what.contains("tilted"), "{found:?}");
}

#[test]
fn the_word_for_a_height_covers_a_plate_too_and_ends_with_a_move() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let name = plate_at(&world, &mut h, -10.0);
    op(&world, &mut h, "Back", SrcRef::Stock, face(27.0));
    let cmd = ConfirmHang::new(&world, &name).expect("a gap only");
    assert!(cmd.held_unseen(), "no jaws are in the setup");
    h.execute(&world, cmd);
    assert!(holds(&world).is_empty());
    // The post writes, and says each time what holds the part.
    let gate = posting::verification_report(&world);
    assert!(gate.warnings.iter().any(|w| format!("{w:?}").contains("something that is not in the model holds the part")), "{:?}", gate.warnings);
    h.execute(&world, MoveFixture::new(&world, &name, at(-150.0, -150.0, -9.0)).expect("move"));
    assert_eq!(holds(&world).len(), 1);
}

#[test]
fn a_gap_between_fixtures_that_stand_on_each_other_is_said() {
    // "Seat again" takes the vise 2 mm up; the plate under it stays behind.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let vise = vise_on_raw(&world, &mut h, 12.0);
    let base = low_vise(12.0).base_height;
    let low = plate_at(&world, &mut h, -2.0 - base);
    op(&world, &mut h, "Outline", part(), contour(27.0, 13.0));
    let cmd = SeatFixture::new(&world, &vise).expect("seats");
    h.execute(&world, cmd);
    let says = |w: &str| w.contains("CamCraft does not check them yet") && w.contains("2.000 mm over") && w.contains(&low);
    let gate = posting::verification_report(&world);
    // #8329: the gap is a problem now, held by name until the user's word.
    let held = gate
        .problems
        .iter()
        .any(|p| p.contains("stands on nothing") && p.contains("2.000 mm over") && p.contains(&vise) && p.contains(&low));
    assert!(held, "{:?}", gate.problems);
    assert!(gate.warnings.iter().any(|w| says(&w.message)), "{:?}", gate.warnings);
    assert!(posting::post_setup_unwritten(&world).is_err());
    h.execute(&world, ConfirmFixtureGap::new(&world, &vise).expect("the user's word"));
    let posted = posting::post_setup_unwritten(&world).expect("posts");
    assert!(posted.warnings.iter().any(|w| says(w)), "{:?}", posted.warnings);
    h.execute(&world, MoveFixture::new(&world, &low, at(-150.0, -150.0, -base)).expect("up"));
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
}

#[test]
fn a_gap_word_does_not_unconfirm_a_seat_word() {
    // #8329 pre-read: the word that a gap is right is not a size of the
    // fixture. The seat check remembers the scene by every fixture's sizes;
    // confirming the gap under the plate must not change those sizes and
    // unconfirm the hang word, or the hold comes back.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let up = plate_at(&world, &mut h, -10.0);
    // A block whose top lies 2 mm under the plate's bottom (the plate spans
    // Z -29.05..-10, the block -51.05..-31.05), beside the part: it plays no
    // part in the seat, and the gap is the plate's alone.
    accessory(&world, &mut h, &block(20.0), at(90.0, 0.0, -51.05));
    op(&world, &mut h, "Back", SrcRef::Stock, face(27.0));
    let cmd = ConfirmHang::new(&world, &up).expect("the part hangs");
    h.execute(&world, cmd);
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
    h.execute(&world, ConfirmFixtureGap::new(&world, &up).expect("the user's word"));
    assert!(holds(&world).is_empty(), "the gap word unconfirmed the seat word: {:?}", holds(&world));
}

#[test]
fn bars_that_stand_past_the_part_carry_nothing() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let wide = Accessory::Parallels { height: 10.0, thickness: 3.0, length: 100.0, spacing: 60.0 };
    let name = accessory(&world, &mut h, &wide, at(0.0, 0.0, -10.0));
    let found = holds(&world);
    assert!(found.len() == 1 && found[0].fixture == name && found[0].what.contains("does not lie on it") && !found[0].seats(), "{found:?}");
}

fn warned(world: &World) -> Vec<String> {
    seat_check::findings(world).into_iter().filter(|f| f.level == Level::Unchecked).map(|f| f.text()).collect()
}

#[test]
fn a_clamp_on_the_part_does_not_end_the_hold_of_a_low_plate() {
    // Reader's E1: the toe on the part, the foot on the plate beside it.
    for kind in ["strap_clamp", "soft_jaw"] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        let name = plate_at(&world, &mut h, -2.0);
        let clamp = Accessory::default_of(kind).expect("kind");
        accessory(&world, &mut h, &clamp, at(25.0, 0.0, -2.0));
        let found = holds(&world);
        assert!(found.len() == 1 && found[0].fixture == name && near(found[0].up, 2.0), "{kind}: {:?}", seat_check::findings(&world));
        op(&world, &mut h, "Outline", part(), contour(27.0, -1.0));
        assert!(posting::post_setup_unwritten(&world).is_err(), "{kind}");
    }
}

#[test]
fn a_lower_carrier_beside_the_one_that_touches_is_said() {
    // Reader's E2: a block touches 1.5 mm of the edge, the plate is 2 mm low.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let cmd = InsertPlate::new(&world, &params, Some("Setup2"), PlatePlacement::At(at(-280.0, -150.0, -2.0))).expect("plate");
    let low = cmd.name().to_owned();
    h.execute(&world, cmd);
    // The plate ends at X 24.8; the block stands from X 30.5 on.
    accessory(&world, &mut h, &block(20.0), at(45.5, 0.0, -20.0));
    assert!(holds(&world).is_empty(), "{:?}", holds(&world));
    let said = warned(&world);
    assert!(said.len() == 1 && said[0].contains(&low) && said[0].contains("by 2.000 mm"), "{said:?}");
}

#[test]
fn right_stacks_say_nothing() {
    // Reader's E3: a vise with parallels on a plate, on a block on a plate,
    // and bars on a block on a plate.
    let base = low_vise(25.0).base_height;
    let flat = |height: f64| Accessory::Block { length: 220.0, width: 400.0, height };
    for block_under in [false, true] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        let cmd = InsertVise::new(&world, &low_vise(25.0), Some("Setup2"), VisePlacement::FitStock).expect("vise");
        let vise = cmd.name().to_owned();
        h.execute(&world, cmd);
        let par = Accessory::default_of("parallels").expect("parallels");
        let cmd = InsertAccessory::new(&world, &par, Some("Setup2"), AccessoryPlacement::UnderStockInVise { vise: vise.clone(), above: 8.0 }).expect("bars");
        h.execute(&world, cmd);
        let foot = pose(&world, &vise).z - base;
        let mut top = foot;
        if block_under {
            top -= 20.0;
            accessory(&world, &mut h, &flat(20.0), at(0.0, 0.0, top));
        }
        plate_at(&world, &mut h, top);
        assert!(seat_check::findings(&world).is_empty(), "block {block_under}: {:?}", seat_check::findings(&world));
    }
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let bars = Accessory::Parallels { height: 10.0, thickness: 3.0, length: 100.0, spacing: 30.0 };
    accessory(&world, &mut h, &bars, at(0.0, 0.0, -10.0));
    accessory(&world, &mut h, &flat(20.0), at(0.0, 0.0, -30.0));
    plate_at(&world, &mut h, -30.0);
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    // One of them 2 mm low is said.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    accessory(&world, &mut h, &bars, at(0.0, 0.0, -10.0));
    accessory(&world, &mut h, &flat(20.0), at(0.0, 0.0, -32.0));
    let said = warned(&world);
    assert!(said.iter().any(|w| w.contains("2.000 mm over")), "{said:?}");
}
