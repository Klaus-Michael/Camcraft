//! #8329: a fixture that touches the one under it along a line only. That
//! contact is no seat, but the lower fixture still carries: the gap under it
//! must be judged, however its top is cut into triangles.
//! Provenance: our own fixtures over plain clamping practice.

use super::*;

/// The riser beside the stock (X -30 to 30), Z -20 to -10, its top cut along one diagonal
/// or the other. The top is wide: the foot of [`uppers`] lies over one of its
/// two triangles, whichever way it is cut.
fn riser(other_diagonal: bool) -> Vec<Triangle> {
    let one = slab((40.0, 100.0), (-64.0, 76.0), (-20.0, -10.0));
    if !other_diagonal {
        return one;
    }
    // The same box mirrored in X about its middle, the winding turned back.
    let m = |p: Point3| Point3::new(140.0 - p.x, p.y, p.z);
    one.iter().map(|t| Triangle { a: m(t.a), b: m(t.c), c: m(t.b) }).collect()
}

/// The fixtures under the part that reach over the riser, their lowest line
/// `h` over it: a ridge, and blocks that lean by a hair and by 1 mm.
fn uppers(h: f64) -> Vec<(&'static str, Vec<(f64, f64)>)> {
    let low = h - 10.0;
    let block = |lean: f64| vec![(10.0, low + lean), (60.0, low), (60.0, 0.0), (10.0, 0.0)];
    vec![
        ("ridge", vec![(10.0, 0.0), (50.0, low), (60.0, 0.0)]),
        ("block that leans 0.06 mm", block(0.06)),
        ("block that leans 1 mm", block(1.0)),
        ("flat block", block(0.0)),
    ]
}

/// The hold messages of one row; the base's top is at `base`.
fn row(upper: &[(f64, f64)], other_diagonal: bool, base: f64) -> Vec<String> {
    let (world, mut h) = part(0.0);
    mesh(&world, &mut h, "Upper", prism(&[upper], (0.0, 20.0)));
    mesh(&world, &mut h, "Riser", riser(other_diagonal));
    // Beside the upper one in Y: only the riser stands on it.
    mesh(&world, &mut h, "Base", slab((40.0, 100.0), (-64.0, -14.0), (-40.0, base)));
    held(&world)
}

/// The silent miss: the pair on the line was no seat, no gap and no reach, so
/// nobody read the base under the riser, and its 2 mm gap posted.
#[test]
fn a_contact_on_one_line_still_asks_what_is_under_the_lower_fixture() {
    let mut missed = Vec::new();
    for h in [0.0, 0.005, 0.015] {
        for (name, upper) in uppers(h) {
            for other in [false, true] {
                let said = row(&upper, other, -22.0);
                if !said.iter().any(|p| p.contains("'Riser' is modelled 2.000 mm over fixture 'Base'")) {
                    missed.push(format!("{name}, {h} mm over the riser, other diagonal {other}: {said:?}"));
                }
            }
        }
    }
    assert!(missed.is_empty(), "{} rows:\n{}", missed.len(), missed.join("\n"));
}

/// The same rows with the base at its true height. A flat block is free; a
/// contact on a line clears nothing, so the user is asked, at each mesh.
#[test]
fn a_contact_on_one_line_asks_the_user_with_all_heights_right() {
    for h in [0.0, 0.005, 0.015] {
        for (name, upper) in uppers(h) {
            for other in [false, true] {
                let said = row(&upper, other, -20.0);
                let row = format!("{name}, {h} mm over the riser, other diagonal {other}: {said:?}");
                if name == "ridge" || name == "block that leans 1 mm" {
                    assert!(said.len() == 1 && said[0].contains("'Upper' touches fixture 'Riser' on a line or a slope only"), "{row}");
                } else {
                    assert!(said.is_empty(), "{row}");
                }
            }
        }
    }
}

/// The helper [`prism`] makes a closed solid. Two of its side triangles once
/// had the same three corners, so the top also counted as an underside, and
/// the rows above were held for a wrong reason.
#[test]
fn the_prism_of_these_rows_is_closed() {
    let key = |p: Point3| (p.x.to_bits(), p.y.to_bits(), p.z.to_bits());
    let tris = prism(&[&[(40.0, 1.0), (80.0, -10.0), (90.0, 1.0)]], (0.5, 20.0));
    let edges: Vec<_> = tris.iter().flat_map(|t| [(t.a, t.b), (t.b, t.c), (t.c, t.a)]).map(|(a, b)| (key(a), key(b))).collect();
    for (a, b) in &edges {
        let same = edges.iter().filter(|e| *e == &(*a, *b)).count();
        let back = edges.iter().filter(|e| *e == &(*b, *a)).count();
        assert_eq!((same, back), (1, 1), "each edge is used once in each direction");
    }
}
