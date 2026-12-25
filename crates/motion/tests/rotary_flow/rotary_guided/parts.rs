//! The Rotary Guided suite's parts and its independent reads: closed
//! radial bodies about world Z, helical strips (a screw's flights),
//! guide curves, and the reads of a program's cut runs - the ball
//! centres, their azimuth against the station, and the spacing
//! between neighbouring passes by the plain point-to-polyline
//! distance, never the kernel's own measure.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{AxisControl, RotaryGuidedLinks, RotaryGuidedParams, RotaryLead, rotary_guided};
use camcraft_motion::tools::Tool;

pub use crate::fixture::{TAU, ball, center_of, gp, no_gouge, no_swept_gouge, p3, seg_dist, stated_axis};

/// A closed body about world Z: the radius `rho(v, th)` over stations
/// `v0..v1`, `nv` by `nth` quads, each end capped by a fan to the axis.
pub fn body(rho: impl Fn(f64, f64) -> f64, v0: f64, v1: f64, nv: usize, nth: usize) -> Vec<Triangle> {
    let at = |i: usize, j: usize| {
        let v = v0 + (v1 - v0) * i as f64 / nv as f64;
        let th = TAU * (j % nth) as f64 / nth as f64;
        gp(rho(v, th), th, v)
    };
    let mut t = Vec::with_capacity(2 * nv * nth + 2 * nth);
    for i in 0..nv {
        for j in 0..nth {
            let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
            t.push(Triangle::new(a, b, c));
            t.push(Triangle::new(a, c, d));
        }
    }
    let (c0, c1) = (p3(0.0, 0.0, v0), p3(0.0, 0.0, v1));
    for j in 0..nth {
        t.push(Triangle::new(c0, at(0, j + 1), at(0, j)));
        t.push(Triangle::new(c1, at(nv, j), at(nv, j + 1)));
    }
    t
}

/// The plain cylinder of radius 10 from station 0 to 40.
pub fn cylinder() -> Vec<Triangle> {
    body(|_, _| 10.0, 0.0, 40.0, 10, 64)
}

/// A helical strip of `turns` turns about world Z: at azimuth `th`
/// the profile `knots` - `(s, radius)` over one `pitch`, `s` along the
/// axis, a repeated `s` a radial wall - stands at `v = s + pitch * th /
/// TAU`. It covers every azimuth at stations `pitch..pitch * turns`.
pub fn screw(knots: &[(f64, f64)], pitch: f64, turns: usize, nth: usize) -> Vec<Triangle> {
    let at = |th: f64, (s, r): (f64, f64)| gp(r, th, s + pitch * th / TAU);
    let mut t = Vec::new();
    for j in 0..nth * turns {
        let (a, b) = (TAU * j as f64 / nth as f64, TAU * (j + 1) as f64 / nth as f64);
        for k in knots.windows(2) {
            let (p, q, r, s) = (at(a, k[0]), at(b, k[0]), at(b, k[1]), at(a, k[1]));
            t.push(Triangle::new(p, q, r));
            t.push(Triangle::new(p, r, s));
        }
    }
    t
}

/// A guide at `radius` whose azimuth is `th(v)` over stations `v0..v1`.
pub fn curve(radius: f64, th: impl Fn(f64) -> f64, v0: f64, v1: f64, n: usize) -> Vec<Point3> {
    (0..=n)
        .map(|i| {
            let v = v0 + (v1 - v0) * i as f64 / n as f64;
            gp(radius, th(v), v)
        })
        .collect()
}

/// A constant-lead helix guide: `lead` mm per turn (negative: left hand).
pub fn helix(radius: f64, lead: f64, v0: f64, v1: f64) -> Vec<Point3> {
    curve(radius, move |v| TAU * (v - v0) / lead, v0, v1, 200)
}

/// The suite's numbers: tolerance 0.05, clearance 16, climb.
pub fn params(tool: &Tool, stepover: Option<f64>) -> RotaryGuidedParams<'_> {
    RotaryGuidedParams {
        tool,
        stepover,
        tolerance: 0.05,
        clearance: 16.0,
        retract: None,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        lateral_shift: 0.0,
        window: None,
        stock: None,
        min_lead: None,
        agree_deg: None,
        max_passes: None,
        angular_band: None,
        radial_band: None,
        links: RotaryGuidedLinks::OneWay,
        pass_lead: RotaryLead::None,
    }
}

/// The program about world Z under the default axis control.
pub fn plan(guides: &[Vec<Point3>], facets: &[Triangle], p: &RotaryGuidedParams<'_>) -> Result<Toolpath, GenError> {
    rotary_guided(guides, facets, &stated_axis(), p, &AxisControl::default())
}

/// The refusal's words of a program that must be refused.
pub fn refusal(guides: &[Vec<Point3>], facets: &[Triangle], p: &RotaryGuidedParams<'_>) -> String {
    match plan(guides, facets, p) {
        Ok(path) => panic!("the program was planned, not refused: {} moves", path.moves.len()),
        Err(e) => e.to_string(),
    }
}

/// The cut runs in program order: the ball centres from each plunge's
/// landing through the feed moves before the run's retract (the last
/// feed before the next rapid, or the program's end).
pub fn runs(path: &Toolpath, r: f64) -> Vec<Vec<Point3>> {
    let mut out: Vec<Vec<Point3>> = Vec::new();
    let mut cur: Option<Vec<Point3>> = None;
    for m in &path.moves {
        match m.kind {
            MoveKind::Plunge => {
                if let Some(mut c) = cur.take() {
                    c.pop();
                    out.push(c);
                }
                cur = center_of(m, r).map(|c| vec![c]);
            }
            MoveKind::Rapid => {
                if let Some(mut c) = cur.take() {
                    c.pop();
                    out.push(c);
                }
            }
            _ => {
                if let (Some(c), Some(q)) = (cur.as_mut(), center_of(m, r)) {
                    c.push(q);
                }
            }
        }
    }
    if let Some(mut c) = cur.take() {
        c.pop();
        out.push(c);
    }
    out
}

/// The (azimuth, radius) of a point about world Z.
pub fn cyl(q: Point3) -> (f64, f64) {
    (q.y.atan2(q.x), q.x.hypot(q.y))
}

/// The run's azimuth, unwound along the run, read at station `v` by
/// linear interpolation (None outside the run).
pub fn theta_at(run: &[Point3], v: f64) -> Option<f64> {
    let mut th: Vec<f64> = Vec::with_capacity(run.len());
    for q in run {
        let raw = cyl(*q).0;
        let t = th.last().map_or(raw, |&p| raw + TAU * ((p - raw) / TAU).round());
        th.push(t);
    }
    for i in 1..run.len() {
        let (a, b) = (run[i - 1].z, run[i].z);
        if (v - a) * (v - b) <= 0.0 && a != b {
            let f = (v - a) / (b - a);
            return Some(th[i - 1] + (th[i] - th[i - 1]) * f);
        }
    }
    None
}

/// The smallest distance from `p` to the polyline `poly`.
pub fn nearest(p: Point3, poly: &[Point3]) -> f64 {
    let mut best = f64::INFINITY;
    for w in poly.windows(2) {
        let (a, b) = (w[0], w[1]);
        let ab = b - a;
        let l2 = ab.dot(ab);
        let t = if l2 > 0.0 { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let q = Point3::new(a.x + ab.x * t, a.y + ab.y * t, a.z + ab.z * t);
        let d = p - q;
        best = best.min(d.dot(d).sqrt());
    }
    best
}

/// The largest distance from a centre of each pass to the next pass
/// around the turn (the last to the first), over the stations of the
/// passes within `[lo, hi]`.
pub fn widest(runs: &[Vec<Point3>], lo: f64, hi: f64) -> f64 {
    let n = runs.len();
    let mut w = 0.0f64;
    for k in 0..n {
        let next = &runs[(k + 1) % n];
        for &c in runs[k].iter().filter(|c| c.z >= lo && c.z <= hi) {
            w = w.max(nearest(c, next));
        }
    }
    w
}

/// Whether the notes hold a line containing `what`.
pub fn says(path: &Toolpath, what: &str) -> bool {
    path.notes.iter().any(|n| n.contains(what))
}

/// The jump law over the travel along the cylinder, read from the
/// posted moves alone: the largest ratio, over two centres of one run
/// within half a ball radius `r` along the axis, of their radius change
/// to the larger of `r` and twice their travel along the cylinder. At
/// most 1 when no emitted step is steep.
pub fn worst_climb(path: &Toolpath, r: f64) -> f64 {
    let mut worst = 0.0f64;
    for run in runs(path, r) {
        for (i, a) in run.iter().enumerate() {
            for b in &run[i + 1..] {
                if (b.z - a.z).abs() > 0.5 * r {
                    continue;
                }
                let ((ta, ra), (tb, rb)) = (cyl(*a), cyl(*b));
                let turn = (tb - ta + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
                let s = (b.z - a.z).hypot(0.5 * (ra + rb) * turn);
                worst = worst.max((rb - ra).abs() / r.max(2.0 * s));
            }
        }
    }
    worst
}
