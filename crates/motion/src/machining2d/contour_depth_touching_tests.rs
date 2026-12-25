//! #8524 pins: a plane read from the facets that reach it gives the section of the whole part.
//! The slicer reads solids that touch or overlap in one mesh as their union, and only from
//! complete solids, so the facets at the plane alone never refuse such a part.
//! Provenance: hand-computable boxes, the shapes of the slicer's own union pins; no vendor
//! material consulted.

use super::planes::{LAST_SCOPE_WORK, READ_ONLY_DIVISOR, Scope, Sections};
use super::section_index::IndexedSection;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::slice::material_above_of;
use crate::geometry::{Point3, Triangle, cube};
use crate::links::Links;
use crate::machining2d::{ContourParams, Lead, Side, contour_whole_bodies};
use crate::machining3d::Entry3D;

type Box3 = [f64; 6];

fn boxes(all: &[Box3]) -> Vec<Triangle> {
    all.iter()
        .flat_map(|&[x0, y0, z0, x1, y1, z1]| cube(Point3::new(x0, y0, z0), Point3::new(x1, y1, z1)).facets.to_vec())
        .collect()
}

/// Two solids in one mesh with no body ranges, and a plane `z` through both.
struct Pair {
    name: &'static str,
    solids: [Box3; 2],
    z: f64,
    /// The XY size and the top of the two together; one corner stands at the origin.
    size: [f64; 3],
}

fn touching() -> [Pair; 3] {
    [
        Pair {
            name: "stacked with an overlap",
            solids: [[0.0, 0.0, 0.0, 10.0, 10.0, 3.0], [0.0, 0.0, 2.0, 10.0, 10.0, 5.0]],
            z: 2.5,
            size: [10.0, 10.0, 5.0],
        },
        Pair {
            name: "touch along a face",
            solids: [[0.0, 0.0, 0.0, 10.0, 10.0, 3.0], [10.0, 0.0, 1.0, 20.0, 10.0, 4.0]],
            z: 2.0,
            size: [20.0, 10.0, 4.0],
        },
        Pair {
            name: "share a whole face",
            solids: [[0.0, 0.0, 0.0, 10.0, 10.0, 5.0], [10.0, 0.0, 0.0, 20.0, 10.0, 5.0]],
            z: 2.5,
            size: [20.0, 10.0, 5.0],
        },
    ]
}

/// The points of a 0.7 mm grid about the parts that stand clear of `section` by 0.25 mm.
fn clear_points(section: &IndexedSection) -> Vec<bool> {
    (0..50)
        .flat_map(|i| (0..30).map(move |k| Point2::new(-5.0 + 0.7 * f64::from(i), -5.0 + 0.7 * f64::from(k))))
        .map(|p| section.clear(&[p], 0.25))
        .collect()
}

#[test]
fn touching_solids_in_one_mesh_read_as_the_whole_part_reads() {
    for Pair { name, solids, z, .. } in touching() {
        let mut facets = boxes(&solids);
        let n = facets.len();
        // A third solid apart from the two makes the ranges real; the first range holds both.
        facets.extend(boxes(&[[25.0, 0.0, 0.0, 28.0, 10.0, 5.0]]));
        for bodies in [vec![], vec![0..n, n..facets.len()]] {
            let whole = material_above_of(&facets, &bodies, z).unwrap_or_else(|e| panic!("{name}: the whole part: {e}"));
            let mut sections = Sections::new(&facets, &bodies);
            let read = sections.read(z, true).unwrap_or_else(|e| panic!("{name}, {} ranges: {e}", bodies.len()));
            let clear = clear_points(read);
            assert_eq!(clear, clear_points(&IndexedSection::new(whole)), "{name}, {} ranges", bodies.len());
            assert!(clear.contains(&true) && clear.contains(&false), "{name}: the grid sees the part and the air");
        }
    }
}

#[test]
fn a_part_of_touching_solids_in_one_mesh_plans_an_outside_contour() {
    for Pair { name, solids, size: [w, d, top_z], .. } in touching() {
        let corners = vec![Point2::new(0.0, 0.0), Point2::new(w, 0.0), Point2::new(w, d), Point2::new(0.0, d)];
        let region = Region::new(vec![Loop::new(corners).expect("loop")]).expect("region");
        let p = ContourParams {
            tool_diameter: 6.0,
            stock_to_leave: 0.0,
            clearance_z: 35.0,
            retract_z: 25.0,
            top_z,
            bottom_z: 0.0,
            stepdown: 1.0,
            feed: 1200.0,
            plunge_feed: 400.0,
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
        };
        let path = contour_whole_bodies(&region, &boxes(&solids), &[], &p).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!path.moves.is_empty(), "{name}: the contour cuts");
    }
}

/// Two solids that share one edge only have no section, and the whole part says so by name.
#[test]
fn solids_that_share_only_an_edge_are_refused_as_the_whole_part_is() {
    let facets = boxes(&[[0.0, 0.0, 0.0, 10.0, 10.0, 5.0], [10.0, 10.0, 0.0, 20.0, 20.0, 5.0]]);
    let whole = material_above_of(&facets, &[], 2.5).expect_err("one shared edge").to_string();
    let mut sections = Sections::new(&facets, &[]);
    let why = sections.read(2.5, true).err().expect("refused");
    assert_eq!(why, whole);
}

/// The plane of a part that must be read whole is charged for all its facets, one time, in a
/// flank read, in its upgrade and in a tip read. A budget that ends there refuses by name.
#[test]
fn a_plane_read_from_the_whole_part_is_charged_for_the_whole_part() {
    let facets = boxes(&touching()[0].solids);
    let total = facets.len();
    let work = |reads: &[bool]| {
        {
            let _scope = Scope::enter();
            let mut sections = Sections::new(&facets, &[]);
            for &full in reads {
                sections.read(2.5, full).expect("reads");
            }
        }
        LAST_SCOPE_WORK.with(std::cell::Cell::get)
    };
    assert_eq!(work(&[true]), total);
    assert_eq!(work(&[false]), total / READ_ONLY_DIVISOR);
    assert_eq!(work(&[false, true, true]), total);
    // The facets at the plane fit this budget, the whole part does not.
    let mut short = Sections::with_budget(&facets, &[], total - 1);
    let why = short.read(2.5, true).err().expect("over budget");
    assert!(why.contains("work budget"), "{why}");
}
