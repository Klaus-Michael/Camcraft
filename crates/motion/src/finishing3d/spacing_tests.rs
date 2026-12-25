//! #6371: the one rule for a raster pass's line spacing, and the
//! generator reading it. Fixture: a hand-made flat plate. Provenance:
//! our own pins over the scallop law (public cusp formula).

use crate::cl::MoveKind;
use crate::geometry::{Point3, Triangle};

use super::params::{line_spacing, scallop_stepover, Finish3DParams, FinishPattern, GapLink, SpacingSource};

#[test]
fn a_stated_stepover_is_an_override_and_the_cusp_height_is_not_read() {
    let (src, v) = line_spacing(Some(1.5), 3.0, 0.05, 0.5);
    assert_eq!(src, SpacingSource::Override);
    assert_eq!(v, 1.5, "the stated value is used as it is");
    // The cusp height does not change an override.
    assert_eq!(line_spacing(Some(1.5), 3.0, 0.5, 0.5).1, 1.5);
}

#[test]
fn no_stepover_reads_the_cusp_height_by_the_scallop_law() {
    let (src, v) = line_spacing(None, 3.0, 0.05, 1.0);
    assert_eq!(src, SpacingSource::CuspHeight);
    assert_eq!(v, scallop_stepover(3.0, 0.05));
    let (_, on_slope) = line_spacing(None, 3.0, 0.05, 0.5);
    assert_eq!(on_slope, v * 0.5, "the slope's cosine scales the derived spacing");
}

#[test]
fn hostile_inputs_give_zero_spacing_that_the_generator_refuses() {
    for (r, tol) in [(0.0, 0.05), (3.0, 0.0), (f64::NAN, 0.05), (3.0, f64::INFINITY), (-1.0, 0.05)] {
        let (src, v) = line_spacing(None, r, tol, 1.0);
        assert_eq!(src, SpacingSource::CuspHeight);
        assert_eq!(v, 0.0, "r {r} tol {tol} collapses to zero");
    }
}

fn plate() -> Vec<Triangle> {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    vec![
        Triangle::new(p(-10.0, -10.0), p(10.0, -10.0), p(10.0, 10.0)),
        Triangle::new(p(-10.0, -10.0), p(10.0, 10.0), p(-10.0, 10.0)),
    ]
}

/// The generator's pass spacing is the number the rule returns: the
/// median Y step between the feed lines of a Parallel pass.
fn line_gap(stepover: Option<f64>, tol: f64) -> f64 {
    let p = Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Parallel,
        stepover,
        tool_diameter: 6.0,
        tolerance: tol,
        chord_tolerance: None,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 5.0,
        bottom_z: -5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    };
    let path = super::parallel(&plate(), &p).expect("a flat plate cuts");
    let feed: Vec<&crate::cl::Move> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    let distinct = |f: &dyn Fn(&crate::cl::Move) -> f64| {
        let mut v: Vec<f64> = feed.iter().map(|m| f(m)).collect();
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        v
    };
    // At direction 0 the lines step across Y.
    let across = distinct(&|m| m.to.y);
    // Rim and lead lines add odd gaps at the edges; the most common
    // gap (to 1e-3) is the line spacing.
    let mut count: Vec<(i64, usize)> = Vec::new();
    for w in across.windows(2) {
        let k = ((w[1] - w[0]) * 1000.0).round() as i64;
        match count.iter_mut().find(|(g, _)| *g == k) {
            Some(c) => c.1 += 1,
            None => count.push((k, 1)),
        }
    }
    count.sort_by_key(|c| std::cmp::Reverse(c.1));
    count.first().map_or(0.0, |c| c.0 as f64 / 1000.0)
}

#[test]
fn the_generator_spaces_its_lines_by_the_rule() {
    // Auto: the gap is the rule's figure (to the 1e-3 the count rounds to).
    for tol in [0.05, 0.2] {
        let want = line_spacing(None, 3.0, tol, 1.0).1;
        let got = line_gap(None, tol);
        assert!((got - want).abs() < 2e-3, "auto at cusp {tol}: {got} vs {want}");
    }
    // Override: the gap is the stated value, whatever the cusp height.
    for tol in [0.05, 0.2] {
        let got = line_gap(Some(1.2), tol);
        assert!((got - 1.2).abs() < 2e-3, "override at cusp {tol}: {got}");
    }
}

#[test]
fn the_page_check_matches_the_generator_check() {
    use super::params::spacing_accepted;
    // Accepted: a normal ball, a stated stepover under the diameter.
    assert!(spacing_accepted(6.0, 0.05, None, None));
    assert!(spacing_accepted(6.0, 0.05, Some(5.9), Some(5.9)));
    // Refused by the generator, so not accepted here: the diameter or the
    // stepover at the ceiling, the cusp height at a quarter of the ball,
    // and every non-finite or non-positive number. The steep stepover is
    // checked for every pattern, Parallel included.
    assert!(!spacing_accepted(6.0, 1.5, None, None));
    assert!(!spacing_accepted(6.0, 0.05, Some(6.0), None));
    assert!(!spacing_accepted(6.0, 0.05, Some(7.0), None));
    assert!(!spacing_accepted(6.0, 0.05, None, Some(6.0)));
    assert!(!spacing_accepted(6.0, 0.05, None, Some(6.5)));
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(!spacing_accepted(bad, 0.05, None, None), "diameter {bad}");
        assert!(!spacing_accepted(6.0, bad, None, None), "cusp {bad}");
        assert!(!spacing_accepted(6.0, 0.05, Some(bad), None), "stepover {bad}");
        assert!(!spacing_accepted(6.0, 0.05, None, Some(bad)), "steep stepover {bad}");
    }
}

/// The page check and the generator agree on a steep stepover: a pass
/// the page accepts is one the generator cuts, one it refuses is not.
#[test]
fn the_generator_refuses_what_the_page_check_refuses_on_the_steep_stepover() {
    let plate = plate();
    for (steep, accepted) in [(None, true), (Some(2.0), true), (Some(6.5), false), (Some(0.0), false)] {
        let p = Finish3DParams {
            gap_link: GapLink::Jump,
            pattern: FinishPattern::Parallel,
            stepover: None,
            tool_diameter: 6.0,
            tolerance: 0.05,
            chord_tolerance: None,
            clearance_z: 25.0,
            retract_z: None,
            top_z: 5.0,
            bottom_z: -5.0,
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            ramp: false,
            min_step: None,
            ramp_angle: 45.0,
            entry_ramp: false,
            steep_stepover: steep,
            pencil_reference: None,
            waterlines: true,
        };
        assert_eq!(super::params::spacing_accepted(6.0, 0.05, None, steep), accepted, "page check {steep:?}");
        assert_eq!(super::parallel(&plate, &p).is_ok(), accepted, "generator {steep:?}");
    }
}
