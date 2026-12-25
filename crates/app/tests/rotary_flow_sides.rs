//! #6076: the Rotary Flow guide picks become SIDE chains - Side A and
//! Side B. The maintainer's part (an oval with an angled end) is the
//! fixture: an oval prism laid along the rotation axis, its far end
//! cut at an angle, so each end of the band is a CREASE LOOP of
//! several segments - the arc and the straights - that share their
//! corners. Picked segment by segment, the loop is what the maintainer
//! had to pick several edges of; the grouping joins them into ONE
//! side per end, the kernel receives the two band boundaries, and the
//! band covers the whole wrap - the no-sliver law at BOTH ends, not
//! just the seam.
//!
//! What each pin holds:
//! - the whole loop picked segment by segment generates (today the
//!   segments are separate chains and the kernel refuses the set that
//!   meets at the shared corners), the notes name the two sides, and
//!   every azimuth about the axis is machined;
//! - the partial-arc picks (one arc per end, the maintainer's
//!   "works but doesn't do the full wrap") refuse the full wrap BY
//!   NAME - each side's winding is measured by its angular extent -
//!   and the band falls back to the sides as picked, the note naming
//!   the fallback;
//! - the side door the panel chips read agrees with the sides the
//!   program cuts;
//! - closed-side pairing: a pick order that started at a mismatched
//!   corner, or ran the loop backwards, still pairs the closed pair
//!   vertex to vertex - the band reads the loops' own offset again,
//!   the note names the re-anchor, and the full wrap is machined.
//!
//! Provenance: our own fixture over our own commands; the oval is a
//! plain arc-and-straight cross-section. Nothing of vendor binaries.
//!
//! Gate map: covers app::operation (the side grouping, the
//! RotaryFlow arm's closure read), camcraft-motion (rotary_flow_pair:
//! the pairing law, side_turns), app::model (features, toolpath).

mod common;

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{feature, Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

const TAU: f64 = std::f64::consts::TAU;
/// The prism's half length: the flat end stands at -16.
const HALF_L: f64 = 16.0;
/// The miter tilt: the far end's plane is x = 16 + TILT * y.
const TILT: f64 = 0.4;

/// The oval cross-section (y, z), walked counterclockwise: a straight
/// right side, one wide arc over the top, a straight left side, a
/// straight bottom. The arc meets the straights at 41-degree corners,
/// so the feature walk splits the end loop into four chains - the
/// arcs and the straights the maintainer picked one by one.
fn oval() -> Vec<[f64; 2]> {
    let a0 = 6.5f64.atan2(7.5);
    let a1 = std::f64::consts::PI - a0;
    let (c, r) = (-2.0f64, 98.5f64.sqrt());
    let n = 15usize;
    let mut out = vec![[7.5, -6.0], [7.5, 4.5]];
    for i in 1..n {
        let a = a0 + (a1 - a0) * i as f64 / n as f64;
        out.push([r * a.cos(), c + r * a.sin()]);
    }
    out.push([-7.5, 4.5]);
    out.push([-7.5, -6.0]);
    out
}

/// The oval prism along X, the far end cut by the miter plane
/// x = 16 + TILT * y. Facets wind outward; the two end loops are the
/// crease chains the picks read.
fn oval_prism() -> Vec<Triangle> {
    let perim = oval();
    let m = perim.len();
    let x0 = -HALF_L;
    let xe = |y: f64| HALF_L + TILT * y;
    let flat = |j: usize| Point3::new(x0, perim[j][0], perim[j][1]);
    let mit = |j: usize| Point3::new(xe(perim[j][0]), perim[j][0], perim[j][1]);
    let mut f = Vec::new();
    for j in 0..m {
        let k = (j + 1) % m;
        let (a, b, c, d) = (flat(j), mit(j), mit(k), flat(k));
        f.push(Triangle::new(a, c, b));
        f.push(Triangle::new(a, d, c));
    }
    let mean = |at: &dyn Fn(usize) -> Point3| {
        let (mut gx, mut gy, mut gz) = (0.0, 0.0, 0.0);
        for j in 0..m {
            let v = at(j);
            gx += v.x;
            gy += v.y;
            gz += v.z;
        }
        let n = m as f64;
        Point3::new(gx / n, gy / n, gz / n)
    };
    let gf = mean(&flat);
    let gm = mean(&mit);
    for j in 0..m {
        let k = (j + 1) % m;
        f.push(Triangle::new(flat(j), gf, flat(k)));
        f.push(Triangle::new(mit(j), mit(k), gm));
    }
    f
}

// The Rotary Flow params fixture lives in its own file (the 400-line law).
#[path = "rotary_flow_sides/flow_params.rs"]
mod flow_params;
use flow_params::{flow};

/// A world with the ball, a snug round stock along X and the oval
/// prism; the op is added by the caller, because its picks read the
/// imported model's own chains.
fn oval_world() -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Cylinder { diameter: 24.0, height: 36.0 },
            Location { pos: Point3::new(-HALF_L - 1.0, 0.0, 0.0), rot: camcraft_app::geometry::IDENTITY_Q },
        )
        .expect("stock"),
    );
    h.execute(&world, ImportModel::from_mesh("oval", Mesh::from_facets(oval_prism())));
    world
}

/// The azimuth of a point (its y, z) about the stated X axis, in [0, TAU).
fn azimuth(y: f64, z: f64) -> f64 {
    z.atan2(y).rem_euclid(TAU)
}

/// One end loop's chains: the feature chains whose points all stand on
/// the end's plane (`on`), in the loop's own order - the smallest
/// wrapped azimuth first - so the two ends' pick lists correspond. The
/// cap's own fan spokes are feature chains too (a tilted cap's fan
/// slivers are distinct faces, and their seams are its edges); they
/// end at the cap's centroid, so a chain through it is not the loop.
fn loop_picks(world: &World, on: &dyn Fn(&[f64; 3]) -> bool) -> Vec<GeoSel> {
    let centroid_z = oval().iter().map(|p| p[1]).sum::<f64>() / oval().len() as f64;
    let at_centroid = |p: &[f64; 3]| p[1].abs() < 1e-9 && (p[2] - centroid_z).abs() < 1e-6;
    let e = model::find_by_name(world, "oval").expect("oval");
    let f = model::features_of(world, &e).expect("features");
    let mut items: Vec<(Vec<f64>, GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            if pts.len() < 2
                || !pts.iter().all(on)
                || pts.iter().any(at_centroid)
            {
                return None;
            }
            let mut keys: Vec<f64> = pts.iter().map(|p| azimuth(p[1], p[2])).collect();
            keys.sort_by(f64::total_cmp);
            Some((keys, GeoSel { entity: "oval".into(), feature: FeatureSel::Chain(c.id) }))
        })
        .collect();
    // The loop's own order: the chains' azimuth keys, compared whole -
    // two chains that share a corner tie on their smallest azimuth,
    // and the rest of the key decides, the same for both ends.
    items.sort_by(|a, b| {
        for (x, y) in a.0.iter().zip(b.0.iter()) {
            match x.total_cmp(y) {
                std::cmp::Ordering::Equal => continue,
                other => return other,
            }
        }
        a.0.len().cmp(&b.0.len())
    });
    items.into_iter().map(|(_, g)| g).collect()
}

fn add_op(world: &World, picks: SrcRef) {
    let cmd = CreateOperation::new(world, "OP", "BN-0600", picks, flow()).expect("create");
    History::default().execute(world, cmd);
}

fn generate(world: &World) {
    let cmd = GenerateOperation::new(world, "OP").expect("generate");
    History::default().execute(world, cmd);
}

fn is_ok(world: &World) -> bool {
    let e = model::find_by_name(world, "OP").expect("op");
    OpStatus::Ok == operation::status_of(world, &e)
}

fn notes(world: &World) -> Vec<String> {
    let e = model::find_by_name(world, "OP").expect("op");
    model::toolpath_of(world, &e).expect("a cached path").path.notes
}

/// The band the side picks owe: ONE band, at the two loops' own
/// axial offset (29 to 35 mm wide over the oval, read 33 to 37 at
/// the pass line), and EVERY azimuth about the axis machined - the
/// no-sliver law at both ends, not just the seam.
fn assert_band_and_full_wrap(world: &World) {
    let notes = notes(world);
    let width: f64 = notes
        .iter()
        .find(|n| n.contains("band 1 spans"))
        .and_then(|n| n.split("band 1 spans ").nth(1)?.split(" mm").next()?.parse().ok())
        .expect("the band's width is stated");
    assert!(notes.iter().any(|n| n.contains("band 1 spans")) && !notes.iter().any(|n| n.contains("band 2 spans")), "the sides did not span ONE band: {notes:?}");
    assert!((33.0..=37.0).contains(&width), "the band width {width} is not the loops' own offset");
    let e = model::find_by_name(world, "OP").expect("op");
    let ms = model::toolpath_of(world, &e).expect("a cached path").path.moves;
    // Along each cutting feed (within 20 mm of the axis), not at its ends: one chord crosses a flat (#7344).
    let near = |p: Point3| p.y.hypot(p.z) < 20.0;
    let cuts = ms.windows(2).filter(|w| w[1].kind == MoveKind::Feed && near(w[0].to) && near(w[1].to));
    let at = |a: Point3, b: Point3, t: f64| azimuth(a.y + t * (b.y - a.y), a.z + t * (b.z - a.z));
    let mut azs: Vec<f64> = cuts.flat_map(|w| (0..=16).map(move |k| at(w[0].to, w[1].to, k as f64 / 16.0))).collect();
    assert!(azs.len() > 50, "a wrap of cut moves, got {}", azs.len());
    azs.sort_by(|a, b| a.total_cmp(b));
    let mut worst = TAU + azs[0] - azs[azs.len() - 1];
    for w in azs.windows(2) {
        worst = worst.max(w[1] - w[0]);
    }
    assert!(worst < 0.35, "an azimuth of the wrap is left unmachined: worst gap {worst:.3} rad");
}

#[test]
fn the_whole_end_loops_group_into_two_sides_and_cover_the_wrap() {
    // The maintainer's fix: the arcs and the straights of BOTH ends,
    // picked segment by segment as he had to. The grouping joins each
    // end's segments into one side, the kernel receives the two band
    // boundaries, one band is cut, and every azimuth of the wrap is
    // machined - no sliver at either end.
    let world = oval_world();
    let flat = |p: &[f64; 3]| (p[0] + HALF_L).abs() < 1e-6;
    let miter = |p: &[f64; 3]| (p[0] - HALF_L - TILT * p[1]).abs() < 1e-6;
    let mut picks = loop_picks(&world, &flat);
    picks.extend(loop_picks(&world, &miter));
    assert_eq!(picks.len(), 8, "four chains per end loop, got {}", picks.len());
    // The panel's side door: the flat end's four picks read Side A,
    // the miter end's Side B - the grouping order.
    let sides = operation::rotary_flow_sides(&world, &picks);
    assert_eq!(
        sides.iter().map(|s| s.as_deref()).collect::<Vec<_>>(),
        vec![Some("Side A"); 4].into_iter().chain(vec![Some("Side B"); 4]).collect::<Vec<_>>(),
        "the side door disagrees with the grouping: {sides:?}"
    );
    add_op(&world, SrcRef::Selection(picks));
    generate(&world);
    assert!(is_ok(&world), "the whole loops group and generate");
    let notes = notes(&world);
    assert!(
        notes.iter().any(|n| n.contains("group into 2 sides - Side A, Side B")),
        "the notes do not state the two sides: {notes:?}"
    );
    assert_band_and_full_wrap(&world);
}

/// #6076 fix pin (the maintainer's oval part, second report): picking
/// the end loops' edges is an accident of order - the maintainer
/// clicks the loop wherever his cursor lands. The green pin above
/// sorts each end's picks so the two loops start at CORRESPONDING
/// corners; these two pins break that correspondence one way each
/// (Side B's run started at a different corner; Side B picked whole-
/// sale backwards). Before the pairing law the band then wound
/// against itself: the width read a skew (40.5 mm and 37.0 mm measured
/// on the fixture where the loops stand 33-37 apart), the passes
/// skewed, and on the real part the flow stations drift past the
/// angled rim - the maintainer's refusal that "the band is narrower
/// than the tool" on a part where the tool fits. The pins: the band
/// reads the loops' own offset again, and the whole wrap is machined.
#[test]
fn closed_sides_picked_at_mismatched_corners_pair_vertex_to_vertex() {
    let world = oval_world();
    let flat = |p: &[f64; 3]| (p[0] + HALF_L).abs() < 1e-6;
    let miter = |p: &[f64; 3]| (p[0] - HALF_L - TILT * p[1]).abs() < 1e-6;
    let mut picks = loop_picks(&world, &flat);
    // Side B's loop picked from a different corner: rotate its runs.
    let mut b = loop_picks(&world, &miter);
    b.rotate_left(2);
    picks.extend(b);
    add_op(&world, SrcRef::Selection(picks));
    generate(&world);
    assert!(is_ok(&world), "mismatched pick start refused: {:?}", notes(&world));
    assert!(
        notes(&world).iter().any(|n| n.contains("winds from the vertex nearest")),
        "the pairing law does not say it re-anchored the closed side: {:?}",
        notes(&world)
    );
    assert_band_and_full_wrap(&world);
}

#[test]
fn closed_sides_picked_backwards_pair_vertex_to_vertex() {
    let world = oval_world();
    let flat = |p: &[f64; 3]| (p[0] + HALF_L).abs() < 1e-6;
    let miter = |p: &[f64; 3]| (p[0] - HALF_L - TILT * p[1]).abs() < 1e-6;
    let mut picks = loop_picks(&world, &flat);
    let mut b = loop_picks(&world, &miter);
    b.reverse();
    picks.extend(b);
    add_op(&world, SrcRef::Selection(picks));
    generate(&world);
    assert!(is_ok(&world), "reverse pick order refused: {:?}", notes(&world));
    let notes = notes(&world);
    let width: f64 = notes
        .iter()
        .find(|n| n.contains("band 1 spans"))
        .and_then(|n| n.split("band 1 spans ").nth(1)?.split(" mm").next()?.parse().ok())
        .expect("the band's width is stated");
    assert!((33.0..=37.0).contains(&width), "the band width {width} is not the loops' own offset");
    assert!(
        notes.iter().any(|n| n.contains("winds from the vertex nearest")),
        "the pairing law does not say it re-anchored the closed side: {notes:?}"
    );
}

#[test]
fn a_partial_side_refuses_the_full_wrap_by_name_and_falls_back() {
    // The maintainer's "it works, but doesn't do the full wrap": one
    // arc per end. Each side winds a fraction of a turn - the angular
    // extent is not whole - so the full wrap is refused BY NAME for
    // each side, and the band falls back to the sides as picked. The
    // program is never a silent partial wrap.
    let world = oval_world();
    let flat = |p: &[f64; 3]| (p[0] + HALF_L).abs() < 1e-6;
    let miter = |p: &[f64; 3]| (p[0] - HALF_L - TILT * p[1]).abs() < 1e-6;
    // Only the arc of each loop: the chains whose points span more
    // than two azimuths of the loop (the straights span one corner to
    // corner run; the arc spans the top).
    let arc_of = |on: &dyn Fn(&[f64; 3]) -> bool| {
        loop_picks(&world, on)
            .into_iter()
            .find(|g| match &g.feature {
                FeatureSel::Chain(id) => {
                    let e = model::find_by_name(&world, "oval").expect("oval");
                    let f = model::features_of(&world, &e).expect("features");
                    let c = model::resolve_chain(&f, *id).expect("chain");
                    feature::chain_points(&f, &c).len() > 4
                }
                _ => false,
            })
            .expect("the end loop's arc chain")
    };
    let picks = vec![arc_of(&flat), arc_of(&miter)];
    add_op(&world, SrcRef::Selection(picks));
    generate(&world);
    assert!(is_ok(&world), "the partial sides fall back and still machine the band");
    let notes = notes(&world);
    let refusals = notes.iter().filter(|n| n.contains("does not close for the full wrap")).count();
    assert_eq!(refusals, 2, "each partial side refuses the full wrap by name: {notes:?}");
    // The winding each note states is the arc's own fraction of a turn
    // (a third of the way around, the walk's own sign either way) -
    // never a whole turn, never a silent pass.
    let winding = |side: &str| {
        notes
            .iter()
            .find(|n| n.contains(side) && n.contains("winds"))
            .and_then(|n| n.split("winds ").nth(1)?.split(" turns").next()?.parse::<f64>().ok())
            .expect(side)
    };
    let (a, b) = (winding("Side A"), winding("Side B"));
    // Not a whole turn by the closure law's own margin (0.05 turns).
    assert!(
        a.abs() > 0.2 && a.abs() < 0.45,
        "Side A's stated winding {a} is not the arc's fraction of a turn"
    );
    assert!(
        b.abs() > 0.2 && b.abs() < 0.45,
        "Side B's stated winding {b} is not the arc's fraction of a turn"
    );
    assert!(
        notes.iter().any(|n| n.contains("Side A winds") && n.contains("falls back to the lap band")),
        "Side A's winding is not stated with the fallback: {notes:?}"
    );
    assert!(
        notes.iter().any(|n| n.contains("Side B winds") && n.contains("falls back to the lap band")),
        "Side B's winding is not stated with the fallback: {notes:?}"
    );
}
