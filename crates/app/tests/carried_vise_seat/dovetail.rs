//! #8461: the small grips of a self-centering vise - a step in the jaw, and a
//! dovetail with a lip - on a stock that the setup takes over.
//! Provenance: our own fixtures over the general practice of 5-axis clamping: a
//! foot of about 3 mm, with flanks of 60 degrees.

use super::*;

use camcraft_app::commands::SetSetupStockSource;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::vise::ViseStyle;

/// Half the foot at its underside, its height, and half the neck over it.
const FOOT: f64 = 25.0;
const HIGH: f64 = 3.0;
const NECK: f64 = FOOT - HIGH * 0.577_350_269;

/// The 125 vise with jaws `jaw` high, a lip or a grip step.
fn vise125(jaw: f64, lip: (f64, f64), grip: (f64, f64)) -> ViseParams {
    let mut p = vise::size("125 mm self-centering").expect("size").half_open();
    p.jaw_height = jaw;
    if let ViseStyle::SelfCentering(sc) = &mut p.style {
        (sc.lip_height, sc.lip_depth) = lip;
        (sc.grip_depth, sc.grip_width) = grip;
    }
    p
}

/// A block 40 x 60 x 30 with a dovetail foot on its underside.
fn footed() -> Mesh {
    let ring = [(-FOOT, 0.0), (FOOT, 0.0), (NECK, HIGH), (30.0, HIGH), (30.0, 30.0), (-30.0, 30.0), (-30.0, HIGH), (-NECK, HIGH)];
    let p = |x: f64, i: usize| Point3::new(x, ring[i % 8].0, ring[i % 8].1);
    let mut t: Vec<Triangle> = Vec::new();
    for i in 0..8 {
        t.push(Triangle::new(p(-20.0, i), p(-20.0, i + 1), p(20.0, i + 1)));
        t.push(Triangle::new(p(-20.0, i), p(20.0, i + 1), p(20.0, i)));
    }
    for (a, b, c) in [(0, 1, 2), (0, 2, 7), (2, 3, 4), (2, 4, 5), (2, 5, 7), (7, 5, 6)] {
        t.push(Triangle::new(p(20.0, a), p(20.0, b), p(20.0, c)));
        t.push(Triangle::new(p(-20.0, a), p(-20.0, c), p(-20.0, b)));
    }
    Mesh::from_facets(t)
}

/// Setup1 faces the block (`cut`) or leaves it; Setup2 takes it over as it stands. The
/// block is a plain one, or one with a dovetail (`foot`).
fn block(foot: bool, cut: bool) -> (World, History) {
    let (mesh, shape) = if foot {
        (footed(), StockShape::FromModel { source: "part".into() })
    } else {
        (cube(Point3::new(-50.0, -30.0, 0.0), Point3::new(50.0, 30.0, 25.0)), StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 })
    };
    let (world, mut h) = bare(Some(mesh), None, shape);
    activate(&world, &mut h, "Setup1");
    if cut {
        op(&world, &mut h, "Top", SrcRef::Stock, face(29.0));
    }
    activate(&world, &mut h, "Setup2");
    if setup_stock::effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("takes it over"));
    }
    op(&world, &mut h, "Next", SrcRef::Stock, face(28.0));
    (world, h)
}

/// A real dovetail under a stock that was faced. Closed on the foot, the flanks slope
/// away from the jaws: that is no thin floor. Closed on the neck, the drawn jaw stands
/// in the foot, because its undercut is drawn solid: "Seat on the stock" is the way out.
#[test]
fn a_dovetail_has_a_way_out_and_is_no_thin_floor() {
    let lipped = vise125(2.0, (1.0, 3.0), (0.0, 0.0));
    let (world, mut h) = block(true, true);
    let cmd = InsertVise::new(&world, &lipped.with_opening(2.0 * NECK), Some("Setup2"), VisePlacement::At(at(0.0, 0.0, 0.0))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && found[0].seats() && found[0].what.contains("in the stock"), "{found:?}");
    h.execute(&world, SeatFixture::new(&world, &name).expect("closes on the foot"));
    let found = seat_check::findings(&world);
    assert!(found.len() == 1 && found[0].by_eye() && found[0].what.contains("dovetail"), "{found:?}");
    h.execute(&world, camcraft_app::commands::ConfirmHang::new(&world, &name).expect("compared with the machine"));
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
}

/// The same jaws on a real floor of 0.2 mm: the numbers of the floor are said too.
#[test]
fn a_lip_on_a_thin_floor_still_names_the_floor() {
    let (world, mut h) = super::skin::milled(0.2, None);
    let all = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried").whole().expect("box");
    let to = at(0.0, 0.5 * (all.min.y + all.max.y), all.min.z);
    let lipped = vise125(2.0, (1.0, 3.0), (0.0, 0.0)).with_opening(60.0);
    h.execute(&world, InsertVise::new(&world, &lipped, Some("Setup2"), VisePlacement::At(to)).expect("vise"));
    let found = seat_check::findings(&world);
    assert!(found.len() == 1 && found[0].by_eye(), "{found:?}");
    for words in ["the jaws hold 0.200 mm of steel", "the part stands 5.000 mm off them", "flanks of a dovetail are not judged"] {
        assert!(found[0].what.contains(words), "{words}: {found:?}");
    }
}

/// A grip step `deep` down in the jaws, its ledge `wide`.
fn step_vise(deep: f64, wide: f64) -> ViseParams {
    vise125(20.0, (0.0, 0.0), (deep, wide))
}

fn insert(world: &World, h: &mut History, p: &ViseParams, setup: &str) -> String {
    let cmd = InsertVise::new(world, p, Some(setup), VisePlacement::FitStock).expect("fits");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

fn silent(world: &World, what: &str) {
    assert!(seat_check::findings(world).is_empty(), "{what}: {:?}", seat_check::findings(world));
    assert!(posting::post_setup_unwritten(world).is_ok(), "{what}: {:?}", posting::verification_gate(world));
}

/// Jaws that press their teeth into straight sides over a few mm: the grip of 5-axis
/// work. It is a full grip for them, also when the step is lower than 1 mm.
#[test]
fn a_small_step_in_the_jaws_is_a_grip() {
    for (deep, wide) in [(3.0, 1.5), (3.0, 3.0), (1.5, 2.0), (1.0, 2.0), (0.8, 2.0)] {
        for cut in [false, true] {
            for turned in [false, true] {
                let what = format!("step {deep} x {wide}, cut {cut}, turned {turned}");
                let (world, mut h) = block(false, cut);
                if turned {
                    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::TurnZ90).expect("turn"));
                    h.execute(&world, GenerateOperation::new(&world, "Next").expect("again"));
                }
                // The first setup on the raw block, the second on what it leaves.
                insert(&world, &mut h, &step_vise(deep, wide), "Setup1");
                let name = insert(&world, &mut h, &step_vise(deep, wide), "Setup2");
                silent(&world, &what);
                // Open to stock keeps it.
                h.execute(&world, SetVise::opening_from_stock(&world, &name).expect("opens to the stock"));
                silent(&world, &what);
                // 2 mm low: held, and seated again.
                let mut to = model::transform_of(&world, &model::find_by_name(&world, &name).expect("vise")).unwrap_or_default();
                to.pos.z -= 2.0;
                h.execute(&world, camcraft_app::commands::MoveFixture::new(&world, &name, to).expect("move"));
                assert_eq!(of(&world, Level::Hold).len(), 1, "{what}: {:?}", seat_check::findings(&world));
                h.execute(&world, SeatFixture::new(&world, &name).expect("seats"));
                silent(&world, &what);
            }
        }
    }
}

/// The sides are milled in Setup1 down to `band` over the seat, so that the teeth grip
/// the raw band under the part again in Setup2.
#[test]
fn the_raw_band_under_a_milled_part_is_held_by_the_step() {
    for (band, deep, said) in [(4.0, 3.0, false), (3.0, 3.0, false), (2.0, 3.0, false), (2.0, 1.5, false), (0.3, 3.0, true)] {
        let (world, mut h) = bare(
            Some(cube(Point3::new(-45.0, -25.0, 0.0), Point3::new(45.0, 25.0, 25.0))),
            None,
            StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 },
        );
        activate(&world, &mut h, "Setup1");
        op(&world, &mut h, "Sides", part(), contour(25.0, band));
        activate(&world, &mut h, "Setup2");
        if setup_stock::effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("takes it over"));
        }
        op(&world, &mut h, "Next", SrcRef::Stock, face(28.0));
        insert(&world, &mut h, &step_vise(deep, 2.0), "Setup2");
        let found = seat_check::findings(&world);
        assert!(of(&world, Level::Hold).is_empty(), "band {band}, step {deep}: {found:?}");
        assert_eq!(found.iter().any(|f| f.what.contains("mm of steel")), said, "band {band}, step {deep}: {found:?}");
    }
}

/// A cut may come down to the jaws and not into them.
#[test]
fn a_cut_just_over_the_step_posts_and_one_in_the_jaws_does_not() {
    for (bottom, posts) in [(3.5, true), (2.0, false)] {
        let (world, mut h) = bare(
            Some(cube(Point3::new(-45.0, -25.0, 0.0), Point3::new(45.0, 25.0, 25.0))),
            None,
            StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 },
        );
        activate(&world, &mut h, "Setup1");
        insert(&world, &mut h, &step_vise(3.0, 2.0), "Setup1");
        op(&world, &mut h, "Sides", part(), contour(25.0, bottom));
        assert_eq!(posting::post_setup_unwritten(&world).is_ok(), posts, "{bottom}: {:?}", posting::verification_gate(&world));
    }
}
