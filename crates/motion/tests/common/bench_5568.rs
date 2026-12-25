//! Issue #5568: the two benchmark parts of a shop user, modelled again in
//! simple form - an open-ended slot and two bosses - shared by the
//! `adaptive2d` and `machining3d` suites.
//! Provenance: our own fixtures from the dimensions in the issue text; no
//! vendor material consulted.
#![allow(dead_code)] // each suite uses its own half

use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};

/// The tool of the issue: a 6 mm flat end mill.
pub const D: f64 = 6.0;
/// The block of both parts in X and Y.
pub const BLOCK: (f64, f64) = (120.0, 80.0);
/// The boss centres and their radius.
pub const BOSSES: [(f64, f64); 2] = [(30.0, 40.0), (90.0, 40.0)];
pub const BOSS_R: f64 = 15.0;

pub fn region(pts: Vec<Point2>) -> Region {
    let Ok(l) = Loop::new(pts) else { panic!("fixture loop") };
    let Ok(r) = Region::new(vec![l]) else { panic!("fixture region") };
    r
}

pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    region(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)])
}

pub fn disc(c: (f64, f64), r: f64) -> Region {
    let n = 96;
    region((0..n).map(|k| k as f64 * std::f64::consts::TAU / n as f64).map(|a| Point2::new(c.0 + r * a.cos(), c.1 + r * a.sin())).collect())
}

/// The stock outline (and the block's own outline).
pub fn stock() -> Region {
    rect(0.0, 0.0, BLOCK.0, BLOCK.1)
}

/// Part 1's pocket: a 16 mm slot with a round closed end about (40, 40)
/// that runs to a 40 mm wide mouth, open at the block's X = 120 side.
/// `past` extends the mouth that far beyond the block edge (0: the
/// pocket as the model has it).
pub fn open_slot(past: f64) -> Region {
    let x1 = BLOCK.0 + past;
    let mut pts = vec![Point2::new(x1, 20.0), Point2::new(x1, 60.0), Point2::new(90.0, 60.0), Point2::new(90.0, 48.0)];
    let n = 48;
    pts.extend((0..=n).map(|k| std::f64::consts::FRAC_PI_2 + k as f64 * std::f64::consts::PI / n as f64).map(|a| Point2::new(40.0 + 8.0 * a.cos(), 40.0 + 8.0 * a.sin())));
    pts.extend([Point2::new(90.0, 32.0), Point2::new(90.0, 20.0)]);
    region(pts)
}

/// Part 2's area at the block top: `outline` less the two bosses.
pub fn round_bosses(outline: &Region) -> Region {
    let mut r = outline.clone();
    for c in BOSSES {
        let Ok(d) = r.difference(&disc(c, BOSS_R)) else { panic!("fixture difference") };
        r = d;
    }
    r
}

/// A closed vertical prism of `outline` between `z0` and `z1`, as a facet
/// soup (outward walls, caps from the region's own triangles).
pub fn prism(outline: &Region, z0: f64, z1: f64) -> Vec<Triangle> {
    let p3 = |p: Point2, z: f64| Point3::new(p.x, p.y, z);
    let Ok(tris) = outline.triangles() else { panic!("fixture triangles") };
    let mut out = Vec::new();
    for [a, b, c] in tris {
        out.push(Triangle::new(p3(a, z1), p3(b, z1), p3(c, z1)));
        out.push(Triangle::new(p3(a, z0), p3(c, z0), p3(b, z0)));
    }
    for l in outline.loops() {
        let pts = l.points();
        for (i, &a) in pts.iter().enumerate() {
            let b = pts[(i + 1) % pts.len()];
            out.push(Triangle::new(p3(a, z0), p3(b, z0), p3(b, z1)));
            out.push(Triangle::new(p3(a, z0), p3(b, z1), p3(a, z1)));
        }
    }
    out
}

/// Part 1: the 120 x 80 x 30 block with the open-ended slot floored at Z 18.
pub fn slot_part() -> Vec<Triangle> {
    let mut f = prism(&stock(), 0.0, 18.0);
    let Ok(walls) = stock().difference(&open_slot(1.0)) else { panic!("fixture difference") };
    f.extend(prism(&walls, 18.0, 30.0));
    f
}

/// Part 2: the 120 x 80 x 20 block with two bosses of 30 mm to Z 30.
pub fn boss_part() -> Vec<Triangle> {
    let mut f = prism(&stock(), 0.0, 20.0);
    for c in BOSSES {
        f.extend(prism(&disc(c, BOSS_R), 20.0, 30.0));
    }
    f
}
