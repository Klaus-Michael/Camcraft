//! The flat-face pose law of Rotary Flow (#7344, slice 1 of the long
//! straight chord of #7169): on a planar face of the part that stands
//! parallel to the rotary axis, the cut pose is the face's own normal,
//! not the station radial. For a ball nose the ball-centre path does
//! not depend on the pose, so the stations stay as planned; only the
//! tool axis changes.
//!
//! The law is a function of the station's azimuth `th` alone. Each
//! flat F has its normal's azimuth `phi` and the azimuth span
//! `[phi + lo, phi + hi]` of the ball-centre line over it (the face's
//! vertices pushed out `r + tol` along its normal). The pose's azimuth
//! `psi(th)` is:
//!
//! - `phi` on the span: the pose is constant, A holds, a chord over
//!   the flat turns no pose, and its swept ball keeps its height over
//!   the flat (no blend lift);
//! - linear in `th` over a blend of width `dl` before the span, from
//!   the radial at its far end to `phi` at the span's edge (`dh` after
//!   it): continuous. A blend is `max(-lo, cap)` wide (`max(hi, cap)`
//!   after), so its slope is at most 2, unless half the round ground to
//!   the next flat is narrower; then it takes that half, steeper;
//! - the station radial everywhere else, bit for bit
//!   ([`super::rotary_flow_frame::tool_axis`] falls back to it).
//!
//! Along the axis the law holds only over the flat's own length
//! `[z0, z1]` (its facets' axial extent): within `za = min(r, half the
//! length)` of either end the pose's azimuth turns linearly back to the
//! radial, and past the ends it is the radial. No pose off the radial
//! stands past the flat's axial ends, over round stock where the radial
//! was clear by construction (the azimuth blends beside the flat do
//! pose round ground, by design). Where a face's section narrows along
//! the axis (a taper, a step, an angled end), the flat is the longest
//! run within a cap of its whole width, held on the run's narrowest span.
//!
//! The walk's turn test and the emitter read the same law, so every
//! blend chord is split until its pose turn fits the budget, and the
//! swept-ball guard proves every move as before. A pose that depends
//! on the azimuth only is constant along a radial line: the radial
//! plunges, retracts and exits over a flat hold it too.
//!
//! A flat is a face whose own (outward) normal faces away from the
//! axis and whose plane bounds the part over the flat's length: no
//! facet there stands outside it. A slot's or a keyway's walls face
//! the axis, and a keyway's floor has walls standing over its plane:
//! none of them is a flat (the #7380 review).
//!
//! A flat qualifies when its span turns the radial more than the chord
//! budget allows (`cap`: the turn whose blend drift is `tol / 2`), so a
//! tessellated round face never freezes, and when each blend beside it
//! gets at least `cap` of round ground: the corners of a square or hex
//! bar (a later slice) freeze nothing. A lateral shift or a lean (lead
//! or lag) keeps the radial law.
//!
//! Provenance: holding the tool normal to a planar face on a 4-axis
//! rotary is general machining practice; the azimuth blend is our own.
//! No vendor material consulted.

use crate::geometry::{Point3, Triangle};

use super::axis::Axis;
use super::rotary_flow_frame::cyl_of;
use super::rotary_flow_unwrap::Basis;
use super::tilt::AxisControl;

const PI: f64 = std::f64::consts::PI;
const TAU: f64 = std::f64::consts::TAU;
/// Widest normal-azimuth gap two facets of one near-flat face may
/// stand apart; past it they are two faces.
const NEAR: f64 = 0.01;

/// One frozen flat: its normal's azimuth, its centre-line span and its
/// two blend widths (radians, relative to `phi`), its axial extent and
/// axial blend length (mm, along the axis from its origin), and the pose.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Flat {
    phi: f64,
    lo: f64,
    hi: f64,
    dl: f64,
    dh: f64,
    z0: f64,
    z1: f64,
    za: f64,
    pose: [f64; 3],
}

impl Flat {
    /// How far the pose at axial station `t` returns to the radial:
    /// 0 (the law) over the flat's middle, 1 (the radial) at and past
    /// its ends, linear over `za` within them.
    fn axial(&self, t: f64) -> f64 {
        let d = (t - self.z0).min(self.z1 - t);
        if d >= self.za {
            0.0
        } else if d <= 0.0 {
            1.0
        } else {
            1.0 - d / self.za
        }
    }
}

/// The flats of one part about one axis.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct FlatLaw {
    flats: Vec<Flat>,
}

/// A facet whose plane stands parallel to the axis, read in section:
/// the outward unit normal (away from the axis), its azimuth and the
/// plane's distance from the axis line.
struct Cand {
    n: Point3,
    phi: f64,
    h: f64,
    f: usize,
}

/// `x` wrapped into `[-PI, PI)`.
fn wrap(x: f64) -> f64 {
    (x + PI).rem_euclid(2.0 * PI) - PI
}

impl FlatLaw {
    /// The flats of `facets` about `ax` for a ball of radius `r` at
    /// chord tolerance `tol`, or `None` when no face qualifies, or the
    /// frame is shifted, or the control leans the tool.
    pub(super) fn of(facets: &[Triangle], ax: &Axis, b: &Basis, r: f64, tol: f64, c: &AxisControl) -> Option<Self> {
        if b.shift != 0.0 || c.lead_deg != 0.0 || c.lag_deg != 0.0 || !(r > 0.0 && tol > 0.0) {
            return None;
        }
        // The radial turn a chord may take: its blend drift
        // `r (1 - cos(cap / 2))` is half the budget.
        let cap = 2.0 * crate::det_trig::acos((1.0 - 0.5 * tol / r).max(-1.0));
        let mut cands = candidates(facets, ax, b);
        cands.sort_by(|p, q| p.phi.total_cmp(&q.phi).then(p.h.total_cmp(&q.h)));
        let mut flats: Vec<Flat> = Vec::new();
        for g in group(&cands, facets, ax, 0.25 * tol) {
            let seed = &cands[g[0]];
            // A point's azimuth about the axis, pushed out to the
            // ball-centre line over the face, relative to `phi`.
            let rel = |p: Point3| {
                let w = p - ax.origin;
                crate::det_trig::atan2(ax.dir.cross(seed.n).dot(w), seed.n.dot(w) + r + tol)
            };
            let tris: Vec<&Triangle> = g.iter().map(|&k| &facets[cands[k].f]).collect();
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut z0, mut z1) = (f64::INFINITY, f64::NEG_INFINITY);
            for v in tris.iter().flat_map(|t| [t.a, t.b, t.c]) {
                z0 = z0.min(ax.dir.dot(v - ax.origin));
                z1 = z1.max(ax.dir.dot(v - ax.origin));
                lo = lo.min(rel(v));
                hi = hi.max(rel(v));
            }
            if !(hi - lo > cap && lo.is_finite() && hi.is_finite() && z1 - z0 > tol) || lifts(facets, ax, seed, z0, z1, tol) {
                continue;
            }
            // Hold over the longest run whole within a cap, on its
            // narrowest section: never past the face's edge.
            let Some((z0, z1, lo, hi)) = steady(&tris, ax, &rel, &|p| ax.dir.cross(seed.n).dot(p - ax.origin), (lo, hi), cap).filter(|s| s.1 - s.0 > tol && s.3 - s.2 > cap) else {
                continue;
            };
            let pose = radial(b, seed.phi)?;
            let za = r.min(0.5 * (z1 - z0));
            flats.push(Flat { phi: seed.phi, lo, hi, dl: 0.0, dh: 0.0, z0, z1, za, pose });
        }
        // The room on each side of a flat: the ground to the nearest
        // other flat's span. A blend takes at most half of it, so two
        // blends never meet. A flat with less than a cap of blend on a
        // side - a corner of a square or hex bar, a coarse facet next to
        // it, or a span another flat overlaps - drops; the rooms are read
        // against every flat found, so dropping one frees none.
        let span = |f: &Flat| (f.phi + f.lo, f.phi + f.hi);
        let mut keep = Vec::with_capacity(flats.len());
        for (i, f) in flats.iter().enumerate() {
            let (a0, a1) = span(f);
            let (mut left, mut right) = (TAU - (a1 - a0), TAU - (a1 - a0));
            for (_, g) in flats.iter().enumerate().filter(|(j, _)| *j != i) {
                let (b0, b1) = span(g);
                if wrap(0.5 * (b0 + b1) - 0.5 * (a0 + a1)).abs() < 0.5 * ((a1 - a0) + (b1 - b0)) {
                    (left, right) = (0.0, 0.0);
                }
                left = left.min((a0 - b1).rem_euclid(TAU));
                right = right.min((b0 - a1).rem_euclid(TAU));
            }
            let (dl, dh) = ((-f.lo).max(cap).min(0.5 * left), f.hi.max(cap).min(0.5 * right));
            if dl >= cap && dh >= cap {
                keep.push(Flat { dl, dh, ..f.clone() });
            }
        }
        let flats = keep;
        (!flats.is_empty()).then_some(FlatLaw { flats })
    }

    /// The pose at ball centre `w` under the law, or `None` where `w`
    /// stands outside every flat's zone (the caller takes the station
    /// radial) or on the axis line.
    pub(super) fn pose(&self, ax: &Axis, b: &Basis, w: Point3) -> Option<[f64; 3]> {
        let (_, th, rho) = cyl_of(ax, b, w);
        rho?;
        let t = ax.dir.dot(w - ax.origin);
        for f in &self.flats {
            let (rel, s) = (wrap(th - f.phi), f.axial(t));
            let psi = if s >= 1.0 {
                continue;
            } else if rel >= f.lo && rel <= f.hi {
                if s == 0.0 {
                    return Some(f.pose);
                }
                0.0
            } else if rel < f.lo && rel >= f.lo - f.dl {
                rel - f.lo * (rel - f.lo + f.dl) / f.dl
            } else if rel > f.hi && rel <= f.hi + f.dh {
                rel - f.hi * (f.hi + f.dh - rel) / f.dh
            } else {
                continue;
            };
            return radial(b, f.phi + psi + s * (rel - psi));
        }
        None
    }

    /// Whether `p0` and `p1` both stand on one flat's frozen span, away
    /// from its axial ends: a chord between them holds the flat's pose.
    pub(super) fn frozen(&self, ax: &Axis, b: &Basis, p0: Point3, p1: Point3) -> bool {
        let span = |w: Point3| {
            let (_, th, rho) = cyl_of(ax, b, w);
            let t = ax.dir.dot(w - ax.origin);
            rho.and_then(|_| {
                self.flats.iter().position(|f| {
                    let rel = wrap(th - f.phi);
                    rel >= f.lo && rel <= f.hi && f.axial(t) == 0.0
                })
            })
        };
        span(p0).is_some_and(|i| span(p1) == Some(i))
    }
}

/// The frame Rotary Flow plans in: the lateral shift of `p`, and the
/// flat-face law of a ball of radius `r` when `flats` (a floored level
/// plans on the radial, `rotary_ladder`). The flat-tool seat (#7523)
/// reads the poses of this same law.
pub(super) fn planned_basis(facets: &[Triangle], ax: &Axis, p: &super::RotaryFlowParams<'_>, r: f64, c: &AxisControl, flats: bool) -> Result<Basis, crate::machining2d::GenError> {
    let mut basis = Basis { shift: p.lateral_shift, ..super::rotary_flow_unwrap::basis(ax)? };
    basis.flats = FlatLaw::of(facets, ax, &basis, r, crate::machining2d::ARC_FIT_TOL.min(p.tolerance), c).filter(|_| flats);
    Ok(basis)
}

/// The unit direction at azimuth `a` in the basis plane.
fn radial(b: &Basis, a: f64) -> Option<[f64; 3]> {
    let (s, c) = crate::det_trig::sin_cos(a);
    crate::cl::normalize_axis([
        b.e1.x * c + b.e2.x * s,
        b.e1.y * c + b.e2.y * s,
        b.e1.z * c + b.e2.z * s,
    ])
}

/// The facets whose planes stand parallel to the axis and face away
/// from it, each read in section (degenerate, tilted and inward-facing
/// facets dropped).
fn candidates(facets: &[Triangle], ax: &Axis, b: &Basis) -> Vec<Cand> {
    let mut out = Vec::new();
    for (f, t) in facets.iter().enumerate() {
        let n = (t.b - t.a).cross(t.c - t.a);
        let l = n.dot(n).sqrt();
        if !(l.is_finite() && l > 1e-12) {
            continue;
        }
        let a = n.dot(ax.dir) / l;
        if a.abs() > 1e-9 {
            continue;
        }
        // The normal in section: its axial part dropped, unit again. A
        // facet the ball rides faces away from the axis by its own
        // winding (#7380 review): a wall that faces the axis - a slot's
        // or a keyway's side - is never a flat, and is not turned round.
        let n = n - Point3::new(ax.dir.x * a * l, ax.dir.y * a * l, ax.dir.z * a * l);
        let l = n.dot(n).sqrt();
        let h = n.dot(t.a - ax.origin) / l;
        let n = Point3::new(n.x / l, n.y / l, n.z / l);
        if h > 1e-6 {
            let phi = crate::det_trig::atan2(n.dot(b.e2), n.dot(b.e1));
            out.push(Cand { n, phi, h, f });
        }
    }
    out
}

/// The candidates grouped into near-flat faces: a facet joins the
/// first open group whose seed plane holds all three of its vertices
/// within `dev` (and whose normal stands within [`NEAR`] of its own),
/// else it opens a group. Indices into `cands`.
fn group(cands: &[Cand], facets: &[Triangle], ax: &Axis, dev: f64) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (k, c) in cands.iter().enumerate() {
        let t = &facets[c.f];
        let fits = |g: &Vec<usize>| {
            let s = &cands[g[0]];
            wrap(c.phi - s.phi).abs() <= NEAR
                && [t.a, t.b, t.c].iter().all(|&v| (s.n.dot(v - ax.origin) - s.h).abs() <= dev)
        };
        // The seeds are sorted by azimuth: past NEAR behind, no seed fits.
        let at = groups
            .iter()
            .rev()
            .take_while(|g| c.phi - cands[g[0]].phi <= NEAR)
            .position(fits);
        match at {
            Some(i) => {
                let n = groups.len();
                groups[n - 1 - i].push(k);
            }
            None => groups.push(vec![k]),
        }
    }
    // A face whose normal points along -e1 reads azimuth +-PI: its
    // facets sort to both ends. The high end's groups join a low-end
    // group whose plane holds them.
    let mut i = groups.len();
    while i > 1 {
        i -= 1;
        let hi = &groups[i];
        if cands[hi[0]].phi < PI - NEAR {
            break;
        }
        let holds = |g: &Vec<usize>| {
            let s = &cands[g[0]];
            wrap(cands[hi[0]].phi - s.phi).abs() <= NEAR
                && hi.iter().all(|&k| {
                    let t = &facets[cands[k].f];
                    [t.a, t.b, t.c].iter().all(|&v| (s.n.dot(v - ax.origin) - s.h).abs() <= dev)
                })
        };
        if let Some(j) = (0..i).take_while(|&j| cands[groups[j][0]].phi <= -PI + NEAR).find(|&j| holds(&groups[j])) {
            let moved = groups.remove(i);
            groups[j].extend(moved);
        }
    }
    groups
}

#[path = "rotary_flow_flat_face.rs"]
mod face;
use face::{lifts, steady};

#[cfg(test)]
#[path = "rotary_flow_flat_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rotary_flow_flat_shape_tests.rs"]
mod shape_tests;
