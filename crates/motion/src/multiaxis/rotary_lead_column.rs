//! The tool-column read of a rotary pass lead (#7985): the one reader
//! the Rotary Guided and Rotary Flow leads (`rotary_flow_emit`'s lead
//! planner) take, built so the Rotary Parallel and Rotary Contour leads
//! of #7479 (`rotary_lead_posed_column`, open in #7501) can call it with
//! their own inputs and read exactly what they read today.
//!
//! The column is the whole tool above each lead point, under the held
//! pose, as spans along the pose measured from the ball centre:
//! - the ball, from the centre out to the link cylinder or the flute
//!   top, whichever is lower (a necked shank above the flute is read at
//!   its own radius, not the ball's);
//! - the flute, from the centre up to `flute_len - r`, at the tool's
//!   radius;
//! - each shank band (`Cutter::shank_bands`) and each holder band
//!   (`Cutter::holder_bands`) at its own radius over its own span;
//! - every stretch between 0 and the top of the highest span that no
//!   span covers (a drawn neck or body whose bands do not meet) at the
//!   larger radius of the spans on either side of it, which can only
//!   refuse more;
//! - past the top of the stack, the top span's radius on up to the link
//!   cylinder plus the ball radius ([`run_on`]): a stated length shorter
//!   than the climb to the hop is never read as air (the old Guided
//!   column ran its holder on to there).
//!
//! Every radius is grown by the stock to leave `s`, and every flat foot
//! stands `s` lower: the grown tool is the real one's Minkowski sum, so
//! a face less than `s` under a wide band's foot is inside the layer the
//! operation leaves (#8018's second review). A tool whose radii already
//! carry the leave (`rotary_leave::grown`) states it as `grown`, and its
//! feet are lowered by it alike. Every step between
//! two lead points is read as the tool sweeps it: each span keeps its
//! radius, less the oracle's float allowance, off the part over the
//! whole parallelogram its axis stretch sweeps under one pose. A span
//! that starts above the ball centre is a flat-ended cylinder, not a
//! capsule: a face wholly under the plane its foot sweeps is the span
//! below's to read, and a face across that plane is read by its part
//! above it (#8018's review: a wide holder's foot read as a hemisphere
//! refused leads it stood clear of). A step whose ends hold different
//! poses is read as one piece first, charged the farthest the span
//! moves as the pose blends on, and halved only where that read comes
//! short, down to pieces whose charge keeps within the tolerance; each
//! half reads only the faces its parent's box screen left.
//!
//! Provenance: the tool stack (flute, shank, holder) of public tooling
//! catalogues; the law of #7479's own column (#7501), moved here as the
//! shared reader; our own composition.

use crate::finishing3d::seg_tri;
use crate::geometry::{Point3, Triangle};
use crate::verify::Cutter;

use super::rotary_flow_guard_sweep::pose_at;
use super::rotary_flow_pass::TOUCH;

#[cfg(test)]
#[path = "rotary_lead_column_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rotary_lead_column_fuzz_tests.rs"]
mod fuzz_tests;

/// One span of the column: `(from, to)` along the pose above the ball
/// centre, its radius, its name in the notes.
pub(in crate::multiaxis) type Span = ((f64, f64), f64, &'static str);

/// The column's spans for a ball of radius `r` read grown by `s`, the
/// tool `cutter`, and the ball's own reach `ball_top` above the centre
/// (the link cylinder's height over the lead point, at least 0, never
/// past the flute top: above it the shank stands at its own radius).
pub(in crate::multiaxis) fn spans(r: f64, s: f64, cutter: &Cutter, ball_top: f64) -> Vec<Span> {
    let named = |w: &'static str| move |(at, rad, len): (f64, f64, f64)| ((at - r, at - r + len), rad + s, w);
    let mut out: Vec<Span> = vec![((0.0, ball_top.max(0.0).min((cutter.flute_len - r).max(0.0))), r + s, "ball")];
    let flute_r = cutter.radius.max(r) + s;
    out.push(((0.0, (cutter.flute_len - r).max(0.0)), flute_r, "flute"));
    out.extend(cutter.shank_bands().into_iter().map(named("shank")));
    out.extend(cutter.holder_bands().into_iter().map(named("holder")));
    out.retain(|&((a, b), rad, _)| rad.is_finite() && rad > 0.0 && a.is_finite() && b.is_finite() && b >= a);
    closed(out)
}

/// `spans` with each stretch no span covers filled, at the larger radius
/// of the spans that meet it from below and from above.
pub(in crate::multiaxis) fn closed(mut spans: Vec<Span>) -> Vec<Span> {
    let mut fill = Vec::new();
    for (a, b) in uncovered(&spans) {
        let below = spans.iter().filter(|s| (s.0.1 - a).abs() <= 1e-9).map(|s| s.1).fold(0.0, f64::max);
        let above = spans.iter().filter(|s| (s.0.0 - b).abs() <= 1e-9).map(|s| s.1).fold(0.0, f64::max);
        fill.push(((a, b), below.max(above), "body"));
    }
    spans.extend(fill);
    spans
}

/// `spans` run on past the top of the tool's stack (every span but the
/// ball's) up to `reach`, at the radius of the stack span that ends
/// highest (the widest of them on a tie), named as it is. Unchanged when
/// the stack already reaches it. With no stack span that reads (an
/// endless flute), the ball's own span runs on.
pub(in crate::multiaxis) fn run_on(mut spans: Vec<Span>, reach: f64) -> Vec<Span> {
    let bare = spans.iter().all(|s| s.2 == "ball");
    let stack = || spans.iter().filter(|s| bare || s.2 != "ball");
    let top = stack().map(|s| s.0.1).fold(f64::NEG_INFINITY, f64::max);
    if !(top.is_finite() && reach.is_finite() && reach > top) {
        return spans;
    }
    let (rad, what) = stack()
        .filter(|s| (s.0.1 - top).abs() <= 1e-9)
        .map(|s| (s.1, s.2))
        .fold((0.0, "body"), |acc, x| if x.0 > acc.0 { x } else { acc });
    spans.push(((top, reach), rad, what));
    spans
}

/// The stretches of `[0, top]` that no span of `spans` covers, `top` the
/// highest span end. Empty is the gap-free column.
pub(in crate::multiaxis) fn uncovered(spans: &[Span]) -> Vec<(f64, f64)> {
    let mut iv: Vec<(f64, f64)> = spans.iter().map(|s| s.0).collect();
    iv.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut gaps = Vec::new();
    let mut reach = 0.0f64;
    for (a, b) in iv {
        if a > reach + 1e-9 {
            gaps.push((reach, a));
        }
        reach = reach.max(b);
    }
    gaps
}

fn add(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

fn scale(a: Point3, s: f64) -> Point3 {
    Point3::new(a.x * s, a.y * s, a.z * s)
}

fn pt(v: [f64; 3]) -> Point3 {
    Point3::new(v[0], v[1], v[2])
}

fn norm(a: Point3) -> f64 {
    a.dot(a).sqrt()
}

/// The parallelogram the axis stretch `[a, b]` along `up` sweeps from
/// `p` to `q` under one held pose, as its four corners in order.
fn sheet(p: Point3, q: Point3, up: Point3, (a, b): (f64, f64)) -> [Point3; 4] {
    [add(p, scale(up, a)), add(p, scale(up, b)), add(q, scale(up, b)), add(q, scale(up, a))]
}

/// The distance from the facet `f` to the parallelogram `c`: exact for
/// two convex flat pieces, as the least of each piece's edges against the
/// other (an edge pierces the other where they cross).
fn sheet_to(c: &[Point3; 4], f: &Triangle) -> f64 {
    let halves = [Triangle::new(c[0], c[1], c[2]), Triangle::new(c[0], c[2], c[3])];
    let mut best = f64::INFINITY;
    for k in 0..4 {
        best = best.min(seg_tri(c[k], c[(k + 1) % 4], f));
    }
    for (u, v) in [(f.a, f.b), (f.b, f.c), (f.c, f.a)] {
        for h in &halves {
            best = best.min(seg_tri(u, v, h));
        }
    }
    best
}

/// The pieces of the facet `f` on the side of the plane `(n, l)` where
/// `n . x >= l` (a foot plane: under it a flat-ended span reaches no
/// face), as up to two triangles; `f` itself when it stands wholly on
/// that side, none when wholly under.
fn above(f: &Triangle, (n, l): Plane) -> Vec<Triangle> {
    let v = [f.a, f.b, f.c];
    let h = v.map(|p| n.dot(p) - l);
    if h.iter().all(|&x| x >= 0.0) {
        return vec![*f];
    }
    let mut poly = Vec::with_capacity(4);
    for k in 0..3 {
        let (p, q, hp, hq) = (v[k], v[(k + 1) % 3], h[k], h[(k + 1) % 3]);
        if hp >= 0.0 {
            poly.push(p);
        }
        if (hp >= 0.0) != (hq >= 0.0) {
            poly.push(add(p, scale(q - p, hp / (hp - hq))));
        }
    }
    (1..poly.len().saturating_sub(1)).map(|k| Triangle::new(poly[0], poly[k], poly[k + 1])).collect()
}

/// The facets (by index; `None`: all of them) whose boxes come within
/// `e` of the box of the sheet `c`.
fn screen(c: &[Point3; 4], model: (&[Triangle], &[[f64; 6]]), e: f64, ids: Option<&[u32]>) -> Vec<u32> {
    let lo = |f: fn(&Point3) -> f64| c.iter().map(f).fold(f64::INFINITY, f64::min) - e;
    let hi = |f: fn(&Point3) -> f64| c.iter().map(f).fold(f64::NEG_INFINITY, f64::max) + e;
    let (x0, x1, y0, y1, z0, z1) = (lo(|v| v.x), hi(|v| v.x), lo(|v| v.y), hi(|v| v.y), lo(|v| v.z), hi(|v| v.z));
    let keep = |i: &u32| {
        let bx = &model.1[*i as usize];
        !(x1 < bx[0] || x0 > bx[3] || y1 < bx[1] || y0 > bx[4] || z1 < bx[2] || z0 > bx[5])
    };
    match ids {
        Some(ids) => ids.iter().copied().filter(keep).collect(),
        None => (0..model.0.len().min(model.1.len()) as u32).filter(keep).collect(),
    }
}

/// A step's join sheet and its blend charge.
pub(in crate::multiaxis) type Join<'a> = (&'a [Point3; 4], f64);

/// A plane `(n, l)`: the points with `n . x >= l` stand on its side.
pub(in crate::multiaxis) type Plane = (Point3, f64);

/// The first shortfall of the sheet `c` against the facets (each with its
/// box; `ids` the ones left by a parent's screen, `None`: all): the
/// distance of a facet that comes nearer than `need`, or `None` when
/// none does. With `foot` - the plane under which the span reaches
/// nothing - only the part of each facet above it is read. With `join` -
/// the same span's sheet at the pass's station and the blend charge - a
/// facet may come as near as it stands to the join (plus the charge),
/// never nearer: the exception is each facet's own, so a facet the join
/// stands clear of is read at the full `need`. Facets whose boxes stay
/// `need` off are skipped. Non-finite input reads 0: it fails closed.
pub(in crate::multiaxis) fn short(
    c: &[Point3; 4],
    model: (&[Triangle], &[[f64; 6]]),
    need: f64,
    (join, foot): (Option<Join<'_>>, Option<Plane>),
    ids: Option<&[u32]>,
) -> Option<f64> {
    let reach = need + 1e-6;
    let foot_ok = foot.is_none_or(|(n, l)| n.is_finite() && l.is_finite());
    if !(c.iter().all(|v| v.is_finite()) && reach.is_finite() && foot_ok) {
        return Some(0.0);
    }
    for i in screen(c, model, reach, ids) {
        let f = &model.0[i as usize];
        let d = match foot {
            Some(plane) => above(f, plane).iter().map(|t| sheet_to(c, t)).fold(f64::INFINITY, f64::min),
            None => sheet_to(c, f),
        };
        let allowed = match join {
            Some((j, pad)) => need.min(sheet_to(j, f) - 1e-9 + pad),
            None => need,
        };
        if d.is_nan() || d < allowed {
            return Some(d);
        }
    }
    None
}

/// Why a lead's column is not proved: the part of the tool that came
/// too near (`"ball"`, `"flute"`, `"shank"`, `"holder"` or `"body"`;
/// empty when the read could not be taken) and the words of the note.
pub(in crate::multiaxis) type Unproved = (&'static str, String);

/// The inputs of one column read: the ball radius `r` the lead points
/// are centres of, the stock to leave `s` every radius grows by, the
/// stock to leave `grown` the cutter's radii already carry, the tool,
/// the chord tolerance the pose blend is cut within, and the part
/// (facets with their boxes). Each flat foot is read `s + grown` under
/// the real one.
pub(in crate::multiaxis) struct Column<'a> {
    pub r: f64,
    pub s: f64,
    pub grown: f64,
    pub cutter: &'a Cutter,
    pub tol: f64,
    pub model: (&'a [Triangle], &'a [[f64; 6]]),
}

impl Column<'_> {
    /// The tool-column read of a lead. `chain` is the lead's ball centres
    /// in the order the tool runs them, with the pose it holds at each:
    /// on a lead-in the point the plunge comes from, then the circle; on
    /// a lead-out the join, the circle, then the point the lift rises to.
    /// `rho` is a centre's distance from the axis line (`None` on it),
    /// `hop` the link cylinder's radius, `join` the pass's station when
    /// its own nearness to the part is to be excused (`None`: never).
    /// Each step is read by [`spans`] (the ball's reach taken at the
    /// step's lower end, [`run_on`] to it plus the ball radius) over the
    /// sheet its axis stretch sweeps; a step whose ends hold different
    /// poses (the controller blends them, `pose_at`) is read in pieces,
    /// each under the pose at its start and charged the farthest any
    /// point of the span moves as the pose blends on to the piece's end:
    /// the whole step first, each piece that comes short halved, until
    /// the pieces are as short as keep that charge within the tolerance.
    /// On a step that ends on `join`, a facet may come as near as the
    /// join itself stands to it, never nearer; every other facet is read
    /// at the full radius.
    pub(in crate::multiaxis) fn read(
        &self,
        rho: &dyn Fn(Point3) -> Option<f64>,
        chain: &[(Point3, [f64; 3])],
        hop: f64,
        join: Option<Point3>,
    ) -> Result<(), Unproved> {
        let off_axis = || -> Unproved { ("", "the lead circle crosses the axis line".into()) };
        let r = self.r;
        for w in chain.windows(2) {
            let ((c0, p0), (c1, p1)) = (w[0], w[1]);
            let at = rho(c0).ok_or_else(off_axis)?.min(rho(c1).ok_or_else(off_axis)?);
            let sp = run_on(spans(r, self.s, self.cutter, hop - at), (hop - at).max(0.0) + r);
            let reach = r + sp.iter().map(|x| x.0.0.abs().max(x.0.1.abs())).fold(0.0, f64::max);
            let turn = norm(pt(p1) - pt(p0));
            let k = if turn > 0.0 { ((reach * turn / self.tol.max(1e-3)).ceil()).clamp(1.0, 4096.0) as usize } else { 1 };
            let tips = (add(c0, scale(pt(p0), -r)), add(c1, scale(pt(p1), -r)));
            let step = Step { col: self, sp: &sp, tips, poses: (p0, p1), at, join: join.filter(|&j| c0 == j || c1 == j) };
            step.piece((0.0, 1.0), k.next_power_of_two().trailing_zeros(), None)?;
        }
        Ok(())
    }
}

/// One step of a lead as [`Column::read`] reads it: the spans, the tips
/// and poses at its ends, the lower end's distance from the axis line,
/// the join when the step ends on it.
struct Step<'a, 'c> {
    col: &'a Column<'c>,
    sp: &'a [Span],
    tips: (Point3, Point3),
    poses: ([f64; 3], [f64; 3]),
    at: f64,
    join: Option<Point3>,
}

impl Step<'_, '_> {
    /// The read of the stretch `u` of the step's pose blend; `depth` the
    /// halvings left, `ids` each span's faces left by the parent's screen.
    fn piece(&self, (u0, u1): (f64, f64), depth: u32, ids: Option<&[Vec<u32>]>) -> Result<(), Unproved> {
        let (r, (p0, p1), (t0, t1)) = (self.col.r, self.poses, self.tips);
        let (Some(q0), Some(q1)) = (pose_at(p0, p1, u0), pose_at(p0, p1, u1)) else {
            return Err(("", "the tool turns its pose half round beside the lead".into()));
        };
        let up = pt(q0);
        let along = |u: f64| add(add(t0, scale(t1 - t0, u)), scale(up, r));
        let (a, b) = (along(u0), along(u1));
        let drift = norm(pt(q1) - up);
        // Each span's sheet and charge under this piece's held pose.
        let read = |&(span, rad, _): &Span| {
            let pad = (r + span.0.abs().max(span.1.abs())) * drift;
            (sheet(a, b, up, span), pad, rad - TOUCH + pad)
        };
        let mut miss = None;
        for (i, s) in self.sp.iter().enumerate() {
            let (c, pad, need) = read(s);
            // The join's own stretch, read under the same held pose `up` as the piece.
            let at_join = self.join.map(|j| sheet(j, j, up, s.0));
            // The plane the span's foot sweeps, lowered by the blend: the
            // axis moves `pad` at most, the foot's rim tilts `rad * drift`;
            // and by the stock to leave, as the grown solid's foot stands.
            let low = a.dot(up).min(b.dot(up)) + s.0.0 - pad - s.1 * drift - TOUCH - self.col.s - self.col.grown;
            let foot = (s.0.0 > 1e-9).then_some((up, low));
            let got = short(&c, self.col.model, need, (at_join.as_ref().map(|j| (j, pad)), foot), ids.map(|v| &v[i][..]));
            if let Some(got) = got {
                miss = Some((s, got));
                break;
            }
        }
        let Some((&(_, rad, what), got)) = miss else { return Ok(()) };
        if depth == 0 {
            let at = self.at;
            return Err((
                what,
                format!(
                    "the tool's {what} above it comes {:.4} mm from the part at R {at:.3} mm, inside its {rad:.3} mm \
                     radius - a face overhangs the lead",
                    got.max(0.0)
                ),
            ));
        }
        // Each half's sheet stands within `pad` of this one, its charge
        // within this one's: a box screen `pad` wider keeps every face it reads.
        let next: Vec<Vec<u32>> = self
            .sp
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let (c, pad, need) = read(s);
                screen(&c, self.col.model, need + pad + 1e-6, ids.map(|v| &v[i][..]))
            })
            .collect();
        let m = 0.5 * (u0 + u1);
        self.piece((u0, m), depth - 1, Some(&next))?;
        self.piece((m, u1), depth - 1, Some(&next))
    }
}
