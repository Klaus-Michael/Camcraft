//! #8305: a carried stock that no operation cut yet is its real body: a bar is
//! round, a model stock has its own shape. The box round it touches where the
//! stock does not.
//! Provenance: our own fixtures over plain bar and plate practice.

use super::*;

use camcraft_app::geometry::Aabb;

/// `shape` at `loc` in Setup1 with nothing cut, turned over in Setup2, and the
/// box of what Setup2 holds.
fn uncut(shape: StockShape, loc: Location) -> (World, History, Aabb) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 27.0))));
    if let StockShape::FromModel { source } = &shape {
        // A foot 40 wide under a head that reaches out to X 60 at Z 0 to 20.
        let p = Point3::new;
        let (y0, y1) = (-20.0, 20.0);
        let at = |x: f64, z: f64| [p(x, y0, z), p(x, y1, z)];
        let ring = [at(-20.0, 0.0), at(60.0, 0.0), at(60.0, 20.0), at(20.0, 20.0), at(20.0, 40.0), at(-20.0, 40.0)];
        let mut t: Vec<Triangle> = Vec::new();
        for i in 0..6 {
            let (a, b) = (ring[i], ring[(i + 1) % 6]);
            t.extend([Triangle::new(a[0], b[1], b[0]), Triangle::new(a[0], a[1], b[1])]);
        }
        for (a, b, c) in [(0, 1, 2), (0, 2, 3), (0, 3, 4), (0, 4, 5)] {
            let ([a0, a1], [b0, b1], [c0, c1]) = (ring[a], ring[b], ring[c]);
            t.extend([Triangle::new(a0, b0, c0), Triangle::new(a1, c1, b1)]);
        }
        h.execute(&world, ImportModel::from_mesh(source, Mesh::from_facets(t)));
    }
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("turn"));
    // After the turn: a copy of a lying bar cannot be turned with the setup.
    activate(&world, &mut h, "Setup1");
    h.execute(&world, SetStock::new(&world, shape, loc).expect("stock"));
    activate(&world, &mut h, "Setup2");
    let all = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried").whole().expect("box");
    (world, h, all)
}

fn plate(world: &World, h: &mut History, z: f64) -> String {
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let cmd = InsertPlate::new(world, &params, Some("Setup2"), PlatePlacement::At(at(-150.0, -150.0, z))).expect("plate");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

/// A bar of diameter 60 that lies along X, 120 long.
pub(super) fn lying(diameter: f64, length: f64) -> (World, History, Aabb) {
    let rot = quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2);
    uncut(StockShape::Cylinder { diameter, height: length }, Location { pos: Point3::new(-0.5 * length, 0.0, 13.5), rot })
}

#[test]
fn a_block_at_the_corner_of_the_box_does_not_carry_what_is_not_there() {
    // A standing bar: the block is in the corner of its box. A box stock: the
    // block is beside it. Each touches the height of the underside only.
    for (shape, x, y) in [
        (StockShape::Cylinder { diameter: 60.0, height: 29.0 }, -28.0, -28.0),
        (StockShape::Box { dx: 64.0, dy: 53.72, dz: 29.0 }, -43.0, 0.0),
    ] {
        let (world, mut h, all) = uncut(shape.clone(), Location::default());
        let low = plate(&world, &mut h, all.min.z - 2.0);
        let stop = Accessory::Block { length: 10.0, width: 10.0, height: 2.0 };
        put(&world, &mut h, &stop, at(x, y, all.min.z - 2.0));
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && found[0].fixture == low && near(found[0].up, 2.0), "{shape:?}: {:?}", seat_check::findings(&world));
        // On the raised plate the round or flat end lies down: nothing to say.
        let (world, mut h, all) = uncut(shape.clone(), Location::default());
        plate(&world, &mut h, all.min.z);
        assert!(seat_check::findings(&world).is_empty(), "{shape:?}: {:?}", seat_check::findings(&world));
    }
}

#[test]
fn a_model_stock_is_carried_where_its_own_shape_stands() {
    // Turned over, the foot is down and the head hangs 20 over it.
    let (world, mut h, all) = uncut(StockShape::FromModel { source: "billet".into() }, Location::default());
    assert!(near(all.max.z - all.min.z, 40.0) && near(all.max.x - all.min.x, 80.0), "{all:?}");
    let low = plate(&world, &mut h, all.min.z - 2.0);
    put(&world, &mut h, &Accessory::Block { length: 10.0, width: 10.0, height: 2.0 }, at(45.0, 0.0, all.min.z - 2.0));
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && near(found[0].up, 2.0), "{low}: {:?}", seat_check::findings(&world));
    // A block 20 higher touches the head, and it is shown to carry.
    put(&world, &mut h, &Accessory::Block { length: 10.0, width: 10.0, height: 22.0 }, at(45.0, 0.0, all.min.z - 2.0));
    assert!(of(&world, Level::Hold).is_empty(), "{:?}", seat_check::findings(&world));
}

#[test]
fn a_bar_that_lies_touches_a_plate_in_a_line_and_that_is_said() {
    // The thin long bar has a coarse grid: its lowest line is under no column.
    // 800 long, the columns stand too far apart for the lowest line.
    for (d, long) in [(60.0, 120.0), (12.0, 250.0), (12.0, 800.0)] {
        let (world, mut h, all) = lying(d, long);
        assert!(near(all.max.z - all.min.z, d), "{d}: {all:?}");
        plate(&world, &mut h, all.min.z);
        let found = seat_check::findings(&world);
        assert!(found.len() == 1 && found[0].level == Level::Unchecked && found[0].what.contains("in a line only"), "{d}: {found:?}");
        let (world, mut h, all) = lying(d, long);
        let low = plate(&world, &mut h, all.min.z - 2.0);
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && found[0].fixture == low && near(found[0].up, 2.0), "{d}: {found:?}");
    }
}

#[test]
fn a_vise_grips_a_bar_that_stands_or_lies() {
    let stands = || uncut(StockShape::Cylinder { diameter: 60.0, height: 29.0 }, Location::default());
    for (what, (world, mut h, all), jaw) in [("stands", stands(), 12.0), ("lies", lying(60.0, 120.0), 40.0)] {
        let mid = 0.5 * (all.min.y + all.max.y);
        let p = low_vise(jaw).with_opening(60.0);
        let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(at(0.0, mid + 30.0, all.min.z))).expect("vise");
        h.execute(&world, cmd);
        plate(&world, &mut h, all.min.z - 80.0);
        assert!(of(&world, Level::Hold).is_empty(), "{what}: {:?}", seat_check::findings(&world));
        assert!(!seat_check::findings(&world).iter().any(|f| f.what.contains("in a line")), "{what}: a vise holds it");
    }
    // Jaws that end under the axis stand off the bar: 48 wide at 12 high.
    let (world, mut h, all) = lying(60.0, 120.0);
    let mid = 0.5 * (all.min.y + all.max.y);
    let p = low_vise(12.0).with_opening(60.0);
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(at(0.0, mid + 30.0, all.min.z))).expect("vise");
    h.execute(&world, cmd);
    assert_eq!(of(&world, Level::Hold).len(), 1, "{:?}", seat_check::findings(&world));
}
