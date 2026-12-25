//! #8329: a contact clears a gap only when the chain of seats under it ends
//! at a fixture that stands on the table. Each shape stands at its true height
//! and with the plate 2 mm low. The shapes come from the reviews and the
//! break-tests of PR #8379.
//! Provenance: our own fixtures over plain clamping practice.

use super::mesh_rows::{bar, bored, said};
use super::*;

/// What the gate must say about the stack.
enum Want {
    Free,
    /// One of the holds: `.0` is 2 mm over `.1`.
    Low(&'static str, &'static str),
    /// `.0` is held over `.1`; the distance is not the 2 mm (a known limit).
    Held(&'static str, &'static str),
}
use Want::{Free, Held, Low};

type Fixtures = Vec<(&'static str, Vec<Triangle>)>;

/// Each row that is wrong, all in one message.
fn check(rows: Vec<(String, Fixtures, Want)>) {
    let mut wrong = Vec::new();
    for (name, fixtures, want) in &rows {
        let got = said(fixtures);
        let right = match want {
            Free => got.is_empty(),
            Low(a, b) => got.iter().any(|p| p.contains(&format!("'{a}' is modelled 2.000 mm over fixture '{b}'"))),
            Held(a, b) => got.iter().any(|p| p.contains(&format!("'{a}' is modelled")) && p.contains(&format!("over fixture '{b}'"))),
        };
        if !right {
            wrong.push(format!("{name}: {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} rows:\n{}", wrong.len(), rows.len(), wrong.join("\n"));
}

/// The base's seat: Z -3 to 0 under the part.
fn seat() -> Vec<Triangle> {
    slab((15.0, 45.0), (9.0, 39.0), (-3.0, 0.0))
}

fn wide(z: (f64, f64)) -> Vec<Triangle> {
    slab((-40.0, 100.0), (-40.0, 90.0), z)
}

/// A pin or a stud in the bore of [`bored`].
fn pin(z: (f64, f64)) -> Vec<Triangle> {
    slab((28.0, 32.0), (22.0, 26.0), z)
}

fn join(parts: &[Vec<Triangle>]) -> Vec<Triangle> {
    parts.concat()
}

/// The top of the plate, and what the gate must say about base and plate.
fn heights(right: f64, upper: &'static str) -> [(f64, Want); 2] {
    [(right, Free), (right - 2.0, Low(upper, "Plate"))]
}

/// A stop on the dovetail base, or a pin of the pallet, turns the boxes: the
/// base still never stands on the pallet.
#[test]
fn a_captive_pallet_never_carries_its_base() {
    let pallet = |tip: Option<f64>| {
        let mut out = prism(
            &[
                &[(16.0, -6.0), (55.0, -6.0), (55.0, 0.0), (16.0, 0.0)],
                &[(18.0, -12.0), (42.0, -12.0), (38.0, -6.0), (22.0, -6.0)],
            ],
            (5.0, 43.0),
        );
        out.extend(tip.map(|z| slab((28.0, 32.0), (44.0, 47.0), (z, -1.0))).unwrap_or_default());
        out
    };
    let base = |stop: Option<f64>| {
        let mut out = prism(
            &[
                &[(5.0, -30.0), (55.0, -30.0), (55.0, -13.5), (5.0, -13.5)],
                &[(5.0, -13.5), (17.0, -13.5), (22.0, -6.0), (5.0, -6.0)],
                &[(43.0, -13.5), (55.0, -13.5), (55.0, -6.0), (38.0, -6.0)],
            ],
            (5.0, 43.0),
        );
        out.extend(stop.map(|z| slab((6.0, 14.0), (5.0, 43.0), (-6.0, z))).unwrap_or_default());
        out
    };
    let mut rows = Vec::new();
    for stop in [None, Some(-0.05), Some(-0.015), Some(0.0), Some(5.0)] {
        for (top, want) in heights(-30.0, "Dovetail base") {
            rows.push((format!("stop {stop:?}, plate {top}"), vec![("Pallet", pallet(None)), ("Dovetail base", base(stop)), ("Plate", wide((top - 20.0, top)))], want));
        }
        rows.push((format!("stop {stop:?}, no plate"), vec![("Pallet", pallet(None)), ("Dovetail base", base(stop))], Free));
    }
    for tip in [-29.5, -29.985, -30.0] {
        for (top, want) in heights(-30.0, "Dovetail base") {
            rows.push((format!("pallet pin to {tip}, plate {top}"), vec![("Pallet", pallet(Some(tip))), ("Dovetail base", base(None)), ("Plate", wide((top - 20.0, top)))], want));
        }
    }
    check(rows);
}

/// A T-nut under the ceiling of its slot: each face is flat, so no slope
/// tells which one stands on the other.
#[test]
fn a_t_nut_in_its_slot_never_carries_the_base() {
    let (x, y) = ((5.0, 55.0), (5.0, 43.0));
    let pallet = join(&[slab((16.0, 55.0), y, (-6.0, 0.0)), slab((27.0, 33.0), y, (-13.0, -5.0)), slab((22.0, 38.0), y, (-16.0, -12.0))]);
    let base = |stop: f64| {
        join(&[
            slab(x, y, (-30.0, -17.0)),
            slab((5.0, 21.0), y, (-18.0, -6.0)),
            slab((39.0, 55.0), y, (-18.0, -6.0)),
            slab((20.0, 26.0), y, (-12.0, -6.0)),
            slab((34.0, 40.0), y, (-12.0, -6.0)),
            slab((6.0, 14.0), y, (-7.0, stop)),
        ])
    };
    let mut rows = Vec::new();
    for stop in [-5.0, -1.0, 0.0, 5.0] {
        for (top, want) in heights(-30.0, "Base") {
            rows.push((format!("stop {stop}, plate {top}"), vec![("Pallet", pallet.clone()), ("Base", base(stop)), ("Plate", wide((top - 20.0, top)))], want));
        }
    }
    check(rows);
}

/// A nut under the plate: the plate lies over it, and the base still stands
/// on the plate.
#[test]
fn a_nut_under_the_plate_keeps_the_gap_of_the_seat() {
    let mut rows = Vec::new();
    // The nut's top under the plate's bottom, at the true height.
    for loose in [0.0, 0.01, 0.5, 2.0] {
        for (top, want) in heights(-3.0, "Base") {
            for low in ["none", "sub-plate"] {
                for stud in [false, true] {
                    // The nut keeps its place on the base; only the plate moves.
                    let nut = -13.0 - loose - if low == "none" { 2.0 } else { 0.0 };
                    let base = join(&[seat(), pin((nut - 4.0, -2.0)), slab((26.0, 34.0), (20.0, 28.0), (nut - 3.0, nut))]);
                    let mut plate = bored((top - 10.0, top));
                    if stud {
                        plate.extend(slab((90.0, 94.0), (22.0, 26.0), (top - 1.0, 6.0)));
                    }
                    let mut all = vec![("Base", base), ("Plate", plate)];
                    if low == "sub-plate" {
                        let z = (top - 40.0, top - 10.0);
                        let hole = join(&[slab((-40.0, 20.0), (-40.0, 90.0), z), slab((40.0, 100.0), (-40.0, 90.0), z)]);
                        all.push(("Sub-plate", hole));
                    }
                    // With nothing under the plate but the nut, nothing is shown to carry the plate.
                    let want = match want {
                        Free if low == "none" => Held("Plate", "Base"),
                        Free => Free,
                        _ => Low("Base", "Plate"),
                    };
                    rows.push((format!("nut {loose} mm loose, plate {top}, under it: {low}, stud {stud}"), all, want));
                }
            }
        }
    }
    check(rows);
}

/// A dowel, a pin or a bolt that is its own fixture hangs in the plate: it
/// carries nothing.
#[test]
fn a_loose_pin_never_carries_the_base() {
    let mut rows = Vec::new();
    for (top, want) in heights(-3.0, "Base") {
        for solid in [false, true] {
            // At the true height a solid plate would hold the pin's steel.
            for head in [-3.0, -3.015] {
                for tip in [-8.0, -15.0, -30.0] {
                    let z = (top - 20.0, top);
                    let plate = if solid { wide(z) } else { bored(z) };
                    let want = if matches!(want, Free) { Free } else { Low("Base", "Plate") };
                    rows.push((format!("pin {tip}..{head}, solid {solid}, plate {top}"), vec![("Base", seat()), ("Pin", pin((tip, head))), ("Plate", plate)], want));
                }
            }
        }
        // KNOWN LIMIT (#8387): a dowel on the floor of a blind bore in a sub-plate is
        // a chain of flat seats, as a riser is. It is free at the two heights.
        let sub = join(&[bored((-40.0, top - 5.0)), slab((27.0, 33.0), (21.0, 27.0), (-40.0, -20.0))]);
        rows.push((format!("dowel on a sub-plate, plate {top}"), vec![("Base", seat()), ("Dowel", pin((-20.0, -3.0))), ("Plate", bored((top - 5.0, top))), ("Sub-plate", sub)], Free));
        // A bolt from above with a collar under the base.
        for collar in [false, true] {
            let mut base = slab((15.0, 27.0), (9.0, 39.0), (-3.0, 0.0));
            base.extend(slab((33.0, 45.0), (9.0, 39.0), (-3.0, 0.0)));
            let mut bolt = join(&[slab((25.0, 35.0), (20.0, 28.0), (0.0, 5.0)), pin((-15.0, 1.0))]);
            if collar {
                bolt.extend(slab((25.0, 35.0), (20.0, 28.0), (-5.0, -3.0)));
            }
            // The bore is wide enough for the collar.
            let z = (top - 20.0, top);
            let plate = join(&[slab((-40.0, 20.0), (-40.0, 90.0), z), slab((40.0, 100.0), (-40.0, 90.0), z)]);
            let want = if matches!(want, Free) { Free } else { Low("Base", "Plate") };
            rows.push((format!("bolt, collar {collar}, plate {top}"), vec![("Base", base), ("Bolt", bolt), ("Plate", plate)], want));
        }
    }
    check(rows);
}

/// A face that goes through the plate's top is no contact with it, at each
/// slope: a tapered pin, a chamfered pin, a stud that stands up into a bar.
#[test]
fn a_face_that_goes_through_the_plate_is_no_contact() {
    let mut rows = Vec::new();
    for (name, half) in [("square", 4.0), ("2 degrees", 3.72), ("45 degrees", 0.5)] {
        let cone = prism(&[&[(30.0 - half, -24.0), (30.0 + half, -24.0), (34.0, -16.0), (26.0, -16.0)]], (20.0, 28.0));
        rows.push((format!("bar with a pin, {name}"), vec![("Bar", join(&[bar(64), cone])), ("Plate", wide((-50.0, -22.0)))], Low("Bar", "Plate")));
    }
    for (a, b, z) in [(28.0, 32.0, -18.0), (22.0, 26.0, -18.0), (21.0, 25.0, -16.0)] {
        let plate = join(&[wide((-50.0, -22.0)), slab((a, b), (22.0, 26.0), (-23.0, z))]);
        let want = if a == 22.0 { Held("Bar", "Plate") } else { Low("Bar", "Plate") };
        rows.push((format!("stud x {a}..{b} up to {z}"), vec![("Bar", bar(64)), ("Plate", plate)], want));
    }
    // A dowel in a blind bore, and a bar over a low plate: the bar's distance.
    let blind = join(&[bored((-50.0, -22.0)), slab((27.0, 33.0), (21.0, 27.0), (-50.0, -30.0))]);
    rows.push(("bar with a dowel in a blind bore".into(), vec![("Bar", join(&[bar(64), pin((-26.0, -15.0))])), ("Plate", blind)], Low("Bar", "Plate")));
    for slope in [0.008, 0.011, 0.1] {
        let d = 15.0 * slope;
        let rib = prism(&[&[(15.0, -5.0 + d), (45.0, -5.0 - d), (45.0, -2.0), (15.0, -2.0)]], (22.0, 26.0));
        rows.push((format!("rib with slope {slope}"), vec![("Base", join(&[seat(), rib])), ("Plate", wide((-35.0, -5.0)))], Low("Base", "Plate")));
    }
    check(rows);
}

/// A side stop against the drafted wall of the base is beside it: it neither
/// carries it nor sets the distance.
#[test]
fn a_drafted_side_wall_is_no_seat() {
    let mut rows = Vec::new();
    let draft = 1.0_f64.to_radians().tan();
    for (top, want) in heights(-3.0, "Base") {
        for side in [0.0, 0.0002, 0.001, 0.01, 0.2] {
            // The base is wider at its top; the stop leans the same way.
            let base = prism(&[&[(15.0, -3.0), (45.0, -3.0), (45.0 + 3.0 * draft, 0.0), (15.0, 0.0)]], (9.0, 39.0));
            let foot = 45.0 + side + (top + 3.0) * draft;
            let stop = prism(&[&[(foot, top), (56.0, top), (56.0, -1.0), (45.0 + side + 2.0 * draft, -1.0)]], (9.0, 39.0));
            let want = if matches!(want, Free) { Free } else { Low("Base", "Plate") };
            rows.push((format!("{side} mm beside, plate {top}"), vec![("Base", base), ("Stop", stop), ("Plate", wide((top - 20.0, top)))], want));
        }
    }
    check(rows);
}

/// The areas name the wrong upper one: a backing under the plate that is wider
/// than the seat, and pads of the plate that carry most of the part.
#[test]
fn a_wide_backing_or_wide_pads_hide_no_gap() {
    let mut rows = Vec::new();
    let square = |h: f64, z| slab((30.0 - h, 30.0 + h), (24.0 - h.min(20.0), 24.0 + h.min(20.0)), z);
    for (top, want) in heights(-8.0, "Base") {
        for h in [4.0, 7.0, 10.0, 12.0, 14.0, 15.0, 18.0, 25.0] {
            let base = join(&[square(10.0, (-8.0, -3.0)), pin((-20.0, -7.0)), square(h, (-25.0, top - 5.0))]);
            let all = vec![("Pallet", slab((0.0, 60.0), (0.0, 48.0), (-3.0, 0.0))), ("Base", base), ("Plate", bored((top - 5.0, top)))];
            // Tight under the plate the two hold each other: nothing is shown to stand.
            let want = if matches!(want, Free) { Held("Pallet", "Plate") } else { Low("Base", "Plate") };
            rows.push((format!("backing {h}, plate {top}"), all, want));
        }
    }
    for (top, want) in heights(-3.0, "Base") {
        for pad in [6.0, 8.4, 8.6, 10.0] {
            for nut in [4.0, 12.0] {
                let base = join(&[slab((24.0, 36.0), (18.0, 30.0), (-3.0, 0.0)), pin((-20.0, -2.0)), square(nut, (-25.0, top - 10.0))]);
                let mut plate = bored((top - 10.0, top));
                for (x, y) in [(2.0, 2.0), (58.0 - pad, 2.0), (2.0, 46.0 - pad), (58.0 - pad, 46.0 - pad)] {
                    plate.extend(slab((x, x + pad), (y, y + pad), (top - 1.0, 0.0)));
                }
                let want = if matches!(want, Free) { Free } else { Low("Base", "Plate") };
                rows.push((format!("pads {pad}, nut {nut}, plate {top}"), vec![("Base", base), ("Plate", plate)], want));
            }
        }
    }
    check(rows);
}

/// A pin with a flat tip crosses a plate with a small slope, at each place and
/// with each diagonal of the plate's top.
#[test]
fn a_flat_tip_that_crosses_a_slope_is_no_line_contact() {
    let mut rows = Vec::new();
    for degrees in [0.7_f64, 1.0, 2.0, 5.0] {
        let fall = degrees.to_radians().tan();
        for k in 0..12 {
            let x = 16.0 + 2.0 * f64::from(k);
            for deep in [0.25, 0.5, 0.75] {
                let tip = -5.0 - fall * (x - 15.0 + 4.0 * deep);
                let base = join(&[seat(), slab((x, x + 4.0), (22.0, 26.0), (tip, -2.0))]);
                let plate = prism(&[&[(15.0, -35.0), (90.0, -35.0), (90.0, -5.0 - 75.0 * fall), (15.0, -5.0)]], (-40.0, 90.0));
                rows.push((format!("{degrees} degrees, pin at {x}, {deep}"), vec![("Base", base), ("Plate", plate)], Low("Base", "Plate")));
            }
        }
    }
    check(rows);
}

/// Steep faces: an edge over a low plate keeps its distance beside a pin that
/// goes into the plate. A V-block and an angle plate are no level seat: they
/// are held, and the user confirms them (a known price).
#[test]
fn a_steep_face_keeps_its_distance_and_clears_nothing() {
    let edge = || prism(&[&[(30.0, -20.0), (41.0, 0.0), (19.0, 0.0)]], (9.0, 39.0));
    let mut rows = Vec::new();
    for with_pin in [false, true] {
        for solid in [false, true] {
            let mut upper = edge();
            if with_pin {
                upper.extend(pin((-26.0, -10.0)));
            }
            let z = (-42.0, -22.0);
            let plate = if solid { wide(z) } else { bored(z) };
            rows.push((format!("edge, pin {with_pin}, solid {solid}"), vec![("Edge", upper), ("Plate", plate)], Low("Edge", "Plate")));
        }
    }
    // The bar (radius 10, middle at Z -10) touches the two sides at 60 degrees.
    let t = 60.0_f64.to_radians();
    let vee = |sign: f64| {
        let at = |z: f64| 30.0 + sign * (10.0 / t.sin() + (z + 10.0) / t.tan() + 0.012);
        let (a, b, end) = (at(-24.0), at(-6.0), 30.0 + sign * 30.0);
        let side: Vec<(f64, f64)> = if sign > 0.0 { vec![(a, -24.0), (end, -24.0), (end, -6.0), (b, -6.0)] } else { vec![(end, -24.0), (a, -24.0), (b, -6.0), (end, -6.0)] };
        prism(&[&side], (0.0, 48.0))
    };
    let block = join(&[slab((0.0, 60.0), (0.0, 48.0), (-45.0, -33.0)), slab((0.0, 24.0), (0.0, 48.0), (-34.0, -24.0)), slab((36.0, 60.0), (0.0, 48.0), (-34.0, -24.0)), vee(1.0), vee(-1.0)]);
    rows.push(("a bar in a V-block of 60 degrees".into(), vec![("Bar", bar(240)), ("V-block", block)], Held("Bar", "V-block")));
    let (low, high) = (-20.0, -20.0 + 10.0 * t.tan());
    let upper = prism(&[&[(20.0, low), (30.0, high), (20.0, high)]], (9.0, 39.0));
    let angle = prism(&[&[(20.0, -30.0), (30.0, -30.0), (30.0, high), (20.0, low)]], (9.0, 39.0));
    rows.push(("a block on an angle plate of 60 degrees".into(), vec![("Upper", upper), ("Angle", angle), ("Plate", wide((-50.0, -30.0)))], Held("Upper", "Plate")));
    check(rows);
}

/// An inclined block on its wedge over a plate has no level seat: it is held,
/// and the user confirms it (a known price).
#[test]
fn an_inclined_seat_clears_nothing() {
    let mut rows = Vec::new();
    for (square, low) in [(0.0, "Plate"), (0.013, "Plate"), (0.018, "Wedge")] {
        let dz = square * std::f64::consts::SQRT_2;
        let upper = prism(&[&[(20.0, -20.0 + dz), (40.0, dz), (20.0, dz)]], (9.0, 39.0));
        let wedge = prism(&[&[(20.0, -30.0), (40.0, -30.0), (40.0, 0.0), (20.0, -20.0)]], (9.0, 39.0));
        rows.push((format!("{square} mm square to the faces"), vec![("Upper", upper), ("Wedge", wedge), ("Plate", wide((-50.0, -30.0)))], Held("Upper", low)));
    }
    check(rows);
}

/// Ordinary stacks at the true heights: a chain of seats to the table frees
/// a fixture, however far it is over the plate beside its riser.
#[test]
fn a_chain_of_seats_to_the_table_is_free() {
    let riser = |z: (f64, f64)| slab((15.0, 25.0), (9.0, 39.0), z);
    let right = |z: (f64, f64)| slab((35.0, 45.0), (9.0, 39.0), z);
    check(vec![
        ("riser on the plate".into(), vec![("Base", seat()), ("Riser", riser((-20.0, -3.0))), ("Plate", wide((-40.0, -20.0)))], Free),
        ("two risers on the plate".into(), vec![("Base", seat()), ("A", riser((-20.0, -3.0))), ("B", right((-20.0, -3.0))), ("Plate", wide((-40.0, -20.0)))], Free),
        ("a riser on a block on the plate".into(), vec![("Base", seat()), ("Riser", riser((-10.0, -3.0))), ("Block", riser((-20.0, -10.0))), ("Plate", wide((-40.0, -20.0)))], Free),
        ("a riser on the table beside a lower one".into(), vec![("Base", seat()), ("A", riser((-20.0, -3.0))), ("B", right((-20.0, -9.0)))], Free),
        ("the riser hangs over the plate".into(), vec![("Base", seat()), ("Riser", riser((-20.0, -3.0))), ("Plate", wide((-40.0, -22.0)))], Low("Riser", "Plate")),
        (
            "a second riser under the base hangs over the plate".into(),
            vec![("Base", seat()), ("A", riser((-40.0, -3.0))), ("B", right((-20.0, -5.0))), ("Low", slab((30.0, 60.0), (0.0, 48.0), (-40.0, -22.0)))],
            Low("B", "Low"),
        ),
    ]);
}

/// A jaw or a clamp is held by its bolt, not by what is under it: a base that
/// rests on one is still 5 mm over the plate.
#[test]
fn a_jaw_that_only_touches_ends_no_chain() {
    let (world, mut h) = part(0.0);
    mesh(&world, &mut h, "Base", seat());
    let jaw = Accessory::soft_jaw(20.0, 2.0, 10.0);
    h.execute(&world, InsertAccessory::new(&world, &jaw, None, AccessoryPlacement::At(at(30.0, 24.0, -5.0))).expect("jaw"));
    let touching = held(&world);
    assert_eq!(touching, Vec::<String>::new(), "nothing is under the base but the jaw");
    mesh(&world, &mut h, "Plate", wide((-28.0, -8.0)));
    let got = held(&world);
    assert!(got.len() == 1 && got[0].contains("'Base' is modelled 5.000 mm over fixture 'Plate' and rests only on"), "{got:?}");
}

/// A dowel that floats in its bore is confirmed. The base that rests on it is
/// then asked with its own distance: one word never covers two fixtures.
#[test]
fn the_word_for_a_lower_fixture_does_not_clear_the_one_on_it() {
    let (world, mut h) = part(0.0);
    let mut plate = bored((-25.0, -5.0));
    plate.extend(slab((27.0, 33.0), (21.0, 27.0), (-25.0, -16.0)));
    for (name, tris) in [("Base", seat()), ("Pin", pin((-15.0, -3.0))), ("Plate", plate)] {
        mesh(&world, &mut h, name, tris);
    }
    let first = held(&world);
    assert!(first.iter().any(|p| p.contains("'Pin' is modelled 1.000 mm over fixture 'Plate'")), "{first:?}");
    h.execute(&world, ConfirmFixtureGap::new(&world, "Pin").expect("confirm"));
    let after = held(&world);
    assert!(after.len() == 1 && after[0].contains("'Base' is modelled 2.000 mm over fixture 'Plate' and rests only on 'Pin'"), "{after:?}");
}
