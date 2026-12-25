//! #8329: a loose dowel under the base ends a chain of flat seats. A plate that
//! a bolt or a post goes through is then no end of a chain, and a gap over it
//! is not cleared. The last test has the shapes that are known limits.
//! Provenance: our own fixtures over plain clamping practice; the shapes are
//! from the break-test of PR #8379.

use super::mesh_rows::{bored, said};
use super::*;

fn base() -> Vec<Triangle> {
    slab((15.0, 45.0), (9.0, 39.0), (-3.0, 0.0))
}

fn pin(z: (f64, f64)) -> Vec<Triangle> {
    slab((28.0, 32.0), (22.0, 26.0), z)
}

/// The base over a plate with its top at `top`, and the two extra fixtures.
fn stack(top: f64, extra: Option<Vec<Triangle>>, dowel: bool) -> Vec<String> {
    let mut all = vec![("Base", base()), ("Plate", bored((-15.0, top)))];
    if dowel {
        all.push(("Dowel", pin((-15.0, -3.0))));
    }
    all.extend(extra.map(|tris| ("Bolt", tris)));
    said(&all)
}

#[test]
fn a_gap_over_a_plate_that_is_not_shown_to_stand_is_not_cleared() {
    let head = || slab((85.0, 95.0), (19.0, 29.0), (-5.0, 0.0));
    let bolt = |foot: f64| [slab((88.0, 92.0), (22.0, 26.0), (foot, -4.0)), head()].concat();
    let post = slab((85.0, 95.0), (19.0, 29.0), (-40.0, 2.0));
    for (name, extra) in [("no bolt", None), ("a bolt through it", Some(bolt(-20.0))), ("a bolt in it", Some(bolt(-14.0))), ("a post through it", Some(post))] {
        for dowel in [false, true] {
            let low = stack(-5.0, extra.clone(), dowel);
            assert!(low.iter().any(|p| p.contains("'Base' is modelled 2.000 mm over fixture 'Plate'")), "{name}, dowel {dowel}: {low:?}");
            let right = stack(-3.0, extra.clone(), dowel);
            assert!(!right.iter().any(|p| p.contains("'Base' is")), "{name}, dowel {dowel}, the plate at its height: {right:?}");
        }
    }
}

/// KNOWN LIMITS (#8387), silent before this check also: a plate that rests flat
/// on the nut of a separate bolt, and a side stop under the edge of the base.
#[test]
fn a_nut_of_its_own_bolt_and_a_thin_side_stop_are_known_limits() {
    let bolt = [pin((-19.0, -3.0)), slab((25.0, 35.0), (19.0, 29.0), (-18.0, -15.0))].concat();
    assert_eq!(stack(-5.0, Some(bolt), false), Vec::<String>::new(), "the nut carries the plate, the bolt carries the base");
    for under in [0.01, 0.5] {
        let stop = slab((45.0 - under, 60.0), (9.0, 39.0), (-25.0, -3.0));
        let plate = slab((-40.0, 44.0), (-40.0, 90.0), (-25.0, -5.0));
        assert_eq!(said(&[("Base", base()), ("Stop", stop), ("Plate", plate)]), Vec::<String>::new(), "{under} mm under the edge");
    }
}
