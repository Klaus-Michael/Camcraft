//! #2658: the stock-top re-reading of law (d3)'s feed plunges - pinned on
//! a stepped slab (Z 20, a boss to Z 30 over x 10..20) with an 8 mm tool,
//! the convictions at a 3 mm limit.

use super::*;
use crate::cl::Move;
use crate::geometry::{Point3, cube};

fn quad(a: Point3, b: Point3, c: Point3, d: Point3, f: &mut Vec<Triangle>) {
    f.push(Triangle::new(a, b, c));
    f.push(Triangle::new(a, c, d));
}

/// The slab with the boss as one closed, outward shell; `boss_top` false
/// leaves the boss's top out (an open shell).
fn stepped(boss_top: bool) -> Vec<Triangle> {
    let slab = cube(Point3::new(-30.0, -30.0, -10.0), Point3::new(30.0, 30.0, 20.0)).facets;
    let boss = cube(Point3::new(10.0, -5.0, 20.0), Point3::new(20.0, 5.0, 30.0)).facets;
    let mut f: Vec<Triangle> = slab.iter().take(2).cloned().collect();
    f.extend(slab.iter().skip(4).cloned());
    let o = [(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)];
    let i = [(10.0, -5.0), (20.0, -5.0), (20.0, 5.0), (10.0, 5.0)];
    let p = |(x, y): (f64, f64)| Point3::new(x, y, 20.0);
    for k in 0..4 {
        let n = (k + 1) % 4;
        quad(p(o[k]), p(o[n]), p(i[n]), p(i[k]), &mut f);
    }
    f.extend(boss.iter().skip(if boss_top { 2 } else { 4 }).cloned());
    f
}

/// One plunge at `x` from Z 25 to `z`, convicted at a 3 mm limit.
fn plunge(kind: MoveKind, x: f64, z: f64) -> (Toolpath, Vec<Warning>) {
    let path = Toolpath::new(vec![Move::new(kind, Point3::new(x, 0.0, 25.0), Point3::new(x, 0.0, z), Some(300.0))]);
    (path, vec![Warning::PlungeTooDeep { at: 0, mm: 25.0 - z, limit_mm: 3.0 }])
}

fn reread(path: &Toolpath, solid: &[Triangle], mut warns: Vec<Warning>) -> Vec<Warning> {
    acquit_plunge_by_stock_top(path, Mode::Boundary, &[solid], 4.0, 1e-6, 0.0, &mut warns);
    warns
}

#[test]
fn a_plunge_into_the_low_part_within_the_limit_is_acquitted() {
    let s = stepped(true);
    let (path, warns) = plunge(MoveKind::Feed, -10.0, 17.0);
    assert!(reread(&path, &s, warns).is_empty(), "3 mm into the slab under Z 20");
}

#[test]
fn a_plunge_past_the_limit_or_beside_the_boss_stays_convicted() {
    let s = stepped(true);
    let (path, warns) = plunge(MoveKind::Feed, -10.0, 16.0);
    assert_eq!(reread(&path, &s, warns.clone()), warns, "4 mm into the slab");
    // The disc at x 7 reaches the boss's wall at x 10 (radius 4).
    let (path, warns) = plunge(MoveKind::Feed, 7.0, 17.0);
    assert_eq!(reread(&path, &s, warns.clone()), warns, "the boss stands under the disc");
}

#[test]
fn what_proves_nothing_keeps_the_conviction() {
    let (path, warns) = plunge(MoveKind::Feed, -10.0, 17.0);
    assert_eq!(reread(&path, &stepped(false), warns.clone()), warns, "an open shell");
    let mut w = warns.clone();
    acquit_plunge_by_stock_top(&path, Mode::Boundary, &[&stepped(true)], 4.0, 1e-6, f64::NAN, &mut w);
    assert_eq!(w, warns, "an excess that is not finite");
    let mut w = warns.clone();
    acquit_plunge_by_stock_top(&path, Mode::Radial, &[&stepped(true)], 4.0, 1e-6, 0.0, &mut w);
    assert_eq!(w, warns, "a radial path");
    let (path, warns) = plunge(MoveKind::Rapid, -10.0, 17.0);
    assert_eq!(reread(&path, &stepped(true), warns.clone()), warns, "a rapid is law (d)'s");
    // A coarse model's excess lifts the top: 0.5 mm over the 3 mm bite.
    let (path, warns) = plunge(MoveKind::Feed, -10.0, 17.0);
    let mut w = warns.clone();
    acquit_plunge_by_stock_top(&path, Mode::Boundary, &[&stepped(true)], 4.0, 1e-6, 0.5, &mut w);
    assert_eq!(w, warns, "the excess");
}
