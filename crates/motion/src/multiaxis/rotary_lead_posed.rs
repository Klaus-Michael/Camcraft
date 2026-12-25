//! The tangential lead of the posed rotary twins (#7479 slice A): Rotary
//! Parallel and Rotary Contour, on the shared lead law of `rotary_lead`
//! (#6762).
//!
//! The twins' links are radial by construction (M13.8: `rotary_links`,
//! `radial::radial_relink_z`). A pass is entered by a plunge along the
//! station radial, and left by a feed retract along it (then the index
//! rapids) or by the exit rapid along it. This hook reads the POSED world
//! path - every move carries the pose the post will write - and recovers
//! each ball centre by the pivot law (`centre = tip + r * pose`, `retip`).
//! - Where a radial plunge lands on a pass, the plunge stops `2 * radius`
//!   off the pass start, and the half circle of `rotary_lead::half_circle`
//!   carries the tool onto the pass, tangent to it.
//! - Where a pass ends in a radial lift, the mirrored half circle leaves
//!   the pass, tangent to it, and the lift goes on from the circle's top.
//!
//! The tool holds one pose through each lead: the first cut move's pose
//! on a lead-in, the last cut move's pose on a lead-out. So the rotary
//! axis does not turn during a lead.
//!
//! Every lead is read by the swept-ball law that `prove_path` reads
//! (`rotary_lead::prove`). The chain it reads is the one that is posted:
//! the cylinder point the tool comes from and the circle, or the circle
//! and the point the lift rises to. The circle's one chord that ends on
//! the pass may come as near the part as the pass itself stands there,
//! never nearer. Every point of the circle must stand at or under that
//! cylinder, and the tool standing at each point under the held pose -
//! the ball out to that cylinder, then the real shank and holder bands,
//! each at its own radius - keeps off the part (the Rotary Guided leads'
//! column law, #6762, read with the real tool). With a stock to leave
//! `s` (#7477) the ball, the shank and the holder are each read grown by
//! `s` (the `rotary_leave` keep-out's law). With "Do not touch" items
//! (#7407) each lead is read against them too ([`items`]). The circle is
//! tangent to the pass's slope at the join, read through three stations,
//! so it does not run back inside a ring. A lead that is not proven
//! is not written: the pass keeps its plunge or its lift, and a note names
//! the pass and the reason. With the lead off, the path comes back
//! untouched, bit for bit.
//!
//! Provenance: the half-circle tangential lead of 2D contouring (this
//! codebase's own `Lead::Tangential`), set into the plane of the pass
//! tangent and the radial of 4-axis rotary milling from general machining
//! practice; our own composition. No vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use camcraft_sim::verify::{AvoidSpec, Cutter};

use super::axis::Axis;
use super::entry_ramp::boxes;
use super::retip::radial_at;
use super::rotary_flow_guard::seg_clearance;
use super::rotary_flow_guard_sweep::axis_drift;
use super::rotary_flow_pass::TOUCH;
use super::rotary_lead::{add, half_circle, scale, RotaryLead};

#[path = "rotary_lead_posed_column.rs"]
mod column;
#[path = "rotary_lead_posed_items.rs"]
mod items;
#[path = "rotary_lead_posed_tangent.rs"]
mod tangent;
#[cfg(test)]
#[path = "rotary_lead_posed_tests.rs"]
mod tests;
use tangent::tangent;

/// How far off its station radial a link may run, as a share of its
/// length, and still read as the radial plunge or lift: the relinks
/// build it exactly, so only the pivot law's float noise is allowed.
const RADIAL_SLACK: f64 = 1e-6;
/// The upright pose of a move that states none (`retip`'s own default).
const UP: [f64; 3] = [0.0, 0.0, 1.0];

/// The posed rotary path `path` with the tangential `lead` written where
/// it is proven, or the path untouched with the lead off. `facets` is the
/// part the leads are proven against, `ax` the line the path turns about,
/// `(r, s, cutter)` the ball radius, the stock to leave the leads keep
/// (0: none) and the tool the stack laws judge (its shank and holder
/// bands) and `tol` the chord tolerance of the circles. `kind` names the
/// notes. A radius or a stock to leave that does not read is refused.
pub fn rotary_lead_posed(path: Toolpath, facets: &[Triangle], ax: &Axis, tool: (f64, f64, &Cutter), lead: RotaryLead, tol: f64, kind: &'static str) -> Result<Toolpath, GenError> {
    rotary_lead_posed_avoiding(path, (facets, None), ax, tool, lead, tol, kind)
}

/// [`rotary_lead_posed`] with each lead also kept clear of the "Do not
/// touch" items `avoid` (#7407): a lead that comes within the clearance
/// of one is not written, by name, and its pass keeps its plunge or lift.
pub fn rotary_lead_posed_avoiding(
    mut path: Toolpath,
    (facets, avoid): (&[Triangle], Option<&AvoidSpec>),
    ax: &Axis,
    (r, s, cutter): (f64, f64, &Cutter),
    lead: RotaryLead,
    tol: f64,
    kind: &'static str,
) -> Result<Toolpath, GenError> {
    let Some(radius) = lead.radius() else {
        return Ok(path);
    };
    lead.validate(kind)?;
    if !(r.is_finite() && r > 0.0 && s.is_finite() && s >= 0.0) {
        return Err(GenError::Invalid(format!(
            "{kind}: the tangential lead needs a ball radius above 0 mm and a stock to leave of 0 or more mm, not {r} and {s}"
        )));
    }
    if path.moves.iter().any(|m| m.arc.is_some()) || !path.cycles.is_empty() || !path.comps.is_empty() {
        path.notes.push(format!(
            "{kind}: no tangential lead is written - the path holds arcs, cycles or compensated spans that the lead does not read"
        ));
        return Ok(path);
    }
    let bx = boxes(facets);
    let grown = if s > 0.0 { format!(" (the ball read grown by the {s:.3} mm stock to leave)") } else { String::new() };
    let mut p = Plan { ax, r, g: r + s, grown, cutter, avoid, radius, tol, model: (facets, &bx), kind, said: Vec::new(), written: (0, 0) };
    let ms = std::mem::take(&mut path.moves);
    let mut out: Vec<Move> = Vec::with_capacity(ms.len());
    let mut pass = 0usize;
    for (i, m) in ms.iter().enumerate() {
        let next = ms.get(i + 1);
        if m.kind == MoveKind::Feed && (i == 0 || ms[i - 1].kind != MoveKind::Feed) {
            pass += 1;
        }
        if m.kind == MoveKind::Plunge && i > 0 && next.is_some_and(|n| n.kind == MoveKind::Feed) {
            match p.lead_in(&ms, i) {
                Ok((pts, pose)) => {
                    p.written.0 += 1;
                    let tips: Vec<Point3> = pts.iter().map(|&c| tip(c, pose, r)).collect();
                    let cut = next.and_then(|n| n.feed);
                    for (j, &t) in tips.iter().enumerate() {
                        let (k, feed) = if j == 0 { (MoveKind::Plunge, m.feed) } else { (MoveKind::Feed, cut) };
                        push(&mut out, Move { axis: Some(pose), ..Move::new(k, t, t, feed) });
                    }
                    continue;
                }
                Err(why) => p.refused(pass + 1, "in", "plunge", &why),
            }
        }
        push(&mut out, *m);
        if p.is_cut_end(&ms, i) {
            match p.lead_out(&ms, i) {
                Ok((pts, pose)) => {
                    p.written.1 += 1;
                    for &c in &pts {
                        let t = tip(c, pose, r);
                        push(&mut out, Move { axis: Some(pose), ..Move::new(MoveKind::Feed, t, t, m.feed) });
                    }
                }
                Err(why) => p.refused(pass, "out", "lift", &why),
            }
        }
    }
    path.moves = out;
    path.notes.extend(p.said);
    path.notes.push(format!(
        "{kind}: tangential leads of {radius:.3} mm radius - {} lead-ins and {} lead-outs written",
        p.written.0, p.written.1
    ));
    Ok(path)
}

/// Push `m`, its start chained onto the move before it: an untouched
/// move keeps its own start, bit for bit, since the chain already met it.
fn push(out: &mut Vec<Move>, mut m: Move) {
    if let Some(last) = out.last() {
        m.from = last.to;
    }
    out.push(m);
}

fn pose_of(m: &Move) -> [f64; 3] {
    m.axis.unwrap_or(UP)
}

fn pt(a: [f64; 3]) -> Point3 {
    Point3::new(a[0], a[1], a[2])
}

/// The ball centre at the end of `m` (the pivot law).
fn centre(m: &Move, r: f64) -> Point3 {
    add(m.to, scale(pt(pose_of(m)), r))
}

/// The tip of the ball at `c` under `pose`.
fn tip(c: Point3, pose: [f64; 3], r: f64) -> Point3 {
    add(c, scale(pt(pose), -r))
}

struct Plan<'a> {
    ax: &'a Axis,
    r: f64,
    /// The ball the proofs read: `r` grown by the stock to leave (#7477).
    g: f64,
    /// The note words of a refusal that the grown ball made ("" at s = 0).
    grown: String,
    cutter: &'a Cutter,
    /// The "Do not touch" items each lead keeps clear of (#7407).
    avoid: Option<&'a AvoidSpec>,
    radius: f64,
    tol: f64,
    model: (&'a [Triangle], &'a [[f64; 6]]),
    kind: &'static str,
    /// The notes this hook writes, each an information note: a lead left
    /// out keeps its pass's plunge or lift, so no coverage is lost.
    said: Vec<String>,
    written: (usize, usize),
}

impl Plan<'_> {
    /// The distance of `q` from the axis line.
    fn rho(&self, q: Point3) -> f64 {
        let d = q - self.ax.origin;
        let s = d.dot(self.ax.dir);
        let n = d - scale(self.ax.dir, s);
        n.dot(n).sqrt()
    }

    /// Whether the move from centre `low` out to centre `high` runs along
    /// the station radial at `low`, outward.
    fn radial(&self, low: Point3, high: Point3) -> bool {
        let Some(n) = radial_at(self.ax, low) else { return false };
        let d = high - low;
        let l = d.dot(d).sqrt();
        let along = d.dot(pt(n));
        let off = d - scale(pt(n), along);
        l.is_finite() && l > 1e-9 && along > 0.0 && off.dot(off).sqrt() <= RADIAL_SLACK * l + 1e-9
    }

    /// The circle `pts` stands at or under the cylinder through `top`.
    fn fits(&self, pts: &[Point3], top: Point3) -> Result<(), String> {
        let cap = self.rho(top);
        for &q in pts {
            let rho = self.rho(q);
            if rho.is_nan() || rho > cap + 1e-9 {
                return Err(format!(
                    "a {:.3} mm radius rises to R {rho:.3} mm, over the cylinder at R {cap:.3} mm that the tool \
                     links on - the radius does not fit under it",
                    self.radius
                ));
            }
        }
        Ok(())
    }

    /// The lead-in that replaces the plunge `ms[i]` onto the pass that
    /// starts with `ms[i + 1]`: its ball centres (the first is where the
    /// plunge stops, the last the pass start) and the pose held.
    fn lead_in(&self, ms: &[Move], i: usize) -> Result<(Vec<Point3>, [f64; 3]), String> {
        let (above, plunge, first) = (&ms[i - 1], &ms[i], ms.get(i + 1).ok_or("the pass holds no cut move")?);
        let (top, join, c1) = (centre(above, self.r), centre(plunge, self.r), centre(first, self.r));
        // A radial feed retract after a one-move pass is a link, not a station.
        let c2 = ms.get(i + 2).filter(|m| m.kind == MoveKind::Feed && !self.is_retract(ms, i + 2)).map(|m| centre(m, self.r));
        if !self.radial(join, top) {
            return Err("the plunge does not run along the station radial".into());
        }
        let pose = first.axis.ok_or("the pass states no pose at its start")?;
        let n = radial_at(self.ax, join).ok_or("the pass start stands on the axis line")?;
        let pts = half_circle(join, tangent(join, c1, c2), n, self.radius, self.tol, true)?;
        self.fits(&pts, top)?;
        let mut chain = Vec::with_capacity(pts.len() + 1);
        chain.push((top, pose_of(above)));
        chain.extend(pts.iter().map(|&q| (q, pose)));
        self.prove(&chain, join)?;
        self.column(&chain, top, join)?;
        items::clear(self.avoid, above, pts.iter().map(|&q| (tip(q, pose, self.r), pose)), None)?;
        Ok((pts, pose))
    }

    /// Whether `ms[i]` is the last cut move of a pass that a lift leaves:
    /// a cut feed followed by a radial feed retract and a rapid, or by the
    /// radial exit rapid.
    fn is_cut_end(&self, ms: &[Move], i: usize) -> bool {
        let (Some(m), Some(lift)) = (ms.get(i), ms.get(i + 1)) else { return false };
        if m.kind != MoveKind::Feed || i == 0 {
            return false;
        }
        // A cut move that reads as the feed retract is a link, not a cut.
        if self.is_retract(ms, i) {
            return false;
        }
        lift.kind == MoveKind::Rapid || self.is_retract(ms, i + 1)
    }

    /// Whether `ms[k]` is the feed retract: a feed radially out from the
    /// move before it, then a rapid.
    fn is_retract(&self, ms: &[Move], k: usize) -> bool {
        k > 0
            && ms.get(k).is_some_and(|m| m.kind == MoveKind::Feed)
            && ms.get(k + 1).is_some_and(|n| n.kind == MoveKind::Rapid)
            && self.radial(centre(&ms[k - 1], self.r), centre(&ms[k], self.r))
    }

    /// The lead-out off the pass that ends with `ms[i]`, before the lift
    /// `ms[i + 1]`: its ball centres (the join not listed) and the pose.
    fn lead_out(&self, ms: &[Move], i: usize) -> Result<(Vec<Point3>, [f64; 3]), String> {
        let (last, lift) = (&ms[i], ms.get(i + 1).ok_or("the pass is not lifted")?);
        let (prev, join, top) = (centre(&ms[i - 1], self.r), centre(last, self.r), centre(lift, self.r));
        let prev2 = (i >= 2 && ms[i - 1].kind == MoveKind::Feed).then(|| centre(&ms[i - 2], self.r));
        if !self.radial(join, top) {
            return Err("the lift does not run along the station radial".into());
        }
        let pose = last.axis.ok_or("the pass states no pose at its end")?;
        let n = radial_at(self.ax, join).ok_or("the pass end stands on the axis line")?;
        let pts = half_circle(join, scale(tangent(join, prev, prev2), -1.0), n, self.radius, self.tol, false)?;
        self.fits(&pts, top)?;
        let mut chain = Vec::with_capacity(pts.len() + 2);
        chain.push((join, pose));
        chain.extend(pts.iter().map(|&q| (q, pose)));
        chain.push((top, pose_of(lift)));
        self.prove(&chain, join)?;
        self.column(&chain, top, join)?;
        items::clear(self.avoid, last, pts.iter().map(|&q| (tip(q, pose, self.r), pose)), Some(lift))?;
        Ok((pts, pose))
    }

    /// The swept-ball read of one lead (`prove_path`'s law, as
    /// `rotary_lead::prove` reads it): each step of `chain` keeps the
    /// ball radius, less the oracle's float allowance, plus the drift of
    /// the pose between its ends, off every facet. The one step that ends
    /// on `join` - the pass's own station, where the ladder already
    /// stands within its tolerance - may come as near as the join itself
    /// does, never nearer. The pass's own chords are not the lead's.
    fn prove(&self, chain: &[(Point3, [f64; 3])], join: Point3) -> Result<(), String> {
        let (facets, bx) = self.model;
        let r = self.g;
        let at_join = seg_clearance(join, join, facets, bx, r + 1.0);
        for w in chain.windows(2) {
            let ((a, pa), (b, pb)) = (w[0], w[1]);
            let mut need = r - TOUCH + axis_drift(pa, pb, r);
            if (a == join || b == join) && at_join.is_finite() {
                need = need.min(at_join - 1e-9);
            }
            let got = seg_clearance(a, b, facets, bx, need + 1e-6);
            if got.is_nan() || got < need {
                return Err(format!(
                    "its swept ball comes {:.4} mm from the part, inside the {r:.3} mm ball radius - it would gouge{}",
                    got.max(0.0), self.grown
                ));
            }
        }
        Ok(())
    }

    fn refused(&mut self, pass: usize, end: &str, keeps: &str, why: &str) {
        self.said.push(format!(
            "{}: pass {pass} keeps its {keeps} - the tangential lead-{end} is not written: {why}",
            self.kind
        ));
    }
}
