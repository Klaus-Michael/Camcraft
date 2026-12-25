//! #8398 pins: an inside 2D Contour with a Ramp entry and an overlap never
//! ramps a level in a straight chord across the core of the pocket, which
//! the levels above never cut. Each pin measures the axial engagement of
//! every feed on a height grid of the stock (a flat end mill's disc lowers
//! the grid; a plunge is read as well) and reads every rapid for stock in
//! its way.
//! Provenance: our own height-grid reading of the path and the issue's
//! input; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

/// Grid pitch (mm) and the reading's margin inside the tool radius.
const PITCH: f64 = 0.2;
const INSET: f64 = 0.05;
const TOP: f64 = 36.5;
const STEP: f64 = 4.0;

/// A height grid over `[lo, hi]^2`, every cell at `TOP`.
struct Grid {
    lo: f64,
    n: usize,
    h: Vec<f64>,
}

impl Grid {
    fn new(lo: f64, hi: f64) -> Self {
        let n = ((hi - lo) / PITCH).ceil() as usize + 1;
        Self { lo, n, h: vec![TOP; n * n] }
    }

    fn disc(&self, c: Point2, r: f64) -> Vec<usize> {
        let idx = |v: f64| ((v - self.lo) / PITCH).round().clamp(0.0, (self.n - 1) as f64) as usize;
        let (i0, i1, j0, j1) = (idx(c.x - r), idx(c.x + r), idx(c.y - r), idx(c.y + r));
        let mut out = Vec::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let (x, y) = (self.lo + i as f64 * PITCH, self.lo + j as f64 * PITCH);
                if (x - c.x).hypot(y - c.y) <= r {
                    out.push(j * self.n + i);
                }
            }
        }
        out
    }

    /// The stock a tool tip at `z` over `c` meets (read [`INSET`] inside
    /// the radius `r`); a cut lowers the grid under the whole disc.
    fn meet(&mut self, c: Point2, z: f64, r: f64, cut: bool) -> f64 {
        let deep = self.disc(c, r - INSET).iter().map(|&k| self.h[k] - z).fold(0.0_f64, f64::max);
        if cut {
            for k in self.disc(c, r) {
                self.h[k] = self.h[k].min(z);
            }
        }
        deep
    }
}

/// The deepest axial engagement of a feed or a plunge (a stand-in dive
/// is read too), and the deepest stock that a rapid meets: `(cutting
/// move, depth, rapid move, depth)`.
fn deepest(tp: &Toolpath, tool_r: f64) -> (usize, f64, usize, f64) {
    let mut g = Grid::new(-25.0, 25.0);
    let r = tool_r;
    let (mut feed, mut rapid) = ((usize::MAX, 0.0_f64), (usize::MAX, 0.0_f64));
    for (i, m) in tp.moves.iter().enumerate() {
        let is_rapid = m.kind == MoveKind::Rapid;
        for (a, b) in m.segments3(0.01) {
            let len = (b.x - a.x).hypot(b.y - a.y);
            let steps = (len / PITCH).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let t = s as f64 / steps as f64;
                let c = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                let d = g.meet(c, a.z + (b.z - a.z) * t, r, !is_rapid);
                let worst = if is_rapid { &mut rapid } else { &mut feed };
                if d > worst.1 {
                    *worst = (i, d);
                }
            }
        }
    }
    (feed.0, feed.1, rapid.0, rapid.1)
}

fn poly(pts: &[(f64, f64)]) -> Region {
    let l = Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop");
    Region::new(vec![l]).expect("region")
}

/// The issue's 40 mm square pocket with sharp corners, centred at 0.
fn square() -> Region {
    poly(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)])
}

/// An L-shaped pocket (the issue's generator-level case).
fn ell() -> Region {
    poly(&[(-20.0, -20.0), (20.0, -20.0), (20.0, -5.0), (-5.0, -5.0), (-5.0, 20.0), (-20.0, 20.0)])
}

/// The issue's input: D6, Top Z 36.5, Bottom Z 24, stepdown 4 (levels
/// 32.5, 28.5, 24.5, 24.0), climb, Inside, entry Ramp.
fn params(lead: Lead, overlap: f64, level: Link) -> ContourParams {
    let mut links = Links { level, ..Links::PLANAR };
    links.approach.center_cutting = true;
    links.approach.overlap = overlap;
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 51.5,
        retract_z: 41.5,
        top_z: TOP,
        bottom_z: 24.0,
        stepdown: STEP,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Ramp,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn check(name: &str, region: &Region, p: &ContourParams) {
    let tp = contour(region, p).unwrap_or_else(|e| panic!("{name}: {e}"));
    let (fi, fd, ri, rd) = deepest(&tp, 3.0);
    let at = |i: usize| tp.moves.get(i).map(|m| format!("{:?} -> {:?}", m.from, m.to)).unwrap_or_default();
    assert!(fd <= STEP + 0.05, "{name}: move {fi} ({}) cuts {fd:.3} mm deep, more than the {STEP} mm stepdown", at(fi));
    assert!(rd <= 0.05, "{name}: rapid {ri} ({}) meets {rd:.3} mm of stock", at(ri));
}

#[test]
fn a_ramp_with_an_overlap_never_crosses_the_uncut_core_of_a_square_pocket() {
    // On main: one straight ramp from X17 Y-17 Z24.5 across the pocket to
    // the lead-in at Z24, 12.4 mm deep at the cutting feed.
    for level in [Link::Clearance, Link::Auto] {
        check(&format!("square, Arc lead, {level:?}"), &square(), &params(Lead::Arc { radius: 2.0 }, 2.0, level));
    }
}

#[test]
fn a_ramp_with_an_overlap_never_crosses_the_uncut_core_of_an_l_pocket() {
    for lead in [Lead::Arc { radius: 2.0 }, Lead::Perpendicular { length: 3.0 }] {
        check(&format!("L, {lead:?}"), &ell(), &params(lead, 2.0, Link::Clearance));
    }
}

#[test]
fn a_ramp_without_an_overlap_stays_one_stepdown_deep() {
    // The control of the issue's table: no overlap read 4.0 mm already.
    check("square, no overlap", &square(), &params(Lead::Arc { radius: 2.0 }, 0.0, Link::Clearance));
}

#[test]
fn a_fed_stand_in_plunge_is_read_and_stays_one_stepdown_deep() {
    // At the default plunge height (2 mm) the last level's lifted descent
    // does not fit, so the stand-in feeds straight down to the level above
    // first (`lifted_or_fed`, a `Plunge` move at the plunge feed). The
    // grid reads that plunge as well as the feeds.
    let p = params(Lead::Arc { radius: 2.0 }, 2.0, Link::Clearance);
    let tp = contour(&square(), &p).expect("square");
    assert!(tp.notes.iter().any(|n| n.contains("fed straight down to the level above first")), "no fed stand-in: {:?}", tp.notes);
    assert!(tp.moves.iter().any(|m| m.kind == MoveKind::Plunge), "no plunge to read");
    check("square, the fed stand-in", &square(), &p);
}
