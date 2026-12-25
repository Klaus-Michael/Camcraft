//! #6367: the picked flat faces of a finish-plane proposal are read once
//! per exact input (the #6629 memo), and a span answer and a flats answer
//! on the same picks are both kept, each found by its own kind.
//! Provenance: our own tests over our own memo.

use super::super::memo::{self, Kept};
use super::*;
use crate::commands::{History, ImportModel};
use crate::geometry::cube;

fn top_pick(world: &World, name: &str) -> GeoSel {
    let e = model::find_by_name(world, name).expect("the model");
    let f = model::features_of(world, &e).expect("features");
    let fa = f
        .faces
        .iter()
        .filter(|fa| fa.kind == FaceKind::Planar && fa.normal[2].abs() > 0.999)
        .max_by(|a, b| {
            let z = |fa: &crate::geometry::feature::Face| f.verts[fa.loops[0].verts[0] as usize][2];
            z(a).total_cmp(&z(b))
        })
        .expect("a flat face");
    GeoSel { entity: name.into(), feature: FeatureSel::Face(fa.id) }
}

fn block(name: &str) -> (World, History, Vec<GeoSel>) {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh(name, cube(Point3::new(0.0, 0.0, 0.0), Point3::new(2.0, 2.0, 5.0))));
    let picks = vec![top_pick(&world, name)];
    (world, h, picks)
}

fn face() -> OpParams {
    super::super::seed_params(0)
}

/// The second ask is a memo hit: the flats are kept after the first.
#[test]
fn the_picked_faces_are_kept_after_the_first_ask() {
    let (world, _h, picks) = block("kept_flats");
    let bodies = memo::bodies_of(&world, None, &picks).expect("bodies");
    assert!(memo::find_kept(&picks, &bodies, true).is_none(), "nothing kept before the ask");
    let got = finish_plane(&world, None, &SrcRef::Selection(picks.clone()), &face()).expect("a plane");
    assert_eq!(got.face_z, 5.0);
    match memo::find_kept(&picks, &bodies, true) {
        Some(Kept::Flats(Ok(flats))) => assert_eq!(flats[0][0], 5.0),
        _ => panic!("the flats are kept after the first ask"),
    }
}

/// A span ask and a flats ask on the same picks are both kept, and each
/// lookup finds its own kind.
#[test]
fn a_span_and_a_flats_answer_on_the_same_picks_are_both_kept() {
    let (world, _h, picks) = block("both_kinds");
    let src = SrcRef::Selection(picks.clone());
    assert_eq!(super::super::selection_z_range(&world, None, &src), Ok((5.0, 5.0)));
    assert!(finish_plane(&world, None, &src, &face()).is_ok());
    let bodies = memo::bodies_of(&world, None, &picks).expect("bodies");
    // The flats first: the span was kept first, so a lookup blind to the
    // kind would find it here.
    assert!(matches!(memo::find_kept(&picks, &bodies, true), Some(Kept::Flats(Ok(_)))), "the flats stay kept");
    assert_eq!(memo::find(&picks, &bodies), Some((5.0, 5.0)), "the span stays kept");
    assert!(matches!(memo::find_kept(&picks, &bodies, false), Some(Kept::Span(_))), "a span lookup finds the span");
}

/// Only an outward body gives a plane; each fault has a refusal of its own,
/// and none of them gives the advice of an alignment pick.
#[test]
fn each_body_fault_has_its_own_refusal() {
    use BodyWinding::{Flat, InsideOut, Mixed, NonManifold, Open, Outward};
    assert_eq!(body_refusal(Some(Outward)), None);
    let whys: Vec<&str> =
        [Some(Open), Some(InsideOut), Some(NonManifold), Some(Mixed), Some(Flat), None].into_iter().map(|v| body_refusal(v).expect("a refusal")).collect();
    assert_eq!(whys, [OPEN_BODY, INSIDE_OUT_BODY, NON_MANIFOLD_BODY, MIXED_BODY, NO_VOLUME_BODY, NOT_PLANAR]);
    assert!(whys.iter().all(|w| !w.contains("align")), "{whys:?}");
}
