//! #8495: an Outside contour of two parts nearer to each other than the tool
//! says by name where the stock between them stays.
//! Gate map: covers camcraft_motion::machining2d (contour_part_gap, contour_region, contour_avoid, contour_finish, contour_whole, contour_whole_finish, contour_avoid_whole).
//! Provenance: our own tests, over round and square prisms made here.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle, cube};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{
    ContourFinish, ContourParams, Lead, Side, contour, contour_finish_bands, contour_finish_whole, contour_on_picked, contour_on_picked_avoid,
    contour_whole_bodies, contour_whole_bodies_with_avoid,
};
use camcraft_motion::machining3d::Entry3D;
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

const R_PART: f64 = 10.0;
const NOTE: &str = "stock stays between two parts";

fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 20.0,
        retract_z: 10.0,
        top_z: 5.0,
        bottom_z: 0.0,
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Outside,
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

fn round(cx: f64, r: f64) -> Loop {
    let pts = (0..180).map(|k| {
        let a = std::f64::consts::TAU * f64::from(k) / 180.0;
        Point2::new(cx + r * a.cos(), r * a.sin())
    });
    Loop::new(pts.collect()).expect("round")
}

/// Two round parts of [`R_PART`] with `gap` between them on the X axis.
fn two_rounds(gap: f64) -> Region {
    Region::new(vec![round(0.0, R_PART), round(2.0 * R_PART + gap, R_PART)]).expect("two parts")
}

fn named(path: &Toolpath) -> Vec<&String> {
    path.notes.iter().filter(|n| n.contains(NOTE)).collect()
}

/// The greatest distance from a wall point of the two parts to the path at
/// the floor, less the tool radius: the wall that stays uncut.
fn uncut(path: &Toolpath, gap: f64) -> f64 {
    let cuts: Vec<(Point2, Point2)> = path
        .moves
        .iter()
        .filter(|m| m.from.z.abs() < 1e-6 && m.to.z.abs() < 1e-6)
        .flat_map(|m| m.chords(0.001))
        .collect();
    let two = two_rounds(gap);
    let far = |w: &Point2| cuts.iter().map(|(a, b)| camcraft_motion::geo2d::point_segment_distance(*w, *a, *b)).fold(f64::INFINITY, f64::min);
    two.loops().iter().flat_map(|l| l.points()).map(far).fold(0.0, f64::max) - 3.0
}

/// The gaps of the issue (tool D6): each gap under the tool leaves wall and
/// is named with its place and width; at 6.1 and 12 mm no wall stays and
/// nothing is said.
#[test]
fn a_gap_under_the_tool_is_named_with_its_place_and_a_wider_gap_is_not() {
    for (gap, narrow) in [(1.0, true), (4.0, true), (5.9, true), (6.1, false), (12.0, false)] {
        let path = contour(&two_rounds(gap), &params()).expect("contour");
        let left = uncut(&path, gap);
        assert_eq!(left > 0.02, narrow, "gap {gap}: {left} mm of wall uncut");
        let notes = named(&path);
        if !narrow {
            assert!(notes.is_empty(), "gap {gap}: {notes:?}");
            continue;
        }
        assert_eq!(notes.len(), 1, "gap {gap}: {:?}", path.notes);
        let at = format!("({:.3}, 0.000)", R_PART + 0.5 * gap);
        assert!(notes[0].contains(&at) && notes[0].contains(&format!("{gap:.3} mm wide")), "gap {gap}: {}", notes[0]);
        assert!(notes[0].contains("6.000 mm tool") && !notes[0].contains("stock to leave"), "{}", notes[0]);
    }
}

/// The stock to leave widens what the tool needs: 7 mm lets a D6 tool
/// through, but not with 0.6 mm left on each part.
#[test]
fn the_stock_to_leave_counts_on_each_part() {
    let region = two_rounds(7.0);
    assert!(named(&contour(&region, &params()).expect("no leave")).is_empty());
    let path = contour(&region, &ContourParams { stock_to_leave: 0.6, ..params() }).expect("leave");
    let notes = named(&path);
    assert!(notes.len() == 1 && notes[0].contains("0.600 mm stock to leave"), "{:?}", path.notes);
}

/// One part with a bore near its edge has a thin wall, not a gap: nothing is
/// said. A second part inside the bore of a ring is a gap.
#[test]
fn a_thin_wall_is_no_gap_and_a_part_inside_a_ring_is() {
    let ring = |inner: f64| vec![round(0.0, 40.0), round(0.0, inner)];
    let thin = contour(&Region::new(ring(38.0)).expect("ring"), &params()).expect("thin ring");
    assert!(named(&thin).is_empty(), "{:?}", thin.notes);
    for (r, narrow) in [(33.0, true), (20.0, false)] {
        let mut loops = ring(38.0);
        loops.push(round(0.0, r));
        let path = contour(&Region::new(loops).expect("ring and part"), &params()).expect("ring and part");
        assert_eq!(named(&path).len(), usize::from(narrow), "part radius {r}: {:?}", path.notes);
    }
}

/// Inside is the other law: the pocket walls are the picks, and no part
/// stands on the two sides of a gap.
#[test]
fn an_inside_contour_says_nothing() {
    let path = contour(&two_rounds(4.0), &ContourParams { side: Side::Inside, ..params() }).expect("inside");
    assert!(named(&path).is_empty(), "{:?}", path.notes);
}

fn two_blocks(gap: f64) -> (Vec<Triangle>, Vec<std::ops::Range<usize>>, Region) {
    let mut facets: Vec<Triangle> = Vec::new();
    let mut bodies = Vec::new();
    let mut loops = Vec::new();
    for x in [0.0, 20.0 + gap] {
        let start = facets.len();
        facets.extend(cube(Point3::new(x, 0.0, 0.0), Point3::new(x + 20.0, 20.0, 5.0)).facets.iter().copied());
        bodies.push(start..facets.len());
        loops.push(Loop::new([(x, 0.0), (x + 20.0, 0.0), (x + 20.0, 20.0), (x, 20.0)].map(|(x, y)| Point2::new(x, y)).to_vec()).expect("block"));
    }
    (facets, bodies, Region::new(loops).expect("two blocks"))
}

/// A "Do not touch" block south of the two parts, off their walls.
fn far_block() -> AvoidSpec {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 8.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 10.0, holder_len: 20.0 };
    let tris = cube(Point3::new(0.0, -60.0, 0.0), Point3::new(10.0, -50.0, 5.0)).facets.to_vec();
    AvoidSpec { items: vec![AvoidItem { label: "clamp".into(), tris, edges: vec![] }], cutter: Cutter::flat(&tool), clearance: 1.0 }
}

/// Each door of the operation says it one time: picked rings, the finish
/// bands of picked rings, the whole model and its finish bands, and the two
/// doors beside a "Do not touch" item.
#[test]
fn each_outside_door_names_the_gap_one_time() {
    let finish = ContourFinish::DEFAULT;
    for (gap, count) in [(3.0, 1), (9.0, 0)] {
        let (f, bodies, region) = two_blocks(gap);
        let p = params();
        let spec = far_block();
        let paths = [
            ("picked, avoid", contour_on_picked_avoid(&region, &f, &bodies, &p, &spec)),
            ("whole, avoid", contour_whole_bodies_with_avoid(&region, &f, &bodies, &p, &spec, &mut Ok).map(|(path, _)| path)),
            ("picked", contour_on_picked(&region, &f, &bodies, &p)),
            ("finish bands", contour_finish_bands(&region, Some((&f, &bodies)), &p, &finish, None)),
            ("whole", contour_whole_bodies(&region, &f, &bodies, &p)),
            ("whole finish", contour_finish_whole(&region, &f, &bodies, &p, &finish, None, &mut Ok).map(|(path, _)| path)),
        ];
        for (door, path) in paths {
            let path = path.unwrap_or_else(|e| panic!("{door}, gap {gap}: {e}"));
            assert_eq!(named(&path).len(), count, "{door}, gap {gap}: {:?}", path.notes);
        }
    }
}

/// The finish bands read the last allowance, not the rough one: a gap that
/// only the rough band cannot enter is cut by the finishing band.
#[test]
fn a_gap_that_only_the_rough_band_cannot_enter_is_not_named() {
    let finish = ContourFinish { allowance: 1.0, ..ContourFinish::DEFAULT };
    let (f, bodies, region) = two_blocks(7.0);
    let path = contour_finish_bands(&region, Some((&f, &bodies)), &params(), &finish, None).expect("bands");
    assert!(named(&path).is_empty(), "{:?}", path.notes);
}
