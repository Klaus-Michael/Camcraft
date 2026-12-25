//! #6534 pins: the depth ladder reads a bounded number of planes for a whole-model ring that is
//! clear of the part, and refuses by name when its work budget is spent.
//! Provenance: synthetic box meshes with subdivided walls; no vendor material consulted.

use super::planes::{
    FRESH_READS, LAST_SCOPE_WORK, PROVEN_FLANK_READS, READ_ONLY_DIVISOR, SHADOW_FAULT, Scope, Sections, exhaust_scope_for_test, flank_planes,
};
use super::ladder;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle, cube};
use crate::links::Links;
use crate::machining2d::{
    ContourFinish, ContourParams, GenError, Lead, Side, contour_finish_whole, contour_whole_bodies, contour_whole_bodies_with,
};
use crate::machining3d::Entry3D;

/// A closed box `[0,w] x [0,d] x [0,h]` whose four walls are cut into `strips` horizontal bands
/// at distinct heights (a dense mesh: `strips + 1` vertex heights, as a modelled thread has).
fn dense_box(w: f64, d: f64, h: f64, strips: usize) -> Vec<Triangle> {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let corners = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
    let zs: Vec<f64> = (0..=strips).map(|i| h * i as f64 / strips as f64 + 1e-4 * ((i * 7919) % 13) as f64 * f64::from(i > 0 && i < strips)).collect();
    let mut f = Vec::new();
    for k in 0..4 {
        let ((x0, y0), (x1, y1)) = (corners[k], corners[(k + 1) % 4]);
        for pair in zs.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            f.push(Triangle::new(p(x0, y0, a), p(x1, y1, a), p(x1, y1, b)));
            f.push(Triangle::new(p(x0, y0, a), p(x1, y1, b), p(x0, y0, b)));
        }
    }
    let c = |k: usize, z: f64| p(corners[k].0, corners[k].1, z);
    f.push(Triangle::new(c(0, h), c(1, h), c(2, h)));
    f.push(Triangle::new(c(0, h), c(2, h), c(3, h)));
    f.push(Triangle::new(c(0, 0.0), c(2, 0.0), c(1, 0.0)));
    f.push(Triangle::new(c(0, 0.0), c(3, 0.0), c(2, 0.0)));
    f
}

fn params(side: Side, top_z: f64, bottom_z: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 35.0,
        retract_z: 25.0,
        top_z,
        bottom_z,
        stepdown: 2.0,
        feed: 1200.0,
        plunge_feed: 400.0,
        climb: true,
        side,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn rect(w: f64, d: f64) -> Region {
    let pts = vec![Point2::new(0.0, 0.0), Point2::new(w, 0.0), Point2::new(w, d), Point2::new(0.0, d)];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

#[test]
fn whole_model_outside_ring_clear_of_a_dense_mesh_reads_a_bounded_number_of_planes() {
    // 2000 wall strips = 2001 distinct vertex heights; 5 stepdown levels. Before #6534 every
    // level read 256 flank planes (1300+ readings of a 16k-facet part); now a proven-clear ring
    // reads the tip plane and an even sample of PROVEN_FLANK_READS flank planes per level.
    let facets = dense_box(30.0, 40.0, 10.0, 2000);
    let p = params(Side::Outside, 10.0, 0.0);
    FRESH_READS.with(|c| c.set(0));
    let path = contour_whole_bodies(&rect(30.0, 40.0), &facets, &[], &p).expect("a clear outside contour generates");
    assert!(!path.moves.is_empty(), "the contour cuts");
    let reads = FRESH_READS.with(std::cell::Cell::get);
    eprintln!("fresh plane reads: {reads}");
    // levels (5) x (tip + sampled flank) + the reach/first-split reads: far below 5 x 256.
    assert!(reads <= 5 * (PROVEN_FLANK_READS + 1) + 40, "fresh plane reads {reads}");
}

#[test]
fn plane_work_budget_refuses_by_name() {
    let facets = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0)).facets.to_vec();
    // #8524: only the 8 side-wall triangles reach interior planes (z = 3, 4, 5).
    let reach = 8;
    let mut sec = Sections::with_budget(&facets, &[], 2 * reach);
    assert!(sec.read(3.0, true).is_ok());
    assert!(sec.read(4.0, true).is_ok());
    let why = sec.read(5.0, true).err().expect("the third fresh plane is over budget").to_string();
    assert!(why.contains("work budget"), "named refusal: {why}");
    assert!(sec.read(6.0, false).is_err(), "a readable-only reading spends the same budget");
    // A plane read before the budget ran out stays readable (cached).
    assert!(sec.read(3.0, true).is_ok());
}

#[test]
fn flank_to_tip_reuses_the_section_and_charges_only_the_full_allowance() {
    let facets = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0)).facets.to_vec();
    // #8524: only the 8 side-wall triangles reach interior planes (z = 3, 4).
    let reach = 8;
    let mut sec = Sections::with_budget(&facets, &[], reach + reach / READ_ONLY_DIVISOR);
    FRESH_READS.with(|c| c.set(0));
    assert!(sec.read(3.0, false).is_ok());
    assert!(sec.read(3.0, true).is_ok());
    assert!(sec.read(3.0, true).is_ok());
    assert!(sec.read(4.0, false).is_ok());
    assert_eq!(FRESH_READS.with(std::cell::Cell::get), 2);
    let why = sec.read(4.0, true).err().expect("the next upgrade exceeds the budget");
    assert!(why.contains("work budget"), "{why}");
}

#[test]
fn planes_only_count_and_read_triangles_that_reach_them() {
    // A main plate (0..20 mm, 12 facets) plus 400 thin disconnected bands in 10..12 mm
    // (simulating fine modeled threads that do not touch the lower plane z = 3.0).
    let mut facets = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 40.0, 20.0)).facets.to_vec();
    for i in 0..400 {
        let z0 = 10.0 + f64::from(i) * 0.005;
        let z1 = z0 + 0.002;
        facets.extend(cube(Point3::new(15.0, 15.0, z0), Point3::new(25.0, 25.0, z1)).facets.iter().copied());
    }
    let total = facets.len();
    assert!(total > 4_800, "fixture carries thousands of thin-band facets: {total}");
    {
        let _scope = Scope::enter();
        // Budget is far below `total`: charging all facets for z = 3.0 would fail.
        let mut sec = Sections::with_budget(&facets, &[], 100);
        assert!(sec.read(3.0, true).is_ok(), "plane z = 3.0 only reads the 8 plate wall facets");
    }
    assert_eq!(LAST_SCOPE_WORK.with(std::cell::Cell::get), 8);
}

#[test]
fn flank_samples_cover_the_window_ends_and_unproven_rings_keep_the_lowest() {
    let heights: Vec<f64> = (0..1000).map(f64::from).collect();
    let proven = flank_planes(&heights, 10.5, 900.5, true, 256);
    assert_eq!(proven.len(), PROVEN_FLANK_READS);
    assert_eq!((proven[0], proven[proven.len() - 1]), (11.0, 900.0));
    let unproven = flank_planes(&heights, 10.5, 900.5, false, 256);
    assert_eq!(unproven.len(), 256);
    assert_eq!(unproven[0], 11.0);
    let few = flank_planes(&heights, 10.5, 14.5, true, 256);
    assert_eq!(few, vec![11.0, 12.0, 13.0, 14.0], "a small window is read whole");
}

/// A ring 10 mm outside the 30 x 40 box: clear of its XY hull, so a "proven" ring.
fn ring_outside() -> Vec<Point2> {
    vec![Point2::new(-10.0, -10.0), Point2::new(40.0, -10.0), Point2::new(40.0, 50.0), Point2::new(-10.0, 50.0)]
}

/// A ring inside the box: never clear of the hull, so an unproven ring.
fn ring_inside() -> Vec<Point2> {
    vec![Point2::new(8.0, 8.0), Point2::new(22.0, 8.0), Point2::new(22.0, 32.0), Point2::new(8.0, 32.0)]
}

#[test]
fn hull_clear_ring_refuses_an_unreadable_sampled_plane_through_the_contour_path() {
    // A box of 8 strips (9 heights: all of them sampled) with an open triangle inside it that
    // spans Z 4.9 to 5.1. The ring is far outside the hull, so it is "proven clear"; the plane
    // the open triangle breaks is read all the same and refuses, by name.
    let mut facets = dense_box(30.0, 40.0, 10.0, 8);
    let first_end = facets.len();
    facets.push(Triangle::new(Point3::new(10.0, 20.0, 4.9), Point3::new(12.0, 20.0, 4.9), Point3::new(11.0, 20.0, 5.1)));
    let bodies = [0..first_end, first_end..facets.len()];
    let p = params(Side::Outside, 10.0, 0.0);
    let err = contour_whole_bodies(&rect(30.0, 40.0), &facets, &bodies, &p).expect_err("the unreadable plane refuses");
    let msg = err.to_string();
    assert!(matches!(err, GenError::Model(_)), "a model error, got {err:?}");
    assert!(msg.contains("cannot section") && msg.contains("mesh is open"), "named section failure: {msg}");
    assert!(!msg.contains("solid below") && !msg.contains("meets the part"), "never claims material: {msg}");
}

#[test]
fn spent_plane_budget_refuses_by_name_through_the_ladder_for_proven_and_unproven_rings() {
    let facets = dense_box(30.0, 40.0, 10.0, 8);
    let zs = [8.0, 6.0, 4.0];
    for ring in [ring_outside(), ring_inside()] {
        let mut notes = Vec::new();
        let _scope = Scope::enter();
        exhaust_scope_for_test();
        let lad = ladder(std::slice::from_ref(&ring), &facets, &[], &zs, 10.0, 3.0, 0.0, &mut notes);
        let why = lad.unread[0].as_deref().expect("a spent budget is an unreadable plane, not a dropped level");
        assert!(why.contains("work budget"), "named refusal: {why}");
        assert!(lad.per_ring[0].is_empty(), "no level is walked: {:?}", lad.per_ring[0]);
        assert!(notes.iter().any(|n| n.contains("cannot be sectioned")), "{notes:?}");
    }
    // End to end: the whole-model contour of a clear outside ring refuses by name too.
    let _scope = Scope::enter();
    exhaust_scope_for_test();
    let err = contour_whole_bodies(&rect(30.0, 40.0), &facets, &[], &params(Side::Outside, 10.0, 0.0))
        .expect_err("a spent budget refuses the contour");
    assert!(err.to_string().contains("work budget"), "named in the refusal: {err}");
}

#[test]
fn the_plane_budget_is_per_generate_and_clears_with_its_scope() {
    let facets = dense_box(30.0, 40.0, 10.0, 8);
    let ring = ring_outside();
    {
        let _scope = Scope::enter();
        exhaust_scope_for_test();
        let _inner = Scope::enter(); // a nested scope joins the spent budget
        let mut notes = Vec::new();
        let lad = ladder(std::slice::from_ref(&ring), &facets, &[], &[8.0], 10.0, 3.0, 0.0, &mut notes);
        assert!(lad.unread[0].is_some(), "the nested scope shares the spent budget");
    }
    let mut notes = Vec::new();
    let lad = ladder(std::slice::from_ref(&ring), &facets, &[], &[8.0], 10.0, 3.0, 0.0, &mut notes);
    assert!(lad.unread[0].is_none(), "the next generate starts from zero: {:?}", lad.unread);
    assert_eq!(lad.per_ring[0], vec![8.0]);
}

#[test]
fn a_shadow_failure_at_a_tip_plane_still_refuses_for_a_hull_clear_ring() {
    // The tip plane of each level is read in full: section and overhead shadow.
    let facets = dense_box(30.0, 40.0, 10.0, 8);
    let ring = ring_outside();
    SHADOW_FAULT.with(|f| f.set(Some(8.0)));
    let mut notes = Vec::new();
    let lad = ladder(std::slice::from_ref(&ring), &facets, &[], &[8.0], 10.0, 3.0, 0.0, &mut notes);
    SHADOW_FAULT.with(|f| f.set(None));
    let why = lad.unread[0].as_deref().expect("a shadow failure at the tip is an unreadable plane");
    assert!(why.contains("injected shadow failure"), "{why}");
    assert!(lad.per_ring[0].is_empty());
}

#[test]
fn a_shadow_failure_at_a_sampled_flank_refuses_for_a_hull_clear_ring() {
    let facets = dense_box(30.0, 40.0, 10.0, 8);
    let ring = ring_outside();
    SHADOW_FAULT.with(|f| f.set(Some(facets[14].a.z)));
    let mut notes = Vec::new();
    let lad = ladder(&[ring], &facets, &[], &[8.0], 10.0, 3.0, 0.0, &mut notes);
    SHADOW_FAULT.with(|f| f.set(None));
    let why = lad.unread[0].as_deref().expect("a shadow failure at a sampled flank refuses");
    assert!(why.contains("injected shadow failure"), "{why}");
    assert!(lad.per_ring[0].is_empty());
}

#[test]
fn shadow_failure_in_floor_search_is_an_unreadable_plane() {
    let facets = dense_box(30.0, 40.0, 10.0, 8);
    let ring = ring_inside();
    SHADOW_FAULT.with(|f| f.set(Some(facets[14].a.z)));
    let mut notes = Vec::new();
    let lad = ladder(&[ring], &facets, &[], &[10.0, 5.0], 11.0, 3.0, 0.0, &mut notes);
    SHADOW_FAULT.with(|f| f.set(None));
    let why = lad.unread[0].as_deref().expect("an unreadable floor must refuse by name");
    assert!(why.contains("injected shadow failure"), "{why}");
    assert_eq!(lad.per_ring[0], vec![10.0]);
    assert!(notes.iter().all(|note| !note.contains("solid below")), "{notes:?}");
}

#[test]
fn out_of_range_shadow_facet_refuses_below_its_top() {
    // Test the shadow reader directly: the section also rejects this facet
    // during its whole-mesh coordinate check.
    let facets = [Triangle::new(
        Point3::new(2e12, 0.0, 10.0),
        Point3::new(2e12, 1.0, 10.0),
        Point3::new(2e12 + 1.0, 0.0, 10.0),
    )];
    let shadow = super::shadow::ShadowIndex::new(&facets);
    assert!(shadow.validate_plane(10.0).is_ok());
    let why = shadow.validate_plane(5.0).expect_err("the unsupported shadow refuses");
    assert!(why.contains("overhead shadow") && why.contains("coordinate range"), "{why}");
}

/// Two touching bodies (a narrow block on a wide base), so the outline grows below Top Z.
fn stepped() -> Vec<Triangle> {
    let mut f = cube(Point3::new(-20.0, -20.0, -9.0), Point3::new(20.0, 20.0, -3.0)).facets.to_vec();
    f.extend(cube(Point3::new(-10.0, -10.0, -3.0), Point3::new(10.0, 10.0, 0.0)).facets.iter().copied());
    f
}

#[test]
fn the_radial_bands_of_a_finish_sequence_share_one_plane_budget() {
    let facets = stepped();
    let bodies = [0..12, 12..24];
    let mut p = params(Side::Outside, 0.0, -6.0);
    p.stepdown = 3.0;
    p.lead = Lead::Arc { radius: 1.0 };
    let top = rect_at(-10.0, 10.0);
    FRESH_READS.with(|c| c.set(0));
    contour_whole_bodies_with(&top, &facets, &bodies, &p, &mut Ok).expect("one band generates");
    let one = LAST_SCOPE_WORK.with(std::cell::Cell::get);
    let one_reads = FRESH_READS.with(|c| c.replace(0));
    assert!(one > 0 && one_reads > 0, "the single band read planes");
    let f = ContourFinish { allowance: 0.5, passes: 1, spring_passes: 0 };
    contour_finish_whole(&top, &facets, &bodies, &p, &f, None, &mut Ok).expect("two bands generate");
    let both = LAST_SCOPE_WORK.with(std::cell::Cell::get);
    let both_reads = FRESH_READS.with(std::cell::Cell::get);
    // One scope over both radial bands holds both bands' work and readings: the second band
    // reads (and is charged for) only the planes the first did not. One scope per band would
    // read every plane again (about twice `one_reads`).
    assert!(both >= one, "the bands' work is held together: one band {one}, two bands {both}");
    assert!(both_reads * 2 < one_reads * 3, "the bands share one scope: one band read {one_reads}, two bands {both_reads}");
}

fn rect_at(lo: f64, hi: f64) -> Region {
    let pts = vec![Point2::new(lo, lo), Point2::new(hi, lo), Point2::new(hi, hi), Point2::new(lo, hi)];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// A square frustum: top `[inset, w - inset]^2` at Z `h`, bottom `[0, w]^2` at Z 0, its four
/// sloped walls cut into `strips` bands at distinct heights. Its outline grows at every level
/// below Top Z, so the whole-model contour opens a new band (and a reach-up) at each level.
fn dense_frustum(w: f64, inset: f64, h: f64, strips: usize) -> Vec<Triangle> {
    let corner = |k: usize, z: f64| {
        let t = inset * z / h;
        let (x, y) = [(t, t), (w - t, t), (w - t, w - t), (t, w - t)][k];
        Point3::new(x, y, z)
    };
    let zs: Vec<f64> = (0..=strips).map(|i| h * i as f64 / strips as f64 + 1e-4 * ((i * 7919) % 13) as f64 * f64::from(i > 0 && i < strips)).collect();
    let mut f = Vec::new();
    for k in 0..4 {
        let n = (k + 1) % 4;
        for pair in zs.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            f.push(Triangle::new(corner(k, a), corner(n, a), corner(n, b)));
            f.push(Triangle::new(corner(k, a), corner(n, b), corner(k, b)));
        }
    }
    f.push(Triangle::new(corner(0, h), corner(1, h), corner(2, h)));
    f.push(Triangle::new(corner(0, h), corner(2, h), corner(3, h)));
    f.push(Triangle::new(corner(0, 0.0), corner(2, 0.0), corner(1, 0.0)));
    f.push(Triangle::new(corner(0, 0.0), corner(3, 0.0), corner(2, 0.0)));
    f
}

#[test]
fn ladders_of_one_generate_read_each_plane_of_the_part_once() {
    let facets = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0)).facets.to_vec();
    let other = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 12.0)).facets.to_vec();
    FRESH_READS.with(|c| c.set(0));
    {
        let _scope = Scope::enter();
        Sections::new(&facets, &[]).read(3.0, false).expect("reads");
        let mut again = Sections::new(&facets, &[]);
        again.read(3.0, false).expect("the second ladder takes the first one's plane");
        assert_eq!(FRESH_READS.with(std::cell::Cell::get), 1, "one fresh read for one plane");
        again.read(3.0, true).expect("upgrades in place");
        drop(again);
        Sections::new(&facets, &[]).read(3.0, true).expect("reads");
        assert_eq!(FRESH_READS.with(std::cell::Cell::get), 1, "the upgraded plane is kept too");
        Sections::new(&other, &[]).read(3.0, true).expect("another part reads its own plane");
        assert_eq!(FRESH_READS.with(std::cell::Cell::get), 2);
    }
    // Charged once: the full allowance of the reaching (8 side-wall) facets for each part.
    assert_eq!(LAST_SCOPE_WORK.with(std::cell::Cell::get), 16);
    let _next = Scope::enter();
    Sections::new(&facets, &[]).read(3.0, true).expect("reads");
    assert_eq!(FRESH_READS.with(std::cell::Cell::get), 3, "the next generate reads its part afresh");
}

#[test]
fn a_whole_model_outline_that_grows_at_every_level_reads_each_plane_once() {
    // A 40 mm frustum whose walls slope out 1:1 over 10 mm, cut in 400 bands (401 heights).
    // Its outline grows at each of the 10 levels: the contour opens a band and a reach-up
    // per level, each with its own ladder over the same planes. Before the readings were
    // kept across ladders, the later ladders read again the planes of every earlier one
    // (quadratic in the levels), and a finer part spent the whole plane budget.
    let facets = dense_frustum(40.0, 10.0, 10.0, 400);
    let heights = {
        let mut v: Vec<u64> = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).map(f64::to_bits).collect();
        v.sort_unstable();
        v.dedup();
        v.len()
    };
    let mut p = params(Side::Outside, 10.0, 0.0);
    p.stepdown = 1.0;
    FRESH_READS.with(|c| c.set(0));
    let path = contour_whole_bodies(&rect_at(10.0, 30.0), &facets, &[], &p).expect("the sloped outline generates");
    assert!(!path.moves.is_empty(), "the contour cuts");
    let reads = FRESH_READS.with(std::cell::Cell::get);
    eprintln!("fresh plane reads: {reads} over {heights} vertex heights");
    // Each plane at most once: the vertex heights and the levels' own tip planes.
    assert!(reads <= heights + 2 * 11, "fresh plane reads {reads} over {heights} heights");
}
