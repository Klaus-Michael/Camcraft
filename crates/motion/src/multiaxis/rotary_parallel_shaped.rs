//! Rotary Parallel with a flat end mill or a bull nose (#7523, slice 1).
//!
//! The kind plans its passes as BALL CENTRES (the swarf raster laid
//! along the axis, [`super::rotary_parallel_over_stated`]) and stands
//! the tool on the radial through each centre. A flat or bull-nose
//! cutter on that radial does not touch where the ball touches: on a
//! taper its rim rests on the high side, so the ball's tip would put
//! the flat face into the part - a silent gouge. Here every point the
//! ball program states is SEATED for the real cutter: it stays on the
//! radial line through its ball centre (the same station and azimuth,
//! the same pose) and moves out along that line by the cutter's drop
//! ([`super::rotary_shaped_drop`]) until no part of the cutter is
//! inside the mesh. A point already clear stays where it is; nothing
//! moves in. The tip the post writes then puts the contact - the face,
//! the rim or the corner, wherever the drop found it - on the surface.
//!
//! Between seated points a cut is split until it is PROVED never to
//! carry the cutter deeper than [`DEPTH`] or the chord budget, if
//! smaller, inside the part, and, between two points in contact, its middle stands no
//! further than the chord budget from the seated middle. The proof is
//! the sibling module's ([`super::rotary_parallel_shaped_march`]): a move
//! that turns little is read as swept cutters, any other is sampled so
//! densely that no point of the cutter moves between samples further than
//! the margin the sample proved. Where the seat JUMPS (the face reaching an
//! end face or a shoulder) no split converges: the piece left is cut as
//! a step, out along the lower end's radial, then across. A rapid is
//! proved the same way to stay wholly clear of the part, or refused by
//! name. The verifier sweeps the real cutter over the result (law (f),
//! `verify::posed_gouge`).
//!
//! What this slice does not prove for a flat or bull-nose tool is
//! refused by name before any planning: a part that is not round (the
//! wrap passes), a stock to leave, "Do not touch" items, a lead or lag
//! angle, picked faces, a radial Top/Bottom band, stock held past an
//! end of the model, and ramped entries.
//!
//! Provenance: drop-cutter seating along the tool axis from public CAM
//! literature; our own composition on this codebase's ball ladder. No
//! vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::finishing3d::Finish3DParams;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::radial::RadialHeights;
use super::retip::{along, radial_at, UP};
use super::rotary_parallel_shaped_refuse::{no_as, refuse};
pub use super::rotary_parallel_shaped_refuse::ShapedOptions;
use super::rotary_parallel_shaped_march::RADIAL;
use super::rotary_shaped_drop::{ShapedCutter, ShapedDrop};
use super::rotary_shaped_geom::{dist, lerp, p3, part_rho, perp};
use super::tilt::AxisControl;

pub(super) const KIND: &str = "Rotary Parallel";
/// The deepest split of one piece of a cut.
const MAX_DEPTH: u32 = 14;
/// The least depth a bull nose's proof is asked for, mm.
const LEAST: f64 = 2e-4;
/// The most moves a seated program may hold.
const MAX_MOVES: usize = 4_000_000;
/// The ball moves seated between two readings of that count.
const BLOCK: usize = 8192;
/// The deepest the proved moves may carry the cutter inside the part,
/// mm. It is this module's own limit, not the verifier's: law (f) allows a
/// gouge as deep as the operation's tolerance, so at a wide tolerance it
/// would not see a cut this proof let through. The part of a small
/// tolerance it leaves is for a model coarser than its surface.
const DEPTH: f64 = 0.002;

/// [`super::rotary_parallel_over_stated`] cut with the flat or bull-nose
/// `cut` (the params' `tool_diameter` is its diameter): the ball program,
/// every point seated for the real cutter. The options this slice does
/// not prove are refused by name first.
#[allow(clippy::too_many_arguments)]
pub fn rotary_parallel_shaped(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    picked: Option<&[Triangle]>,
    ax: Axis,
    p: &Finish3DParams,
    c: &AxisControl,
    radial: RadialHeights,
    (cut, o): (&ShapedCutter, ShapedOptions),
) -> Result<Toolpath, GenError> {
    if (cut.radius - p.tool_diameter * 0.5).abs() > 1e-9 {
        return Err(GenError::Invalid(format!("{KIND}: the cutter radius {} is not the planned tool's", cut.radius)));
    }
    refuse(cut, facets, stock, picked, &ax, p, c, (&radial, &o))?;
    let budget = p.chord_tolerance.filter(|t| t.is_finite() && *t > 0.0).unwrap_or(0.25 * p.tolerance);
    if !(budget.is_finite() && budget > 0.0) {
        return Err(GenError::Invalid(format!("{KIND}: the chord budget {budget} is not a positive length")));
    }
    let ball = super::rotary_parallel_over_stated(facets, stock, None, ax, p, c, radial)?;
    let drop = ShapedDrop::new(facets, &ax, cut)?;
    let seat = Seat { drop: &drop, ax: &ax, r: cut.radius, budget, cut, rho: part_rho(facets, &ax), depth: proof_depth(cut, p.tolerance, budget), kind: KIND, law: None };
    let mut out = seat.path(&ball)?;
    // A turn past the letters' pole is cut there, so the controller walks
    // the circle the seat proved (#8171, `rotary_shaped_letters`).
    out.moves = super::rotary_shaped_letters::split_at_poles(out.moves)?;
    out.notes.push(format!(
        "{KIND}: cut with {} (diameter {:.3}, corner {:.3}) - each point of the ball passes is moved out along its \
         radial until the real cutter rests on the part; the rest it leaves is not measured yet, so the program cannot be posted",
        cut.name(),
        2.0 * cut.radius,
        cut.corner
    ));
    Ok(out)
}

/// The depth the proof allows `cut` at the operation's `tolerance`. A bull
/// nose's bottom rises so gently off its flat that the verifier, which
/// reads a gouge ACROSS the cutter from the tolerance `t` up, sees a cut
/// `d` deep as `d` times the corner over `sqrt(2 t c)`: past half of `t`
/// (the rest is its own swing) it would call a proved cut a gouge.
fn depth_of(cut: &ShapedCutter, tolerance: f64) -> f64 {
    if cut.corner <= 0.0 {
        return DEPTH;
    }
    (0.5 * tolerance * (tolerance / cut.corner).sqrt()).clamp(LEAST, DEPTH)
}

/// The depth a seat proves its moves to: the cutter's at the tolerance,
/// or the chord budget where that is smaller (a tolerance under 0.008 mm
/// with no chord tolerance stated).
pub(super) fn proof_depth(cut: &ShapedCutter, tolerance: f64, budget: f64) -> f64 {
    depth_of(cut, tolerance).min(budget)
}

/// One stated point: its ball centre, the tip emitted for it, and
/// whether the cutter rests on the part there.
#[derive(Clone, Copy, Debug)]
struct Pt {
    c: Point3,
    tip: Point3,
    pose: Point3,
    contact: bool,
}

impl Pt {
    /// The ball program's own point: its tip, not seated.
    fn ball(tip: Point3, pose: Point3, r: f64) -> Self {
        Pt { c: along(tip, [pose.x, pose.y, pose.z], r), tip, pose, contact: false }
    }
}

/// The pose a ball move states.
fn ball_pose(m: &Move) -> Point3 {
    p3(m.axis.unwrap_or(UP))
}

/// A kind's own pose law (#7523 slice 2): the tool axis a ball centre
/// stands under, square to the rotary axis. Rotary Flow's flat-face law
/// (#7380) is one; `None` there is no pose.
pub(super) type PoseLaw<'a> = &'a (dyn Fn(Point3) -> Option<[f64; 3]> + Sync);

pub(super) struct Seat<'a> {
    pub(super) drop: &'a ShapedDrop,
    pub(super) ax: &'a Axis,
    pub(super) r: f64,
    pub(super) budget: f64,
    pub(super) cut: &'a ShapedCutter,
    /// The part's largest radius about the axis.
    pub(super) rho: f64,
    /// The deepest a proved move may carry the cutter into the part.
    pub(super) depth: f64,
    /// The kind named in a refusal.
    pub(super) kind: &'static str,
    /// The pose each ball centre stands under: the radial through it
    /// when `None` (Rotary Parallel), else the kind's own law.
    pub(super) law: Option<PoseLaw<'a>>,
}

impl Seat<'_> {
    /// The pose at the ball centre `c` - the radial, or the kind's law -
    /// refused on the axis line.
    fn radial(&self, i: usize, c: Point3) -> Result<Point3, GenError> {
        self.law.map_or_else(|| radial_at(self.ax, c), |law| law(c)).map(p3).ok_or_else(|| {
            GenError::Invalid(format!("{} with {}: move {i} stands on the rotation axis, where no radial exists", self.kind, self.cut.name()))
        })
    }

    /// The point seated for the ball centre `c`: the ball's tip on the
    /// radial, moved out by the cutter's lift when it is inside the part.
    fn at(&self, i: usize, c: Point3) -> Result<Pt, GenError> {
        let n = self.radial(i, c)?;
        let ball_tip = along(c, [n.x, n.y, n.z], -self.r);
        let lift = self.drop.lift_over(ball_tip, n, -self.budget)?;
        let t = lift.map_or(0.0, |l| l.max(0.0));
        Ok(Pt { c, tip: along(ball_tip, [n.x, n.y, n.z], t), pose: n, contact: lift.is_some() })
    }

    /// The seated program of the posed ball program `ball`. Where a move
    /// ends depends on that ball move only, so the ends are seated first
    /// and the moves between them then stand alone: both run as parts
    /// ([`crate::parallel`]), each move one cancel point and progress step.
    pub(super) fn path(&self, ball: &Toolpath) -> Result<Toolpath, GenError> {
        crate::progress::expect(ball.moves.len());
        let index: Vec<usize> = (0..ball.moves.len()).collect();
        let ends = crate::parallel::map_parts(&index, |&i| {
            crate::cancel::check_every(i, 63)?;
            self.end(i, &ball.moves[i])
        })?;
        let mut moves: Vec<Move> = Vec::with_capacity(ball.moves.len() * 2);
        for block in index.chunks(BLOCK) {
            let parts = crate::parallel::map_parts(block, |&i| {
                crate::cancel::check()?;
                let m = &ball.moves[i];
                let from = i.checked_sub(1).map_or_else(|| Pt::ball(m.from, ball_pose(m), self.r), |k| ends[k]);
                self.along(i, m, from, ends[i])
            })?;
            for (&i, pts) in block.iter().zip(parts) {
                let m = ball.moves[i];
                let mut from = moves.last().map_or(m.from, |l| l.to);
                if m.kind == MoveKind::Rapid {
                    moves.push(Move { from, ..m });
                    continue;
                }
                // A point at the same tip with a new pose is a turn in
                // place, proved as such: it is kept as a move of its own,
                // or the next move would turn while it travels, unproved.
                let mut held = moves.last().and_then(|l| l.axis).map_or_else(|| ball_pose(&m), p3);
                for q in pts {
                    let still = dist(q.tip, from) <= 1e-12;
                    if still && dist(q.pose, held) <= RADIAL {
                        continue;
                    }
                    let to = if still { from } else { q.tip };
                    moves.push(Move { from, to, axis: Some([q.pose.x, q.pose.y, q.pose.z]), ..m });
                    (from, held) = (to, q.pose);
                }
            }
            if moves.len() > MAX_MOVES {
                return Err(GenError::Invalid(format!("{} with {}: the seated program passes {MAX_MOVES} moves", self.kind, self.cut.name())));
            }
        }
        let mut out = ball.clone();
        out.moves = moves;
        Ok(out)
    }

    /// Where the ball move `m` ends: a rapid at its own tip, a cut at the
    /// seat of its ball centre.
    fn end(&self, i: usize, m: &Move) -> Result<Pt, GenError> {
        if m.arc.is_some() {
            return Err(GenError::Invalid(format!("{}: move {i} is an arc - the posed ball program states chords only", self.kind)));
        }
        let own = Pt::ball(m.to, ball_pose(m), self.r);
        if m.kind == MoveKind::Rapid {
            return Ok(own);
        }
        if dist(own.pose, self.radial(i, own.c)?) > RADIAL {
            return Err(no_as(self.kind, self.cut, "a cut pose off the radial", "set lead and lag to 0"));
        }
        self.at(i, own.c)
    }

    /// The proved points of the ball move `m` after `start`, up to its end
    /// `last`; none for a rapid, which is proved clear as it stands.
    fn along(&self, i: usize, m: &Move, start: Pt, last: Pt) -> Result<Vec<Pt>, GenError> {
        let mut pts = Vec::new();
        if m.kind == MoveKind::Rapid {
            self.clear_rapid(i, &start, (last.tip, last.pose))?;
            return Ok(pts);
        }
        // Along one radial (a plunge, a lift) every point over the seat
        // is clear: no split ahead of the chord check.
        let (d, pose) = (last.c - start.c, last.pose);
        let along_ray = dist(d, Point3::new(pose.x * d.dot(pose), pose.y * d.dot(pose), pose.z * d.dot(pose))) <= 1e-9;
        let n = if along_ray { 1 } else { (dist(start.c, last.c) / (0.5 * self.r)).ceil().clamp(1.0, 1e6) as usize };
        let mut a = start;
        for k in 1..=n {
            let b = if k == n { last } else { self.at(i, lerp(start.c, last.c, k as f64 / n as f64))? };
            self.piece(i, a, b, 0, &mut pts)?;
            a = b;
        }
        Ok(pts)
    }

    /// Splits the cut `a..b` until its chord is proved (`march`) and,
    /// between two points in contact, its middle stands within the
    /// budget of the seated middle; pushes the points after `a`.
    fn piece(&self, i: usize, a: Pt, b: Pt, depth: u32, out: &mut Vec<Pt>) -> Result<(), GenError> {
        let m = self.at(i, lerp(a.c, b.c, 0.5))?;
        let off = a.contact && b.contact && dist(lerp(a.tip, b.tip, 0.5), m.tip) > self.budget;
        if !off && self.march((a.tip, a.pose), (b.tip, b.pose), 0.0)? {
            out.push(b);
            return Ok(());
        }
        if depth >= MAX_DEPTH {
            return self.step(i, a, b, out);
        }
        self.piece(i, a, m, depth + 1, out)?;
        self.piece(i, m, b, depth + 1, out)
    }

    /// A cut too short to split further that is still not proved: the
    /// seat jumps across it (the face reaching a shoulder or an end
    /// face). It is cut as a step: out along the lower end's own radial
    /// to the higher end's radius (clear: every height over a seat is
    /// clear), then across at that radius, which must be proved - or the
    /// move is refused by name.
    fn step(&self, i: usize, a: Pt, b: Pt, out: &mut Vec<Pt>) -> Result<(), GenError> {
        // Heights along each end's own pose: a tip past the axis (the ball
        // rolled over an end face) stands at a negative one.
        let height = |p: Pt| perp(self.ax, p.tip).dot(p.pose);
        let rise = height(b) - height(a);
        let up = |p: Pt, by: f64| Pt { tip: along(p.tip, [p.pose.x, p.pose.y, p.pose.z], by), contact: false, ..p };
        let (corner, leg) = if rise >= 0.0 { (up(a, rise), (up(a, rise), b)) } else { (up(b, -rise), (a, up(b, -rise))) };
        if !rise.is_finite() || !self.march((leg.0.tip, leg.0.pose), (leg.1.tip, leg.1.pose), 0.0)? {
            let at = lerp(a.tip, b.tip, 0.5);
            return Err(GenError::Invalid(format!(
                "{} with {}: move {i} cannot be followed within the {:.4} mm chord budget near ({:.3}, {:.3}, {:.3})",
                self.kind,
                self.cut.name(),
                self.budget,
                at.x,
                at.y,
                at.z
            )));
        }
        out.push(corner);
        out.push(b);
        Ok(())
    }

    /// Refuses the rapid `start..to` (its pose turning from the one held
    /// to `pose`) unless it is proved clear of the part: along one radial
    /// between two clear ends, or the real cutter at each sample grown by
    /// the step to the next.
    fn clear_rapid(&self, i: usize, start: &Pt, (to, pose): (Point3, Point3)) -> Result<(), GenError> {
        // Along one radial, between two clear ends: every height over a
        // seat is clear (a lift off the part, an approach to it).
        let d = to - start.tip;
        let on_ray = dist(start.pose, pose) <= RADIAL && dist(d, Point3::new(pose.x * d.dot(pose), pose.y * d.dot(pose), pose.z * d.dot(pose))) <= 1e-9;
        if on_ray && self.drop.clear_by(start.tip, pose, 0.0)? && self.drop.clear_by(to, pose, 0.0)? {
            return Ok(());
        }
        if self.march((start.tip, start.pose), (to, pose), self.depth)? {
            return Ok(());
        }
        Err(GenError::Invalid(format!(
            "{} with {}: the rapid of move {i} would carry the cutter into the part between ({:.3}, {:.3}, {:.3}) and ({:.3}, {:.3}, {:.3})",
            self.kind,
            self.cut.name(),
            start.tip.x,
            start.tip.y,
            start.tip.z,
            to.x,
            to.y,
            to.z
        )))
    }
}

#[cfg(test)]
#[path = "rotary_parallel_shaped_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rotary_parallel_shaped_proof_tests.rs"]
mod proof_tests;

#[cfg(test)]
#[path = "rotary_parallel_shaped_letters_tests.rs"]
mod letters_tests;
