//! One flow pass of the Rotary Flow kernel (#2824): the
//! iso-parametric curve between an ALIGNED pair of unwrapped guide
//! chains. At each normalized arc-length place the pass blends the
//! pair's cylindrical coordinates (theta, v, rho) - the blend the
//! unwrap exists for: a straight blend of two helices in the
//! development is a helix on the flank, while a straight blend of
//! their 3D points is a chord that cuts the flank - pushes the
//! station's ball center out along its radial until every facet
//! keeps one ball radius of clear (the `closest_pt_tri` oracle, so
//! steep helical flanks never gouge), and chords the pushed-out
//! curve within the tolerance.
//!
//! The push-out MARCHES before it bisects: the clearance along a
//! radial is monotone on a star-shaped band, but a neighbouring
//! flute can overhang, so the first clear radius the march finds
//! wins and the bisection only refines inside its step. No radius
//! below the radial drop's own touch is a station (#6600): the
//! distance is unsigned and reads a centre buried in the solid as
//! clear. A station the ball cannot clear within five radii of room
//! is refused by name, at the station's own spot - never posted.
//!
//! Provenance: iso-parametric flow-line machining on developed
//! cylindrical surfaces and gouge-free radial ball offsets are
//! published 4-axis CAM practice; the closest-point oracle is the
//! codebase's own finishing law. No vendor material consulted.

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::rotary_flow_frame::{chord_dev, chord_turn_fits};
use super::rotary_flow_guard::seg_clearance;
use super::rotary_flow_probe::{mesh_dist, near};
use super::rotary_flow_unwrap::{Basis, Unwrapped, lerp_at};

/// The oracle's float allowance - the finishing kinds' own TOUCH_EPS.
pub(super) const TOUCH: f64 = 1e-7;
/// The farthest a station may be pushed out along its radial past its
/// seed (or the drop's touch, if higher), in ball radii, before refusal.
pub(super) const PUSH_CAP: f64 = 5.0;
/// Bisection depth of the chord walk: 2^12 spans inside one knot
/// span is beyond any honest tessellation; past it the span is
/// accepted and said in the notes, never silently.
const CHORD_DEPTH: u32 = 12;
/// Most chord stations one pass may state.
pub(super) const CHORD_CAP: usize = 16384;

/// One pass's answer: the chorded ball centers, and whether the walk
/// had to accept a span at the depth cap.
pub(super) struct PassOut {
    pub centers: Vec<Point3>,
    pub depth_capped: bool,
}

// The station law lives in the frame module (#6037, the lateral
// shift); the pass and the ramp read it from here as before.
pub(super) use super::rotary_flow_frame::station;
// The reach screen lives in the probe module with the mesh probes
// (#6461, #6600); callers keep reading `boxes_of` from here.
pub(super) use super::rotary_flow_probe::boxes_of;

/// Why a station has no ball center.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PushFail {
    /// No radius within [`PUSH_CAP`] radii of the blended one clears.
    Blocked,
    /// The radius cannot advance: the coordinates are so large that a
    /// march step is lost in the float spacing.
    Precision,
    /// The lateral shift (#6037) reaches past the band: `|d| >= rho +
    /// r` at this station, so no ball on the shifted line touches it.
    OutOfReach,
}

impl PushFail {
    /// The out-of-reach refusal's own words (#6037), shared by the
    /// pass and the seam ramp: `at` names the station.
    pub(super) fn reach_words(at: &str, shift: f64, rho: f64, r: f64) -> String {
        format!(
            "Rotary Flow: the {shift:.3} mm lateral shift puts the ball beside the band at {at} - \
             the band's {rho:.3} mm radius plus the {r:.3} mm ball does not reach it; lower the \
             lateral shift"
        )
    }
}

/// The ball center at station `(th, v, rho)` pushed out along its
/// radial until every facet keeps `r + margin` around it (the margin
/// is the chord allowance that the swept segments between stations
/// may spend). `contact` is the radial drop's own touch at this
/// station's own `(v, th)` (`RadialDrop::centre_radius`, #2772), when
/// one exists. The seed is the carried radius `rho` - the chains'
/// blend, as always - EXCEPT where the true contact stands below it by
/// more than the boundary: a lobe valley the blend bridges over, where
/// the carried ball would float and leave rest material, the seed
/// descends to the true touch and the push-out rises from it. Every
/// other station seeds from the carried radius exactly as before, so a
/// revolution's band keeps its program bit for bit (the revolve goldens
/// pin it). An error when no radius within [`PUSH_CAP`] radii of the
/// seed clears, or when the radius cannot advance - the caller refuses
/// by name at the station's own spot.
#[allow(clippy::too_many_arguments)] // one push-out's flat read
pub(super) fn ball_center(
    ax: &Axis,
    b: &Basis,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    th: f64,
    v: f64,
    rho: f64,
    r: f64,
    margin: f64,
    contact: Option<f64>,
) -> Result<Point3, PushFail> {
    let need = r + margin;
    // The lateral shift (#6037): a ball whose shifted line passes
    // the band's own radius plus its radius touches nothing there -
    // refused, never a made-up centre in the air beside the band.
    // A NaN on either side is not `Less`, so it is refused too.
    if b.shift != 0.0 && b.shift.abs().partial_cmp(&(rho + r)) != Some(std::cmp::Ordering::Less) {
        return Err(PushFail::OutOfReach);
    }
    // The seed: the chains' carried radius, descended to the radial
    // drop's own touch when that touch stands below it by more than
    // the push-out's boundary (`contact + margin < rho` - the ball at
    // the carried radius would rest a whole gap above the true
    // surface). A touch that is not a positive finite radius is no
    // touch; `None` (the ray meets nothing within the ball radius -
    // air, or past the part's end) keeps the carried seed too.
    let seed = match contact {
        Some(c) if c.is_finite() && c > 0.0 && c + margin < rho => c,
        _ => rho,
    };
    // The floor (#6600): the drop's touch is the OUTERMOST touch on
    // this radial, so a centre below it that the unsigned distance
    // clears is buried in the solid - a lobe a twisted part turns
    // across the blend's azimuth - or under an overhang the radial
    // shank cuts through. Neither is a station. Above the touch the
    // law is unchanged: on a band the blend never buries, every radius
    // the oracle clears already stands there, bit for bit.
    let floor = match contact {
        Some(c) if c.is_finite() && c > 0.0 => c,
        _ => f64::NEG_INFINITY,
    };
    // The march: quarter-radius steps to the cap. Each step must move
    // the radius, or the march stops by name - a step lost in the
    // float spacing would repeat forever. A floor above the seed
    // lengthens the corridor so a buried seed can march out past it.
    const STEPS: usize = (PUSH_CAP * 4.0) as usize;
    let step = 0.25 * r;
    let cap = seed.max(floor) + PUSH_CAP * r;
    if !(cap.is_finite() && cap > seed && seed + step > seed) {
        return Err(PushFail::Precision);
    }
    // The screen is the ball's whole push corridor: any facet that
    // can come within `need` of a center on it has a box within
    // `need` of the corridor's bounds.
    let idx = near(
        boxes,
        station(ax, b, th, v, seed),
        station(ax, b, th, v, cap),
        need + 1e-6,
    );
    let clear = |rr: f64| -> bool {
        let q = station(ax, b, th, v, rr);
        rr >= floor && mesh_dist(q, facets, &idx) >= need - TOUCH
    };
    if clear(seed) {
        return Ok(station(ax, b, th, v, seed));
    }
    // The FIRST clear radius wins, then the bisection refines inside
    // its step.
    let mut lo = seed;
    let mut hi = None;
    let steps = (((cap - seed) / step).ceil() as usize).max(STEPS);
    for _ in 0..steps {
        let x = (lo + step).min(cap);
        if x.is_nan() || x <= lo {
            return Err(PushFail::Precision);
        }
        if clear(x) {
            hi = Some(x);
            break;
        }
        lo = x;
        if lo >= cap {
            break;
        }
    }
    let Some(mut hi) = hi else {
        return Err(PushFail::Blocked);
    };
    for _ in 0..24 {
        let mid = 0.5 * (lo + hi);
        if clear(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Ok(station(ax, b, th, v, hi))
}

/// The blended cylindrical coordinates at cross fraction `t` and
/// normalized place `x` between the aligned pair.
pub(super) fn blend_track(a: &Unwrapped, b: &Unwrapped, t: f64, x: f64) -> (f64, f64, f64) {
    let one = |ya: &[f64], ua: &[f64], yb: &[f64], ub: &[f64]| -> f64 {
        let va = lerp_at(ua, ya, x);
        let vb = lerp_at(ub, yb, x);
        va + (vb - va) * t
    };
    (
        one(&a.th, &a.u, &b.th, &b.u),
        one(&a.v, &a.u, &b.v, &b.u),
        one(&a.rho, &a.u, &b.rho, &b.u),
    )
}
/// The pass at cross fraction `t` between the ALIGNED pair `(a, b)`:
/// iso-parametric stations blended in the development, each pushed
/// out until the oracle clears, chorded so consecutive centers stay
/// within `tol` of the curve between them. The union of the two
/// chains' arc-length knots seeds the walk, so every blend kink is a
/// chord endpoint. `drop` is the radial drop over the same mesh, axis
/// and ball (#2772): each station's push-out seeds from the drop's own
/// touch at the station's `(v, th)` when the blend's carried radius
/// floats above it (the lobe-valley fix). Refuses, by name and at the
/// station's own spot, a station the push-out cannot clear, and a
/// curve that outruns the chord cap.
#[allow(clippy::too_many_arguments)] // one pass's flat read
pub(super) fn flow_pass(
    ax: &Axis,
    basis: &Basis,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    a: &Unwrapped,
    b: &Unwrapped,
    t: f64,
    r: f64,
    tol: f64,
    drop: &super::radial_drop::RadialDrop,
) -> Result<PassOut, GenError> {
    let at = |x: f64| -> Result<Point3, GenError> {
        let (th, v, rho) = blend_track(a, b, t, x);
        let contact = drop.centre_radius(v, th);
        ball_center(ax, basis, facets, boxes, th, v, rho, r, tol, contact).map_err(|why| {
            let msg = match why {
                PushFail::Blocked => format!(
                    "Rotary Flow: the ball cannot clear the part within {PUSH_CAP} radii of the \
                     flow station at cross {t:.2} - the band is narrower than the tool there; pick \
                     flow lines on exposed ground, or use a smaller ball"
                ),
                PushFail::Precision => format!(
                    "Rotary Flow: the flow station at cross {t:.2} stands so far from the axis \
                     that a {:.3} mm push-out step is lost in the float spacing - move the work \
                     and the axis near the origin",
                    0.25 * r
                ),
                PushFail::OutOfReach => {
                    PushFail::reach_words(&format!("the flow station at cross {t:.2}"), basis.shift, rho, r)
                }
            };
            GenError::invalid_at(msg, station(ax, basis, th, v, rho))
        })
    };
    // The knot union: every place either chain states a vertex.
    let mut knots: Vec<f64> = a.u.iter().chain(b.u.iter()).copied().collect();
    knots.sort_by(|x, y| x.total_cmp(y));
    knots.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
    let mut first = Vec::with_capacity(knots.len());
    for &x in &knots {
        first.push(at(x)?);
    }
    let Some(&p0) = first.first() else {
        return Err(GenError::Empty(
            "Rotary Flow: a guide pair left no arc-length knot to walk".into(),
        ));
    };
    let walk = Walk {
        at: &at,
        facets,
        boxes,
        r,
        tol,
        what: "Rotary Flow: a flow pass",
        kind: "Rotary Flow",
    };
    let walk = walk.framed(ax, basis);
    let mut out = PassOut {
        centers: vec![p0],
        depth_capped: false,
    };
    for span in 0..knots.len() - 1 {
        walk.flatten(
            knots[span],
            first[span],
            knots[span + 1],
            first[span + 1],
            0,
            &mut out,
        )?;
    }
    walk.merge_frozen(&mut out);
    Ok(out)
}

/// One pass's chord walk: the station oracle and the swept-ball law.
pub(super) struct Walk<'a> {
    pub(super) at: &'a dyn Fn(f64) -> Result<Point3, GenError>,
    pub(super) facets: &'a [Triangle],
    pub(super) boxes: &'a [[f64; 6]],
    pub(super) r: f64,
    pub(super) tol: f64,
    /// The walker's own name for the chord-cap refusal: a flow pass,
    /// the spiral, or one of its seam crossings.
    pub(super) what: &'a str,
    /// The kind's name the depth-cap refusal opens with (#6461).
    pub(super) kind: &'a str,
}

impl Walk<'_> {
    /// The swept-ball clearance of the chord `p0 -> p1`.
    pub(super) fn sweep(&self, p0: Point3, p1: Point3) -> f64 {
        seg_clearance(p0, p1, self.facets, self.boxes, self.r + self.tol + 1e-6)
    }

    /// Walk one span: accept its endpoint when the midpoint station
    /// sits within `tol` of the chord ([`chord_dev`]) AND the chord's swept ball keeps
    /// `r + tol / 2` off the part AND, under a `frame` whose station
    /// radial is the cut pose, the pose turn fits (#7169), else bisect.
    /// At the depth cap a span whose sweep still clears the bare ball
    /// is accepted and flagged (said in the notes); a span that does
    /// not is refused at its own spot - never posted.
    pub(super) fn flatten_framed(
        &self,
        frame: Option<(&Axis, &Basis)>,
        (x0, p0): (f64, Point3),
        (x1, p1): (f64, Point3),
        depth: u32,
        out: &mut PassOut,
    ) -> Result<(), GenError> {
        if out.centers.len() >= CHORD_CAP {
            return Err(GenError::Invalid(format!(
                "{} needs more than {CHORD_CAP} chord stations - the picks or the tolerance are \
                 wrong for this band",
                self.what
            )));
        }
        if depth >= CHORD_DEPTH {
            let got = self.sweep(p0, p1);
            if got.is_nan() || got < self.r - TOUCH {
                let jump = (p1 - p0).dot(p1 - p0).sqrt();
                return Err(GenError::invalid_at(cap_words(self.kind, got, self.r, jump), p1));
            }
            out.depth_capped = true;
            out.centers.push(p1);
            return Ok(());
        }
        let xm = 0.5 * (x0 + x1);
        let pm = (self.at)(xm)?;
        let turns = chord_turn_fits(frame, p0, p1, self.r, self.tol);
        if turns && chord_dev(frame, p0, p1, pm) <= self.tol && self.sweep(p0, p1) >= self.r + 0.5 * self.tol {
            out.centers.push(p1);
            return Ok(());
        }
        self.flatten_framed(frame, (x0, p0), (xm, pm), depth + 1, out)?;
        self.flatten_framed(frame, (xm, pm), (x1, p1), depth + 1, out)
    }
}

/// The depth-cap refusal's words. Two stations a depth-cap span apart
/// that stand more than a ball radius apart are no narrow band: the
/// floored push-out jumped over material that stands above the flow
/// line (#6600) - an overhang, or a lobe the guides' blend crosses -
/// and a smaller ball does not help there. The words open with the
/// planning kind's name (#6461).
fn cap_words(kind: &str, got: f64, r: f64, jump: f64) -> String {
    let swept = format!(
        "{kind}: a flow chord sweeps the ball {:.4} mm off the part, inside its {r:.3} mm \
         radius, at the chord depth cap",
        got.max(0.0)
    );
    if jump > r {
        format!(
            "{swept} - two neighbouring flow stations stand {jump:.3} mm apart there: material \
             stands over the flow line (an overhang, or a lobe the guides' blend crosses), and \
             the radial tool cannot reach under it; pick flow lines on exposed ground"
        )
    } else {
        format!("{swept} - the band is narrower than the tool there; use a smaller ball")
    }
}
