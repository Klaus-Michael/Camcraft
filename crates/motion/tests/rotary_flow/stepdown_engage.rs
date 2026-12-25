//! #8033: the stock that one level of a spiral stepdown meets, read on an
//! independent stock model (the pre-review's oracle). The remaining stock
//! is a radial height field H(theta, z) about world Z, cut level by level
//! by the real ball swept along every move (centres every 0.04 mm).
//!
//! Where the finishing spiral stays on its band (a round bar, an oval)
//! a level meets at most one stepdown, at the ball's core and at its
//! side. Where it dives radially down a wall (a ring groove), a radius
//! hold cannot bound the ball's side: a deeper ball sweeps a wider angle.
//! Each such level says so in a note, and what it meets is pinned at the
//! measured worst case.
//!
//! Gate map (#8033): covers camcraft_motion::multiaxis (rotary_flow_wind,
//! rotary_ladder_wind) on this crate's own fixtures.
//!
//! Provenance: our own oracle and fixtures; nothing from vendor binaries.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{rotary_flow_levels, Ladder, RotaryLinkStyle};

use crate::fixture::*;
use crate::stepdown::{blank, oval_pair, oval_tube, quiet, shifted, BALL_R, BLANK_R, LEAVE};
use crate::stepdown_groove::{grooved, revolve, BLANK_R as GROOVE_BLANK_R, R as GROOVE_R};

const NT: usize = 1440;
const DZ: f64 = 0.05;
const Z0: f64 = -9.0;
const NZ: usize = 361;
const DIVE: &str = "dives radially down a wall";

/// The remaining stock: a radial height per (theta, z) cell, and the
/// cells the ball's core (lateral offset under 0.8 r) passed over.
#[derive(Clone)]
struct Field {
    h: Vec<f64>,
    core: Vec<bool>,
    cs: Vec<(f64, f64)>,
}

impl Field {
    /// A 96-gon prism blank of corner radius `br` from `z0` to `z1`.
    fn blank(br: f64, z0: f64, z1: f64) -> Self {
        let step = TAU / 96.0;
        let cs = (0..NT).map(|i| (TAU * i as f64 / NT as f64).sin_cos()).map(|(s, c)| (c, s)).collect();
        let mut h = vec![0.0; NT * NZ];
        for i in 0..NT {
            let phi = (TAU * i as f64 / NT as f64) % step - 0.5 * step;
            for j in 0..NZ {
                let z = Z0 + DZ * j as f64;
                if (z0..=z1).contains(&z) {
                    h[i * NZ + j] = br * (0.5 * step).cos() / phi.cos();
                }
            }
        }
        Field { core: vec![false; h.len()], h, cs }
    }

    /// Cuts the ball at centre `c` out of the field.
    fn ball(&mut self, c: Point3, r: f64) {
        let rho = c.x.hypot(c.y);
        let span = if rho > r { (r / rho).asin() + 0.01 } else { std::f64::consts::PI };
        let n_span = (span / TAU * NT as f64).ceil() as i64 + 1;
        let i0 = (c.y.atan2(c.x) / TAU * NT as f64).round() as i64;
        let j0 = (((c.z - r) - Z0) / DZ).floor().max(0.0) as usize;
        let j1 = ((((c.z + r) - Z0) / DZ).ceil().max(0.0) as usize).min(NZ - 1);
        for di in -n_span..=n_span {
            let i = (i0 + di).rem_euclid(NT as i64) as usize;
            let (co, si) = self.cs[i];
            let a = c.x * co + c.y * si;
            if a <= 0.0 {
                continue;
            }
            let lat2 = (rho * rho - a * a).max(0.0);
            for j in j0..=j1 {
                let z = Z0 + DZ * j as f64;
                let b2 = lat2 + (z - c.z) * (z - c.z);
                if b2 >= r * r {
                    continue;
                }
                if b2 < 0.64 * r * r {
                    self.core[i * NZ + j] = true;
                }
                let t1 = a - (r * r - b2).sqrt();
                let hh = &mut self.h[i * NZ + j];
                *hh = hh.min(t1.max(0.0));
            }
        }
    }

    fn sweep(&mut self, a: Point3, b: Point3, r: f64) {
        let d = b - a;
        let n = (d.dot(d).sqrt() / 0.04).ceil().max(1.0) as usize;
        for k in 0..=n {
            let f = k as f64 / n as f64;
            self.ball(p3(a.x + d.x * f, a.y + d.y * f, a.z + d.z * f), r);
        }
    }

    /// Cuts the level's feed moves; the most it removed at the core and
    /// anywhere (the side).
    fn level(&mut self, p: &Toolpath, r: f64) -> (f64, f64) {
        let before = self.h.clone();
        self.core.iter_mut().for_each(|x| *x = false);
        let mut prev = None;
        for m in &p.moves {
            let c = center_of(m, r);
            if let (Some(a), Some(b)) = (prev, c)
                && m.kind != MoveKind::Rapid
            {
                self.sweep(a, b, r);
            }
            prev = c.or(prev);
        }
        let mut out = (0.0f64, 0.0f64);
        for (ix, (x, y)) in before.iter().zip(&self.h).enumerate() {
            out.1 = out.1.max(x - y);
            if self.core[ix] {
                out.0 = out.0.max(x - y);
            }
        }
        out
    }
}

struct Part {
    chains: Vec<Vec<Point3>>,
    part: Vec<Triangle>,
    blank: Vec<Triangle>,
    field: Field,
    r: f64,
    stepover: f64,
    leave: f64,
}

/// Each level of the ladder: (core, side, whether it notes a dive).
fn levels(p: &Part, style: RotaryLinkStyle, step: f64) -> Vec<(f64, f64, bool)> {
    let t = ball(2.0 * p.r);
    let mut q = shifted(&t, 0.0);
    q.stepover = Some(p.stepover);
    q.link_style = style;
    let l = Ladder { stepdown: step, max_passes: None };
    let lv = rotary_flow_levels(&p.chains, &p.part, Some(&p.blank), &stated_axis(), &q, &quiet(), p.leave, &l)
        .unwrap_or_else(|e| panic!("{style:?}: {e}"));
    let mut f = p.field.clone();
    lv.cut.iter().map(|(_, path)| {
        let (core, side) = f.level(path, p.r);
        (core, side, path.notes.iter().any(|n| n.contains(DIVE)))
    }).collect()
}

fn bound(p: &Part, step: f64) -> f64 {
    step + p.r - (p.r * p.r - 0.25 * p.stepover * p.stepover).sqrt() + 0.03
}

fn bar(chains: Vec<Vec<Point3>>, part: Vec<Triangle>) -> Part {
    Part { chains, part, blank: blank(), field: Field::blank(BLANK_R, -7.0, 7.0), r: BALL_R, stepover: 1.0, leave: LEAVE }
}

fn groove() -> Part {
    walled(vec![ring(96, 10.0, -4.0), ring(96, 10.0, 4.0)], grooved())
}

/// A step shoulder: R 7 for v < 0, R 10 beyond (the second pre-review's
/// shape), its profile split into pieces under 0.75 mm.
fn shoulder() -> Part {
    let corners: [(f64, f64); 4] = [(7.0, -6.0), (7.0, 0.0), (10.0, 0.0), (10.0, 6.0)];
    let mut prof = vec![corners[0]];
    for w in corners.windows(2) {
        let n = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1).div_euclid(0.75) as usize + 1;
        prof.extend((1..=n).map(|k| {
            let f = k as f64 / n as f64;
            (w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f)
        }));
    }
    walled(vec![ring(96, 7.0, -4.0), ring(96, 10.0, 4.0)], revolve(&prof, 96))
}

fn walled(chains: Vec<Vec<Point3>>, part: Vec<Triangle>) -> Part {
    Part {
        chains,
        part,
        blank: prism(96, GROOVE_BLANK_R, -8.0, 8.0),
        field: Field::blank(GROOVE_BLANK_R, -8.0, 8.0),
        r: GROOVE_R,
        stepover: 0.25,
        leave: 0.0,
    }
}

const SPIRALS: [RotaryLinkStyle; 2] = [RotaryLinkStyle::Spiral, RotaryLinkStyle::SpiralLap];

#[test]
fn on_its_band_a_level_meets_one_stepdown_core_and_side() {
    let round = bar(vec![ring(96, 7.0, -3.0), ring(96, 7.0, 3.0)], prism(96, 7.0, -6.0, 6.0));
    for (name, p) in [("round", round), ("oval", bar(oval_pair(), oval_tube()))] {
        for style in SPIRALS {
            let lv = levels(&p, style, 1.0);
            assert!(lv.len() >= 3, "{name} {style:?}: {} levels", lv.len());
            for (k, (core, side, dive)) in lv.into_iter().enumerate() {
                let tag = format!("{name} {style:?} level {k}");
                assert!(!dive, "{tag}: notes a dive on a bar with no wall");
                assert!(core <= bound(&p, 1.0) && side <= bound(&p, 1.0), "{tag}: meets {core:.4} core, {side:.4} side");
            }
        }
    }
}

/// The measured worst case at a 1 mm stepdown (pre-reviews of #8055 and
/// this file): on the 3 mm groove core 1.058 (Spiral) / 1.130 (Spiral
/// lap) and side 2.56 / 2.68; on the step shoulder 1.049 / 1.119 and
/// 1.555 / 1.672; all on levels that note the dive. Every other level
/// meets one stepdown, and the deepest level always notes its dive.
#[test]
fn where_the_spiral_dives_down_a_wall_the_level_says_so_and_meets_no_more_than_measured() {
    for (name, p) in [("groove", groove()), ("shoulder", shoulder())] {
    for style in SPIRALS {
        let lv = levels(&p, style, 1.0);
        assert!(lv.iter().rev().nth(1).is_some_and(|l| l.2), "{name} {style:?}: the deepest floored level does not note its dive");
        for (k, (core, side, dive)) in lv.into_iter().enumerate() {
            let tag = format!("{name} {style:?} level {k}: core {core:.4}, side {side:.4}");
            if dive {
                assert!(core <= 1.15 && side <= 2.75, "{tag}: over the measured worst case");
            } else {
                assert!(core <= bound(&p, 1.0) && side <= bound(&p, 1.0), "{tag}: no dive noted, over one stepdown");
            }
        }
    }
    }
}

