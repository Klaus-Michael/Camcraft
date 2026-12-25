//! #7479 slice B: the wrap's entry angles read at the level's radius.

use super::super::hsm::Seam;
use super::super::params::{Entry3D, Pocket3DParams};
use super::{asked, level_params};
use crate::approach::Approach;
use crate::links::Links;
use crate::machining2d::PocketStrategy;

const TAU: f64 = std::f64::consts::TAU;

fn params(entry: Entry3D, ramp: f64, helix: f64) -> Pocket3DParams {
    let mut links = Links::ROUGH3D;
    links.approach = Approach { ramp_angle: ramp, helix_angle: helix, ..Approach::DEFAULT };
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 2.0,
        stepover: 0.8,
        stock_to_leave: 0.0,
        clearance_z: 20.0,
        top_z: 10.0,
        bottom_z: 0.0,
        stepdown: 1.0,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        retract_z: None,
        entry,
        helix_radius: 1.0,
        optimal_load: 0.15,
        links,
    }
}

/// The wrap of a 10 mm stock radius.
fn seam() -> Seam {
    Seam { lo: 0.0, hi: 2.0 * TAU * 10.0, period: TAU * 10.0, reach: 2.0 }
}

fn tan(a: f64) -> f64 {
    a.to_radians().tan()
}

#[test]
fn the_ramp_is_never_steeper_than_stated_at_the_level() {
    // z 4 is the tool tip's radius: 4 of 10, so k = 0.4 (the ball centre,
    // at 5, would give 0.5 and a tip 1.25 times steeper than stated).
    let got = level_params(params(Entry3D::Ramp, 6.0, 0.0), Some(&seam()), 4.0);
    assert!((tan(got.links.approach.ramp_angle) - 0.4 * tan(6.0)).abs() < 1e-12);
    // The level link's ramp (a Ramp transition) is read the same way.
    assert!((tan(got.links.ramp_angle) - 0.4 * tan(crate::links::DEFAULT_RAMP_ANGLE)).abs() < 1e-12);
    // A one-millimetre run around the bar at the tip is k mm true: the
    // developed slope k tan(a) over it climbs tan(a) - the stated angle.
    let true_slope = tan(got.links.approach.ramp_angle) / 0.4;
    assert!(true_slope <= tan(6.0) + 1e-12);
}

#[test]
fn an_unstated_ramp_zigzags_at_the_level_link_angle() {
    let got = level_params(params(Entry3D::Ramp, 0.0, 0.0), Some(&seam()), 4.0);
    assert!(got.links.approach.ramp_zigs(), "a bare chord ramp is a plunge on a bar");
    assert!((tan(got.links.approach.ramp_angle) - 0.4 * tan(crate::links::DEFAULT_RAMP_ANGLE)).abs() < 1e-12);
}

#[test]
fn the_helix_is_never_steeper_anywhere_on_the_world_ellipse() {
    for (z, k) in [(1.0, 0.1), (4.0, 0.4), (7.0, 0.7), (9.5, 0.95)] {
        let got = level_params(params(Entry3D::Helix, 0.0, 4.0), Some(&seam()), z);
        let dev = tan(got.links.approach.helix_angle);
        // The helix falls uniformly in developed length; where the turn
        // runs around the bar a developed millimetre is k mm true, along
        // the axis 1 mm: the steepest world slope is dev / k.
        let steepest = (dev / k).max(dev);
        assert!(steepest <= tan(4.0) * (1.0 + 1e-12), "z {z}: {steepest} > {}", tan(4.0));
        assert!((dev - k * tan(4.0)).abs() < 1e-12, "z {z}: not tan a' = k tan a");
    }
    let got = level_params(params(Entry3D::Helix, 0.0, 4.0), Some(&seam()), 4.0);
    // An unstated ramp angle under a Helix stays unstated.
    assert_eq!(got.links.approach.ramp_angle, 0.0);
}

#[test]
fn an_air_level_outside_the_sheet_never_steepens() {
    let p = params(Entry3D::Ramp, 6.0, 4.0);
    let got = level_params(p, Some(&seam()), 30.0);
    assert_eq!(got.links.approach.ramp_angle.to_bits(), 6.0f64.to_bits());
    assert_eq!(got.links.approach.helix_angle.to_bits(), 4.0f64.to_bits());
}

#[test]
fn a_level_at_the_axis_takes_a_flat_angle_never_the_stated_one() {
    for z in [0.0, -1.0, f64::NAN] {
        let got = level_params(params(Entry3D::Ramp, 6.0, 4.0), Some(&seam()), z);
        let (r, h) = (got.links.approach.ramp_angle, got.links.approach.helix_angle);
        assert!(r > 0.0 && r < 1e-3 && h > 0.0 && h < 1e-3, "z {z}: ramp {r}, helix {h}");
    }
}

#[test]
fn off_the_wrap_or_with_only_the_plunge_nothing_moves() {
    let p = params(Entry3D::Ramp, 6.0, 4.0);
    assert_eq!(level_params(p, None, 4.0), p);
    let plunge = params(Entry3D::Plunge, 6.0, 4.0);
    assert!(!asked(&plunge));
    assert_eq!(level_params(plunge, Some(&seam()), 4.0), plunge);
    // A Plunge level transition is still only the plunge.
    let mut t = plunge;
    t.links.transition = Some(Entry3D::Plunge);
    assert!(!asked(&t));
    t.links.transition = Some(Entry3D::Helix);
    assert!(asked(&t));
}
