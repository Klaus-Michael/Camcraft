//! #8329: the verdict on a stack does not turn with the mesh. One pin, one
//! small triangle or one spent budget must not hide the gap of the seat.
//! The rows come from the reviews of PR #8379.
//! Provenance: our own fixtures over plain clamping practice.

use super::*;

/// A plate with a 6 x 6 through bore at x 27..33, y 21..27.
pub(super) fn bored(z: (f64, f64)) -> Vec<Triangle> {
    let mut out = slab((-40.0, 27.0), (-40.0, 90.0), z);
    out.extend(slab((33.0, 100.0), (-40.0, 90.0), z));
    out.extend(slab((27.0, 33.0), (-40.0, 21.0), z));
    out.extend(slab((27.0, 33.0), (27.0, 90.0), z));
    out
}

/// A 30 x 30 base with its seat at Z -3 and a 4 x 4 pin down to `tip`.
fn pinned(tip: f64) -> Vec<Triangle> {
    let mut out = slab((15.0, 45.0), (9.0, 39.0), (-3.0, 0.0));
    out.extend(slab((28.0, 32.0), (22.0, 26.0), (tip, -2.0)));
    out
}

/// The hold messages with these fixtures, in this order.
pub(super) fn said(fixtures: &[(&str, Vec<Triangle>)]) -> Vec<String> {
    let (world, mut h) = part(0.0);
    for (name, tris) in fixtures {
        mesh(&world, &mut h, name, tris.clone());
    }
    posting::verification_gate(&world).into_iter().filter(|p| p.contains("is modelled") || p.contains("could not be judged")).collect()
}

/// Exactly one hold: `upper` is 2 mm over `lower`.
fn two_mm(said: &[String], upper: &str, lower: &str) -> bool {
    said.len() == 1 && said[0].contains(&format!("'{upper}' is modelled 2.000 mm over fixture '{lower}'"))
}

/// The blocker: the tip of a pin that goes through the plate is lower than
/// the plate, so the plate "started higher" and its gap was dropped.
#[test]
fn a_pin_through_the_plate_keeps_the_gap_of_the_seat() {
    for tip in [-8.0, -12.9, -13.1, -15.1, -20.0, -60.0] {
        for (top, low) in [(-3.0, false), (-5.0, true)] {
            let got = said(&[("Base", pinned(tip)), ("Plate", bored((top - 10.0, top)))]);
            let right = if low { two_mm(&got, "Base", "Plate") } else { got.is_empty() };
            assert!(right, "pin to {tip}, plate top {top}: {got:?}");
        }
    }
}

/// The same with a sub-plate: the pin floats over the floor of its blind
/// bore, and that distance is neither a gap nor the number of one.
#[test]
fn a_pin_through_the_plate_into_a_sub_plate_reads_the_seat() {
    for (top, low) in [(-3.0, false), (-5.0, true)] {
        let mut sub = bored((-60.0, top - 10.0));
        sub.extend(slab((27.0, 33.0), (21.0, 27.0), (-60.0, -27.0)));
        let got = said(&[("Base", pinned(-20.0)), ("Plate", bored((top - 10.0, top))), ("Subplate", sub)]);
        let right = if low { two_mm(&got, "Base", "Plate") } else { got.is_empty() };
        assert!(right, "plate top {top}: {got:?}");
    }
}

/// A plate that starts and ends higher than the base, because it has a stud
/// of its own, still carries the base: nothing of it stands over the base.
#[test]
fn a_plate_with_a_tall_stud_still_carries_a_base_with_a_pin_through_it() {
    for (top, low) in [(-3.0, false), (-5.0, true)] {
        let mut plate = bored((top - 10.0, top));
        plate.extend(slab((70.0, 74.0), (22.0, 26.0), (top - 1.0, 6.0)));
        let got = said(&[("Base", pinned(-20.0)), ("Plate", plate)]);
        let right = if low { two_mm(&got, "Base", "Plate") } else { got.is_empty() };
        assert!(right, "plate top {top}: {got:?}");
    }
}

/// The blocker: a fin crosses the plate's top between two mesh seams. The
/// small triangle there lay within the contact tolerance and was a seat.
#[test]
fn a_fine_mesh_where_a_slope_crosses_the_plate_hides_no_gap() {
    for w in [0.0, 0.02, 0.04, 0.06, 0.1, 1.0] {
        let mut base = slab((15.0, 45.0), (9.0, 39.0), (-3.0, 0.0));
        base.extend(prism(&[&[(18.0, -3.0), (28.0, -8.0), (29.0, -3.0)]], (20.0, 28.0)));
        let (a, b) = (22.0 - 0.5 * w, 22.0 + 0.5 * w);
        let (y, z) = ((-40.0, 90.0), (-35.0, -5.0));
        let mut plate = slab((-40.0, a), y, z);
        plate.extend(slab((b, 100.0), y, z));
        if w > 0.0 {
            plate.extend(slab((a, b), y, z));
        }
        let got = said(&[("Base", base), ("Plate", plate)]);
        assert!(two_mm(&got, "Base", "Plate"), "seams {w} mm apart: {got:?}");
    }
}

/// A rib with a round nose that reaches into the plate: the number of its
/// segments sets neither the verdict nor the distance.
#[test]
fn a_round_nose_in_the_plate_hides_no_gap_at_any_mesh() {
    for r in [0.5, 1.0, 3.0] {
        for n in [16_u32, 32, 128] {
            for deep in [0.1, 0.4] {
                let mid = -5.0 - deep + r;
                let mut nose: Vec<(f64, f64)> = (0..=n)
                    .map(|k| std::f64::consts::PI * (1.0 + f64::from(k) / f64::from(n)))
                    .map(|t| (30.0 + r * t.cos(), mid + r * t.sin()))
                    .collect();
                nose.extend([(30.0 + r, -2.0), (30.0 - r, -2.0)]);
                let mut base = slab((15.0, 45.0), (9.0, 39.0), (-3.0, 0.0));
                base.extend(prism(&[&nose], (20.0, 28.0)));
                let got = said(&[("Base", base), ("Plate", slab((-40.0, 100.0), (-40.0, 90.0), (-35.0, -5.0)))]);
                assert!(two_mm(&got, "Base", "Plate"), "radius {r}, {n} segments, {deep} mm deep: {got:?}");
            }
        }
    }
}

/// A bar of 20 mm on its side, a corner line down, Z -20 to 0.
pub(super) fn bar(sides: u32) -> Vec<Triangle> {
    let ring: Vec<(f64, f64)> = (0..sides)
        .map(|k| std::f64::consts::TAU * f64::from(k) / f64::from(sides) - std::f64::consts::FRAC_PI_2)
        .map(|t| (30.0 + 10.0 * t.cos(), -10.0 + 10.0 * t.sin()))
        .collect();
    prism(&[&ring], (0.0, 48.0))
}

/// Is this one hold, for a contact on a line?
fn touches(said: &[String], upper: &str, lower: &str) -> bool {
    said.len() == 1 && said[0].contains(&format!("'{upper}' touches fixture '{lower}' on a line or a slope only"))
}

/// A bar that rests on one line is asked about without a number, and it is
/// held with the true distance over a low plate, at each number of sides.
#[test]
fn a_round_bar_reads_the_same_at_any_mesh() {
    for sides in [16, 32, 64, 128] {
        for (top, low) in [(-20.0, false), (-22.0, true)] {
            let got = said(&[("Bar", bar(sides)), ("Plate", slab((-40.0, 100.0), (-40.0, 90.0), (-50.0, top)))]);
            let right = if low { two_mm(&got, "Bar", "Plate") } else { touches(&got, "Bar", "Plate") };
            assert!(right, "{sides} sides, plate top {top}: {got:?}");
        }
    }
}

/// A pin that only reaches into the plate is no contact on a line: it does
/// not clear the distance of a bar that has no flat face.
#[test]
fn a_pin_that_reaches_in_does_not_clear_a_bar_over_a_low_plate() {
    let mut upper = bar(64);
    upper.extend(slab((28.0, 32.0), (22.0, 26.0), (-24.0, -15.0)));
    let got = said(&[("Bar", upper), ("Plate", slab((-40.0, 100.0), (-40.0, 90.0), (-50.0, -22.0)))]);
    assert!(two_mm(&got, "Bar", "Plate"), "{got:?}");
}

/// A block that leans 0.3 mm over 50 mm touches the riser on a line. It reads
/// the same when the riser's top has a seam away from the contact.
#[test]
fn a_block_that_leans_a_little_reads_the_same_with_a_seam_in_the_riser() {
    for seam in [None, Some(50.0), Some(58.0)] {
        let (y, z) = ((-64.0, 76.0), (-20.0, -10.0));
        let riser = match seam {
            None => slab((40.0, 100.0), y, z),
            Some(x) => [slab((40.0, x), y, z), slab((x, 100.0), y, z)].concat(),
        };
        let upper = prism(&[&[(10.0, -9.7), (60.0, -10.0), (60.0, 0.0), (10.0, 0.0)]], (0.0, 20.0));
        let got = said(&[("Upper", upper), ("Riser", riser)]);
        assert!(touches(&got, "Upper", "Riser"), "seam at {seam:?}: {got:?}");
    }
}

/// A box whose top and bottom have `n` x `n` cells of two triangles, the
/// cells in the order of X.
fn dense(x: (f64, f64), y: (f64, f64), z: (f64, f64), n: u32) -> Vec<Triangle> {
    let at = |r: (f64, f64), k: u32| r.0 + (r.1 - r.0) * f64::from(k) / f64::from(n);
    let mut out: Vec<Triangle> = slab(x, y, z).into_iter().filter(|t| t.a.z != t.b.z || t.b.z != t.c.z).collect();
    for i in 0..n {
        for j in 0..n {
            let p = |a: u32, b: u32, z: f64| Point3::new(at(x, i + a), at(y, j + b), z);
            out.push(Triangle { a: p(0, 0, z.1), b: p(1, 0, z.1), c: p(1, 1, z.1) });
            out.push(Triangle { a: p(0, 0, z.1), b: p(1, 1, z.1), c: p(0, 1, z.1) });
            out.push(Triangle { a: p(0, 0, z.0), b: p(1, 1, z.0), c: p(1, 0, z.0) });
            out.push(Triangle { a: p(0, 0, z.0), b: p(0, 1, z.0), c: p(1, 1, z.0) });
        }
    }
    out
}

/// Two fixtures under a fine mesh, one of them 2 mm low: the hold names each
/// one that was not read, so the user's word never covers an unnamed plate.
#[test]
fn a_hold_names_each_fixture_that_was_not_read() {
    let upper = dense((-10.0, 70.0), (-5.0, 55.0), (-3.0, 0.0), 60);
    let fine = dense((50.0, 90.0), (-5.0, 55.0), (-30.0, -13.0), 60);
    let plate = slab((-60.0, 45.0), (-60.0, 90.0), (-40.0, -5.0));
    let (world, mut h) = part(0.0);
    for (name, tris) in [("Upper", upper), ("A dense", fine), ("Z plate", plate)] {
        mesh(&world, &mut h, name, tris);
    }
    let found: Vec<_> = gaps(&world).into_iter().filter(|g| g.fixture == "Upper").collect();
    assert_eq!(found.len(), 1, "{found:?}");
    let text = found[0].text();
    assert!(text.contains("'A dense'") && text.contains("'Z plate'") && text.contains("could not be judged"), "{text}");

    h.execute(&world, ConfirmFixtureGap::new(&world, "Upper").expect("confirm"));
    let after: Vec<_> = gaps(&world).into_iter().filter(|g| g.fixture == "Upper").collect();
    assert!(after.len() == 1 && after[0].confirmed, "one word for the whole list: {after:?}");
}

/// A gap that was measured before the budget ended is shown with it.
#[test]
fn a_measured_gap_is_shown_beside_a_fixture_that_was_not_read() {
    let got = said(&[
        ("Upper", dense((-10.0, 70.0), (-5.0, 55.0), (-3.0, 0.0), 60)),
        ("A plate", slab((-60.0, 45.0), (-60.0, 90.0), (-40.0, -5.0))),
        ("Z dense", dense((50.0, 90.0), (-5.0, 55.0), (-30.0, -13.0), 60)),
    ]);
    let upper: Vec<_> = got.iter().filter(|p| p.contains("fixture 'Upper'")).collect();
    assert!(
        upper.len() == 1 && upper[0].contains("2.000 mm over fixture 'A plate'") && upper[0].contains("'Z dense' could not be judged"),
        "{got:?}"
    );
}

/// One fixture carries, and the budget ends at the next one: what is under
/// that one was not read, so the post is held.
#[test]
fn a_carrier_does_not_clear_a_fixture_that_was_not_read() {
    // Only the last cells of "B dense" are under the upper one.
    let got = said(&[
        ("Upper", dense((-10.0, 70.0), (-5.0, 55.0), (-3.0, 0.0), 60)),
        ("A riser", slab((0.0, 60.0), (0.0, 48.0), (-20.0, -3.0))),
        ("B dense", dense((-70.0, -9.0), (-5.0, 55.0), (-20.0, -3.0), 60)),
        ("C plate", slab((-70.0, -30.0), (-5.0, 55.0), (-40.0, -22.0))),
    ]);
    assert!(
        got.iter().any(|p| p.contains("fixture 'Upper'") && p.contains("'B dense'") && p.contains("could not be judged")),
        "{got:?}"
    );
}
