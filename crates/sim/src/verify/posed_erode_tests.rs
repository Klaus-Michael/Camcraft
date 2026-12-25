//! #8168: the core of a flat or bull-nose stack is its erosion by a ball,
//! checked against the definition by brute force; a stack the law does
//! not erode keeps the radial reading, which still reads a gouge.
//! Provenance: our own checks of the morphology in `posed_erode`.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::geometry::{Point3, Triangle};
use crate::verify::solid_index::SolidIndex;

const R: f64 = 3.0;
const FL: f64 = 15.0;

fn bull(cr: f64) -> Vec<Atom> {
    let a = |z0, z1, prof| Atom { z0, z1, prof, cap: false, seat: false };
    if cr == 0.0 {
        return vec![a(0.0, FL, Prof::Flat(R))];
    }
    vec![a(0.0, cr, Prof::Bull { flat: R - cr, cr }), a(cr, FL, Prof::Flat(R))]
}

/// The stack's radius at `w`: none under the tip, the top's over the top
/// (the flute top is not a cutting face, the core keeps it).
fn rho_of(stack: &[Atom], w: f64) -> f64 {
    if w < 0.0 {
        return f64::NEG_INFINITY;
    }
    let top = stack.iter().map(|t| t.z1).fold(0.0, f64::max);
    let w = w.min(top);
    stack.iter().filter(|t| t.z0 <= w && w <= t.z1).map(|t| t.rho(w)).fold(f64::NEG_INFINITY, f64::max)
}

/// The definition: the largest radius at height `z` whose ball of radius
/// `a` stays in the stack, `min over |h| <= a of rho(z + h) - sqrt(a^2 - h^2)`.
fn brute(stack: &[Atom], a: f64, z: f64) -> f64 {
    let n = 20_000;
    (0..=n)
        .map(|i| {
            let h = -a + 2.0 * a * i as f64 / n as f64;
            rho_of(stack, z + h) - (a * a - h * h).max(0.0).sqrt()
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn the_core_is_the_stack_eroded_by_a_ball() {
    for cr in [0.0, 0.5, 1.0, 3.0] {
        let stack = bull(cr);
        for a in [0.005, 0.05, 0.3, 0.5, 0.999, 1.0, 1.7] {
            let Some(core) = eroded(&stack, a) else { panic!("cr {cr} a {a}: a flat or bull stack erodes") };
            // Under `a` the ball leaves the tip: no core.
            assert!(core.iter().all(|t| t.z0 >= a - 1e-12), "cr {cr} a {a}: {core:?}");
            for k in 0..=400 {
                let z = a + (FL - a) * k as f64 / 400.0;
                let want = brute(&stack, a, z);
                let got = rho_of(&core, z);
                // The brute minimum samples h: it reads at most a hair over.
                assert!((got - want).abs() <= 2e-4 * a.max(0.05), "cr {cr} a {a} z {z}: core {got}, ball {want}");
            }
        }
    }
}

#[test]
fn a_flute_that_ends_at_the_top_of_its_corner_is_eroded_exactly() {
    // `top == cr`: one Bull atom, its top the vertical flank's start.
    for cr in [0.5, 1.0, 3.0] {
        let stack = vec![Atom { z0: 0.0, z1: cr, prof: Prof::Bull { flat: R - cr, cr }, cap: false, seat: false }];
        for a in [0.005, 0.2, 0.49] {
            let Some(core) = eroded(&stack, a) else { panic!("cr {cr} a {a}: a whole corner erodes") };
            for k in 0..=200 {
                let z = a + (cr - a) * k as f64 / 200.0;
                let (got, want) = (rho_of(&core, z), brute(&stack, a, z));
                assert!((got - want).abs() <= 2e-4 * a.max(0.05), "cr {cr} a {a} z {z}: core {got}, ball {want}");
            }
        }
    }
}

#[test]
fn the_core_is_never_wider_than_the_radial_reading_allows() {
    // The core at `a` stands at least `a` inside the cutter at each height:
    // a facet clear of the old radial reading is clear of the core too.
    let stack = bull(1.0);
    for a in [0.005, 0.3, 1.2] {
        let Some(core) = eroded(&stack, a) else { panic!("erodes") };
        for k in 0..=300 {
            let z = a + (FL - a) * k as f64 / 300.0;
            assert!(rho_of(&core, z) <= rho_of(&stack, z) - a + 1e-12, "a {a} z {z}");
        }
    }
}

#[test]
fn a_stack_the_law_does_not_erode_keeps_the_radial_reading() {
    let at = |z0, z1, prof, seat| Atom { z0, z1, prof, cap: false, seat };
    let pilot = vec![at(0.0, 2.0, Prof::Flat(1.0), false), at(2.0, FL, Prof::Flat(R), true)];
    let cone = vec![at(0.0, 2.0, Prof::Cone { k: 1.5, r: R }, false), at(2.0, FL, Prof::Flat(R), false)];
    let shank = vec![at(0.0, FL, Prof::Flat(R), false), at(FL, FL + 10.0, Prof::Flat(2.0), false)];
    // #8190 review: a flute that ends inside its corner (a round insert,
    // corner 6 on flute 5) ends on a sharp rim; no core for it.
    let short = vec![at(0.0, 5.0, Prof::Bull { flat: 10.0, cr: 6.0 }, false)];
    let stub = vec![at(0.0, 1.0, Prof::Bull { flat: 1.0, cr: 5.0 }, false)];
    for s in [&pilot, &cone, &shank, &short, &stub] {
        assert!(eroded(s, 0.01).is_none(), "{s:?}");
    }
    for a in [0.0, -0.01, f64::NAN, f64::INFINITY, R, FL + 1.0] {
        assert!(eroded(&bull(1.0), a).is_none(), "a {a}");
    }
}

/// A closed box, outward wound (12 triangles).
fn solid_box(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |i: usize| {
        Point3::new(
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        )
    };
    let quads = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
    quads
        .iter()
        .flat_map(|q| [Triangle::new(p(q[0]), p(q[1]), p(q[2])), Triangle::new(p(q[0]), p(q[2]), p(q[3]))])
        .collect()
}

#[test]
fn a_stack_without_a_core_still_reads_a_leaning_gouge() {
    // A pilot under a counterbore face leans 20 deg about X over a plate
    // 0.2 mm above its lowest rim: no core describes it, and the radial
    // reading it keeps reads the cut.
    let at = |z0, z1, prof, seat| Atom { z0, z1, prof, cap: false, seat };
    let pilot = vec![at(0.0, 2.0, Prof::Flat(1.0), false), at(2.0, FL, Prof::Flat(R), true)];
    let t = 20f64.to_radians();
    let axis = Some([0.0, t.sin(), t.cos()]);
    // The pilot's rim dips 1.0 sin 20 under the tip.
    let top = -(t.sin()) + 0.2;
    let facets = solid_box([-30.0, -30.0, -10.0], [30.0, 30.0, top]);
    let Some(mut model) = SolidIndex::build(&facets) else { panic!("index") };
    let m = Move::new(MoveKind::Feed, Point3::new(-2.0, 0.0, 0.0), Point3::new(2.0, 0.0, 0.0), Some(1000.0));
    let got = super::super::posed_gouge::leaning_hits(&mut model, &m, axis, axis, &pilot, 0.05);
    assert_eq!(got, Ok(true), "the leaning pilot cuts the plate 0.2 mm deep");
}
