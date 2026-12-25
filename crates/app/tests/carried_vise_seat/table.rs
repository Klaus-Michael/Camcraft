//! #8305: arrangements of plates, vises, jaws and clamps under a part of a
//! carried setup, each with what the seat check says of it. The part is 60 x
//! 48 x 27 in a 64 x 53.72 x 29 block, faced and turned over: its real seat is
//! Z 0, where the raw block started at Z -2.
//! Provenance: our own fixtures over plain clamping practice.

use super::*;

#[derive(Clone, Copy, Debug)]
enum Says {
    Nothing,
    /// A warning with these words, and no hold.
    Warns(&'static str),
    /// The same, and nowhere the second words.
    WarnsWithout(&'static str, &'static str),
    /// The post is held, with these words.
    Holds(&'static str),
}
use Says::{Holds, Nothing, Warns, WarnsWithout};

type Job = (World, History);

const SQUARE: StockShape = StockShape::Box { dx: 80.0, dy: 80.0, dz: 29.0 };
const BAR: StockShape = StockShape::Cylinder { diameter: 80.0, height: 29.0 };

fn faced() -> Job {
    job(false, Some(AlignPreset::FlipX))
}

fn vise_in(j: &mut Job, p: &ViseParams, to: Location) {
    let cmd = InsertVise::new(&j.0, p, Some("Setup2"), VisePlacement::At(to)).expect("vise");
    j.1.execute(&j.0, cmd);
}

fn plate_in(j: &mut Job, x: f64, y: f64, z: f64) {
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let cmd = InsertPlate::new(&j.0, &params, Some("Setup2"), PlatePlacement::At(at(x, y, z))).expect("plate");
    j.1.execute(&j.0, cmd);
}

fn add(j: &mut Job, a: &Accessory, to: Location) {
    put(&j.0, &mut j.1, a, to);
}

fn turned(face: f64, z: f64) -> Location {
    Location { pos: Point3::new(0.0, -face, z), rot: quat_from_axis_angle(2, std::f64::consts::PI) }
}

/// A box fixture with `lost` facets missing.
fn mesh(j: &mut Job, a: Point3, b: Point3, lost: usize) {
    let mut t = cube(a, b).facets.to_vec();
    t.truncate(t.len() - lost);
    j.1.execute(&j.0, ImportModel::from_mesh("My vise", Mesh::from_facets(t)));
    j.1.execute(&j.0, TagFixture::new(&j.0, "My vise", Some("Setup2")).expect("tag"));
}

/// Two blocks under the part, the first `height` high and the other 20.
fn two_blocks(height: f64) -> Job {
    let mut j = faced();
    add(&mut j, &Accessory::Block { length: 20.0, width: 40.0, height }, at(-16.0, 0.0, -20.0));
    add(&mut j, &Accessory::Block { length: 20.0, width: 40.0, height: 20.0 }, at(16.0, 0.0, -20.0));
    j
}

/// A square subplate of 100 at 45 degrees with its corner hole at (`x`, `x`), its
/// top at the part, and a block 2 mm lower under the middle of the part. The box
/// round the plate is far wider than the plate.
fn turned_plate(x: f64) -> Job {
    let mut j = faced();
    let plate = Accessory::RotarySubplate { length: 100.0, width: 100.0, thickness: 10.0, bore_spacing: 50.0, bore_x: 25.0, bore_y: 50.0, bore_diameter: 10.0 };
    let to = Location { pos: Point3::new(x, x, -10.0), rot: quat_from_axis_angle(2, std::f64::consts::FRAC_PI_4) };
    add(&mut j, &plate, to);
    add(&mut j, &Accessory::Block { length: 10.0, width: 10.0, height: 18.0 }, at(20.0, 0.0, -20.0));
    j
}

fn soft_vise_low(low: f64) -> Job {
    let (world, h, _, _) = soft_vise(26.86, -low, 20.0, None);
    (world, h)
}

/// Normal jobs in a stock that nothing cut yet, with steel `hair` in it: what a
/// modelled size or a sum of lengths leaves.
fn uncut_in_imported_jaws(hair: f64) -> Job {
    let (world, mut h, low) = law::turned_over(RAW);
    let (p, y) = (Point3::new, 26.86 - hair);
    let bed = (p(-60.0, -90.0, low - 40.0), p(60.0, 90.0, low + hair));
    let jaws = [(p(-60.0, y, low - 40.0), p(60.0, 90.0, low + 15.0)), (p(-60.0, -90.0, low - 40.0), p(60.0, -y, low + 15.0))];
    import(&world, &mut h, "My vise", &[bed, jaws[0], jaws[1]]);
    (world, h)
}

fn uncut_in_soft_jaws(hair: f64) -> Job {
    let (world, h, low) = law::turned_over(RAW);
    let (mut j, face) = ((world, h), 26.86 - hair);
    vise_in(&mut j, &low_vise(20.0).with_opening(2.0 * (face + 25.0)), at(0.0, face + 25.0, low));
    add(&mut j, &soft(20.0, None), at(0.0, face, low));
    add(&mut j, &soft(20.0, None), turned(face, low));
    j
}

fn uncut_on_parallels(hair: f64) -> Job {
    let (world, h, low) = law::turned_over(RAW);
    let mut j = (world, h);
    vise_in(&mut j, &low_vise(25.0).with_opening(53.72), at(0.0, 26.86, low - 7.0));
    add(&mut j, &bars(7.0 + hair, 47.72), at(0.0, 0.0, low - 7.0));
    j
}

/// `shape`, uncut, in the chuck of `kind` that grips 80, its face `under` the stock.
fn uncut_in_a_chuck(shape: StockShape, kind: &str, under: f64) -> Job {
    let (world, h, low) = law::turned_over(shape);
    let mut j = (world, h);
    add(&mut j, &real_bodies::on_80(kind), at(0.0, 0.0, low - under));
    j
}

/// A vise 300 beside the part; with 1 a plate under it, 2 a clamp on it, 3 a right vise.
fn beside(what: u32) -> Job {
    let mut j = faced();
    vise_in(&mut j, &low_vise(12.0).with_opening(53.72), at(300.0, 26.86, 0.0));
    match what {
        1 => plate_in(&mut j, -150.0, -150.0, 0.0),
        2 => mesh(&mut j, Point3::new(20.0, -8.0, 27.0), Point3::new(80.0, 8.0, 35.0), 0),
        3 => vise_in(&mut j, &low_vise(12.0).with_opening(53.72), at(0.0, 26.86, 0.0)),
        _ => {}
    }
    j
}

/// A vise with nothing between its jaws, the body of one jaw in the stock.
fn a_jaw_of_a_spare_vise() -> Job {
    let (world, h, low) = law::turned_over(RAW);
    let mut j = (world, h);
    vise_in(&mut j, &low_vise(12.0).with_opening(53.72), at(0.0, -27.0, low));
    // Something else carries the part.
    plate_in(&mut j, -150.0, -150.0, low);
    j
}

/// A vise round the middle of the part, `open` wide with its floor at `z`.
fn one_vise(open: f64, z: f64) -> Job {
    let mut j = faced();
    vise_in(&mut j, &low_vise(12.0).with_opening(open), at(0.0, 0.5 * open, z));
    j
}

/// The sides milled to Y +-24; a soft jaw at +Y, the bare jaw `off` from the part.
fn one_soft_jaw(off: f64) -> Job {
    let mut j = job(true, Some(AlignPreset::FlipX));
    vise_in(&mut j, &low_vise(20.0).with_opening(73.0 + off), at(0.0, 49.0, 0.0));
    add(&mut j, &soft(20.0, None), at(0.0, 24.0, 0.0));
    j
}

/// Two nest jaws, the floor of the nest right, each jaw `out` from its place.
fn nest_jaws(out: f64, clearance: f64) -> Job {
    let (mut j, f) = (faced(), 10.0 + out);
    vise_in(&mut j, &low_vise(20.0).with_opening(2.0 * (f + 25.0)), at(0.0, f + 25.0, -30.0));
    let jaw = soft(40.0, Some(Nest { clearance, ..nest(10.0, 10.0) }));
    add(&mut j, &jaw, at(0.0, f, -30.0));
    add(&mut j, &jaw, turned(f, -30.0));
    j
}

/// One nest jaw in its place, the bare jaw `off` from the part. The jaws reach
/// over the nest floor.
fn one_nest_jaw(off: f64) -> Job {
    let mut j = faced();
    vise_in(&mut j, &low_vise(40.0).with_opening(61.86 + off), at(0.0, 35.0, -30.0));
    add(&mut j, &soft(40.0, Some(nest(10.0, 10.0))), at(0.0, 10.0, -30.0));
    j
}

/// Two nest jaws with half a bore each, for a bar of diameter 60, `out` from their place.
fn bored_jaws(out: f64) -> Job {
    let (world, h) = bare(
        Some(cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 27.0))),
        Some(AlignPreset::FlipX),
        StockShape::Cylinder { diameter: 60.0, height: 27.0 },
    );
    let (mut j, f) = ((world, h), 5.0 + out);
    activate(&j.0, &mut j.1, "Setup2");
    vise_in(&mut j, &low_vise(20.0).with_opening(2.0 * (f + 35.0)), at(0.0, f + 35.0, -30.0));
    let bore = Nest { shape: NestShape::Circle { diameter: 60.0, centre: [0.0, -5.0] }, depth: 10.0, clearance: 0.0 };
    let jaw = Accessory::SoftJaw { width: 100.0, height: 40.0, thickness: 35.0, spec: JawSpec { nest: Some(bore), ..JawSpec::default() } };
    add(&mut j, &jaw, at(0.0, f, -30.0));
    add(&mut j, &jaw, turned(f, -30.0));
    j
}

/// A block of `height` in the vise under the part; the vise floor at `floor`.
fn block_in_the_vise(height: f64, floor: f64) -> Job {
    let mut j = faced();
    vise_in(&mut j, &low_vise(25.0).with_opening(53.72), at(0.0, 26.86, floor));
    add(&mut j, &Accessory::Block { length: 60.0, width: 40.0, height }, at(0.0, 0.0, floor));
    j
}

fn bars(height: f64, spacing: f64) -> Accessory {
    Accessory::Parallels { height, thickness: 3.0, length: 100.0, spacing }
}

/// A vise with a pair of 7 and a pair of 5 mm in it.
fn two_pairs(floor: f64) -> Job {
    let mut j = faced();
    vise_in(&mut j, &low_vise(25.0).with_opening(53.72), at(0.0, 26.86, floor));
    add(&mut j, &bars(7.0, 47.72), at(0.0, 0.0, floor));
    add(&mut j, &bars(5.0, 20.0), at(0.0, 0.0, floor));
    j
}

/// Two narrow vises side by side, the second at `z`.
fn two_vises(z: f64) -> Job {
    let mut p = low_vise(12.0).with_opening(53.72);
    (p.jaw_width, p.width) = (20.0, 20.0);
    let mut j = faced();
    vise_in(&mut j, &p, at(-18.0, 26.86, 0.0));
    vise_in(&mut j, &p, at(18.0, 26.86, z));
    j
}

/// An imported vise under the part, on a plate 60 lower.
fn imported_vise(lost: usize) -> Job {
    let mut j = faced();
    plate_in(&mut j, -150.0, -150.0, -60.0);
    mesh(&mut j, Point3::new(-40.0, -60.0, -60.0), Point3::new(40.0, 60.0, 0.0), lost);
    j
}

/// An imported clamp whose foot is `hair` under the piece, on a low plate.
fn foot_under(hair: f64) -> Job {
    let mut j = faced();
    plate_in(&mut j, -150.0, -150.0, -2.0);
    mesh(&mut j, Point3::new(32.0 - hair, -8.0, -2.0), Point3::new(70.0, 8.0, -0.5), 0);
    j
}

/// A stepped underside: the rim 15 over the core. A plate at `plate` under the
/// core's edge, a block with its top at `rim` under the rim.
fn stepped(plate: f64, rim: f64) -> Job {
    let mut j = faced();
    activate(&j.0, &mut j.1, "Setup1");
    op(&j.0, &mut j.1, "Sides", part(), contour(27.0, 12.0));
    activate(&j.0, &mut j.1, "Setup2");
    plate_in(&mut j, -150.0, 24.0 - 304.8, plate);
    add(&mut j, &Accessory::Block { length: 60.0, width: 2.0, height: 20.0 }, at(0.0, 25.8, rim - 20.0));
    j
}

#[test]
fn each_arrangement_is_silent_a_warning_or_a_hold() {
    let plate = |z: f64| {
        let mut j = faced();
        plate_in(&mut j, -150.0, -150.0, z);
        j
    };
    let table: Vec<(&str, Job, Says)> = vec![
        ("a right plate", plate(0.0), Nothing),
        ("a plate at the raw block", plate(-2.0), Holds("2.000 mm over its top")),
        ("the part 2 in the plate", plate(2.0), Holds("2.000 mm under its top")),
        ("a block 2 in the part, beside one that carries it", two_blocks(22.0), Holds("2.000 mm under its top")),
        ("two blocks of one height", two_blocks(20.0), Nothing),
        ("a turned plate beside the part, a low block under it", turned_plate(-92.677_67), Holds("2.000 mm over its top")),
        ("a turned plate under the part, a low block beside it", turned_plate(-20.0), Warns("by 2.000 mm")),
        ("soft jaws that end under the part", soft_vise_low(25.0), Holds("25.000 mm over")),
        ("an uncut stock in an imported vise", uncut_in_imported_jaws(0.0), Warns("not checked")),
        ("the same, its jaws a hair in the stock", uncut_in_imported_jaws(0.001), Warns("not checked")),
        ("the same in one mesh with a known error", real_bodies::in_one_mesh(0.0, Some(0.01)), WarnsWithout("not checked", "its mesh is known to")),
        ("the same, its jaws in the stock by less than that error", real_bodies::in_one_mesh(0.05, Some(0.1)), WarnsWithout("not checked", "its mesh is known to")),
        ("the same with an error of 0.2", real_bodies::in_one_mesh(0.05, Some(0.2)), Warns("its mesh is known to 0.200 mm only")),
        ("the same, its jaws 3 in the stock", real_bodies::in_one_mesh(3.0, Some(0.01)), Holds("a part of it stands inside")),
        ("the same, its jaws 0.3 in the stock with an error of 0.5", real_bodies::in_one_mesh(0.3, Some(0.5)), Warns("its mesh is known to 0.500 mm only")),
        ("the same, and nobody knows its error", real_bodies::in_one_mesh(0.0, Some(model_fidelity::UNKNOWN_MM)), Warns("nobody knows how exact")),
        ("a jaw of a spare vise in an uncut stock", a_jaw_of_a_spare_vise(), Holds("a part of it stands inside")),
        ("a square block in a three-jaw chuck", uncut_in_a_chuck(SQUARE, "three_jaw_chuck", 0.0), Holds("not round where the jaws are")),
        ("the same, the block over its seat", uncut_in_a_chuck(SQUARE, "three_jaw_chuck", 10.0), Holds("not round where the jaws are")),
        ("a square block in a four-jaw chuck", uncut_in_a_chuck(SQUARE, "four_jaw_chuck", 0.0), Nothing),
        ("a bar in a three-jaw chuck", uncut_in_a_chuck(BAR, "three_jaw_chuck", 0.0), Nothing),
        ("no workholding at all", faced(), Nothing),
        ("a vise 300 beside the part, alone", beside(0), Holds("nothing else holds the part")),
        ("the same, a plate under the part", beside(1), Warns("it holds nothing")),
        ("the same, a clamp on the part", beside(2), Warns("it holds nothing")),
        ("the same, another vise has the part", beside(3), Warns("it holds nothing")),
        ("a plate 2 low, nothing grips the part", plate(-2.0), Holds("something which is not in the model")),
        ("an uncut stock in soft jaws", uncut_in_soft_jaws(0.0), Nothing),
        ("the same, the soft jaws a hair in the stock", uncut_in_soft_jaws(0.001), Nothing),
        ("an uncut stock on parallels of the exact height", uncut_on_parallels(0.0), Nothing),
        ("the same, the parallels a hair too high", uncut_on_parallels(0.001), Nothing),
        ("the same, the parallels 2 too high", uncut_on_parallels(2.0), Holds("2.000 mm under the top of the parallels")),
        ("a right vise", one_vise(53.72, 0.0), Nothing),
        ("2 of air over the vise floor", one_vise(53.72, -2.0), Holds("2.000 mm over its floor")),
        ("the part 2 in the vise floor", one_vise(53.72, 2.0), Holds("2.000 mm under the top of its floor")),
        ("jaws 2 off on each side", one_vise(57.72, 0.0), Holds("a jaw stands 2.000 mm off the stock")),
        ("jaws 2 in on each side", one_vise(49.72, 0.0), Holds("a jaw stands 2.000 mm in the stock")),
        ("one soft jaw, the bare jaw touches", one_soft_jaw(0.0), Nothing),
        ("one soft jaw, the bare jaw 2.86 off", one_soft_jaw(2.86), Holds("2.860 mm off the stock")),
        ("one soft jaw, the bare jaw 30 off", one_soft_jaw(30.0), Holds("30.000 mm off the stock")),
        ("two nest jaws in place", nest_jaws(0.0, 0.0), Nothing),
        ("two nest jaws with play", nest_jaws(0.0, 0.2), Nothing),
        ("two nest jaws 5 too far out", nest_jaws(5.0, 0.0), Holds("5.000 mm off the stock")),
        ("two nest jaws 1 too far out, with play", nest_jaws(1.0, 0.2), Holds("1.000 mm off the stock")),
        ("two bored jaws round a bar", bored_jaws(0.0), Nothing),
        ("two bored jaws 1 too far out", bored_jaws(1.0), Holds("1.000 mm off the stock")),
        ("one nest jaw, the bare jaw touches", one_nest_jaw(0.0), Nothing),
        ("one nest jaw, the bare jaw 20 off", one_nest_jaw(20.0), Holds("20.000 mm off the stock")),
        ("a block in the vise for parallels", block_in_the_vise(10.0, -10.0), Nothing),
        ("a block in the vise, all at the raw block", block_in_the_vise(10.0, -12.0), Holds("2.000 mm over the block")),
        ("two pairs of parallels", two_pairs(-7.0), Nothing),
        ("two pairs, the vise 2 too high", two_pairs(-5.0), Holds("2.000 mm under the top of the parallels")),
        ("two vises", two_vises(0.0), Nothing),
        ("two vises, one low", two_vises(-2.0), Holds("2.000 mm")),
        ("an imported vise on a plate", imported_vise(0), Warns("60.000 mm lower")),
        ("an imported vise with an open mesh", imported_vise(2), Warns("60.000 mm lower")),
        ("a clamp's foot 0.05 under the part", foot_under(0.05), Holds("2.000 mm over its top")),
        ("a foot 1 mm under the part", foot_under(1.0), Warns("2.000 mm lower")),
        ("a stepped part on both", stepped(0.0, 15.0), Nothing),
        ("a stepped part, the plate low", stepped(-2.0, 15.0), Warns("by 2.000 mm")),
        ("a stepped part, the rim block low", stepped(0.0, 13.0), Warns("by 2.000 mm")),
        ("a stepped part, both low", stepped(-2.0, 13.0), Holds("2.000 mm over its top")),
    ];
    let mut wrong = Vec::new();
    for (name, (world, _), says) in &table {
        let found = seat_check::findings(world);
        let held: Vec<_> = found.iter().filter(|f| f.level == Level::Hold).collect();
        let ok = match says {
            Nothing => found.is_empty(),
            Warns(w) => held.is_empty() && found.iter().any(|f| f.what.contains(w)),
            WarnsWithout(w, not) => {
                held.is_empty() && found.iter().any(|f| f.what.contains(w)) && !found.iter().any(|f| f.what.contains(not))
            }
            Holds(w) => held.iter().any(|f| f.text().contains(w)),
        };
        if !ok {
            wrong.push(format!("{name}: {says:?}, but {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_plate_far_under_the_part_is_held_and_never_lifted_into_the_gap() {
    let (world, _, name) = plated(-60.0, 150.0);
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && found[0].fixture == name && !found[0].seats(), "{found:?}");
    assert!(SeatFixture::new(&world, &name).is_err(), "a fixture is missing there");
    assert!(found[0].text().contains("place it by position"), "{}", found[0].text());
}
