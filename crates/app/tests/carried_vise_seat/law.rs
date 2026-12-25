//! Classes of the seat law in a setup that takes over stock, each with a job
//! that posted: a confirmation for jaws that do not touch, and steel in the
//! stock beside a fixture that carries. The turned plate is in `table`.
//! Provenance: our own fixtures over plain clamping practice.

use super::*;

use camcraft_app::accessory::JawChuck;
use camcraft_app::commands::{ConfirmHang, MoveFixture, SetAccessory};

/// `shape` that nothing cut yet, turned over in Setup2 with a cut there, and the
/// height of its underside.
pub(super) fn turned_over(shape: StockShape) -> (World, History, f64) {
    let (world, mut h) = bare(None, Some(AlignPreset::FlipX), shape);
    activate(&world, &mut h, "Setup2");
    op(&world, &mut h, "Back", SrcRef::Stock, face(27.0));
    let low = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried").whole().expect("box").min.z;
    (world, h, low)
}

fn refused(world: &World) -> bool {
    posting::post_setup_unwritten(world).is_err()
}

/// A three-jaw chuck for a bar of 80, its jaws `high`, its face `under` the bar.
fn chucked(under: f64, high: f64) -> (World, History, String, JawChuck) {
    let (world, mut h, low) = turned_over(StockShape::Cylinder { diameter: 80.0, height: 29.0 });
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let mut c = c.gripping(80.0);
    (c.jaw_height, c.step_height, c.step_depth) = (high, 0.0, 0.0);
    let name = put(&world, &mut h, &Accessory::ThreeJawChuck(c), at(0.0, 0.0, low - under));
    (world, h, name, c)
}

#[test]
fn a_chuck_that_does_not_reach_the_part_has_no_confirmation() {
    // The face 40 under the bar, jaws 30 high: they end 10 mm under it.
    let (world, _, name, _) = chucked(40.0, 30.0);
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && found[0].hang.is_none(), "{found:?}");
    assert!(ConfirmHang::new(&world, &name).is_err() && refused(&world), "no jaw touches the bar");

    // The face 10 under it: the jaws hold 20 mm of the bar.
    let (world, mut h, name, c) = chucked(10.0, 30.0);
    let cmd = ConfirmHang::new(&world, &name).expect("the jaws hold it");
    h.execute(&world, cmd);
    assert!(of(&world, Level::Hold).is_empty(), "{:?}", seat_check::findings(&world));
    // Each size of the chuck ends the word.
    for (what, c) in [
        ("jaws 5 high, that end under the bar", JawChuck { jaw_height: 5.0, ..c }),
        ("other jaws, that still reach it", JawChuck { jaw_height: 25.0, ..c }),
        ("narrower jaws", JawChuck { jaw_width: c.jaw_width * 0.8, ..c }),
    ] {
        let cmd = SetAccessory::new(&world, &name, Accessory::ThreeJawChuck(c)).expect(what);
        h.execute(&world, cmd);
        assert!(of(&world, Level::Hold).len() == 1 && refused(&world), "{what}: {:?}", seat_check::findings(&world));
        assert!(h.undo(&world) && of(&world, Level::Hold).is_empty(), "{what}: and back");
    }
}

#[test]
fn a_mod_vise_under_the_part_has_no_confirmation() {
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let inch = 25.4;
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let (world, mut h, low) = turned_over(RAW);
    let corner = |z: f64| at(-3.5 * inch, -26.86 - fixed.face_offset - 2.5 * inch, z);
    let cmd = InsertPlate::new(&world, &params, Some("Setup2"), PlatePlacement::At(corner(low))).expect("plate");
    let plate = cmd.name().to_owned();
    h.execute(&world, cmd);
    let cmd = PlaceModVisePair::new(&world, &plate, &fixed, &adj, "C3", 0.0).expect("fits");
    h.execute(&world, cmd);
    assert!(of(&world, Level::Hold).is_empty(), "{:?}", seat_check::findings(&world));
    // The plate goes down with its blocks: under the part no word helps, round
    // it one does.
    let tall = fixed.jaw_height.min(adj.jaw_height);
    for (down, word) in [(tall + 10.0, false), (0.5 * tall, true)] {
        h.execute(&world, MoveFixture::new(&world, &plate, corner(low - down)).expect("down"));
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && found[0].hang.is_some() == word, "{down} under a pair {tall} high: {found:?}");
        assert_eq!(ConfirmHang::new(&world, &plate).is_ok(), word, "{down}");
        assert!(h.undo(&world));
    }
}

#[test]
fn soft_jaws_under_the_part_have_no_confirmation() {
    for (low, word) in [(25.0, false), (5.0, true)] {
        let (world, _, vise, _) = soft_vise(26.86, -low, 20.0, None);
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && found[0].fixture == vise && found[0].hang.is_some() == word, "{low}: {found:?}");
    }
}

/// Steel in the stock holds the post beside a block that carries: under the part,
/// and all inside it, where the #321 check does not read an uncut stock.
#[test]
fn steel_in_the_stock_is_held_whatever_else_carries_the_part() {
    let small = Accessory::Block { length: 20.0, width: 40.0, height: 20.0 };
    for (z, held) in [(0.0, false), (2.0, true), (25.0, true)] {
        let (world, mut h, low) = turned_over(RAW);
        put(&world, &mut h, &small, at(16.0, 0.0, low - 20.0));
        put(&world, &mut h, &small, at(-16.0, 0.0, low - 20.0 + z));
        assert_eq!(refused(&world), held, "{z} up: {:?}", posting::verification_gate(&world));
    }
}

/// The same once an operation of the first setup cut the stock.
#[test]
fn steel_all_inside_a_cut_stock_is_held_too() {
    for (z, held) in [(-20.0, false), (3.0, true)] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        op(&world, &mut h, "Back", SrcRef::Stock, face(27.0));
        put(&world, &mut h, &Accessory::Block { length: 20.0, width: 40.0, height: 20.0 }, at(16.0, 0.0, -20.0));
        put(&world, &mut h, &Accessory::Block { length: 20.0, width: 40.0, height: 20.0 }, at(-16.0, 0.0, z));
        assert_eq!(refused(&world), held, "{z}: {:?}", posting::verification_gate(&world));
    }
}

/// A nest that is cut right through carries nothing, also when the jaw stands
/// at the height of the underside.
#[test]
fn a_nest_cut_right_through_at_the_height_of_the_part_carries_nothing() {
    let (world, mut h, low) = plated(-2.0, 150.0);
    put(&world, &mut h, &soft(20.0, Some(nest(10.0, 20.0))), at(0.0, 10.0, 0.0));
    let found = of(&world, Level::Hold);
    assert!(found.iter().any(|f| f.fixture == low && near(f.up, 2.0)), "{:?}", seat_check::findings(&world));
}

/// An imported fixture alone, inside a stock that nothing cut yet.
#[test]
fn an_imported_fixture_alone_inside_an_uncut_stock_is_held() {
    let p = Point3::new;
    for (inside, held) in [(0.0, false), (3.0, true)] {
        let (world, mut h, low) = turned_over(RAW);
        import(&world, &mut h, "Stop", &[(p(32.0 - inside, -8.0, low + 5.0), p(60.0, 8.0, low + 20.0))]);
        let found = of(&world, Level::Hold);
        assert_eq!(found.iter().any(|f| f.fixture == "Stop"), held, "{inside}: {:?}", seat_check::findings(&world));
        assert_eq!(posting::post_setup_unwritten(&world).is_err(), held, "{inside}: {:?}", posting::verification_gate(&world));
    }
}
