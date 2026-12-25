//! #8305: a contour that ends exactly on the bottom of the stock leaves no floor,
//! only columns of no height. They give the stock no size and no face. A real thin
//! floor counts, and jaws that touch only that are named.
//! Provenance: our own fixtures over plain contour milling.

use super::*;

use camcraft_app::commands::SetSetupStockSource;
use camcraft_app::geometry::Aabb;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock_sim::{Backend, FIELD_BAND, with_carry_engine};

/// The part 90 x 50 x 18 in a block of 100 x 60 x 20, faced, and its sides milled
/// down to Z `bottom`; Setup2 takes it over.
pub(super) fn milled(bottom: f64, preset: Option<AlignPreset>) -> (World, History) {
    let block = cube(Point3::new(-45.0, -25.0, 0.0), Point3::new(45.0, 25.0, 18.0));
    let (world, mut h) = bare(Some(block), preset, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 });
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(18.0));
    op(&world, &mut h, "Sides", part(), contour(18.0, bottom));
    activate(&world, &mut h, "Setup2");
    if setup_stock::effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("takes it over"));
    }
    (world, h)
}

/// The size of the box that the pages, the sheet and MCP give.
fn told(world: &World) -> [f64; 3] {
    let i = setup_stock::incoming(world, "Setup2").expect("known");
    [0, 1, 2].map(|a| i.max[a] - i.min[a])
}

/// The size of the body that the 3D view draws.
fn drawn(world: &World) -> [f64; 3] {
    let mesh = camcraft_app::setup_stock_view::incoming_shape(world, "Setup2").expect("drawn").mesh;
    let points = || mesh.iter().flat_map(|t| [t.a, t.b, t.c]);
    let span = |of: fn(Point3) -> f64| points().map(of).fold(f64::NEG_INFINITY, f64::max) - points().map(of).fold(f64::INFINITY, f64::min);
    [span(|p| p.x), span(|p| p.y), span(|p| p.z)]
}

fn close(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
    a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= tol)
}

fn vise(world: &World, h: &mut History, opening: f64) -> Aabb {
    let all = held_stock::held(world, Some("Setup2")).expect("known").expect("carried").whole().expect("box");
    let mid = 0.5 * (all.min.y + all.max.y);
    let cmd = InsertVise::new(world, &low_vise(10.0).with_opening(opening), Some("Setup2"), VisePlacement::At(at(0.0, mid + 0.5 * opening, all.min.z))).expect("vise");
    h.execute(world, cmd);
    all
}

#[test]
fn a_contour_to_the_bottom_of_the_stock_leaves_the_part_only() {
    for bottom in [0.0, -0.5] {
        for preset in [None, Some(AlignPreset::FlipX)] {
            let (world, mut h) = milled(bottom, preset);
            let what = format!("{bottom} {preset:?}");
            let all = vise(&world, &mut h, 50.0);
            assert!(close(told(&world), [90.0, 50.0, 18.0], 1e-3), "{what}: {:?}", told(&world));
            assert!(close([all.max.x - all.min.x, all.max.y - all.min.y, all.max.z - all.min.z], [90.0, 50.0, 18.0], 1e-3), "{what}: {all:?}");
            assert!(seat_check::findings(&world).is_empty(), "{what}: {:?}", seat_check::findings(&world));
            // The 3D view draws the same body.
            let drawn = drawn(&world);
            assert!(close(drawn, [90.0, 50.0, 18.0], 1.3), "{what}: {drawn:?}");
            // The jaws at the raw block stand 5 off the steel.
            let (world, mut h) = milled(bottom, preset);
            vise(&world, &mut h, 60.0);
            let found = of(&world, Level::Hold);
            assert!(found.len() == 1 && found[0].what.contains("5.000 mm off the stock"), "{what}: {found:?}");
        }
    }
}

#[test]
fn a_thin_floor_counts_and_jaws_on_it_are_named() {
    let (world, mut h) = milled(0.2, None);
    assert!(close(told(&world), [100.0, 60.0, 18.0], 1e-3), "{:?}", told(&world));
    assert!(close(drawn(&world), [100.0, 60.0, 18.0], 1.3), "{:?}", drawn(&world));
    vise(&world, &mut h, 60.0);
    let found = seat_check::findings(&world);
    assert!(found.len() == 1 && found[0].level == Level::Unchecked && found[0].by_eye(), "{found:?}");
    assert!(found[0].what.contains("the jaws hold 0.200 mm of steel") && found[0].what.contains("the part stands 5.000 mm off them"), "{found:?}");
    // Closed on the part, a jaw stands in that floor.
    let (world, mut h) = milled(0.2, None);
    vise(&world, &mut h, 50.0);
    assert!(!of(&world, Level::Hold).is_empty(), "{:?}", seat_check::findings(&world));
    // Turned over, the floor is on top and the jaws hold the part.
    let (world, mut h) = milled(0.2, Some(AlignPreset::FlipX));
    vise(&world, &mut h, 50.0);
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
}

/// Jaws that are low themselves: a floor that fills more than half of them is still a
/// floor, and a straight side is a side.
#[test]
fn a_floor_that_ends_in_low_jaws_is_named_and_a_side_is_not() {
    for (jaw, floor, open, said) in [(1.8, 0.95, 60.0, true), (1.5, 0.8, 60.0, true), (1.8, 2.5, 60.0, false), (1.8, -0.5, 50.0, false), (0.8, -0.5, 50.0, false)] {
        let (world, mut h) = milled(floor, None);
        let all = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried").whole().expect("box");
        let to = at(0.0, 0.5 * (all.min.y + all.max.y + open), all.min.z);
        h.execute(&world, InsertVise::new(&world, &low_vise(jaw).with_opening(open), Some("Setup2"), VisePlacement::At(to)).expect("vise"));
        let found = seat_check::findings(&world);
        let numbers = format!("the jaws hold {floor:.3} mm of steel");
        let named = found.len() == 1 && found[0].level == Level::Unchecked && found[0].what.contains(&numbers) && found[0].what.contains("5.000 mm off them");
        assert!(if said { named } else { found.is_empty() }, "jaw {jaw}, floor {floor}: {found:?}");
    }
}

/// The number itself: just under it is no floor, just over it is one.
#[test]
fn a_film_ends_at_0_02_mm() {
    for (bottom, size) in [(0.018, [90.0, 50.0, 18.0]), (0.022, [100.0, 60.0, 18.0])] {
        let (world, _) = milled(bottom, None);
        assert!(close(told(&world), size, 0.03), "{bottom}: {:?}", told(&world));
    }
}

#[test]
fn the_field_engine_gives_the_same_box() {
    with_carry_engine(Backend::Field { band: FIELD_BAND }, || {
        for (bottom, size) in [(0.0, [90.0, 50.0, 18.0]), (-0.5, [90.0, 50.0, 18.0]), (0.2, [100.0, 60.0, 18.0])] {
            let (world, _) = milled(bottom, None);
            assert!(close(told(&world), size, 1.3), "{bottom}: {:?}", told(&world));
        }
    });
}

/// A pocket that ends exactly on the bottom is a hole: nothing stands over a plate
/// or a stop in it.
#[test]
fn a_pocket_to_the_bottom_of_the_stock_is_a_hole() {
    use camcraft_app::geometry::feature::FaceKind;
    use camcraft_app::operation::{FeatureSel, GeoSel, OpType, seed_params};
    // The bottom of the stock at the floor of the pocket, 0.5 over it, 0.2 under it.
    for (low, open) in [(3.0, true), (3.5, true), (2.8, false)] {
        let (floor, r) = (3.0, 12.0);
        let sq = |s: f64, i: usize, z: f64| {
            let (x, y) = [(-s, -s), (s, -s), (s, s), (-s, s)][i % 4];
            Point3::new(x, y, z)
        };
        let mut t = Vec::new();
        for k in 0..4 {
            let (i, o) = (|j: usize, z: f64| sq(r, j, z), |j: usize, z: f64| sq(20.0, j, z));
            for [a, b, c, d] in [
                [i(k + 1, 18.0), i(k, 18.0), o(k, 18.0), o(k + 1, 18.0)],
                [i(k, 18.0), i(k + 1, 18.0), i(k + 1, floor), i(k, floor)],
                [o(k + 1, 18.0), o(k, 18.0), o(k, 0.0), o(k + 1, 0.0)],
            ] {
                t.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
            }
            t.push(Triangle::new(Point3::new(0.0, 0.0, floor), i(k, floor), i(k + 1, floor)));
            t.push(Triangle::new(Point3::ZERO, o(k + 1, 0.0), o(k, 0.0)));
        }
        let (world, mut h) = bare(Some(Mesh::from_facets(t)), Some(AlignPreset::FlipX), StockShape::Box { dx: 40.0, dy: 40.0, dz: 18.0 });
        activate(&world, &mut h, "Setup1");
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 18.0 - low }, at(0.0, 0.0, low)).expect("stock"));
        let e = model::find_by_name(&world, "part").expect("part");
        let faces = model::features_of(&world, &e).expect("features").faces.clone();
        let id = faces.iter().find(|f| matches!(f.kind, FaceKind::Planar) && f.normal[2] > 0.5 && (f.offset - floor).abs() < 1e-6).map(|f| f.id).expect("floor");
        let mut p = seed_params(OpType::Pocket.ordinal());
        if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, .. } = &mut p {
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(50.0), Height::fixed(18.0), Height::fixed(floor));
            *retract_z = Some(Height::fixed(40.0));
            (*stepdown, *stock_to_leave, *stepover) = (5.0, 0.0, 3.0);
        }
        op(&world, &mut h, "Pocket", SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(id) }]), p);
        activate(&world, &mut h, "Setup2");
        let held = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried");
        let over = held.heights(&held_stock::Plan::WORLD, ((-4.0, 4.0), (-4.0, 4.0)));
        assert_eq!(over.is_none(), open, "{low}: {over:?}");
        assert!(close(told(&world), [40.0, 40.0, 18.0 - low], 1e-3), "{low}: {:?}", told(&world));
    }
}
