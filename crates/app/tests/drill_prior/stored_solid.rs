//! Issue #6853: a Drill operation's stored hole list is checked against
//! the model at generate. A stale stored hole (a blind bore that opens on
//! the bottom face, kept as a through Z hole from the top) once generated
//! with status ok at an R plane over the part and drilled through 6 mm of
//! solid; at R 6 it was refused with advice to raise the R plane, which
//! led to the gouge. Both are now refused by name (part solid over the
//! stored mouth), and the message tells the user to detect the holes
//! again. A stored hole that matches the model still generates. On a
//! stock source each kept part is judged as its own solid: two parts
//! that stand in the same place do not cancel each other's crossings.
//! Provenance: our own fixtures, specced from the Prime Directive; no
//! vendor material.
//!
//! Gate map: covers camcraft_motion::drilling (stored_solid's stored-hole
//! law, with its boundary rule), app::operation (the Z arm of generate's
//! Drill, keep_law::parts_in_stock's part ranges).
//! Lane shape: the tests here run in seconds; the stored-hole sweep is a
//! release heavy test (`app heavy: drill_prior`).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
use camcraft_app::drilling::{self, CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOP: f64 = 12.0;
const BORE_TOP: f64 = 6.0;
const HALF: f64 = 2.05;

fn flip(t: &Triangle) -> Triangle {
    Triangle::new(t.a, t.c, t.b)
}

/// The 40 x 40 face at `z` around the square hole `2 HALF` wide at the
/// origin; `up` winds it to face +Z, else -Z.
fn ring(z: f64, up: bool, f: &mut Vec<Triangle>) {
    let o = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
    let i = [(-HALF, -HALF), (HALF, -HALF), (HALF, HALF), (-HALF, HALF)];
    let p = |(x, y): (f64, f64)| Point3::new(x, y, z);
    for k in 0..4 {
        let n = (k + 1) % 4;
        let (a, b, c, d) = (p(o[k]), p(o[n]), p(i[n]), p(i[k]));
        if up {
            f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
        } else {
            f.extend([Triangle::new(a, c, b), Triangle::new(a, d, c)]);
        }
    }
}

/// A 40 x 40 x 12 plate with a square bore at the origin, 6 mm deep.
/// `from_top`: the bore opens on the top face, blind to Z 6. Otherwise
/// it opens on the bottom face and stops at Z 6, under 6 mm of solid
/// (the part of #6853). Outward-wound.
fn plate(from_top: bool) -> Mesh {
    let outer = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, TOP));
    let mut f: Vec<Triangle> = outer.facets[4..12].to_vec();
    if from_top {
        let inner = cube(Point3::new(-HALF, -HALF, BORE_TOP), Point3::new(HALF, HALF, TOP));
        f.extend(outer.facets[0..2].iter().cloned());
        ring(TOP, true, &mut f);
        f.extend(inner.facets[4..12].iter().map(flip));
        f.extend(inner.facets[0..2].iter().map(flip));
    } else {
        let inner = cube(Point3::new(-HALF, -HALF, 0.0), Point3::new(HALF, HALF, BORE_TOP));
        f.extend(outer.facets[2..4].iter().cloned());
        ring(0.0, false, &mut f);
        f.extend(inner.facets[4..12].iter().map(flip));
        f.extend(inner.facets[2..4].iter().map(flip));
    }
    Mesh::from_facets(f)
}

/// The face at `z` over `[lo, hi]` in X and Y, cut on a grid whose lines
/// are the face bounds and the X and Y of each probe point of `h`: each
/// probe line meets a vertex that six facets share. `up` winds it +Z.
fn grid_face(z: f64, lo: f64, hi: f64, h: &Hole, up: bool, f: &mut Vec<Triangle>) {
    let probes = drilling::stored_probe_points(h);
    let axis = |pick: fn(&(f64, f64)) -> f64| {
        let mut v: Vec<f64> = [lo, -HALF, HALF, hi].into_iter().chain(probes.iter().map(pick)).filter(|c| (lo..=hi).contains(c)).collect();
        v.sort_by(f64::total_cmp);
        v.dedup();
        v
    };
    let (xs, ys) = (axis(|p| p.0), axis(|p| p.1));
    let p = |x, y| Point3::new(x, y, z);
    for wx in xs.windows(2) {
        for wy in ys.windows(2) {
            let (a, b, c, d) = (p(wx[0], wy[0]), p(wx[1], wy[0]), p(wx[1], wy[1]), p(wx[0], wy[1]));
            let pair = [Triangle::new(a, b, c), Triangle::new(a, c, d)];
            f.extend(pair.iter().map(|t| if up { *t } else { flip(t) }));
        }
    }
}

/// The bottom-bore plate of [`plate`] with its top face and bore ceiling
/// cut on the probe grid of `h` (the review probe of #6870).
fn grid_plate(h: &Hole) -> Mesh {
    let outer = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, TOP));
    let inner = cube(Point3::new(-HALF, -HALF, 0.0), Point3::new(HALF, HALF, BORE_TOP));
    let mut f: Vec<Triangle> = outer.facets[4..12].to_vec();
    grid_face(TOP, -20.0, 20.0, h, true, &mut f);
    ring(0.0, false, &mut f);
    f.extend(inner.facets[4..12].iter().map(flip));
    grid_face(BORE_TOP, -HALF, HALF, h, false, &mut f);
    Mesh::from_facets(f)
}

/// The 4 mm drill, with a 30 mm flute: the reach law never stops a
/// stored hole here before the stored-hole law reads it.
fn add_drill(world: &World, h: &mut History) {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "DR-0400").map(|(_, t)| t).expect("catalog");
    t.flute_len = 30.0;
    h.execute(world, AddTool::new(world, "DR-0400", t).expect("tool"));
}

fn world_of(from_top: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", plate(from_top)));
    add_drill(&world, &mut h);
    (world, h)
}

/// `copies` bottom-bore plates in one place, each its own model, in a
/// stock of the plate's footprint: the parts a stock-source Drill keeps.
fn stock_world(copies: usize) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    for k in 0..copies {
        h.execute(&world, ImportModel::from_mesh(&format!("plate{k}"), plate(false)));
    }
    let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP + 0.5 };
    h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    add_drill(&world, &mut h);
    (world, h)
}

/// One stored Z hole at the origin from `entry_z` to `floor_z`.
fn drill_op(entry_z: f64, floor_z: f64, through: bool, r: f64) -> Operation {
    drill_at(Point2::new(0.0, 0.0), entry_z, floor_z, through, r, SrcRef::Entity("plate".into()))
}

/// One stored Z hole at `xy` from `entry_z` to `floor_z`, on `src`.
fn drill_at(xy: Point2, entry_z: f64, floor_z: f64, through: bool, r: f64, src: SrcRef) -> Operation {
    let hole = Hole { xy, radius: 2.0, entry_z, floor_z, through, stepped: false };
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(r + 15.0),
        retract_z: None,
        top_z: Height::fixed(r),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    Operation {
        tool: "DR-0400".into(),
        src,
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    }
}

/// The generate's stored-hole refusal, if it refused with that law.
fn stored_refusal(world: &World, op: &Operation) -> Option<String> {
    operation::generate(world, op, "").err().map(|e| e.to_string()).filter(|e| e.contains("solid part over its entry Z"))
}

#[test]
fn a_stored_through_hole_over_a_bottom_bore_is_refused_at_r6_and_r14() {
    let (world, _h) = world_of(false);
    for r in [BORE_TOP, 14.0] {
        // The stored list of #6853: a through hole entering at Z 6.
        let err = operation::generate(&world, &drill_op(BORE_TOP, 0.0, true, r), "").err();
        assert_eq!(err.as_ref().and_then(|e| e.location()), Some(Point3::new(0.0, 0.0, TOP)), "R {r}: {err:?}");
        let e = err.map(|e| e.to_string()).unwrap_or_else(|| panic!("R {r}: the drill through 6 mm of solid generated"));
        for word in ["stored hole 1 at (0.000, 0.000)", "solid part over its entry Z 6.000", "to Z 12.000", "detect the holes again"] {
            assert!(e.contains(word), "R {r}: the refusal names '{word}': {e}");
        }
        assert!(!e.contains("raise Top of Part Z"), "R {r}: the refusal must not advise a higher R plane: {e}");
    }
}

#[test]
fn a_stored_hole_that_matches_a_real_blind_hole_generates() {
    let (world, _h) = world_of(true);
    for r in [TOP, 14.0] {
        let (tp, _) = operation::generate(&world, &drill_op(TOP, BORE_TOP, false, r), "").unwrap_or_else(|e| panic!("R {r}: {e}"));
        assert!(!tp.cycles.is_empty(), "R {r}: the blind hole is drilled");
    }
}

/// The review probe of #6870: two kept parts in one place once paired
/// their duplicated crossings into zero-length runs and let the cycle
/// through; each kept part is now its own solid.
#[test]
fn a_stock_source_refuses_the_stored_hole_under_one_or_two_kept_parts() {
    for copies in [1, 2] {
        let (world, _h) = stock_world(copies);
        let op = drill_at(Point2::new(0.0, 0.0), BORE_TOP, 0.0, true, 14.0, SrcRef::Stock);
        let res = operation::generate(&world, &op, "").map(|_| ()).map_err(|e| e.to_string());
        let named = res.as_ref().err().is_some_and(|e| e.contains("solid part over its entry Z 6.000"));
        assert!(named, "{copies} kept part(s): the drill through 6 mm of kept solid is refused by name: {res:?}");
    }
}

/// The review probe of #6870 (BLOCKER 1): the top face and the bore
/// ceiling cut on a grid that holds all three probe points, so each probe
/// line meets six facets at one vertex on each face. Those crossings once
/// paired into zero-length runs and the cycle generated through 6 mm of
/// solid; now no probe line is clear and the hole is refused as not
/// judged, at R 6 and R 14.
#[test]
fn a_bottom_bore_cut_on_the_probe_grid_is_refused_not_drilled() {
    let world = new_world();
    let mut h = History::default();
    let op = drill_op(BORE_TOP, 0.0, true, 14.0);
    let OpParams::Drill { holes, .. } = &op.params else { panic!("a drill op") };
    let mesh = grid_plate(&holes[0]);
    let shared = drilling::stored_probe_points(&holes[0])
        .iter()
        .all(|&(x, y)| mesh.facets.iter().filter(|t| [t.a, t.b, t.c].iter().any(|p| p.x == x && p.y == y && p.z == TOP)).count() == 6);
    assert!(shared, "each probe line meets a six-facet vertex of the top face");
    h.execute(&world, ImportModel::from_mesh("plate", mesh));
    add_drill(&world, &mut h);
    for r in [BORE_TOP, 14.0] {
        let res = operation::generate(&world, &drill_op(BORE_TOP, 0.0, true, r), "").map(|(tp, _)| tp.cycles.len());
        let e = res.as_ref().err().map(ToString::to_string).unwrap_or_else(|| panic!("R {r}: the drill through 6 mm of solid generated: {res:?}"));
        for word in ["stored hole 1 at (0.000, 0.000)", "cannot be judged", "detect the holes again"] {
            assert!(e.contains(word), "R {r}: the refusal names '{word}': {e}");
        }
    }
}

/// The stored-hole law over a grid of holes, on a part source and on a
/// stock source with one to three kept parts in one place: every stored
/// entry under the top face has part solid over it and is refused by
/// name; no entry on the top face is refused by this law.
#[test]
#[ignore = "heavy lane: app heavy: drill_prior (#6853 stored-hole sweep, 240 generates) - run with --release -- --ignored"]
fn the_stored_hole_law_refuses_each_entry_under_solid_over_a_grid() {
    let mut worlds = vec![("part source", world_of(false), SrcRef::Entity("plate".into()))];
    for copies in 1..=3 {
        worlds.push(("stock source", stock_world(copies), SrcRef::Stock));
    }
    let mut refused = 0;
    for (what, (world, _h), src) in &worlds {
        for x in [-15.0, -8.0, 0.0, 8.0, 15.0] {
            for y in [-15.0, 0.0, 15.0] {
                for entry in [3.0, BORE_TOP, 9.0, TOP] {
                    let op = drill_at(Point2::new(x, y), entry, 0.0, true, TOP + 2.0, src.clone());
                    let e = stored_refusal(world, &op);
                    if entry < TOP {
                        assert!(e.is_some(), "{what} ({x}, {y}) entry {entry}: solid over the mouth is refused by name");
                        refused += 1;
                    } else {
                        assert!(e.is_none(), "{what} ({x}, {y}) entry {entry}: a top-face mouth has air over it: {e:?}");
                    }
                }
            }
        }
    }
    assert_eq!(refused, 4 * 15 * 3, "each entry under the top face is refused");
}
