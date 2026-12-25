//! #8076: the programs that `grbl.cps` and `fluidnc.cps` post with an A, read by the NC reader (#5091): each
//! cut stands in the part frame where the operation asked for it, with the tool from that side.
//! Provenance: our own golden; the part points are written by hand from the job of its test
//! (`crates/post/tests/script_rotary/grbl_indexed_a.rs`): the front (-Y) and the back (+Y) of a
//! bar, cut 20 mm from the A centerline from X10 to X40, and 4 mm across it at each end.

use camcraft_gcode::{Dialect, IndexedA, ParseOptions, ReferencePositions};
use camcraft_geometry::geometry::Point3;

use crate::parse_in_time;

/// The golden that `grbl_indexed_a::an_upright_face_then_two_sides_index_a_at_the_safe_z` writes.
/// and that of `fluidnc_a::a_tilted_operation_indexes_a_at_the_safe_z`.
const INDEXED: [&str; 2] = [
    include_str!("../../../post/tests/script_rotary/grbl_indexed_a/indexed.nc"),
    include_str!("../../../post/tests/script_rotary/fluidnc_a/indexed.nc"),
];

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
}

#[test]
fn the_reader_puts_each_posted_cut_on_its_side_of_the_part() {
    INDEXED.into_iter().for_each(each_cut_is_on_its_side);
}

fn each_cut_is_on_its_side(nc: &str) {
    // Grbl 1.1 is an RS-274 dialect. Machine Z0 (`G53 G0 Z0`) is stated 150 mm over the work zero.
    let options = ParseOptions {
        dialect: Dialect { name: "grbl".to_string(), ..Dialect::rs274() },
        indexed_a: Some(IndexedA { reversed: false }),
        references: ReferencePositions { g53_origin: Some(Point3::new(0.0, 0.0, -150.0)), ..Default::default() },
        ..Default::default()
    };
    let p = parse_in_time(nc, &options).unwrap_or_else(|e| panic!("the reader refuses the posted program: {e:?}"));
    // Each long cut (X changes on a feed move): its index, its ends, and where the tool comes from.
    let cuts: Vec<_> = p
        .sections
        .iter()
        .flat_map(|s| s.toolpath.moves.iter().map(move |m| (s.index_a.unwrap_or(0.0), m)))
        .filter(|(_, m)| m.feed.is_some() && (m.to.x - m.from.x).abs() > 1.0)
        .collect();
    let up = [0.0, 0.0, 1.0];
    let want = [
        (0.0, [0.0, 0.0, 20.0], [30.0, 0.0, 20.0], up),
        (90.0, [10.0, -20.0, -4.0], [40.0, -20.0, 4.0], [0.0, -1.0, 0.0]),
        (-90.0, [10.0, 20.0, 4.0], [40.0, 20.0, -4.0], [0.0, 1.0, 0.0]),
        (0.0, [0.0, 0.0, 20.0], [30.0, 0.0, 20.0], up),
    ];
    assert_eq!(cuts.len(), want.len(), "{cuts:?}");
    for ((a, m), (wa, from, to, axis)) in cuts.iter().zip(want) {
        assert_eq!(*a, wa);
        assert!(near([m.from.x, m.from.y, m.from.z], from) && near([m.to.x, m.to.y, m.to.z], to), "A{wa}: {m:?}");
        assert!(near(m.axis.unwrap_or(up), axis), "the tool direction at A{wa}: {:?}", m.axis);
    }
}

/// The goldens of `grbl_turning_a` (#8076 slice 2) and of `fluidnc_a` (slice 4).
const BETWEEN: [&str; 2] = [
    include_str!("../../../post/tests/script_rotary/grbl_turning_a/between.nc"),
    include_str!("../../../post/tests/script_rotary/fluidnc_a/between.nc"),
];
const TURNING: [&str; 2] = [
    include_str!("../../../post/tests/script_rotary/grbl_turning_a/turning.nc"),
    include_str!("../../../post/tests/script_rotary/fluidnc_a/turning.nc"),
];

fn grbl() -> ParseOptions {
    ParseOptions {
        dialect: Dialect { name: "grbl".to_string(), ..Dialect::rs274() },
        indexed_a: Some(IndexedA { reversed: false }),
        references: ReferencePositions { g53_origin: Some(Point3::new(0.0, 0.0, -150.0)), ..Default::default() },
        ..Default::default()
    }
}

/// The tip on the radial of its own angle, `r` from the A centerline.
fn radial(x: f64, r: f64, a: f64) -> [f64; 3] {
    let (s, c) = a.to_radians().sin_cos();
    [x, -r * s, r * c]
}

/// An A that turns between the passes: the reader puts each pass on its own radial.
#[test]
fn the_reader_puts_each_pass_of_a_guided_operation_on_its_radial() {
    BETWEEN.into_iter().for_each(each_pass_is_on_its_radial);
}

fn each_pass_is_on_its_radial(nc: &str) {
    let p = parse_in_time(nc, &grbl()).unwrap_or_else(|e| panic!("the reader refuses the posted program: {e:?}"));
    let moves = p.sections.iter().flat_map(|s| s.toolpath.moves.iter());
    let cuts: Vec<_> = moves.filter(|m| m.feed.is_some() && (m.to.x - m.from.x).abs() > 1.0).collect();
    let want = [(170.0, 40.0), (-175.0, 40.0), (0.0, 30.0)];
    assert_eq!(cuts.len(), want.len(), "{cuts:?}");
    for (m, (a, x)) in cuts.iter().zip(want) {
        assert!(near([m.from.x, m.from.y, m.from.z], radial(0.0, 20.0, a)), "A{a}: {m:?}");
        assert!(near([m.to.x, m.to.y, m.to.z], radial(x, 20.0, a)), "A{a}: {m:?}");
    }
}

/// The reader does not read `G93`, and says so. So each `G93` line is given to it as the index and
/// the line that end at the same words, and it puts each end point of the operation on the part.
/// This proves the points and their order, not the motion between them and not the time. The ring
/// (X6, A-66 to A-56) moves no X Y Z, so here it is one index: its end is where the next cut starts.
#[test]
fn the_reader_puts_the_end_of_each_turning_cut_on_the_part() {
    TURNING.into_iter().for_each(each_turning_cut_ends_on_the_part);
}

fn each_turning_cut_ends_on_the_part(nc: &str) {
    let refused = parse_in_time(nc, &grbl()).expect_err("G93 is not read");
    assert!(format!("{refused:?}").contains("G93"), "{refused:?}");
    let (mut inverse, mut text) = (false, String::new());
    for l in nc.lines() {
        inverse = (inverse || l.starts_with("G93")) && l != "G94";
        if inverse {
            let a = l.split(' ').find(|w| w.starts_with('A')).expect("a G93 line turns A");
            let rest: Vec<&str> = l.split(' ').filter(|w| *w != "G93" && *w != a).collect();
            text += &format!("G0 {a}\n{}\n", rest.join(" "));
        } else {
            text += &format!("{l}\n");
        }
    }
    let p = parse_in_time(&text, &grbl()).unwrap_or_else(|e| panic!("{e:?}\n{text}"));
    let ends: Vec<[f64; 3]> = p.sections.iter().flat_map(|s| &s.toolpath.moves).filter(|m| m.feed.is_some()).flat_map(|m| [m.from, m.to]).map(|p| [p.x, p.y, p.z]).collect();
    let mut want = vec![radial(0.0, 20.0, -90.0)];
    want.extend((1..=6).map(|i| radial(f64::from(i), 20.0, -90.0 + 4.0 * f64::from(i))));
    want.extend([radial(6.0, 20.0, -56.0), radial(16.0, 20.0, -56.0), radial(30.0, 18.0, -40.0), radial(30.0, 30.0, -40.0)]);
    want.extend([radial(0.0, 20.0, 40.0), radial(2.0, 20.0, 43.0)]);
    let mut from = 0;
    for w in want {
        let at = ends[from..].iter().position(|e| (0..3).all(|k| (e[k] - w[k]).abs() < 1.5e-3));
        from += 1 + at.unwrap_or_else(|| panic!("{w:?} is not met in order after {from}: {ends:?}"));
    }
}
