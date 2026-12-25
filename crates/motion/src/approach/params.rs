//! Defaults, validation and derived values for the entry and lead parameters.
//! Provenance: the published CAM practice and machining handbooks noted in the parent module.

use crate::machining2d::Lead;

use super::{
    APPROACH_DISTANCE_REFUSAL, Approach, Compensation, DEFAULT_APPROACH_DISTANCE, DEFAULT_AXIS_TOL,
    DEFAULT_PLUNGE_HEIGHT, ENGAGEMENT_NOTE,
};

impl Approach {
    /// Every pre-M11.3 entry, lead and feed.
    pub const DEFAULT: Approach = Approach {
        ramp_angle: 0.0,
        ramp_max_len: 0.0,
        ramp_to_depth: false,
        helix_min_radius: 0.0,
        helix_pitch: 0.0,
        helix_angle: 0.0,
        helix_cw: false,
        arc_radius: 0.0,
        arc_sweep: 0.0,
        arc_xy: false,
        predrilled: false,
        predrilled_only: false,
        plunge_height: DEFAULT_PLUNGE_HEIGHT,
        feed_start: crate::feed_start::FeedStart::Auto,
        approach_distance: DEFAULT_APPROACH_DISTANCE,
        stock_top: None,
        rapid_at_stock_cap: false,
        equal_steps: false,
        typed_hole: None,
        ramp_feed: 0.0,
        plunge_feed: 0.0,
        retract_feed: None,
        lead_feed_pct: 100.0,
        max_engagement: 0.0,
        lead_out: None,
        ext_in: 0.0,
        ext_out: 0.0,
        lead_height: 0.0,
        overlap: 0.0,
        level_exit_arc: false,
        axis_start: false,
        axis_tol: DEFAULT_AXIS_TOL,
        compensation: Compensation::Computer,
        center_cutting: true,
        tool_corner: 0.0,
        tool_flute: f64::INFINITY,
        material_top: None,
        stay_down_closed: false,
    };

    /// The material's top over the first level (#1559): the top of the
    /// cut, or the carried stock's top where the application stated one
    /// above it.
    #[must_use]
    pub fn entry_top(&self, top_z: f64) -> f64 {
        match self.material_top {
            Some(m) if m.is_finite() && m > top_z => m,
            _ => top_z,
        }
    }

    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::DEFAULT
    }

    /// The approach distance outside the stock (#3745), refused by name
    /// when it is negative, not finite or past 10 m.
    #[must_use]
    pub fn approach_distance_refusal(&self) -> Option<&'static str> {
        let d = self.approach_distance;
        (!(d.is_finite() && (0.0..=10_000.0).contains(&d))).then_some(APPROACH_DISTANCE_REFUSAL)
    }

    /// Door sanity: `Err` names the field.
    pub fn validate(&self) -> Result<(), &'static str> {
        let len = |v: f64| v.is_finite() && (0.0..=10_000.0).contains(&v);
        let ang = |v: f64| v.is_finite() && (0.0..90.0).contains(&v);
        let feed = |v: f64| v.is_finite() && (0.0..=1.0e6).contains(&v);
        if !ang(self.ramp_angle) {
            return Err("the entry ramp angle must be 0 (one chord) or between 0 and 90 degrees");
        }
        if !len(self.ramp_max_len) {
            return Err("the maximum ramp length must be zero (no limit) or positive");
        }
        if !len(self.helix_min_radius) || !len(self.helix_pitch) {
            return Err("the helix minimum radius and pitch must be zero or positive");
        }
        if !ang(self.helix_angle) {
            return Err("the helix angle must be 0 (by pitch) or between 0 and 90 degrees");
        }
        if !len(self.arc_radius) {
            return Err("the arc entry radius must be zero (the tool diameter) or positive");
        }
        if !(self.arc_sweep.is_finite() && (0.0..=90.0).contains(&self.arc_sweep)) {
            return Err("the arc sweep must be 0 (cover the drop) or up to 90 degrees");
        }
        if !len(self.plunge_height) || !len(self.lead_height) || !len(self.overlap) {
            return Err("the plunge height, vertical lead-in height and overlap must be zero or positive");
        }
        if let Some(why) = self.approach_distance_refusal() {
            return Err(why);
        }
        self.feed_start.validate()?;
        if !len(self.ext_in) || !len(self.ext_out) {
            return Err("the lead extensions must be zero or positive");
        }
        if !feed(self.ramp_feed) || !feed(self.plunge_feed) {
            return Err("the entry feeds must be zero (the op's feed) or positive");
        }
        if let Some(why) = crate::fed_retract::retract_feed_refusal(self.retract_feed) {
            return Err(why);
        }
        if !(self.lead_feed_pct.is_finite() && self.lead_feed_pct > 0.0 && self.lead_feed_pct <= 100.0) {
            return Err("the lead-in feed must be above 0 and at most 100 percent");
        }
        if !(self.max_engagement.is_finite() && (0.0..=1.0).contains(&self.max_engagement)) {
            return Err("the entry engagement limit must be 0 (off) up to 100 percent of the tool diameter");
        }
        if !(self.axis_tol.is_finite() && (0.0..=45.0).contains(&self.axis_tol)) {
            return Err("the axis tolerance must be between 0 and 45 degrees");
        }
        match self.lead_out {
            None | Some(Lead::None) => {}
            Some(Lead::Linear { length } | Lead::Perpendicular { length }) if len(length) => {}
            Some(Lead::Arc { radius } | Lead::Tangential { radius }) if radius > 0.0 && len(radius) => {}
            Some(_) => return Err("bad lead-out parameters"),
        }
        Ok(())
    }

    /// The feed scale the engagement limit asks of a full-diameter entry
    /// cut: the limit itself, or `1` when off.
    #[must_use]
    pub fn engagement_scale(&self) -> f64 {
        if self.max_engagement > 0.0 && self.max_engagement < 1.0 { self.max_engagement } else { 1.0 }
    }

    /// The feed of a ramp, helix or arc descent.
    #[must_use]
    pub fn descent_feed(&self, cut: f64) -> f64 {
        let f = if self.ramp_feed > 0.0 { self.ramp_feed } else { cut };
        let s = self.engagement_scale();
        if s < 1.0 { f * s } else { f }
    }

    /// The feed of an entry plunge.
    #[must_use]
    pub fn plunge(&self, op_plunge: f64) -> f64 {
        if self.plunge_feed > 0.0 { self.plunge_feed } else { op_plunge }
    }

    /// The feed of the lead-in / the cut out of a descent.
    #[must_use]
    pub fn lead_feed(&self, cut: f64) -> f64 {
        let mut f = cut;
        if self.lead_feed_pct < 100.0 {
            f *= self.lead_feed_pct / 100.0;
        }
        let s = self.engagement_scale();
        if s < 1.0 { f * s } else { f }
    }

    /// The named note when the engagement limit reduced the entry feeds.
    #[must_use]
    pub fn engagement_note(&self) -> Option<String> {
        let s = self.engagement_scale();
        (s < 1.0).then(|| {
            format!(
                "{ENGAGEMENT_NOTE} (100% of D) - over the {:.0}% limit, so their feeds are scaled to {:.0}%",
                s * 100.0,
                s * 100.0
            )
        })
    }

    /// The pitch of an entry helix at radius `r`: the angle's, the
    /// pitch, or `0` (the entry's law).
    #[must_use]
    pub fn entry_pitch(&self, r: f64) -> f64 {
        if self.helix_angle > 0.0 {
            let p = std::f64::consts::TAU * r * self.helix_angle.to_radians().tan();
            if p.is_finite() && p > 0.0 { p } else { 0.0 }
        } else {
            self.helix_pitch
        }
    }

    /// The helix radii to try, largest first: the op's, halving down to
    /// the minimum (inclusive), at most 16.
    #[must_use]
    pub fn helix_radii(&self, r: f64) -> Vec<f64> {
        let mut out = vec![r];
        let min = self.helix_min_radius;
        if !(min > 0.0 && min < r) {
            return out;
        }
        let mut q = r;
        while out.len() < 16 && q > min {
            q = (q * 0.5).max(min);
            out.push(q);
        }
        out
    }

    /// The arc entry's nominal radius: the user's, else `nominal`.
    #[must_use]
    pub fn arc_nominal(&self, nominal: f64) -> f64 {
        if self.arc_radius > 0.0 { self.arc_radius } else { nominal }
    }

    /// The arc's sweep cap in radians (`0` none).
    #[must_use]
    pub fn arc_sweep_rad(&self) -> f64 {
        self.arc_sweep.to_radians()
    }

    /// Does the entry Ramp zig-zag (an angle is set)?
    #[must_use]
    pub fn ramp_zigs(&self) -> bool {
        self.ramp_angle > 0.0
    }

    /// The point a ramp chord `leg -> e` starts at under the leg limit:
    /// `leg` itself, or the point `ramp_max_len` back from `e` along the
    /// chord (a sub-segment of the proved chord - proved with it).
    #[must_use]
    pub fn ramp_start(&self, leg: crate::geo2d::Point2, e: crate::geo2d::Point2) -> crate::geo2d::Point2 {
        let (dx, dy) = (leg.x - e.x, leg.y - e.y);
        let l = dx.hypot(dy);
        if !(self.ramp_max_len > 0.0 && l.is_finite() && l > self.ramp_max_len) {
            return leg;
        }
        let t = self.ramp_max_len / l;
        let q = crate::geo2d::Point2::new(e.x + dx * t, e.y + dy * t);
        crate::geo2d::Point2::new(crate::cl::lattice(q.x), crate::cl::lattice(q.y))
    }
}
