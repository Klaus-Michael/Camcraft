//! #8849: two rows of #8770 that held on `main` and had no test. A tilted (3+2)
//! cut before the setup probe in the same hold is refused by name, and a block
//! that the user set in a setup with no operation is a new block for the rest
//! in the setup after it.
//! Gate map: covers app::rest::standing_stock and app::stock_sim::route.
//! Provenance: our own blocks, our own numbers.

use super::*;
use camcraft_app::geometry::{cube, Mesh, Triangle};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::Tilt;

/// The Face of `face`, leaned by `deg` degrees about Y.
fn tilted_face(z: f64, deg: f64) -> OpParams {
    let mut params = face(z, 45.0);
    if let OpParams::Face { tilt, .. } = &mut params {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: deg, origin: [0.0, 0.0, z] });
    }
    params
}

/// Row 1. A cut that the column grid does not hold stands before the probe: the
/// probe has no height to take from it, so it is refused, and a flat cut is not.
#[test]
fn a_tilted_cut_before_the_probe_in_the_same_hold_is_refused_by_name() {
    for deg in [0.0, 15.0, 30.0] {
        let (world, mut h) = two(None, StockSource::Own);
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
        let params = if deg == 0.0 { face(19.5, 45.0) } else { tilted_face(19.5, deg) };
        h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, params).expect("face"));
        h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generates"));
        let got = expects(&world, &mut h);
        if deg == 0.0 {
            assert_eq!(got, Ok(19.5), "a flat cut is read");
        } else {
            let why = got.expect_err(&format!("tilted by {deg}"));
            assert!(why.contains("Face1") && why.contains("posed moves"), "{deg} degrees: {why}");
        }
    }
}

/// 60 x 60 x 20 with a pocket of 30 x 30 sunk to Z10.
fn plate_with_pocket() -> Mesh {
    let mut facets = Vec::new();
    let outer = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0));
    facets.extend(outer.facets[0..2].iter().cloned());
    facets.extend(outer.facets[4..12].iter().cloned());
    let inner = cube(Point3::new(-15.0, -15.0, 10.0), Point3::new(15.0, 15.0, 20.0));
    facets.extend(inner.facets[0..2].iter().cloned());
    facets.extend(inner.facets[4..12].iter().cloned());
    let o = [(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)].map(|(x, y)| Point3::new(x, y, 20.0));
    let i = [(-15.0, -15.0), (15.0, -15.0), (15.0, 15.0), (-15.0, 15.0)].map(|(x, y)| Point3::new(x, y, 20.0));
    for k in 0..4 {
        let (a, b, c, d) = (o[k], o[(k + 1) % 4], i[(k + 1) % 4], i[k]);
        facets.push(Triangle::new(a, b, c));
        facets.push(Triangle::new(a, c, d));
    }
    Mesh::from_facets(facets)
}

fn pocket(rest_rough: bool) -> OpParams {
    OpParams::Pocket3D {
        pass_start: Default::default(),
        links: camcraft_app::links::Links::ROUGH3D,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(10.0),
        stepdown: 5.0,
        feed: 1500.0,
        plunge_feed: 400.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        rest_rough,
        optimal_load: camcraft_app::load::load_of_degrees(60.0),
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

/// Setup1 pockets to Z10. Setup2 has no operation, holds the part turned about
/// Z when `turn`, and has a block that the user set when `set`. Setup3 takes
/// what Setup2 leaves and rests the pocket to Z10. The result is the lowest Z
/// that its path reaches.
fn rest_after(turn: bool, set: bool) -> Result<f64, String> {
    let (world, mut h) = two(None, StockSource::Own);
    off(&world, &mut h);
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
    h.execute(&world, ImportModel::from_mesh("part", plate_with_pocket()));
    let src = || SrcRef::Entity("part".into());
    h.execute(&world, CreateOperation::new(&world, "Pocket1", "EM-0400-2FL", src(), pocket(false)).expect("the pocket"));
    h.execute(&world, GenerateOperation::new(&world, "Pocket1").expect("generates"));
    if turn {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).expect("turn"));
        pick(&world, &mut h, "Setup2", StockSource::Own);
    }
    if set {
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
        box_stock(&world, &mut h, 60.0, 60.0, 20.0);
    }
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::FromPrevious));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("Setup3"));
    h.execute(&world, CreateOperation::new(&world, "Rest3", "EM-0400-2FL", src(), pocket(true)).map_err(|e| e.to_string())?);
    h.execute(&world, GenerateOperation::new(&world, "Rest3").map_err(|e| e.to_string())?);
    post_of(&world)?;
    let path = model::toolpath_of(&world, &model::find_by_name(&world, "Rest3").expect("Rest3")).expect("a path");
    Ok(path.path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min))
}

/// Row 2. A new block in Setup2 (a different hold, or one that the user set) is
/// whole, so the rest cuts to Z10 and posts. A copy that nobody changed carries
/// the pocket of Setup1: nothing is left to cut.
#[test]
fn a_new_block_in_the_middle_is_whole_for_the_rest_after_it() {
    for (turn, set) in [(true, true), (true, false)] {
        let lowest = rest_after(turn, set).unwrap_or_else(|why| panic!("turn={turn} set={set}: {why}"));
        assert!((lowest - 10.0).abs() < 1e-6, "turn={turn} set={set}: the rest cuts to Z10, not to {lowest}");
    }
    let why = rest_after(false, false).expect_err("an unedited copy has the pocket");
    assert!(why.contains("nothing left to cut"), "{why}");
}
