//! #8305: only what is shown to carry the part excuses a plate that is too
//! low. A clamp, a stop and a fixture beside the part never do. A part in soft
//! jaws lies on the floor of their nest.
//! Provenance: our own fixtures over plain clamping practice.

use super::*;

#[path = "alone.rs"]
mod alone;
#[path = "dovetail.rs"]
mod dovetail;
#[path = "law.rs"]
mod law;
#[path = "once.rs"]
mod once;
#[path = "real_bodies.rs"]
mod real_bodies;
#[path = "seen.rs"]
mod seen;
#[path = "skin.rs"]
mod skin;
#[path = "spare.rs"]
mod spare;
#[path = "table.rs"]
mod table;
#[path = "uncut.rs"]
mod uncut;

use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::geometry::quat_from_axis_angle;

fn of(world: &World, level: Level) -> Vec<seat_check::Finding> {
    seat_check::findings(world).into_iter().filter(|f| f.level == level).collect()
}

fn put(world: &World, h: &mut History, a: &Accessory, to: Location) -> String {
    let cmd = InsertAccessory::new(world, a, Some("Setup2"), AccessoryPlacement::At(to)).expect("accessory");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

/// The faced job with a plate under the part, its top at `z`; it ends at `x1`.
fn plated(z: f64, x1: f64) -> (World, History, String) {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let cmd = InsertPlate::new(&world, &params, Some("Setup2"), PlatePlacement::At(at(x1 - 304.8, -150.0, z))).expect("plate");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    (world, h, name)
}

fn import(world: &World, h: &mut History, name: &str, boxes: &[(Point3, Point3)]) {
    let tris: Vec<Triangle> = boxes.iter().flat_map(|(a, b)| cube(*a, *b).facets.iter().copied().collect::<Vec<_>>()).collect();
    h.execute(world, ImportModel::from_mesh(name, Mesh::from_facets(tris)));
    h.execute(world, TagFixture::new(world, name, Some("Setup2")).expect("tag"));
}

/// An imported clamp: its foot on the plate at `z` beside the part, its toe on the part.
fn mesh_clamp(world: &World, h: &mut History, z: f64) {
    let p = Point3::new;
    import(world, h, "Clamp", &[(p(50.0, -8.0, z), p(70.0, 8.0, 27.0)), (p(27.0, -8.0, 27.0), p(70.0, 8.0, 40.0))]);
}

fn block(height: f64) -> Accessory {
    Accessory::Block { length: 20.0, width: 20.0, height }
}

/// A soft jaw 100 long, `height` tall and 25 thick.
fn soft(height: f64, nest: Option<Nest>) -> Accessory {
    Accessory::SoftJaw { width: 100.0, height, thickness: 25.0, spec: JawSpec { nest, ..JawSpec::default() } }
}

/// The raw block's outline as a nest in a jaw whose face is `face` from the middle.
fn nest(face: f64, depth: f64) -> Nest {
    let (x, y0, y1) = (32.0, -face - 26.86, 26.86 - face);
    Nest { shape: NestShape::Outline { loops: vec![vec![[-x, y0], [x, y0], [x, y1], [-x, y1]]] }, depth, clearance: 0.0 }
}

#[test]
fn a_clamp_a_stop_or_a_through_nest_does_not_excuse_a_low_plate() {
    // Reader's F1, and everything of the shop on the plate at once.
    for case in ["imported clamp", "nest cut through", "all"] {
        let (world, mut h, name) = plated(-2.0, 150.0);
        if case != "nest cut through" {
            mesh_clamp(&world, &mut h, -2.0);
        }
        if case != "imported clamp" {
            put(&world, &mut h, &soft(20.0, Some(nest(10.0, 20.0))), at(0.0, 10.0, -2.0));
        }
        if case == "all" {
            put(&world, &mut h, &block(20.0), at(-60.0, 0.0, -2.0));
            put(&world, &mut h, &Accessory::default_of("strap_clamp").expect("kind"), at(27.0, 15.0, -2.0));
        }
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && found[0].fixture == name && near(found[0].up, 2.0), "{case}: {:?}", seat_check::findings(&world));
        op(&world, &mut h, "Outline", part(), contour(27.0, -1.0));
        assert!(posting::post_setup_unwritten(&world).is_err(), "{case}");
    }
}

#[test]
fn a_stop_on_a_low_plate_does_not_switch_its_warning_off() {
    // Reader's F2: a block touches the edge, a stop stands on the low plate.
    let (world, mut h, name) = plated(-2.0, 24.8);
    put(&world, &mut h, &block(20.0), at(40.5, 0.0, -20.0));
    put(&world, &mut h, &block(20.0), at(-60.0, 0.0, -2.0));
    assert!(of(&world, Level::Hold).is_empty(), "{:?}", seat_check::findings(&world));
    let said = of(&world, Level::Unchecked);
    assert!(said.len() == 1 && said[0].what.contains(&name) && said[0].what.contains("by 2.000 mm"), "{said:?}");
}

#[test]
fn a_right_plate_with_a_clamp_and_a_stop_says_nothing() {
    let (world, mut h, _) = plated(0.0, 150.0);
    put(&world, &mut h, &Accessory::default_of("strap_clamp").expect("kind"), at(27.0, 15.0, 0.0));
    put(&world, &mut h, &block(20.0), at(-60.0, 0.0, 0.0));
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    // An imported clamp has its own line only.
    mesh_clamp(&world, &mut h, 0.0);
    let found = seat_check::findings(&world);
    assert!(found.len() == 1 && found[0].what.contains("its seat is not checked"), "{found:?}");
}

#[test]
fn a_nest_floor_carries_the_part() {
    // One jaw with a nest beside a low plate: its floor touches, or is low too.
    for (low, holds) in [(0.0, 0), (2.0, 1)] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        put(&world, &mut h, &soft(40.0, Some(nest(10.0, 10.0))), at(0.0, 10.0, -30.0 - low));
        assert_eq!(of(&world, Level::Hold).len(), holds, "{low}: {:?}", seat_check::findings(&world));
    }
}

/// A vise with a pair of soft jaws whose faces are `face` from the middle.
fn soft_vise(face: f64, floor: f64, height: f64, nest: Option<Nest>) -> (World, History, String, [String; 2]) {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let p = low_vise(20.0).with_opening(2.0 * (face + 25.0));
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(at(0.0, face + 25.0, floor))).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let jaw = soft(height, nest);
    let back = put(&world, &mut h, &jaw, at(0.0, face, floor));
    let turned = Location { pos: Point3::new(0.0, -face, floor), rot: quat_from_axis_angle(2, std::f64::consts::PI) };
    let front = put(&world, &mut h, &jaw, turned);
    (world, h, vise, [back, front])
}

#[test]
fn a_vise_with_soft_jaws_is_judged_at_their_faces_and_their_nest() {
    // Plain jaws at the raw sides, the part on the vise floor; then a nest
    // whose floor is 30 mm over the vise floor.
    for (face, floor, nest) in [(26.86, 0.0, None), (10.0, -30.0, Some(nest(10.0, 10.0)))] {
        let height = if nest.is_some() { 40.0 } else { 20.0 };
        let (world, _, _, _) = soft_vise(face, floor, height, nest.clone());
        assert!(seat_check::findings(&world).is_empty(), "right: {:?}", seat_check::findings(&world));
        let (world, mut h, vise, jaws) = soft_vise(face, floor - 2.0, height, nest);
        let found = of(&world, Level::Hold);
        assert!(found.len() == 1 && found[0].fixture == vise && near(found[0].up, 2.0), "{found:?}");
        let cmd = SeatFixture::new(&world, &vise).expect("seats");
        h.execute(&world, cmd);
        assert!(jaws.iter().all(|j| near(pose(&world, j).z, floor)) && near(pose(&world, &vise).z, floor), "all go up together");
        assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    }
    // Plain soft jaws 1 mm off the part on each side.
    let (world, _, _, _) = soft_vise(27.86, 0.0, 20.0, None);
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && found[0].what.contains("1.000 mm off the stock") && found[0].hang.is_none(), "{found:?}");
}
