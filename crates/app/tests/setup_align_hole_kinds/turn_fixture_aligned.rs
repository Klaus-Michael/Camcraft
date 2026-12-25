//! #8605: a setup that turns the part turns no fixture. So a place on a fixture
//! goes along with it as the fixture itself goes, by its own axes.
//! Provenance: a break test of #8726.
use super::*;
use camcraft_app::commands::{MoveFixture, TagFixture, TurnFixture};

/// A part, and a jaw with a Slot from X35 to X55, in a setup that is turned by
/// 90 degrees about Z. The jaw was cut there, and is a fixture now.
fn aligned() -> (World, History) {
    let mut p = retype_params(&contour_params(), OpType::Slot as usize);
    let OpParams::Slot { a, b, width, .. } = &mut p else { panic!("expected Slot") };
    ((a.x, a.y), (b.x, b.y), *width) = ((35.0, 0.0), (55.0, 0.0), 6.0);
    let (world, mut h) = document(Case::Baked, "EM-0400-2FL");
    let jaw = camcraft_app::geometry::cube(Point3::new(30.0, -10.0, -5.0), Point3::new(60.0, 10.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("jaw", jaw));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn the part"));
    h.execute(&world, CreateOperation::new(&world, "Cut", "EM-0400-2FL", SrcRef::Entity("jaw".into()), p).expect("create"));
    h.execute(&world, TagFixture::new(&world, "jaw", Some("Setup1")).expect("tag"));
    (world, h)
}

/// The places of the Slot, and its notes.
fn slot(world: &World) -> ([f64; 4], Vec<String>) {
    let e = model::find_by_name(world, "Cut").expect("the operation");
    let OpParams::Slot { a, b, .. } = model::operation_of(world, &e).expect("op").params else { panic!("expected Slot") };
    ([a.x, a.y, b.x, b.y], model::operation_meta_of(world, &e).needs_review)
}

fn jaw_at(world: &World) -> Location {
    model::transform_of(world, &model::find_by_name(world, "jaw").expect("the jaw")).unwrap_or_default()
}

#[test]
fn a_place_on_a_fixture_goes_with_it_in_a_turned_setup() {
    for turn in [false, true] {
        let (world, mut h) = aligned();
        if turn {
            h.execute(&world, TurnFixture::new(&world, "jaw", 2, 90.0).expect("turn the jaw"));
        } else {
            let to = Location { pos: Point3::new(10.0, 0.0, 0.0), ..Default::default() };
            h.execute(&world, MoveFixture::new(&world, "jaw", to).expect("move the jaw"));
        }
        let now = jaw_at(&world);
        let [a, b] = [35.0, 55.0].map(|x| transform_point(Point3::new(x, 0.0, 0.0), now.pos, now.rot));
        let (got, notes) = slot(&world);
        let off = got.iter().zip([a.x, a.y, b.x, b.y]).map(|(g, w)| (g - w).abs()).fold(0.0, f64::max);
        assert!(off < 1e-9 && notes.len() == 1, "turn={turn}: {got:?} for {a:?} to {b:?}, {notes:?}");
        assert!(h.undo(&world) && slot(&world) == ([35.0, 0.0, 55.0, 0.0], Vec::new()), "turn={turn}: undo");
    }
}
