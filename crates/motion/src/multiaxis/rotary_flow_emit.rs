//! The world exit of the Rotary Flow kernel (#2824): the ball-center
//! passes the pass module chorded, posed and emitted as the stream's
//! records. Every point is a TOOL TIP (the pivot law, `retip`: a
//! pose turned about the tip carries the ball off the skin it was
//! planned against), every cut move is posed by the lean law on the
//! radial at its own ball center (`tilt`, the rotary twins' own
//! law), rapids travel under the radial they inherit (the post keeps
//! the tilt modal), and the links are rebuilt radially like the
//! rotary twins' (`rotary_links`): a feed retract along the radial to
//! the hop cylinder, an index chorded on that cylinder the short way
//! round, a plunge along the next pass's own radial. The program
//! opens on the clearance pose above its first cut (M13.8) and exits
//! the same way.
//!
//! The cylinders are named in BALL-CENTER radii about the stated
//! axis (the hop and clearance of the params): every link point is
//! a center pushed straight out along its own radial, so the tool
//! never swings sideways through the band it just cut.
//!
//! With a lateral shift (#6037, `rotary_flow_frame`) "the radial" of
//! a centre is its STATION radial `u(th)`: the tool axis stays
//! parallel to it, the centre `d` to its side. The cylinders keep
//! their radial-component reading; the index chords on the centre's
//! true circle, `hypot(cyl, d)` about the axis. Over a flat face of
//! the part (#7344) it is the flat-face law (`rotary_flow_flat`).
//!
//! Provenance: radial retract / angular index / radial infeed
//! linking of 4-axis rotary milling from general machining practice
//! (`rotary_links` states the star-shaped argument); our own
//! composition. No vendor material consulted.

use crate::cl::{ArcPlane, MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::{ARC_FIT_TOL, GenError};

use super::axis::Axis;
use super::retip::tip_of;
use super::rotary_flow_frame::{cyl_of, law_posed, station, tool_axis, turn_radius};
use super::rotary_flow_unwrap::{Basis, TAU};
use super::tilt::AxisControl;

mod exit;
mod finish;
mod keep;
mod lead;
mod pose;

pub(super) use lead::{LeadRead, Rise};

/// Chord cap of one cylinder index (`rotary_links`' own clamp).
const INDEX_CHORDS: usize = 8192;
/// Half of the short-way unwrapping constant, spelled once.
const PI: f64 = std::f64::consts::PI;

/// The kernel's builder state: one program, opened once, linked
/// through every band.
pub(super) struct Emitter<'a> {
    ax: &'a Axis,
    basis: &'a Basis,
    c: &'a AxisControl,
    r: f64,
    /// Ball-center radius of the clearance cylinder.
    clear: f64,
    /// The raw stock's largest radius about the axis (#6323), if stated.
    stock: Option<f64>,
    feed: f64,
    plunge_feed: f64,
    builder: Option<PathBuilder>,
    held: Option<[f64; 3]>,
    /// The planning kind its refusals name (#6461): Rotary Flow unless
    /// [`named`](Self::named) says otherwise.
    kind: &'static str,
    keep: Option<&'a super::rotary_keepout::Keepout>,
    /// #7342 (`pose`): a one-rotary machine's lean, and the next pass.
    about: bool,
    aim: pose::Aim,
}

impl<'a> Emitter<'a> {
    #[allow(clippy::too_many_arguments)] // one emitter's flat read
    pub(super) fn new(
        ax: &'a Axis,
        basis: &'a Basis,
        c: &'a AxisControl,
        r: f64,
        clear: f64,
        feed: f64,
        plunge_feed: f64,
    ) -> Self {
        Emitter {
            ax,
            basis,
            c,
            r,
            clear,
            stock: None,
            feed,
            plunge_feed,
            builder: None,
            held: None,
            kind: "Rotary Flow",
            keep: None,
            about: false,
            aim: pose::Aim::default(),
        }
    }

    /// The builder, once opened - a private invariant the kernel
    /// keeps by calling [`open`](Self::open) before anything else.
    fn b(&mut self) -> Result<&mut PathBuilder, GenError> {
        let kind = self.kind;
        self.builder
            .as_mut()
            .ok_or_else(|| GenError::Invalid(format!("{kind}: the emitter was not opened")))
    }

    /// The cut pose at ball center `w` travelling `t`: the radial
    /// through the lean law (rotary.rs's own cut_pose, refused by
    /// name where no pose can be framed, never guessed).
    fn cut_pose(&self, w: Point3, t: Point3) -> Result<[f64; 3], GenError> {
        let Some(n3) = tool_axis(self.ax, self.basis, w) else {
            return Err(GenError::invalid_at(
                format!(
                    "{}: a cut station stands on the axis line - no radial to pose",
                    self.kind
                ),
                w,
            ));
        };
        let n = Point3::new(n3[0], n3[1], n3[2]);
        let l = t.dot(t).sqrt();
        if !(l.is_finite() && l > 1e-12) {
            return Ok(n3); // nowhere to lead: hold the radial
        }
        let a = self.lean(n, Point3::new(t.x / l, t.y / l, t.z / l)).ok_or_else(|| {
                GenError::invalid_at(
                    format!(
                        "{}: the lean law cannot frame a pose at this station - the axis \
                 control's angles are not usable",
                        self.kind
                    ),
                    w,
                )
            })?;
        Ok([a.x, a.y, a.z])
    }

    /// A rapid's pose: the radial at its own ball center, held where
    /// none exists (`retip`'s law, said never silent).
    fn air_pose(&mut self, w: Point3) -> Option<[f64; 3]> {
        let p = tool_axis(self.ax, self.basis, w).or(self.held);
        if p.is_none() {
            tracing::warn!(
                "multiaxis: a {} rapid at {w:?} stands on the axis; it holds the last pose",
                self.kind
            );
        }
        p
    }

    /// The program's opening (M13.8): the clearance pose over the
    /// first cut - the pose-stating record first, then the plunge
    /// into the first station along its own radial.
    pub(super) fn open(&mut self, first: Point3) -> Result<(), GenError> {
        self.open_above(first)?;
        self.plunge_from(self.clear, first)
    }

    /// The opening's rapid alone: the clearance pose over `first`.
    pub(super) fn open_above(&mut self, first: Point3) -> Result<(), GenError> {
        let (v, th, _) = cyl_of(self.ax, self.basis, first);
        let top = station(self.ax, self.basis, th, v, self.clear);
        let Some(rad) = tool_axis(self.ax, self.basis, top) else {
            return Err(GenError::invalid_at(
                format!(
                    "{}: the opening station stands on the axis line - no radial to hold",
                    self.kind
                ),
                top,
            ));
        };
        let t0 = tip_of(top, Some(rad), self.r);
        let mut b = PathBuilder::new(t0);
        b.set_axis(Some(rad));
        b.push(MoveKind::Rapid, t0, None);
        self.builder = Some(b);
        self.held = Some(rad);
        Ok(())
    }

    /// Plunge from the `cyl` cylinder above `into`, along `into`'s
    /// own radial, at plunge feed.
    fn plunge_from(&mut self, cyl: f64, into: Point3) -> Result<(), GenError> {
        let (v, th, _) = cyl_of(self.ax, self.basis, into);
        let above = station(self.ax, self.basis, th, v, cyl);
        self.kept(above, into)?;
        let pose = self.entry_pose(above, into)?; // #7342: turned in the air
        let tip = tip_of(into, Some(pose), self.r);
        let feed = self.plunge_feed;
        {
            let b = self.b()?;
            b.set_axis(Some(pose));
            b.push(MoveKind::Plunge, tip, Some(feed));
        }
        self.held = Some(pose);
        Ok(())
    }

    /// One pass's cut moves: ball centers in, tips out, every move
    /// posed by the lean law on its own travel.
    pub(super) fn pass(&mut self, centers: &[Point3]) -> Result<(), GenError> {
        if centers.len() < 2 {
            return Err(GenError::Invalid(format!(
                "{}: a flow pass holds fewer than two stations",
                self.kind
            )));
        }
        self.read_turn(centers)?;
        self.chords(centers)
    }

    /// The continuous spiral's cut moves (#5584): the pass's own
    /// station-to-station emission, with the helix fit's arc runs
    /// riding G2/G3 in the axis's own plane where the stations allow
    /// and the pose holds over the run (#6324: an arc never turns A).
    /// Two pose laws gate the arcs: a lean law with lead or lag turns
    /// every pose off the radial, so the tips leave the circle the fit
    /// read - the fitted center no longer carries the ball centers it
    /// was fitted on - so a tilted control keeps every station its own
    /// straight chord (the walk's own chords: the fitted runs group
    /// stations, and a chord across a run rides coarser than the walk
    /// accepted). And a posed vertical arc never spans a Z extremum:
    /// the arc is split there, each side carrying the poses of its own
    /// two ends, because a single G2/G3-with-Z through its own Z
    /// extremum stamps the run's end pose on the split vertex - a pose
    /// that station never held. Every emitted arc, like every chord,
    /// is proved by the swept-ball guard.
    pub(super) fn pass_helix(&mut self, centers: &[Point3], tol: f64) -> Result<(), GenError> {
        if centers.len() < 2 {
            return Err(GenError::Invalid(
                "Rotary Flow: the spiral holds fewer than two stations".into(),
            ));
        }
        let tilted = self.c.lead_deg.abs() > 1e-9 || self.c.lag_deg.abs() > 1e-9;
        if tilted {
            return self.pass(centers);
        }
        let feed = self.feed;
        let mut from = 0usize;
        for step in super::rotary_flow_helix::fit(self.ax, centers, tol, self.r) {
            let (prev, to) = (centers[from], centers[step.to]);
            match step.arc {
                // #6324: an arc rides only where the pose holds. A pose
                // that turns over the run turns the rotary the post
                // reads it as, and a 4th-axis post writes a turning A
                // on straight G0 / G1 moves only - it refuses the arc
                // by name. The radial pose turns with every station
                // about the axis, so the run's own stations go out as
                // the walk's straight chords instead; so do stations the
                // flat law poses (#7344): they ride a flat, not a circle.
                Some((center, ccw, plane))
                    if !self.turns_pose(to, to - prev)? && !law_posed(self.ax, self.basis, prev, to) =>
                {
                    self.arc_wind(prev, to, center, ccw, plane, feed)?
                }
                _ => self.chords(&centers[from..=step.to])?,
            }
            from = step.to;
        }
        Ok(())
    }

    /// Whether the cut pose at `to` (travelling `t`) differs from the
    /// pose the machine holds - a move to it turns the rotary axes.
    fn turns_pose(&self, to: Point3, t: Point3) -> Result<bool, GenError> {
        let pose = self.cut_pose(to, t)?;
        Ok(self
            .held
            .is_none_or(|h| h.iter().zip(&pose).any(|(a, b)| (a - b).abs() > 1e-12)))
    }

    /// The straight station-to-station chords over `centers` (its first
    /// station the one the tool already stands on), each posed by the
    /// lean law on its own travel - the pass's own emission.
    fn chords(&mut self, centers: &[Point3]) -> Result<(), GenError> {
        let feed = self.feed;
        for w in centers.windows(2) {
            let pose = self.cut_pose(w[1], w[1] - w[0])?;
            let tip = tip_of(w[1], Some(pose), self.r);
            {
                let b = self.b()?;
                b.set_axis(Some(pose));
                b.push(MoveKind::Feed, tip, Some(feed));
            }
            self.held = Some(pose);
        }
        Ok(())
    }

    /// One fitted arc run's emission: the run's pieces, split where the
    /// arc crosses its plane's Z extremum, every piece carrying the
    /// poses of its own two ends read by the lean law at its own
    /// travel. On a plane that has no Z extremum inside the run this is
    /// the single piece the run already is.
    fn arc_wind(
        &mut self,
        from: Point3,
        to: Point3,
        center: Point2,
        ccw: bool,
        plane: ArcPlane,
        feed: f64,
    ) -> Result<(), GenError> {
        let mut bounds: Vec<Point3> = Vec::with_capacity(4);
        bounds.push(from);
        for f in super::rotary_flow_helix::z_extremum_fractions(from, to, center, ccw, plane) {
            bounds.push(super::rotary_flow_helix::arc_point(
                from, to, center, ccw, plane, f,
            ));
        }
        bounds.push(to);
        for w in bounds.windows(2) {
            let (a, end) = (w[0], w[1]);
            let pose = self.cut_pose(end, end - a)?;
            let tip = tip_of(end, Some(pose), self.r);
            {
                let b = self.b()?;
                b.set_axis(Some(pose));
                b.push_arc_in(MoveKind::Feed, tip, Some(feed), center, ccw, plane);
            }
            self.held = Some(pose);
        }
        Ok(())
    }

    /// Leave one pass's last center: a feed retract along its radial
    /// to the `cyl` cylinder (`rotary_links`' cut-feed exit off a
    /// pass, on this kernel's ball-center radius).
    pub(super) fn retract(&mut self, last: Point3, cyl: f64) -> Result<(), GenError> {
        let (v, th, _) = cyl_of(self.ax, self.basis, last);
        let top = station(self.ax, self.basis, th, v, cyl);
        self.kept(last, top)?;
        let pose = self.exit_pose(top, last)?; // #7342: the last cut pose, held
        let tip = tip_of(top, Some(pose), self.r);
        let feed = self.feed;
        {
            let b = self.b()?;
            b.set_axis(Some(pose));
            b.push(MoveKind::Feed, tip, Some(feed));
        }
        self.held = Some(pose);
        Ok(())
    }

    /// The index onto the `cyl` cylinder over `next`, from wherever
    /// the same cylinder already holds the tool (`rotary_links`' law:
    /// short way round, chorded at `ARC_FIT_TOL`), then the plunge
    /// into `next` along its own radial.
    pub(super) fn link(&mut self, last: Point3, next: Point3, cyl: f64) -> Result<(), GenError> {
        self.index(last, next, cyl)?;
        self.plunge_from(cyl, next)
    }

    /// The link's index alone: onto the `cyl` cylinder over `next`.
    pub(super) fn index(&mut self, last: Point3, next: Point3, cyl: f64) -> Result<(), GenError> {
        let (v0, th0, _) = cyl_of(self.ax, self.basis, last);
        let (v1, th1, _) = cyl_of(self.ax, self.basis, next);
        let dphi = (th1 - th0 + PI).rem_euclid(TAU) - PI;
        // The index turns the centre on its own circle: `hypot(cyl, d)`
        // about the axis once the frame is shifted (#6037).
        let turn = turn_radius(self.basis, cyl);
        let cap = 2.0 * crate::det_trig::acos(1.0 - (ARC_FIT_TOL / turn).min(2.0));
        let n = if cap > 1e-12 {
            (dphi.abs() / cap).ceil() as usize
        } else {
            1
        };
        let n = n.clamp(1, INDEX_CHORDS);
        let mut at = station(self.ax, self.basis, th0, v0, cyl);
        for j in 1..=n {
            let t = j as f64 / n as f64;
            let to = if j == n {
                station(self.ax, self.basis, th1, v1, cyl)
            } else {
                let (x, ph) = (v0 + (v1 - v0) * t, th0 + dphi * t);
                station(self.ax, self.basis, ph, x, cyl)
            };
            if to != at {
                self.kept(at, to)?;
                let pose = self.air_pose(to);
                let tip = tip_of(to, pose, self.r);
                {
                    let b = self.b()?;
                    b.set_axis(pose);
                    b.push(MoveKind::Rapid, tip, None);
                }
                self.held = pose.or(self.held);
                at = to;
            }
        }
        Ok(())
    }
}
