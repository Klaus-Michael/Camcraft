//! A seeded property of `Column::read` (#8018's second review): when the
//! column proves a step, the real tool - an exact solid of a sphere and
//! flat-ended flute, shank and holder cylinders - swept densely under
//! the pose blend keeps every facet at least the stock to leave away.
//! Each case: a random tool (wide stubs weighted), one step whose pose
//! turns up to 175 degrees (pure pivots included), one small facet at a
//! shank or holder foot (under it, inside its rim, or just past its rim)
//! or anywhere near the tool, and a stock to leave in half the cases,
//! stated either as `s` on the real tool or as `grown` on the tool
//! `rotary_leave::grown` makes. The exact sweep shares no code with the
//! reader. Adapted from the reviewer's scratch fuzz; bounded to run in
//! about a minute in a debug build (`COLUMN_FUZZ_N` and
//! `COLUMN_FUZZ_BASE` pick other seeds).

use super::*;

type V = [f64; 3];
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn addv(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dotv(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn lenv(a: V) -> f64 {
    dotv(a, a).sqrt()
}
fn unitv(a: V) -> V {
    mul(a, 1.0 / lenv(a))
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn pv(a: V) -> Point3 {
    Point3::new(a[0], a[1], a[2])
}

/// splitmix64.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn u(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * ((self.next() >> 11) as f64 / (1u64 << 53) as f64)
    }
    fn p(&mut self, x: f64) -> bool {
        self.u(0.0, 1.0) < x
    }
}

/// The real tool: ball radius `r`, flute to `fl`, shank `(sr, sl)`,
/// holder `(hr, hl)`, all from the tip.
#[derive(Clone, Copy)]
struct Solid {
    r: f64,
    fl: f64,
    sr: f64,
    sl: f64,
    hr: f64,
    hl: f64,
}

impl Solid {
    fn top(&self) -> f64 {
        self.fl + self.sl + self.hl
    }
    fn maxr(&self) -> f64 {
        self.r.max(self.sr).max(self.hr)
    }
    /// The signed distance of `p` from the tool whose ball centre is `c`
    /// and whose axis is `q`.
    fn sdf(&self, p: V, c: V, q: V) -> f64 {
        let t = sub(c, mul(q, self.r));
        let mut d = lenv(sub(p, c)) - self.r;
        let w = sub(p, t);
        let h = dotv(w, q);
        let rho = lenv(sub(w, mul(q, h)));
        for (a, b, rad) in [(self.r, self.fl, self.r), (self.fl, self.fl + self.sl, self.sr), (self.fl + self.sl, self.top(), self.hr)] {
            if b <= a {
                continue;
            }
            let (dx, dy) = (rho - rad, (a - h).max(h - b));
            d = d.min(dx.max(dy).min(0.0) + (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt());
        }
        d
    }
}

/// The least signed distance of the facet `(a, b, c)` from the tool,
/// by branch and bound on the facet (the distance is 1-Lipschitz).
fn tri_min(s: &Solid, (c0, q): (V, V), (a, b, c): (V, V, V), best: &mut f64, depth: u32) {
    let g = mul(addv(addv(a, b), c), 1.0 / 3.0);
    let rad = lenv(sub(a, g)).max(lenv(sub(b, g))).max(lenv(sub(c, g)));
    let vg = s.sdf(g, c0, q);
    *best = best.min(vg);
    if vg - rad >= best.min(2.0) || rad < 2e-4 || depth > 30 {
        return;
    }
    let (ab, bc, ca) = (mul(addv(a, b), 0.5), mul(addv(b, c), 0.5), mul(addv(c, a), 0.5));
    for t in [(a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)] {
        tri_min(s, (c0, q), t, best, depth + 1);
    }
}

fn nlerp(p0: V, p1: V, u: f64) -> V {
    unitv(addv(p0, mul(sub(p1, p0), u)))
}

/// One case: `None` when the column refuses it, else the least clearance
/// of the proved step less the stock to leave.
fn case(seed: u64) -> Option<f64> {
    let mut g = Rng(seed ^ 0x5eed_8018);
    let r = g.u(0.25, 3.0);
    let fl = g.u(r + 0.2, 25.0);
    let sr = if g.p(0.3) { r * g.u(0.4, 0.95) } else { r * g.u(1.0, 3.0) };
    let sl = g.u(1.0, 30.0);
    let hr = if g.p(0.6) { g.u(15.0, 32.0) } else { g.u(sr.max(r) + 1.0, 15.0) };
    let hl = g.u(2.0, 50.0);
    let s = if g.p(0.5) { 0.0 } else { g.u(0.05, 1.0) };
    let grown = g.p(0.5);
    let solid = Solid { r, fl, sr, sl, hr, hl };
    // The step, about the X axis, its centres near y = 20.
    let near = g.p(0.5);
    let p0 = unitv([g.u(-0.3, 0.3), 1.0, g.u(-0.3, 0.3)]);
    let k = unitv(cross(p0, unitv([g.u(-1.0, 1.0), g.u(-1.0, 1.0), g.u(-1.0, 1.0)])));
    let th = if near && g.p(0.6) {
        g.u(0.0, 12f64.to_radians())
    } else if g.p(0.3) {
        g.u(100f64.to_radians(), 175f64.to_radians())
    } else {
        g.u(0.0, 100f64.to_radians())
    };
    let (ct, st) = (th.cos(), th.sin());
    let p1 = unitv(addv(addv(mul(p0, ct), mul(cross(k, p0), st)), mul(k, dotv(k, p0) * (1.0 - ct))));
    let c0 = [g.u(-2.0, 2.0), 20.0 + g.u(-1.0, 1.0), g.u(-2.0, 2.0)];
    let c1 = if g.p(0.4) { c0 } else { addv(c0, [g.u(-3.0, 3.0), g.u(-3.0, 3.0), g.u(-3.0, 3.0)]) };
    let (hop, tol) = (g.u(20.0, 40.0), if g.p(0.5) { 0.01 } else { 0.05 });
    // The ball radius the column reads, and its centre law: the tips at
    // the step's ends run straight, the centre one radius up the pose.
    let rc = if grown { r + s } else { r };
    let (t0, t1) = (sub(c0, mul(p0, rc)), sub(c1, mul(p1, rc)));
    let centre = |u: f64| addv(addv(t0, mul(sub(t1, t0), u)), mul(nlerp(p0, p1, u), rc));
    // One facet at a foot (under it inside its rim, or past its rim) or
    // anywhere near the tool, at a blend fraction.
    let u = g.u(0.0, 1.0);
    let q = nlerp(p0, p1, u);
    let tip = sub(centre(u), mul(q, r));
    let side = unitv(cross(q, unitv([g.u(-1.0, 1.0), g.u(-1.0, 1.0), g.u(-1.0, 1.0)])));
    let (h, rad) = match (g.u(0.0, 1.0) * 4.0) as u32 {
        0 | 1 => (fl + sl, hr),
        2 => (fl, sr),
        _ => (g.u(0.0, solid.top()), solid.maxr() * g.u(0.0, 1.0)),
    };
    let at = if near {
        let d = g.u(0.0, s + 0.3);
        if g.p(0.5) {
            addv(addv(tip, mul(q, h - d)), mul(side, rad * g.u(0.3, 1.0)))
        } else {
            addv(addv(tip, mul(q, h + g.u(0.0, 2.0))), mul(side, rad + d))
        }
    } else {
        let jit = if g.p(0.5) { 0.05 } else { 1.0 };
        addv(addv(tip, mul(q, h + g.u(-jit, jit))), mul(side, rad + g.u(-jit, jit)))
    };
    let size = if near { g.u(0.01, 0.3) } else { g.u(0.02, 1.5) };
    let e1 = unitv([g.u(-1.0, 1.0), g.u(-1.0, 1.0), g.u(-1.0, 1.0)]);
    let e2 = unitv(cross(e1, unitv([g.u(-1.0, 1.0), g.u(-1.0, 1.0), g.u(-1.0, 1.0)])));
    let (a, b, cc) = (addv(at, mul(e1, size)), addv(at, mul(e2, size)), sub(at, mul(addv(e1, e2), size * 0.7)));
    let facets = vec![Triangle::new(pv(a), pv(b), pv(cc))];
    let ext = |f: fn(&Point3) -> f64| (f(&facets[0].a).min(f(&facets[0].b)).min(f(&facets[0].c)), f(&facets[0].a).max(f(&facets[0].b)).max(f(&facets[0].c)));
    let ((x0, x1), (y0, y1), (z0, z1)) = (ext(|v| v.x), ext(|v| v.y), ext(|v| v.z));
    let bx = vec![[x0, y0, z0, x1, y1, z1]];
    // The cutter the column reads: the real one with `s`, or the one
    // `rotary_leave::grown` makes with `grown`.
    let g_ = if grown { s } else { 0.0 };
    let geom = crate::tools::ToolGeom {
        radius: r + g_,
        nose_radius: 0.0,
        flute_len: fl + g_,
        shank_radius: sr + g_,
        shank_len: sl,
        holder_radius: hr + g_,
        holder_len: hl,
    };
    let cutter = Cutter { corner_r: r + g_, ..Cutter::flat(&geom) };
    let col = Column { r: rc, s: s - g_, grown: g_, cutter: &cutter, tol, model: (&facets, &bx) };
    let chain = [(pv(c0), p0), (pv(c1), p1)];
    col.read(&|q: Point3| Some((q.y * q.y + q.z * q.z).sqrt()), &chain, hop, None).ok()?;
    // The exact sweep: no point of the tool moves more than 0.005 mm
    // between two samples.
    let reach = (solid.top().powi(2) + solid.maxr().powi(2)).sqrt();
    let half = (0.5 * (1.0 + dotv(p0, p1))).sqrt().max(0.05);
    let travel = lenv(sub(t1, t0)) + reach * lenv(sub(p1, p0)) / half;
    let m = ((travel / 0.005).ceil() as usize).clamp(1, 400_000);
    let mut best = f64::INFINITY;
    for i in 0..=m {
        let w = i as f64 / m as f64;
        tri_min(&solid, (centre(w), nlerp(p0, p1, w)), (a, b, cc), &mut best, 0);
    }
    Some(best - s)
}

/// No proved step brings the real tool nearer a facet than the stock to
/// leave (less the 0.003 mm the exact sweep is read within).
#[test]
fn a_proved_step_keeps_the_real_tool_the_stock_to_leave_off_every_facet() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (n, base) = (env("COLUMN_FUZZ_N", 3000), env("COLUMN_FUZZ_BASE", 0));
    let (mut proved, mut bad, mut worst) = (0, Vec::new(), f64::INFINITY);
    for seed in base..base + n {
        if let Some(got) = case(seed) {
            proved += 1;
            worst = worst.min(got);
            if got < -0.003 {
                bad.push((seed, got));
            }
        }
    }
    eprintln!("column fuzz: {n} cases from {base}, {proved} proved, least clearance less the leave {worst:.4}, {} below", bad.len());
    assert!(proved > n / 20, "too few cases proved to judge: {proved} of {n}");
    assert!(bad.is_empty(), "{} of {proved} proved cases break the leave (worst {worst:.4}): {:?}", bad.len(), &bad[..bad.len().min(10)]);
}
