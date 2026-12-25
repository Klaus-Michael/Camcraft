//! #8305: contact is judged at the real bodies of the jaws, and the kept answer
//! follows each input: the jaws of a chuck stand at their own angles, a vise in
//! one mesh is not the box round it.
//! Provenance: our own fixtures over plain vise and chuck practice.

use super::*;

use camcraft_app::commands::{ConfirmHang, MoveFixture, VouchModelFidelity};

/// A vise of one closed mesh round the uncut stock, its jaws `deep` in it, imported
/// with the error `chord`.
pub(super) fn in_one_mesh(deep: f64, chord: Option<f64>) -> (World, History) {
    let (world, mut h, low) = law::turned_over(RAW);
    let y = 26.86 - deep;
    let ring = [(-90.0, -40.0), (90.0, -40.0), (90.0, 15.0), (y, 15.0), (y, 0.0), (-y, 0.0), (-y, 15.0), (-90.0, 15.0)];
    let p = |x: f64, i: usize| Point3::new(x, ring[i % 8].0, low + ring[i % 8].1);
    let mut t: Vec<Triangle> = Vec::new();
    for i in 0..8 {
        let (a, b) = (i, i + 1);
        t.push(Triangle::new(p(-60.0, a), p(-60.0, b), p(60.0, b)));
        t.push(Triangle::new(p(-60.0, a), p(60.0, b), p(60.0, a)));
    }
    for (a, b, c) in [(0, 1, 4), (1, 2, 3), (1, 3, 4), (0, 4, 5), (0, 5, 6), (0, 6, 7)] {
        t.push(Triangle::new(p(60.0, a), p(60.0, b), p(60.0, c)));
        t.push(Triangle::new(p(-60.0, a), p(-60.0, c), p(-60.0, b)));
    }
    h.execute(&world, ImportModel::from_mesh("My vise", Mesh::from_facets(t)));
    h.execute(&world, TagFixture::new(&world, "My vise", Some("Setup2")).expect("tag"));
    model_fidelity::set(&world, &model::find_by_name(&world, "My vise").expect("vise"), chord);
    (world, h)
}

/// One change of the document.
type Change<'a> = Box<dyn Fn(&mut History) + 'a>;

/// The generic chuck of `kind`, closed on 80.
pub(super) fn on_80(kind: &str) -> Accessory {
    match Accessory::default_of(kind) {
        Some(Accessory::ThreeJawChuck(c)) => Accessory::ThreeJawChuck(c.gripping(80.0)),
        Some(Accessory::FourJawChuck(c)) => Accessory::FourJawChuck(c.gripping(80.0)),
        other => panic!("{kind}: {other:?}"),
    }
}

/// The kept answer is the one that a fresh look gives.
fn same(world: &World, what: &str) -> Vec<seat_check::Finding> {
    let kept = seat_check::findings(world);
    seat_check::forget();
    held_stock::clear();
    let fresh = seat_check::findings(world);
    assert_eq!(kept, fresh, "{what}: the kept answer is old");
    fresh
}

/// A chuck on a square block with a gap under it: the three jaws stand in the steel
/// between the flats, the four jaws lie on them.
#[test]
fn a_part_hangs_only_in_jaws_that_touch_it() {
    let square = StockShape::Box { dx: 80.0, dy: 80.0, dz: 29.0 };
    for (kind, hangs) in [("three_jaw_chuck", false), ("four_jaw_chuck", true)] {
        let (world, mut h, low) = law::turned_over(square.clone());
        let name = put(&world, &mut h, &on_80(kind), at(0.0, 0.0, low - 10.0));
        let word = ConfirmHang::new(&world, &name);
        assert_eq!(word.is_ok(), hangs, "{kind}: {:?}", seat_check::findings(&world));
        if let Ok(word) = word {
            h.execute(&world, word);
        }
        assert_eq!(posting::post_setup_unwritten(&world).is_ok(), hangs, "{kind}: {:?}", posting::verification_gate(&world));
    }
}

/// A round stock from a model with 32 sides: a jaw between two corners stands a
/// little off, and that is said and not held.
#[test]
fn the_flats_of_a_round_model_are_said_and_not_held() {
    let n = 32;
    let p = |i: usize, z: f64| {
        let (s, c) = (std::f64::consts::TAU * (i % n) as f64 / n as f64).sin_cos();
        Point3::new(40.0 * c, 40.0 * s, z)
    };
    let mut t: Vec<Triangle> = Vec::new();
    for i in 0..n {
        t.push(Triangle::new(p(i, 0.0), p(i + 1, 0.0), p(i + 1, 27.0)));
        t.push(Triangle::new(p(i, 0.0), p(i + 1, 27.0), p(i, 27.0)));
        t.push(Triangle::new(Point3::new(0.0, 0.0, 27.0), p(i, 27.0), p(i + 1, 27.0)));
        t.push(Triangle::new(Point3::ZERO, p(i + 1, 0.0), p(i, 0.0)));
    }
    let (world, mut h) = bare(Some(Mesh::from_facets(t)), Some(AlignPreset::FlipX), StockShape::FromModel { source: "part".into() });
    activate(&world, &mut h, "Setup2");
    let low = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried").whole().expect("box").min.z;
    put(&world, &mut h, &on_80("three_jaw_chuck"), at(0.0, 0.0, low));
    let found = seat_check::findings(&world);
    assert!(of(&world, Level::Hold).is_empty() && found.iter().any(|f| f.what.contains("the flats of its model")), "{found:?}");
}

/// Each thing that the check reads is changed in turn; the kept answer is the fresh
/// one each time, and most of them change it.
#[test]
fn the_kept_answer_follows_each_input() {
    let (world, mut h) = in_one_mesh(0.0, Some(model_fidelity::UNKNOWN_MM));
    let unknown = same(&world, "the start");
    assert!(unknown.iter().any(|f| f.what.contains("nobody knows how exact")), "{unknown:?}");
    // The word for the accuracy of the model, back, and again.
    let vouch = VouchModelFidelity::new(&world, "My vise", "me").expect("vouch");
    h.execute(&world, vouch);
    let known = same(&world, "vouched");
    assert!(!known.iter().any(|f| f.what.contains("nobody knows")), "{known:?}");
    assert!(h.undo(&world));
    assert_eq!(same(&world, "not vouched"), unknown);
    assert!(h.redo(&world));
    assert_eq!(same(&world, "vouched again"), known);

    let changes: Vec<(&str, Change)> = vec![
        ("the fixture moves", Box::new(|h: &mut History| {
            h.execute(&world, MoveFixture::new(&world, "My vise", at(0.0, 2.0, 0.0)).expect("move"));
        })),
        ("another fixture", Box::new(|h: &mut History| {
            put(&world, h, &Accessory::Block { length: 20.0, width: 20.0, height: 10.0 }, at(0.0, 0.0, 5.0));
        })),
        ("the word for the seat", Box::new(|h: &mut History| {
            h.execute(&world, ConfirmHang::new(&world, "My vise").expect("by eye"));
        })),
        ("the stock", Box::new(|h: &mut History| {
            activate(&world, h, "Setup1");
            h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 64.0, dy: 60.0, dz: 29.0 }, Location::default()).expect("stock"));
        })),
        ("a cut ahead", Box::new(|h: &mut History| {
            activate(&world, h, "Setup1");
            op(&world, h, "Top", SrcRef::Stock, face(26.0));
        })),
    ];
    for (what, change) in changes {
        let before = same(&world, what);
        change(&mut h);
        assert_ne!(same(&world, what), before, "{what} changes nothing: the test is empty");
        while seat_check::findings(&world) != known && h.undo(&world) {}
        same(&world, what);
    }
}

/// A wedge under the round side of a bar that lies: its slope is clear of the bar,
/// and the block round it is not. Nearer to the axis it stands in the bar.
#[test]
fn a_wedge_is_judged_by_its_own_sides() {
    for (nearer, held) in [(0.0, false), (5.0, true)] {
        let (world, mut h, all) = uncut::lying(60.0, 120.0);
        let mid = Point3::new(0.5 * (all.min.x + all.max.x), 0.5 * (all.min.y + all.max.y), 0.0);
        let p = |x: f64, k: usize| {
            let (y, z) = [(15.0, 0.0), (35.0, 0.0), (35.0, 20.0)][k % 3];
            Point3::new(mid.x + x, mid.y + y - nearer, all.min.z + z)
        };
        let mut t = vec![Triangle::new(p(20.0, 0), p(20.0, 1), p(20.0, 2)), Triangle::new(p(-20.0, 0), p(-20.0, 2), p(-20.0, 1))];
        for k in 0..3 {
            t.push(Triangle::new(p(-20.0, k), p(-20.0, k + 1), p(20.0, k + 1)));
            t.push(Triangle::new(p(-20.0, k), p(20.0, k + 1), p(20.0, k)));
        }
        h.execute(&world, ImportModel::from_mesh("Wedge", Mesh::from_facets(t)));
        h.execute(&world, TagFixture::new(&world, "Wedge", Some("Setup2")).expect("tag"));
        let found = seat_check::findings(&world);
        assert_eq!(found.iter().any(|f| f.what.contains("a part of it stands inside")), held, "{nearer}: {found:?}");
    }
}
