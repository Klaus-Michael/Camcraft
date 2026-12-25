//! Issue #1186: the tool sanity law, said by name - the first rule a tool's numbers break, in plain words, so a refusal (a project load, a tool command) can name the field instead of printing the whole tool; our own wording of our own law (`Tool::is_sane` is this function's `is_none`), no vendor material consulted.
//!
//! Every rule the law ever held is here, in the same order, and
//! `is_sane` reads only this: the words and the verdict cannot drift.

use crate::tools::{Tool, ToolKind};
use crate::turning_data::{MAX_FEED_PER_REV, MAX_RPM_CLAMP, MAX_VC, TurningData};

/// Tolerance (degrees) around 180 degrees within which a drill point is treated
/// as flat-bottomed (#3902): `f64::tan(90 deg)` is finite (~1.63e16), so angles
/// within this band collapse to a square end instead of a cone.
pub const FLAT_DRILL_ANGLE_TOL: f64 = 1e-9;

/// True when `tip_angle` (degrees) lies within [`FLAT_DRILL_ANGLE_TOL`] of 180,
/// where a drill point is flat rather than conical (#3902).
#[must_use]
pub fn is_flat_drill_angle(tip_angle: f64) -> bool {
    (tip_angle - 180.0).abs() <= FLAT_DRILL_ANGLE_TOL
}

impl Tool {
    /// True when this tool is a flat-bottom drill (`ToolKind::Drill` with a
    /// 180-degree point within [`FLAT_DRILL_ANGLE_TOL`], #3902).
    #[must_use]
    pub fn is_flat_drill(&self) -> bool {
        self.kind == ToolKind::Drill && is_flat_drill_angle(self.tip_angle)
    }

    /// The first rule this tool's numbers break, in plain words (e.g.
    /// "corner radius 4 mm is more than half the 6 mm diameter"), or
    /// `None` when the tool is sane: finite, positive where it must be,
    /// and geometrically consistent for its kind.
    #[must_use]
    pub fn why_not_sane(&self) -> Option<String> {
        self.sanity_refusal(false, false).or_else(|| self.indexable_diameter_refusal())
    }

    /// Project load may hold a dovetail that passes this check and fails
    /// [`Self::why_not_sane`] on the corner radius limit or arc fit.
    /// #7153: it also holds a thread mill whose pitch is not set (a
    /// controller table without a pitch column landed it so); the
    /// operation that uses the mill asks for the pitch.
    /// #8054: it also holds a diameter outside the range of the tool's
    /// indexable body ([`Self::indexable_diameter_refusal`]).
    #[must_use]
    pub fn why_not_sane_for_project_load(&self) -> Option<String> {
        let pitch_unset = matches!(self.kind, ToolKind::ThreadMill | ToolKind::ThreadMillSingle) && self.pitch == 0.0;
        self.sanity_refusal(self.kind == ToolKind::Dovetail, pitch_unset)
    }

    /// #7153: a source without a pitch column (the PathPilot table)
    /// states no pitch, so a thread mill imports with its pitch not set.
    /// This check holds the pitch rules of a thread mill and runs every
    /// other rule, the form angle first: the operation that uses the
    /// mill asks for the pitch, and refuses by name until it is stated.
    /// The source that can state a pitch keeps [`Self::why_not_sane`].
    #[must_use]
    pub fn why_not_sane_with_the_pitch_unknown(&self) -> Option<String> {
        self.sanity_refusal(false, true)
    }

    fn sanity_refusal(&self, allow_held_corner: bool, pitch_unknown: bool) -> Option<String> {
        let named = [
            ("diameter", self.diameter),
            ("corner radius", self.corner_r),
            ("tip angle", self.tip_angle),
            ("pitch", self.pitch),
            ("finest pitch", self.pitch_min),
            ("nose radius", self.nose_radius),
            ("width", self.width),
            ("flute length", self.flute_len),
            ("shank diameter", self.shank_d),
            ("shank length", self.shank_len),
            ("holder diameter", self.holder_d),
            ("holder length", self.holder_len),
            ("spindle speed", self.rpm),
            ("feed", self.feed),
        ];
        if let Some((name, v)) = named.iter().find(|(_, v)| !v.is_finite()) {
            return Some(format!("{name} {v} is not a finite number"));
        }
        let d = self.diameter;
        if !(d > 0.0 && d <= 500.0) {
            return Some(format!("diameter {d} mm is outside 0..500 mm (it must be over 0)"));
        }
        if self.corner_r < 0.0 {
            return Some(format!("corner radius {} mm is negative", self.corner_r));
        }
        if !allow_held_corner && self.corner_r > d * 0.5 {
            return Some(format!("corner radius {} mm is more than half the {d} mm diameter", self.corner_r));
        }
        // #3902: a flat-bottom drill carries a 180-degree point; every other
        // kind keeps tip_angle strictly under 180.
        if self.kind == ToolKind::Drill {
            if self.tip_angle > 180.0 {
                return Some(format!("tip angle {} degrees must be at most 180", self.tip_angle));
            }
        } else if self.tip_angle >= 180.0 {
            return Some(format!("tip angle {} degrees must be under 180", self.tip_angle));
        }
        let lengths = [
            ("pitch", self.pitch),
            ("finest pitch", self.pitch_min),
            ("nose radius", self.nose_radius),
            ("width", self.width),
            ("shank diameter", self.shank_d),
            ("shank length", self.shank_len),
            ("holder diameter", self.holder_d),
            ("holder length", self.holder_len),
        ];
        if let Some((name, v)) = lengths.iter().find(|(_, v)| *v < 0.0) {
            return Some(format!("{name} {v} mm is negative"));
        }
        if self.flute_len <= 0.0 {
            return Some(format!("flute length {} mm must be over 0", self.flute_len));
        }
        // A torch, a sinker electrode (#541), a waterjet nozzle, a laser
        // head (#4081) and an EDM wire (#2011) turn no spindle: their rpm is 0 by law, and
        // every spinning kind states a positive one.
        if matches!(self.kind, ToolKind::Torch | ToolKind::Electrode | ToolKind::Waterjet | ToolKind::Laser | ToolKind::Wire) {
            if self.rpm != 0.0 {
                return Some(format!("a {} turns no spindle: its spindle speed must be 0, not {} rpm", self.kind, self.rpm));
            }
        } else if self.rpm <= 0.0 {
            return Some(format!("spindle speed {} rpm must be over 0", self.rpm));
        }
        if self.feed <= 0.0 {
            return Some(format!("feed {} mm/min must be over 0", self.feed));
        }
        if let Some(z) = self.flutes.filter(|z| !(1..=32).contains(z)) {
            return Some(format!("flute count {z} is outside 1..32"));
        }
        // #6137: a stated maximum chip load is a finite number over zero;
        // an unusable one is refused at save, never read as "no limit".
        if let Some(fz) = self.max_chip_load.filter(|fz| !(fz.is_finite() && *fz > 0.0)) {
            return Some(format!("maximum chip load {fz} mm per tooth must be a finite number over 0"));
        }
        if let Some(q) = self.orientation.filter(|q| !crate::orientation::is_valid(*q)) {
            return Some(format!("lathe orientation code {q} is outside 1..9"));
        }
        // #898 catalog facts and #890 cutting data carry their own named
        // refusals.
        if let Some(why) = self.catalog.refusal() {
            return Some(why);
        }
        if let Some(why) = crate::cutting_rows::refusal_for_kind(&self.cutting, self.kind) {
            return Some(why);
        }
        if let Some(idx) = &self.indexable
            && let Some(why) = idx.why_not_sane()
        {
            return Some(why);
        }
        // #891: stated turning data is sane, and the constant rpm the
        // tool states never runs over its own max-rpm clamp.
        if let Some(t) = &self.turning {
            if let Some(why) = t.why_not_sane() {
                return Some(why);
            }
            if let Some(m) = t.max_rpm.filter(|m| self.rpm > *m) {
                return Some(format!("spindle speed {} rpm is over the tool's turning max rpm {m}", self.rpm));
            }
        }
        // #3368: a chamfer mill's tip form and tip diameter.
        if let Some(why) = crate::taper::refusal(self) {
            return Some(why);
        }
        // #3369: a form mill's outline, and no outline on another kind.
        if let Some(why) = crate::form_mill::refusal(self) {
            return Some(why);
        }
        self.kind_rule(allow_held_corner, pitch_unknown)
    }

    /// The kind-scoped rules: each kind's own fields (see the notes on
    /// [`ToolKind`]); an inert field may carry any sane number.
    fn kind_rule(&self, allow_held_corner: bool, pitch_unknown: bool) -> Option<String> {
        let (d, a, w, r) = (self.diameter, self.tip_angle, self.width, self.nose_radius);
        match self.kind {
            // A point that cannot self-center is not a drill, and a tap
            // with no thread pitch has no feed the cycle could derive.
            ToolKind::Drill if a <= 60.0 => Some(format!("a drill's tip angle {a} degrees must be over 60")),
            ToolKind::Tap if self.pitch <= 0.0 => Some(format!("a tap's thread pitch {} mm must be over 0", self.pitch)),
            // An insert with no nose is a mathematical point, and a
            // nose wider than half the shank is no insert body's.
            ToolKind::Turning if !(r > 0.0 && r <= d * 0.5) => {
                Some(format!("a turning insert's nose radius {r} mm must be over 0 and at most half the {d} mm diameter"))
            }
            // A blade with no width is a plane; one as wide as its body
            // is no edge a holder grounds.
            ToolKind::Groove if !(w > 0.0 && w < d) => {
                Some(format!("a grooving blade's width {w} mm must be over 0 and under the {d} mm diameter"))
            }
            // #8424: the blade outline the lathe stock field builds
            // (`LatheProfile::Blade`, `flute_len` tall) holds its corner
            // within half the width and half the height; a full-radius
            // blade (exactly half) is a blade.
            ToolKind::Groove if self.corner_r > 0.5 * w => {
                Some(format!("a grooving blade's corner radius {} mm is more than half its {w} mm width", self.corner_r))
            }
            ToolKind::Groove if self.corner_r > 0.5 * self.flute_len => Some(format!(
                "a grooving blade's corner radius {} mm is more than half its {} mm height (flute length)",
                self.corner_r, self.flute_len
            )),
            // A thread V needs an opening and a width under the body.
            ToolKind::Thread if !(w > 0.0 && w < d) => {
                Some(format!("a threading insert's width {w} mm must be over 0 and under the {d} mm diameter"))
            }
            ToolKind::Thread if !(a > 0.0 && a < 180.0) => {
                Some(format!("a threading insert's included angle {a} degrees must be over 0 and under 180"))
            }
            // A gauge needs a crown, and a band no wider than its arc.
            ToolKind::Form if !(w > 0.0 && w < d) => {
                Some(format!("a form gauge's width {w} mm must be over 0 and under the {d} mm diameter"))
            }
            ToolKind::Form if r <= 0.0 => Some(format!("a form gauge's crown radius {r} mm must be over 0")),
            ToolKind::Form if w > 2.0 * r => {
                Some(format!("a form gauge's width {w} mm is more than twice its {r} mm crown radius"))
            }
            // A cone that opens no angle is a cylinder.
            ToolKind::Taper if a <= 0.0 => Some(format!("a chamfer mill's cone angle {a} degrees must be over 0")),
            // A probe tip is a sphere, on a stylus at least its ball long.
            ToolKind::Probe if (self.corner_r - d * 0.5).abs() >= 1e-9 => Some(format!(
                "a probe's ball radius (corner radius) {} mm must be half its {d} mm ball diameter",
                self.corner_r
            )),
            ToolKind::Probe if self.flute_len < d => {
                Some(format!("a probe's stylus length {} mm is shorter than its {d} mm ball", self.flute_len))
            }
            // A torch's kerf is a cut width, never a corner (#670).
            ToolKind::Torch if self.corner_r != 0.0 => {
                Some(format!("a plasma torch carries no corner radius, not {} mm", self.corner_r))
            }
            ToolKind::Waterjet => crate::waterjet::refusal(self),
            ToolKind::Laser => crate::laser::refusal(self),
            // An EDM wire (#2011): a diameter in the wire range, no
            // corner radius, no cutting data rows.
            ToolKind::Wire => crate::wire::refusal(self),
            ToolKind::Electrode => self.electrode_rule(),
            ToolKind::ThreadMill | ToolKind::ThreadMillSingle => self.thread_mill_rule(pitch_unknown),
            ToolKind::TSlot | ToolKind::Keyseat | ToolKind::Dovetail | ToolKind::Lollipop => {
                crate::undercut::refusal_with_corner_hold(self, allow_held_corner)
            }
            // #3573: a reamer's lead chamfer and a counterbore's pilot.
            ToolKind::Reamer | ToolKind::Counterbore => crate::hole_kinds::refusal(self),
            // #897: a spot drill's point and a center drill's pilot.
            ToolKind::SpotDrill | ToolKind::CenterDrill => crate::spot_kinds::refusal(self),
            // No kind rule, or each guarded rule above held. Each kind is
            // named, with no catch-all: a new `ToolKind` does not compile
            // until this match names it (#2505).
            ToolKind::EndMill
            | ToolKind::BallNose
            | ToolKind::BullNose
            | ToolKind::Bore
            | ToolKind::Drill
            | ToolKind::Tap
            | ToolKind::Turning
            | ToolKind::Groove
            | ToolKind::Thread
            | ToolKind::Form
            | ToolKind::Taper
            | ToolKind::Probe
            | ToolKind::Torch
            | ToolKind::FormMill => None,
        }
    }

    /// A sinker electrode (#541): a stated Y size within the diameter's
    /// bound, a sharp-cornered face, and a sound outline record.
    fn electrode_rule(&self) -> Option<String> {
        let w = self.width;
        if !(w > 0.0 && w <= 500.0) {
            return Some(format!("a sinker electrode's Y size (width) {w} mm is outside 0..500 mm (it must be over 0)"));
        }
        if self.corner_r != 0.0 {
            return Some(format!("a sinker electrode's face is sharp-cornered: its corner radius must be 0, not {} mm", self.corner_r));
        }
        crate::electrode_outline::record_refusal(self)
    }

    /// A thread mill (#894): a V form, a core left under the teeth at
    /// the coarsest pitch, and a pitch (range) the cutter can cut.
    /// #7153: `pitch_unknown` holds the pitch rules of a thread mill
    /// whose source states no pitch (the PathPilot table has no pitch
    /// column): the form angle still refuses, and the pitch-dependent
    /// rules below wait for the pitch the tool or the operation states.
    fn thread_mill_rule(&self, pitch_unknown: bool) -> Option<String> {
        let (d, a, p, pm) = (self.diameter, self.tip_angle, self.pitch, self.pitch_min);
        if !(a > 0.0 && a < 180.0) {
            return Some(format!("a thread mill's form angle {a} degrees must be over 0 and under 180"));
        }
        if p <= 0.0 && pitch_unknown {
            // #7153: the pitch rules wait for the pitch the tool or the
            // operation states; every rule below needs a stated pitch.
            return None;
        }
        if p <= 0.0 {
            return Some(format!("a thread mill's pitch {p} mm must be over 0"));
        }
        if d * 0.5 <= self.thread_form.tooth_height(p) {
            return Some(format!("a thread mill of {d} mm diameter leaves no core under the teeth of a {p} mm pitch"));
        }
        if self.kind == ToolKind::ThreadMill && self.flute_len < p {
            return Some(format!("a thread mill's cutting length {} mm is shorter than one {p} mm pitch", self.flute_len));
        }
        if self.kind == ToolKind::ThreadMillSingle && !(pm > 0.0 && pm <= p) {
            return Some(format!("a single-form thread mill's finest pitch {pm} mm must be over 0 and at most its {p} mm coarsest pitch"));
        }
        None
    }
}

impl TurningData {
    /// The first bound this turning data breaks, in plain words, or
    /// `None` when it is sane (`is_sane` is this function's `is_none`).
    #[must_use]
    pub fn why_not_sane(&self) -> Option<String> {
        if !(self.vc.is_finite() && self.vc > 0.0 && self.vc <= MAX_VC) {
            return Some(format!("turning surface speed {} m/min is outside 0..{MAX_VC} m/min (it must be over 0)", self.vc));
        }
        if !(self.feed_per_rev.is_finite() && self.feed_per_rev > 0.0 && self.feed_per_rev <= MAX_FEED_PER_REV) {
            return Some(format!(
                "turning feed {} mm/rev is outside 0..{MAX_FEED_PER_REV} mm/rev (it must be over 0)",
                self.feed_per_rev
            ));
        }
        if let Some(m) = self.max_rpm.filter(|m| !(m.is_finite() && *m > 0.0 && *m <= MAX_RPM_CLAMP)) {
            return Some(format!("turning max rpm {m} is outside 0..{MAX_RPM_CLAMP} (it must be over 0)"));
        }
        None
    }
}

#[cfg(test)]
#[path = "tool_sanity_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tool_sanity_groove_tests.rs"]
mod groove_tests;
