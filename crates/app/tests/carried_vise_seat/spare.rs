//! #8461: which steel makes a vise with nothing in it a spare one. It must hold the
//! part without a vise, and touch the stock itself. Else the vise is held.
//! Provenance: our own fixtures over plain clamping practice.

use super::alone::{holds, vise_at};
use super::*;

use camcraft_app::accessory::JawChuck;
use camcraft_app::commands::{DeleteEntity, MoveFixture, SetModJaw};

const ROUND: StockShape = StockShape::Cylinder { diameter: 60.0, height: 29.0 };

fn held(world: &World, vise: &str) -> bool {
    holds(world).iter().any(|f| f.fixture == vise)
}

/// The vise is only named in the Issues card, and it does not stop the post.
fn spare(world: &World, vise: &str) -> bool {
    !held(world, vise) && of(world, Level::Note).iter().any(|f| f.fixture == vise)
}

fn solid(world: &World, h: &mut History, a: Point3, b: Point3) {
    import(world, h, "Steel", &[(a, b)]);
}

/// Three heights of the vise beside the part: right, and 2 and 10 mm low.
fn held_at_each_height(what: &str, make: impl Fn() -> (World, History, f64)) {
    for down in [0.0, 2.0, 10.0] {
        let (world, mut h, low) = make();
        let vise = vise_at(&world, &mut h, 300.0, 26.86, low - down);
        assert!(held(&world, &vise), "{what}, {down} low: {:?}", seat_check::findings(&world));
        assert!(posting::post_setup_unwritten(&world).is_err(), "{what}, {down} low: it posts");
    }
}

#[test]
fn soft_jaws_that_stay_at_the_part_do_not_excuse_their_vise() {
    for down in [0.0, 2.0, 10.0] {
        let (world, mut h, vise, _) = soft_vise(26.86, 0.0, 20.0, None);
        op(&world, &mut h, "Outline", part(), contour(27.0, 21.0));
        assert!(posting::post_setup_unwritten(&world).is_ok(), "in its place: {:?}", posting::verification_gate(&world));
        h.execute(&world, MoveFixture::new(&world, &vise, at(300.0, 51.86, -down)).expect("away"));
        h.execute(&world, GenerateOperation::new(&world, "Outline").expect("again"));
        assert!(held(&world, &vise), "{down} low: {:?}", seat_check::findings(&world));
        assert!(posting::post_setup_unwritten(&world).is_err(), "{down} low: it posts");
        if down == 0.0 {
            // Closed on the part, its jaws would stand in the soft jaws.
            assert!(SeatFixture::new(&world, &vise).is_err(), "{:?}", holds(&world));
        }
    }
}

#[test]
fn steel_in_an_empty_corner_of_the_box_of_a_round_stock_is_no_holder() {
    let p = Point3::new;
    held_at_each_height("a block", || {
        let (world, mut h, low) = law::turned_over(ROUND);
        put(&world, &mut h, &Accessory::Block { length: 6.0, width: 6.0, height: 20.0 }, at(-26.0, -26.0, low));
        (world, h, low)
    });
    held_at_each_height("a mesh", || {
        let (world, mut h, low) = law::turned_over(ROUND);
        solid(&world, &mut h, p(-29.0, -29.0, low), p(-23.0, -23.0, low + 20.0));
        (world, h, low)
    });
}

/// The rows that stay: what touches the stock and can hold it leaves the vise spare.
#[test]
fn a_clamp_on_the_stock_or_on_its_round_face_leaves_the_vise_spare() {
    let p = Point3::new;
    let clamps = [("on top", RAW, p(20.0, -8.0, 29.0), p(80.0, 8.0, 35.0)), ("on the round face", ROUND, p(30.0, -8.0, 0.0), p(50.0, 8.0, 20.0)), ("on a round top", ROUND, p(15.0, -8.0, 29.0), p(80.0, 8.0, 35.0))];
    for (what, shape, a, b) in clamps {
        for (off, spare_one) in [(0.0, true), (0.5, false)] {
            let (world, mut h, low) = law::turned_over(shape.clone());
            // Off the stock: up for a clamp on top, to the side for the other.
            let (dx, dz) = if what == "on the round face" { (off, low) } else { (0.0, low + off) };
            solid(&world, &mut h, p(a.x + dx, a.y, a.z + dz), p(b.x + dx, b.y, b.z + dz));
            let vise = vise_at(&world, &mut h, 300.0, 26.86, low);
            assert_eq!(spare(&world, &vise), spare_one, "{what}, {off} off: {:?}", seat_check::findings(&world));
            assert_eq!(held(&world, &vise), !spare_one, "{what}, {off} off");
        }
    }
}

#[test]
fn a_slab_that_does_not_touch_the_part_leaves_the_vise_held() {
    let p = Point3::new;
    for under in [0.0, 5.0, 60.0, 300.0] {
        for down in [0.0, 2.0] {
            let (world, mut h, low) = law::turned_over(RAW);
            solid(&world, &mut h, p(-60.0, -60.0, low - under - 20.0), p(60.0, 60.0, low - under));
            let vise = vise_at(&world, &mut h, 300.0, 26.86, low - down);
            assert_eq!(held(&world, &vise), under > 0.0, "{under} under, vise {down} low: {:?}", seat_check::findings(&world));
        }
    }
}

/// Main holds a vise at a wrong height with only a clamp in the setup: that stays.
#[test]
fn a_strap_clamp_excuses_a_vise_at_the_right_height_only() {
    for (off, down, holds) in [(0.0, 0.0, false), (0.5, 0.0, true), (0.0, 2.0, true)] {
        let (world, mut h, low) = law::turned_over(RAW);
        let clamp = Accessory::default_of("strap_clamp").expect("kind");
        let Accessory::StrapClamp { clamp_height, .. } = clamp else { panic!("clamp") };
        put(&world, &mut h, &clamp, at(20.0, 0.0, low + 29.0 - clamp_height + off));
        let vise = vise_at(&world, &mut h, 300.0, 26.86, low - down);
        assert_eq!(held(&world, &vise), holds, "{off} off, vise {down} low: {:?}", seat_check::findings(&world));
    }
}

/// #8363, #8626: a lying bar that was cut is judged exactly. Steel that touches its
/// side can hold the part, so the empty vise is only named; steel that stands off it
/// by less than a grid cell holds nothing.
#[test]
fn steel_beside_a_cut_lying_bar_excuses_the_vise_only_when_it_touches() {
    let p = Point3::new;
    for (off, holds) in [(0.0, false), (0.05, true), (1.0, true)] {
        let (world, mut h, vise) = seen::flat_on_a_bar(-11.5, 60.0);
        h.execute(&world, MoveFixture::new(&world, &vise, at(300.0, 30.0, -11.5)).expect("away"));
        solid(&world, &mut h, p(-10.0, 30.0 + off, 5.0), p(10.0, 50.0, 20.0));
        assert_eq!(held(&world, &vise), holds, "{off} off: {:?}", seat_check::findings(&world));
        assert_eq!(spare(&world, &vise), !holds, "{off} off: {:?}", seat_check::findings(&world));
    }
}

/// A block that was cut and then tilted is read to a grid cell. Steel beside it can
/// stand off it by that much, and nothing asks for a look at it: it excuses no vise.
#[test]
fn a_clamp_at_a_stock_that_is_read_to_a_cell_does_not_excuse_the_vise() {
    let p = Point3::new;
    // The side edge of the block: 26.86 and 13.5 from its middle, turned by 30 degrees.
    let side = 26.86 * 0.75_f64.sqrt() + 13.5 * 0.5;
    for off in [0.0, 1.0] {
        let (world, mut h, low) = alone::tilted();
        solid(&world, &mut h, p(-10.0, side + off, low), p(10.0, side + 20.0, low + 40.0));
        let vise = vise_at(&world, &mut h, 300.0, 26.86, low);
        let found = holds(&world);
        assert!(found.len() == 1 && found[0].fixture == vise && found[0].what.contains("read to"), "{off} off: {found:?}");
    }
}

/// Each kind that carries on a known top: touching, and 5 mm lower.
#[test]
fn a_carrier_counts_only_when_it_touches() {
    let bars = Accessory::Parallels { height: 25.0, thickness: 3.0, length: 100.0, spacing: 30.0 };
    let step = Accessory::StepBlock { steps: 1, rise: 20.0, run: 40.0, width: 40.0 };
    for (what, a, tall) in [("a block", block(20.0), 20.0), ("parallels", bars, 25.0), ("a step block", step, 20.0)] {
        for (under, holds) in [(0.0, false), (5.0, true)] {
            let (world, mut h, low) = law::turned_over(RAW);
            put(&world, &mut h, &a, at(0.0, 0.0, low - tall - under));
            let vise = vise_at(&world, &mut h, 300.0, 26.86, low);
            assert_eq!(held(&world, &vise), holds, "{what}, {under} under: {:?}", seat_check::findings(&world));
        }
    }
}

/// #8581: a step block carries only from below (`Below`) and a strap clamp presses
/// only from above (`Above`). Touching a vertical side of the stock at X 32 leaves
/// the parked vise held and stops the post.
#[test]
fn steel_that_touches_only_a_side_does_not_excuse_the_vise() {
    type Placed<'a> = (&'a Accessory, f64, f64);
    let step = Accessory::StepBlock { steps: 1, rise: 20.0, run: 40.0, width: 40.0 };
    let clamp = Accessory::default_of("strap_clamp").expect("kind");
    let cases: [(&str, &[Placed<'_>]); 3] = [
        ("a step block on the side", &[(&step, 52.0, -20.0)]),
        ("a strap clamp on the side", &[(&clamp, 32.0, 0.0)]),
        ("a step block and a strap clamp on the side", &[(&step, 52.0, -20.0), (&clamp, 32.0, 0.0)]),
    ];
    for (what, placed) in cases {
        let (world, mut h, low) = law::turned_over(RAW);
        for &(a, x, y) in placed {
            put(&world, &mut h, a, at(x, y, low));
        }
        let vise = vise_at(&world, &mut h, 300.0, 26.86, low);
        assert!(held(&world, &vise), "{what}: {:?}", seat_check::findings(&world));
        assert!(!spare(&world, &vise), "{what}: treated as spare");
        assert!(posting::post_setup_unwritten(&world).is_err(), "{what}: it posts");
    }
}

#[test]
fn a_chuck_counts_only_with_the_bar_in_it() {
    let bar = StockShape::Cylinder { diameter: 80.0, height: 29.0 };
    for (x, holds) in [(0.0, false), (-300.0, true)] {
        let (world, mut h, low) = law::turned_over(bar.clone());
        let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
        let mut c: JawChuck = c.gripping(80.0);
        (c.step_height, c.step_depth) = (0.0, 0.0);
        put(&world, &mut h, &Accessory::ThreeJawChuck(c), at(x, 0.0, low));
        let vise = vise_at(&world, &mut h, 300.0, 40.0, low);
        assert_eq!(held(&world, &vise), holds, "chuck at {x}: {:?}", seat_check::findings(&world));
    }
}

/// The plate stands 5 mm under the part: only the blocks touch it. Two of them grip,
/// and one of them is a stop.
#[test]
fn one_block_of_a_mod_vise_holds_nothing() {
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let params = plate::preset("12 x 12 in").expect("preset").params();
    for (blocks, holds) in [(2, false), (1, true)] {
        let (world, mut h, low) = law::turned_over(RAW);
        let corner = |z: f64| at(-3.5 * 25.4, -26.86 - fixed.face_offset - 2.5 * 25.4, z);
        let cmd = InsertPlate::new(&world, &params, Some("Setup2"), PlatePlacement::At(corner(low))).expect("plate");
        let plate = cmd.name().to_owned();
        h.execute(&world, cmd);
        let cmd = PlaceModVisePair::new(&world, &plate, &fixed, &adj, "C3", 0.0).expect("fits");
        let second = cmd.names().1.to_owned();
        h.execute(&world, cmd);
        h.execute(&world, MoveFixture::new(&world, &plate, corner(low - 5.0)).expect("down"));
        if blocks == 1 {
            h.execute(&world, DeleteEntity::new(&world, &second).expect("one block"));
        }
        let vise = vise_at(&world, &mut h, 300.0, 26.86, low);
        let found = seat_check::findings(&world);
        assert_eq!(held(&world, &vise), holds, "{blocks} blocks: {found:?}");
        let under = found.iter().find(|f| f.fixture == plate).expect("the plate is held");
        assert_eq!(under.hang.is_none(), holds, "{blocks} blocks, 'Part hangs here': {under:?}");
    }
}

/// Mod vise blocks 6 in apart, so that they stand clear of each other, on a plate that is
/// `under` a stock 300 long: at each hole a whole pair, or only its fixed block.
struct Blocks {
    world: World,
    h: History,
    low: f64,
    plate: String,
    /// The adjustable blocks that stay.
    adjustable: Vec<String>,
}

fn blocks(under: f64, holes: &[&str], pairs: bool) -> Blocks {
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let (world, mut h, low) = law::turned_over(StockShape::Box { dx: 300.0, dy: 53.72, dz: 60.0 });
    let corner = |z: f64| at(-6.0 * 25.4, -26.86 - fixed.face_offset - 2.5 * 25.4, z);
    let cmd = InsertPlate::new(&world, &params, Some("Setup2"), PlatePlacement::At(corner(low))).expect("plate");
    let plate = cmd.name().to_owned();
    h.execute(&world, cmd);
    let mut adjustable = Vec::new();
    for hole in holes {
        let cmd = PlaceModVisePair::new(&world, &plate, &fixed, &adj, hole, 0.0).expect("fits");
        let second = cmd.names().1.to_owned();
        h.execute(&world, cmd);
        if pairs {
            adjustable.push(second);
        } else {
            h.execute(&world, DeleteEntity::new(&world, &second).expect("drop adjustable"));
        }
    }
    if under != 0.0 {
        h.execute(&world, MoveFixture::new(&world, &plate, corner(low - under)).expect("down"));
    }
    Blocks { world, h, low, plate, adjustable }
}

const NO_GRIP: &str = "they do not grip it";

/// #8580: two fixed blocks on the same side of the stock are two stops, not a grip.
/// The parked vise stays held and the plate is refused without offering "Part hangs here".
#[test]
fn two_blocks_on_the_same_side_do_not_count_as_a_grip() {
    for (pairs, grips) in [(false, false), (true, true)] {
        let Blocks { world, mut h, low, plate, .. } = blocks(5.0, &["C3", "C9"], pairs);
        let vise = vise_at(&world, &mut h, 500.0, 26.86, low);
        let found = seat_check::findings(&world);
        assert_eq!(held(&world, &vise), !grips, "pairs {pairs}, the parked vise: {found:?}");
        let under = found.iter().find(|f| f.fixture == plate).expect("plate held");
        assert_eq!(under.hang.is_some(), grips, "pairs {pairs}, 'Part hangs here': {under:?}");
        assert_eq!(under.what.contains(NO_GRIP), !grips, "pairs {pairs}: {under:?}");
        assert!(posting::post_setup_unwritten(&world).is_err(), "pairs {pairs}: a gap under the part must not post");
    }
}

/// A plate at the stock carries the part. Fixed blocks on one side are then its
/// locating stops: the setup posts. "Seat on the stock" gets there from a gap.
#[test]
fn stops_on_a_plate_that_carries_the_part_post() {
    for (holes, pairs) in [(&[][..], false), (&["C3"], false), (&["C3", "C9"], false), (&["C3", "C9"], true)] {
        let Blocks { world, .. } = blocks(0.0, holes, pairs);
        assert!(holds(&world).is_empty(), "{holes:?}, pairs {pairs}: {:?}", holds(&world));
        let post = posting::post_setup_unwritten(&world);
        assert!(post.is_ok(), "{holes:?}, pairs {pairs}: {:?}", posting::verification_gate(&world));
    }
    let Blocks { world, mut h, plate, .. } = blocks(5.0, &["C3", "C9"], false);
    assert!(posting::post_setup_unwritten(&world).is_err(), "5 mm under the part");
    let cmd = SeatFixture::new(&world, &plate).expect("the plate goes up to the stock");
    h.execute(&world, cmd);
    assert!(posting::post_setup_unwritten(&world).is_ok(), "seated: {:?}", posting::verification_gate(&world));
}

/// Two whole pairs whose adjustable blocks stand off the stock: the opposite blocks are
/// there, so the finding names their gaps only, and the way out is to fit them again.
#[test]
fn adjustable_blocks_that_stand_off_the_stock_are_named_by_their_gap() {
    for under in [0.0, 5.0] {
        let Blocks { world, mut h, plate, adjustable, .. } = blocks(under, &["C3", "C9"], true);
        for name in &adjustable {
            let jaw = fixture::def_of(&world, &model::find_by_name(&world, name).expect(name)).and_then(|d| d.mod_jaw).expect("jaw");
            let slide = jaw.slide - 3.0;
            h.execute(&world, SetModJaw::new(&world, name, jaw.with_slide(slide)).expect("backed off"));
        }
        let found = holds(&world);
        let plate = found.iter().find(|f| f.fixture == plate).expect("plate held");
        assert_eq!(plate.what.matches("stands 3.000 mm off the stock").count(), 2, "{under} under: {plate:?}");
        assert!(!plate.what.contains(NO_GRIP) && plate.refusal.is_none() && plate.hang.is_none(), "{under} under: {plate:?}");
    }
}

/// "Seat on the stock" turns a skew vise to the sides of the stock.
#[test]
fn a_vise_at_30_degrees_is_seated_square_to_the_stock() {
    for deg in [30.0_f64, 60.0, 90.0, -30.0, 200.0] {
        // A stock that was cut: the gate reads the depth of each jaw in it.
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        op(&world, &mut h, "Outline", part(), contour(27.0, 13.0));
        let low = 0.0;
        let vise = vise_at(&world, &mut h, 300.0, 26.86, low);
        let to = Location { pos: Point3::new(300.0, 26.86, low), rot: quat_from_axis_angle(2, deg.to_radians()) };
        h.execute(&world, MoveFixture::new(&world, &vise, to).expect("turn"));
        assert!(held(&world, &vise), "{deg}");
        let cmd = SeatFixture::new(&world, &vise).expect("seats");
        h.execute(&world, cmd);
        assert!(seat_check::findings(&world).is_empty(), "{deg}: {:?}", seat_check::findings(&world));
        let gate = posting::verification_gate(&world);
        assert!(gate.is_empty(), "{deg}: {gate:?}");
        assert!(h.undo(&world) && held(&world, &vise), "one undo step");
    }
}

/// Plain soft jaws on a floor of 0.2 mm, the part 5 mm behind it; and on the part.
#[test]
fn soft_jaws_on_a_thin_floor_are_named() {
    for (floor, face, said) in [(0.2, 30.0, true), (0.95, 30.0, true), (2.5, 30.0, false), (-0.5, 25.0, false)] {
        let (world, mut h) = skin::milled(floor, None);
        let all = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried").whole().expect("box");
        let (mid, low) = (0.5 * (all.min.y + all.max.y), all.min.z);
        let p = low_vise(10.0).with_opening(2.0 * (face + 25.0));
        h.execute(&world, InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(at(0.0, mid + face + 25.0, low))).expect("vise"));
        put(&world, &mut h, &soft(10.0, None), at(0.0, mid + face, low));
        put(&world, &mut h, &soft(10.0, None), Location { pos: Point3::new(0.0, mid - face, low), rot: quat_from_axis_angle(2, std::f64::consts::PI) });
        let found = seat_check::findings(&world);
        let numbers = [format!("the jaws hold {floor:.3} mm of steel"), "the part stands 5.000 mm off them".to_owned()];
        let named = found.len() == 1 && found[0].by_eye() && numbers.iter().all(|n| found[0].what.contains(n));
        assert!(if said { named } else { found.is_empty() }, "floor {floor}: {found:?}");
    }
}
