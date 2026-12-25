//! The twist law of Rotary Guided (#6461, slice 1 of #6460): the
//! picked guide chains, read only as their azimuth against the axial
//! station, become ONE twist function `phi(v)` over the whole area.
//! Every pass is `theta = phi(v) + theta_k`, a translate of one curve
//! in theta, so the passes never pinch, spread or cross.
//!
//! The law (the axial blend):
//! - inside the span of one guide, `phi` follows that guide exactly;
//! - where guides overlap, `phi` follows the mean of their twists when
//!   their helix angles at the largest ball-centre radius agree within
//!   the stated limit, and the overlap is refused by name otherwise;
//! - between two guide spans the twist RATE blends linearly from the
//!   end rate of one guide to the start rate of the next, each read
//!   over one ball diameter of its guide (never one facet edge);
//! - past the outermost guides the end rate continues unchanged.
//!
//! A guide may stand off the model: only its azimuth is read. A guide
//! that turns back along the axis, one shorter than a ball diameter
//! along it, and one steeper than the lead limit are refused by name.
//!
//! Provenance: cylindrical unwrapping and helix lead / helix angle
//! relations (`lead = 2 pi / phi'`, `tan(angle) = rho * phi'`) from
//! machine-tool handbooks and public 4-axis CAM practice; the blend is
//! our own design. No vendor material consulted.

use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::rotary_flow_unwrap::{TAU, Unwrapped};

/// The kind's name in every refusal and note.
pub(super) const KIND: &str = "Rotary Guided";
/// Below this twist rate (rad/mm) a station turns nowhere: the lead
/// is unbounded and the rate has no sign.
pub(super) const RATE_FLOOR: f64 = 1e-9;
/// What to pick instead, in both guide-shape refusals (#7308): a guide
/// runs along the part; an end loop or rim goes round it and is Rotary
/// Flow's pick (a side of its band), not a guide.
pub(super) const PICK_ALONG: &str = "an edge that runs along the part in the pass direction, not an end loop or rim";

/// One guide read against the axial station: its azimuth `th` over
/// strictly ascending stations `v`. `no` is its 1-based pick number.
pub(super) struct Guide {
    pub no: usize,
    v: Vec<f64>,
    th: Vec<f64>,
}

impl Guide {
    pub(super) fn lo(&self) -> f64 {
        self.v.first().copied().unwrap_or(0.0)
    }

    pub(super) fn hi(&self) -> f64 {
        self.v.last().copied().unwrap_or(0.0)
    }

    /// The guide's azimuth at station `v`, linear between its points,
    /// held at its ends.
    pub(super) fn at(&self, v: f64) -> f64 {
        let n = self.v.len().min(self.th.len());
        if n == 0 {
            return 0.0;
        }
        if v <= self.v[0] {
            return self.th[0];
        }
        let i = self.v.partition_point(|&x| x < v).min(n - 1);
        let (v0, v1) = (self.v[i - 1], self.v[i]);
        let f = if v1 > v0 { ((v - v0) / (v1 - v0)).clamp(0.0, 1.0) } else { 1.0 };
        self.th[i - 1] + (self.th[i] - self.th[i - 1]) * f
    }

    /// The mean twist rate over `[a, b]`.
    pub(super) fn rate(&self, a: f64, b: f64) -> f64 {
        if b > a { (self.at(b) - self.at(a)) / (b - a) } else { 0.0 }
    }

    /// The windows of length `w` (step `w / 2`) that tile the span,
    /// the last one ending on the span's own end.
    fn windows(lo: f64, hi: f64, w: f64) -> Vec<(f64, f64)> {
        let w = w.min(hi - lo);
        if w.is_nan() || w <= 0.0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut a = lo;
        while a + w < hi {
            out.push((a, a + w));
            a += 0.5 * w;
        }
        out.push((hi - w, hi));
        out
    }
}

/// The guide chain `no` (cleaned) as a twist track: its points ordered
/// along the axis, refused by name when it turns back along the axis
/// or spans less than one ball diameter (`d`) along it. `dust` merges
/// points at one station (the later azimuth wins, so a turn at one
/// station reads as a steep rate, never vanishes).
pub(super) fn read_guide(
    no: usize,
    t: &Unwrapped,
    pts: &[Point3],
    dust: f64,
    d: f64,
) -> Result<Guide, GenError> {
    let n = t.v.len().min(t.th.len());
    let (first, last) = (t.v.first().copied().unwrap_or(0.0), t.v.last().copied().unwrap_or(0.0));
    let sense = if last >= first { 1.0 } else { -1.0 };
    let (mut v, mut th): (Vec<f64>, Vec<f64>) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        let s = sense * t.v[i];
        match v.last().copied() {
            Some(prev) if s < prev - dust => {
                let at = pts.get(i).copied().unwrap_or(Point3::ZERO);
                return Err(GenError::invalid_at(
                    format!(
                        "{KIND}: guide chain {no} turns back along the axis at point {} (axial \
                         station {:.3} mm) - a pass cannot follow it end to end; pick {PICK_ALONG}",
                        i + 1,
                        t.v[i]
                    ),
                    at,
                ));
            }
            Some(prev) if s <= prev + dust => {
                if let Some(x) = th.last_mut() {
                    *x = t.th[i];
                }
            }
            _ => {
                v.push(s);
                th.push(t.th[i]);
            }
        }
    }
    let span = (last - first).abs();
    if v.len() < 2 || span < d {
        return Err(GenError::Invalid(format!(
            "{KIND}: guide chain {no} spans {span:.3} mm along the axis, less than one ball \
             diameter ({d:.3} mm) - its twist cannot be read; pick a longer guide: {PICK_ALONG}"
        )));
    }
    if sense < 0.0 {
        v.reverse();
        th.reverse();
        for x in &mut v {
            *x = -*x;
        }
    }
    Ok(Guide { no, v, th })
}

/// One piece of the twist function.
enum Seg {
    /// The mean twist of the guides in `set`, anchored at `v0`.
    Follow { v0: f64, v1: f64, set: Vec<usize>, phi0: f64 },
    /// A linear rate blend from `r0` at `v0` to `r1` at `v1`.
    Blend { v0: f64, v1: f64, r0: f64, r1: f64, phi0: f64 },
    /// A constant rate past the outermost guides, anchored at `va`.
    Ramp { v0: f64, v1: f64, rate: f64, va: f64, phia: f64 },
}

/// The twist function `phi(v)`, radians, continuous over every station.
pub(super) struct Twist {
    pub guides: Vec<Guide>,
    segs: Vec<Seg>,
}

/// The helix angle (signed, radians) of the twist rate `k` at radius `rho`.
fn angle(rho: f64, k: f64) -> f64 {
    crate::det_trig::atan(rho * k)
}

/// A rate's lead in words: mm of axial advance per turn and its hand.
pub(super) fn lead_words(k: f64) -> String {
    if k.abs() < RATE_FLOOR {
        "no twist (straight along the axis)".into()
    } else {
        let hand = if k > 0.0 { "right" } else { "left" };
        format!("a {:.3} mm lead, {hand} hand", TAU / k.abs())
    }
}

impl Twist {
    /// The law over `guides` (at least one). `w` is the rate window (one
    /// ball diameter), `rho` the largest ball-centre radius the angles
    /// are read at, `agree` the overlap limit in radians of helix angle.
    pub(super) fn build(guides: Vec<Guide>, w: f64, rho: f64, agree: f64) -> Result<Twist, GenError> {
        let mut cuts: Vec<f64> = guides.iter().flat_map(|g| [g.lo(), g.hi()]).collect();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() <= 1e-12);
        let (Some(&b0), Some(&bn)) = (cuts.first(), cuts.last()) else {
            return Err(GenError::Invalid(format!("{KIND} needs at least one picked guide chain")));
        };
        let same = |x: f64, y: f64| (x - y).abs() <= 1e-12;
        let mean = |f: &dyn Fn(&Guide) -> Option<f64>| {
            let got: Vec<f64> = guides.iter().filter_map(f).collect();
            got.iter().sum::<f64>() / got.len().max(1) as f64
        };
        let start = |g: &Guide| g.rate(g.lo(), (g.lo() + w).min(g.hi()));
        let end = |g: &Guide| g.rate((g.hi() - w).max(g.lo()), g.hi());
        let lead_in = mean(&|g| same(g.lo(), b0).then(|| start(g)));
        let anchor = guides.iter().find(|g| same(g.lo(), b0)).map_or(0.0, |g| g.at(b0));
        let mut segs = vec![Seg::Ramp { v0: f64::NEG_INFINITY, v1: b0, rate: lead_in, va: b0, phia: anchor }];
        let mut phi = anchor;
        for pair in cuts.windows(2) {
            let (v0, v1) = (pair[0], pair[1]);
            let set: Vec<usize> =
                (0..guides.len()).filter(|&i| guides[i].lo() <= v0 + 1e-12 && guides[i].hi() >= v1 - 1e-12).collect();
            let seg = if set.is_empty() {
                let r0 = mean(&|g| same(g.hi(), v0).then(|| end(g)));
                let r1 = mean(&|g| same(g.lo(), v1).then(|| start(g)));
                Seg::Blend { v0, v1, r0, r1, phi0: phi }
            } else {
                Self::agree(&guides, &set, v0, v1, w, rho, agree)?;
                Seg::Follow { v0, v1, set, phi0: phi }
            };
            phi = Self::eval(&guides, &seg, v1);
            segs.push(seg);
        }
        let lead_out = mean(&|g| same(g.hi(), bn).then(|| end(g)));
        segs.push(Seg::Ramp { v0: bn, v1: f64::INFINITY, rate: lead_out, va: bn, phia: phi });
        Ok(Twist { guides, segs })
    }

    /// Refuses, by name and at the station, two guides of `set` whose
    /// helix angles at `rho` differ by more than `agree` over any window
    /// of the overlap `[v0, v1]`.
    fn agree(guides: &[Guide], set: &[usize], v0: f64, v1: f64, w: f64, rho: f64, agree: f64) -> Result<(), GenError> {
        for (a, b) in Guide::windows(v0, v1, w) {
            for (n, &i) in set.iter().enumerate() {
                for &j in &set[n + 1..] {
                    let (ki, kj) = (guides[i].rate(a, b), guides[j].rate(a, b));
                    let gap = (angle(rho, ki) - angle(rho, kj)).abs();
                    if gap > agree {
                        return Err(GenError::Invalid(format!(
                            "{KIND}: guide chains {} and {} disagree at axial station {:.3} mm - \
                             {} against {}, {:.2} degrees of helix angle apart at the largest \
                             ball-centre radius R {rho:.3} mm (the limit is {:.2}); pick guides \
                             that follow one flute, or guides at different stations",
                            guides[i].no,
                            guides[j].no,
                            0.5 * (a + b),
                            lead_words(ki),
                            lead_words(kj),
                            gap.to_degrees(),
                            agree.to_degrees()
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    /// Refuses, by name, a guide whose lead over any window of one ball
    /// diameter `w` is shorter than `min_lead` (mm per turn). The words
    /// state the limit and the radius `rho` it was read at.
    pub(super) fn refuse_steep(&self, w: f64, min_lead: f64, rho: f64) -> Result<(), GenError> {
        for g in &self.guides {
            for (a, b) in Guide::windows(g.lo(), g.hi(), w) {
                let k = g.rate(a, b).abs();
                if k > RATE_FLOOR && TAU / k < min_lead {
                    return Err(GenError::Invalid(format!(
                        "{KIND}: guide chain {} turns too steeply at axial station {:.3} mm - its \
                         {:.3} mm lead is shorter than the {min_lead:.3} mm limit (an 80-degree \
                         helix at the largest ball-centre radius R {rho:.3} mm, unless a limit is \
                         stated); such passes run around the part, not along it - use Rotary \
                         Contour for that ground",
                        g.no,
                        0.5 * (a + b),
                        TAU / k
                    )));
                }
            }
        }
        Ok(())
    }

    fn eval(guides: &[Guide], seg: &Seg, v: f64) -> f64 {
        match *seg {
            Seg::Follow { v0, ref set, phi0, .. } => {
                let n = set.len().max(1) as f64;
                phi0 + set.iter().map(|&i| guides[i].at(v) - guides[i].at(v0)).sum::<f64>() / n
            }
            Seg::Blend { v0, v1, r0, r1, phi0 } => {
                let (x, span) = (v - v0, v1 - v0);
                let q = if span > 0.0 { (r1 - r0) * x * x / (2.0 * span) } else { 0.0 };
                phi0 + r0 * x + q
            }
            Seg::Ramp { rate, va, phia, .. } => phia + rate * (v - va),
        }
    }

    /// The twist at station `v`, radians.
    pub(super) fn phi(&self, v: f64) -> f64 {
        let seg = self.segs.iter().find(|s| {
            let (v0, v1) = match **s {
                Seg::Follow { v0, v1, .. } | Seg::Blend { v0, v1, .. } | Seg::Ramp { v0, v1, .. } => (v0, v1),
            };
            v >= v0 && v <= v1
        });
        seg.or(self.segs.last()).map_or(0.0, |s| Self::eval(&self.guides, s, v))
    }

    /// The mean twist rate over the window of width `w` about `v`,
    /// clipped to `[lo, hi]`.
    pub(super) fn rate_near(&self, v: f64, w: f64, lo: f64, hi: f64) -> f64 {
        let (a, b) = ((v - 0.5 * w).max(lo), (v + 0.5 * w).min(hi));
        if b > a { (self.phi(b) - self.phi(a)) / (b - a) } else { 0.0 }
    }

    /// The survey the notes state over the area `[lo, hi]` read at the
    /// stations `at`: the smallest and largest |rate| (the longest and
    /// shortest lead) and each station where the rate changes sign
    /// (the A axis reverses there).
    pub(super) fn survey(&self, at: &[f64], w: f64, lo: f64, hi: f64) -> (f64, f64, Vec<f64>) {
        let (mut kmin, mut kmax) = (f64::INFINITY, 0.0f64);
        let mut flips = Vec::new();
        let mut last: Option<(f64, f64)> = None;
        for &v in at {
            let k = self.rate_near(v, w, lo, hi);
            kmin = kmin.min(k.abs());
            kmax = kmax.max(k.abs());
            if k.abs() < RATE_FLOOR {
                continue;
            }
            if let Some((v0, k0)) = last
                && k0.signum() != k.signum()
            {
                flips.push(v0 + (v - v0) * k0 / (k0 - k));
            }
            last = Some((v, k));
        }
        (if kmin.is_finite() { kmin } else { 0.0 }, kmax, flips)
    }
}
