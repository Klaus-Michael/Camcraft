//! The STAMP: the pass that reads a finished upright-ball path back
//! into an oriented one (M5.1 stage C). A sphere's envelope is
//! rotation-invariant about its own CENTRE, so the ball ladder a
//! 5-axis finish cuts is exactly the waterline/raster ladder of stage
//! A/B - and what makes it 5-axis is the pose each move holds: at
//! every move whose ball rests on the part, the nearest surface point
//! gives the normal (`d = |c - q| = r` is tangency, read at the BALL
//! CENTRE), the move's own travel gives the tangent, and
//! [`super::tilt::command_axis`] folds lead, lag and the clamp into
//! the direction the spindle must point. Moves whose ball is in air
//! (the hops, the clearances) and level floors hold no lean.
//!
//! The pivot law ([`super::retip`]): the base ladder stores TIPS of an
//! upright ball (finishing3d's convention, and the stream's - the post
//! locates the tool tip), so its centres stand `r` up Z from every
//! point. A pose turns the tool about that centre, never about the
//! tip, so every emitted point is the centre minus `r` along the pose
//! it holds. Keeping the tip and swapping the axis (what this pass did
//! before M13's follow-up) carried every posed ball `r·(a - up)` off
//! the skin it was planned on: most of a radius of air off a wall,
//! and a bite wherever a later upright move inherited the tilt.
//! Two consequences ride along:
//!
//! - **The post keeps the tilt modal.** A move stating nothing runs
//!   under the last pose on the machine, so once a lean has been
//!   stated every later move states its own: a cut the lean the law
//!   gives, or upright `Z` (which the post commands as explicit zero
//!   angles); a rapid the pose it inherits, so a retract lifts the
//!   ball straight off its last contact - the plan's own air path -
//!   instead of swinging the tool upright through that surface.
//! - **Posed arcs are chords.** A tip backed off a turning pose leaves
//!   any circle a G2/G3 could state, so an arc that leans anywhere is
//!   emitted as its chords at `ARC_FIT_TOL`, each end posed fresh; an
//!   arc that stays upright end to end keeps its exact intent.
//!
//! Provenance: the ball-center/axis-pose split and tool-tip (RTCP)
//! programming are standard multi-axis CL practice (tool-axis vectors
//! ride the location words, RS-274/ISO 10791 tradition); written from
//! those published descriptions and our own design notes only.

use crate::cl::{is_vertical, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{GenError, ARC_FIT_TOL};

use super::avoid::{escape_axis, shank_hits_at, Shank};
use super::retip::{along, UP};
use super::stamp_pose::{facet_boxes, pose_law, Mesh, Ruled};
use super::stamp_rise::rise_kind;
use super::stamp_twist;
use super::tilt::AxisControl;

/// The search ceiling shank avoidance tilts within when the control
/// states no cone (`max_tilt_deg: None` = "as far as the geometry
/// asks"): a horizontal spindle is the last pose anyone means, and
/// the cone's own law is a cone, not a plane.
pub(super) const ESCAPE_CAP: f64 = 85.0;

/// Read an upright ball's tip path back as an oriented one: the same
/// BALLS in the same order, each tip re-derived from its centre and
/// the pose it holds. `r` is the ball radius the path was generated
/// with; contact is decided at the centre by the tangent law
/// `|c - q| = r`, with a band that forgives the project's micron
/// lattice and the arc fit, never a whole radius of slack. Facets are
/// scanned with an AABB shell reject. `shank` (M5.1 stage F) is the
/// tool above the ball: where `Some`, a pose whose shank column
/// touches the part tilts to the nearest clear angle inside the cone
/// (about the same centre), and a move no cone angle clears refuses
/// the path by name.
pub(super) fn stamp_axes(
    path: &Toolpath,
    facets: &[Triangle],
    r: f64,
    c: &AxisControl,
    shank: Option<&Shank>,
) -> Result<Toolpath, GenError> {
    stamp_inner(path, facets, r, c, None, shank)
}

/// The same pass with the swarf law: on the facets the ruling
/// analysis marked ruled, the tool lies WITH the blade - its axis is
/// the ruling direction projected into the surface (tangent to the
/// flank, the side-machining contact) - and everywhere else the
/// lean law of stage C holds, second-guessed by the swarf fallback of
/// [`super::stamp_pose`] (a pose under the horizon or in the part
/// carries the ruling; a row no pose clears refuses by name). `dir`
/// is the region's unit XY direction, `ruled` the per-facet verdict
/// of [`super::ruling::analyze`], `tol` the plan's tolerance - the
/// band a station is read as contact to, since the plan's own chords
/// promise nothing tighter. The law tests' door: the swarf kinds enter
/// through [`stamp_axes_twisted`].
#[cfg(test)]
pub(super) fn stamp_axes_ruled(
    path: &Toolpath,
    facets: &[Triangle],
    r: f64,
    c: &AxisControl,
    dir: Point3,
    ruled: &[bool],
    tol: f64,
) -> Result<Toolpath, GenError> {
    stamp_axes_twisted(path, facets, r, c, dir, ruled, &[], tol)
}

/// The swarf law with the TWISTED rulings of #5793: `twist` is the
/// per-facet ruling of [`super::ruling::Field::twist`] (empty where the
/// region holds none - then this is [`stamp_axes_ruled`] exactly).
#[allow(clippy::too_many_arguments)] // the swarf stamp's flat read
pub(super) fn stamp_axes_twisted(
    path: &Toolpath,
    facets: &[Triangle],
    r: f64,
    c: &AxisControl,
    dir: Point3,
    ruled: &[bool],
    twist: &[Option<[f64; 3]>],
    tol: f64,
) -> Result<Toolpath, GenError> {
    if !(tol.is_finite() && tol >= 0.0) {
        return Err(GenError::Invalid(format!(
            "a swarf stamp needs a finite non-negative tolerance, got {tol}"
        )));
    }
    // The ruled reads stay out of stage F: on a ruled facet the tool
    // lies WITH the blade - that direction is stated only with its flank
    // proved in air (#6021), not a free axis to dodge with (RECOMMENDED.md).
    stamp_inner(path, facets, r, c, Some(Ruled { dir, ruled, twist, tol }), None)
}

/// One station of the expanded ladder: a move's end (an arc's chord
/// ends) as the BALL CENTRE the plan put there.
pub(super) struct Station {
    pub(super) kind: MoveKind,
    pub(super) feed: Option<f64>,
    pub(super) from: Point3,
    pub(super) to: Point3,
    /// The base move this station belongs to.
    pub(super) mv: usize,
}

fn stamp_inner(
    path: &Toolpath,
    facets: &[Triangle],
    r: f64,
    c: &AxisControl,
    ruling: Option<Ruled>,
    shank: Option<&Shank>,
) -> Result<Toolpath, GenError> {
    if !path.cycles.is_empty() {
        return Err(GenError::Invalid(
            "a 5-axis stamp cannot re-pose drill cycles".into(),
        ));
    }
    if !(r.is_finite() && r > 0.0) {
        return Err(GenError::Invalid(format!(
            "a 5-axis stamp needs a finite positive ball radius, got {r}"
        )));
    }
    // Micron lattice + float dust, not a radius - or, for a swarf
    // read, the plan's own tolerance (stamp_pose: a ring chord a few
    // hundredths off tangent is contact to the plan, not air).
    let band = (0.01 + 1e-6 * r).max(ruling.map_or(0.0, |rl| rl.tol));
    let boxes = facet_boxes(facets);
    let mesh = Mesh::new(facets, &boxes);
    // The plan's balls: every tip lifted r up Z; arcs at their chords.
    let mut st: Vec<Station> = Vec::with_capacity(path.moves.len());
    for (i, mv) in path.moves.iter().enumerate() {
        let mut ends: Vec<Point3> = match mv.arc {
            Some(_) => mv.segments3(ARC_FIT_TOL).into_iter().map(|(_, e)| e).collect(),
            None => Vec::new(),
        };
        if ends.is_empty() {
            ends.push(mv.to);
        }
        let mut from = along(mv.from, UP, r);
        for e in ends {
            let to = along(e, UP, r);
            st.push(Station { kind: mv.kind, feed: mv.feed, from, to, mv: i });
            from = to;
        }
    }
    // The pose every station holds. `held` is the smoothing memory
    // (stage F): the axis the machine holds entering a station,
    // upright at the home the post wakes at. `leaned` turns true at
    // the first lean and never back: from there on every station
    // states its pose (the modal-tilt law above).
    let mut poses: Vec<Option<[f64; 3]>> = Vec::with_capacity(st.len());
    let mut held = UP;
    let mut leaned = false;
    // The last lean stated (the ruled sign rule's second witness: a
    // ruling is a line, and the end the spindle sits behind is the
    // end it already sat behind - see `ruled_sign`).
    let mut last_lean: Option<[f64; 3]> = None;
    // The kind each station posts as: the plan's own, except a swarf
    // exit rise proved in air under the held lean, which posts as a
    // rapid holding it - and the ball centres of the exit a plan
    // rapid rise takes first, along the contact normal, where the
    // straight rise is not proved (#48, #4315, [`super::stamp_rise`]).
    let (mut kinds, mut vias) = (Vec::with_capacity(st.len()), Vec::with_capacity(st.len()));
    // `air`: the machine is in air entering the station (`in_air` below).
    let (mut k, mut air, room) = (0usize, true, st.len().saturating_mul(2).saturating_add(64));
    while let Some(s) = st.get(k) {
        crate::cancel::check_first_and_every(k, 63)?;
        let (kind, via) = match ruling {
            Some(rl) if leaned => rise_kind(s, &mesh, r, band, rl, held),
            _ => (s.kind, None),
        };
        let lean = match kind {
            MoveKind::Rapid => None,
            // #1015: a station refused hands back the plan before its
            // move - world, as the stamp's input is, not yet posed.
            _ => cut_axis(s, &mesh, r, band, st.get(k + 1..).unwrap_or_default(), c, ruling, shank, held, last_lean)
                .map_err(|e| e.with_ghost_moves(path.moves.get(..s.mv).unwrap_or_default()))?,
        };
        let leans = lean.is_some_and(|a| !is_vertical(&a));
        let pose = match (kind, leaned || leans) {
            (_, false) => lean,
            // A rapid travels under the pose it inherits: the ball
            // leaves its last contact along the axis it cut with and
            // follows the plan's own air path, never swinging upright
            // through the surface it just left.
            (MoveKind::Rapid, true) => Some(held),
            (_, true) => lean.or(Some(UP)),
        };
        // #5793: a twisted cut not proved ON THE WAY to its pose is lifted,
        // or halved inside `room` and posed anew (`stamp_twist::between`).
        let (pose, halves) = ruling.map_or((pose, None), |rl| stamp_twist::between(s, &mesh, r, rl, kind, air, held, pose));
        if let Some(halves) = halves.filter(|_| st.len() < room) {
            drop(st.splice(k..=k, halves));
            continue;
        }
        if leans {
            leaned = true;
            last_lean = pose;
        }
        kinds.push(kind);
        vias.push(via);
        (held, air) = (pose.unwrap_or(UP), kind == MoveKind::Rapid);
        poses.push(pose);
        k += 1;
    }
    // #3300: a path that leans states its pose from its first move. The
    // stations before the first lean hold the upright home, and they
    // say so - the post commands that zero on the opening move, so the
    // control knows its rotaries before the first tilted feed (a feed
    // from an angle it does not know refuses at a stated rotary rate).
    // A path that never leans stays silent, byte for byte as before.
    if leaned {
        for p in poses.iter_mut().filter(|p| p.is_none()) {
            *p = Some(UP);
        }
    }
    // #5793: on a twisted region the ball goes back to the plan's centre.
    let recentre = ruling.is_some_and(|rl| !rl.twist.is_empty());
    super::stamp_emit::emit(path, &st, &poses, &kinds, &vias, r, &super::stamp_emit::Swing::AtTip { recentre })
}

/// The pose one cutting station holds, before and after the shank
/// speaks: None in air and on level floors, the surface normal with
/// lead/lag/clamp folded in wherever the station's ball rests on a
/// facet at its tangent distance. With a `shank` (stage F) a pose that
/// touches is re-aimed by the escape search about the same ball
/// centre; a station nothing inside the cone clears refuses the whole
/// path by name. `seed` is the cone's axis the search tilts around:
/// the contact normal where there is one, vertical wherever the pose
/// is an answer to air or a level floor.
#[allow(clippy::too_many_arguments)] // the stamp's flat read of one station
fn cut_axis(
    s: &Station,
    mesh: &Mesh,
    r: f64,
    band: f64,
    rest: &[Station],
    c: &AxisControl,
    ruling: Option<Ruled>,
    shank: Option<&Shank>,
    held: [f64; 3],
    last_lean: Option<[f64; 3]>,
) -> Result<Option<[f64; 3]>, GenError> {
    let (a0, seed, skip) = pose_law(s, mesh, r, band, rest, c, ruling, held, last_lean)?;
    let Some(sh) = shank.filter(|_| !skip) else {
        return Ok(a0);
    };
    let a = a0.unwrap_or(UP);
    if !shank_hits_at(s.to, a, r, sh, mesh.facets, mesh.boxes) {
        return Ok(a0);
    }
    let cone = c.max_tilt_deg.unwrap_or(ESCAPE_CAP).min(ESCAPE_CAP);
    match escape_axis(s.to, a, seed, held, cone, r, sh, mesh.facets, mesh.boxes) {
        Some(b) => Ok(Some(b)),
        None => Err(GenError::Invalid(format!(
            "the shank of the tool touches the part at move {} of the posed path, and no \
             pose inside the max-tilt cone ({cone:.0} deg) clears it - widen the cone, \
             shorten the tool, or turn shank avoidance off",
            s.mv
        ))),
    }
}

// The stamp-level law tests live in `super::stamp_tests` (the AGENTS
// 400-line seam, crossed by moving the test module, not by trimming a
// law comment).
