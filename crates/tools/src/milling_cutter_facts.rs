//! #6120: indexable milling cutter facts carried onto a derived [`Tool`].
//! Keeps nominal diameter (`DC`) and maximum swept diameter separate,
//! records which diameter cutting calculations use, keeps insert grade
//! separate from body material, and provides chip-thinning and effective-
//! tooth helpers from textbook milling geometry.

use serde::{Deserialize, Serialize};

use crate::tools::Tool;

/// Slack (mm) of a diameter against its body's range: rounding only.
const RANGE_TOL: f64 = 1e-6;

impl Tool {
    /// The width that one straight pass of this mill leaves flat at its tip
    /// plane, mm (#8127): the cutting diameter at the tip less two corner
    /// radii. The one source of a Face's stepover limit and edge rows.
    ///
    /// `diameter` is that width for a square end mill only. An indexable
    /// mill with a lead angle under 90 degrees sweeps `diameter` at the top
    /// of its cut (`APMX`) and only `DC` at the face. Two full nose radii
    /// come off at each lead angle: the true tangent flat is never narrower.
    #[must_use]
    pub fn face_width(&self) -> f64 {
        let at_tip = self.indexable.as_ref().map_or(self.diameter, |f| f.nominal_diameter.min(self.diameter));
        (at_tip - 2.0 * self.tip_corner_r().max(0.0)).max(0.0)
    }

    /// The widest diameter that this mill's edges sweep, mm (#8826).
    /// `diameter` can be typed at the nominal size of an indexable body with
    /// a lead angle; its edges still reach the body's maximum above the tip.
    #[must_use]
    pub fn swept_diameter(&self) -> f64 {
        self.indexable.as_ref().map_or(self.diameter, |f| self.diameter.max(f.max_diameter))
    }
}

/// Cutter body material (kept separate from insert grade).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyMaterial {
    AlloySteel,
    ToolSteel,
    Carbide,
    HeavyMetal,
}

impl BodyMaterial {
    /// Human-readable material label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::AlloySteel => "alloy steel",
            Self::ToolSteel => "tool steel",
            Self::Carbide => "carbide",
            Self::HeavyMetal => "heavy metal",
        }
    }
}

/// Which cutting diameter a calculation uses for an indexable mill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiameterBasis {
    /// Nominal cutting diameter `DC` at the tip plane (90-degree shoulder
    /// mills and round-insert cutters where nominal equals maximum).
    Nominal,
    /// Maximum swept cutting diameter at `APMX` (lead angles below 90
    /// degrees where the cutting edge sweeps wider than `DC`).
    Max,
}

impl DiameterBasis {
    /// Human-readable label for UI display.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Nominal => "nominal (DC)",
            Self::Max => "maximum swept",
        }
    }
}

/// Derived indexable milling cutter facts on a [`crate::tools::Tool`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexableFacts {
    /// Nominal cutting diameter `DC` (mm) at the tip plane.
    pub nominal_diameter: f64,
    /// Maximum swept cutting diameter (mm) across `APMX`.
    pub max_diameter: f64,
    /// Which diameter cutting calculations use (`Nominal` or `Max`).
    pub diameter_basis: DiameterBasis,
    /// Lead (cutting edge) angle `KAPR` in degrees (`None` for round inserts).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_angle_deg: Option<f64>,
    /// Effective maximum axial depth of cut `APMX` (mm).
    pub apmx: f64,
    /// Maximum ramp / helix entry angle in degrees (`Some(0.0)` refuses ramping).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_ramp_angle_deg: Option<f64>,
    /// Insert grade (kept separate from `body_material`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insert_grade: Option<String>,
    /// Cutter body material (kept separate from `insert_grade`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_material: Option<String>,
    /// Number of occupied insert seats on the cutter body.
    pub occupied_seats: u32,
    /// Engaged cutting edges per insert in one revolution (typically 1).
    pub engaged_edges_per_insert: u32,
}

impl IndexableFacts {
    /// Effective cutting teeth: `occupied_seats * engaged_edges_per_insert`.
    /// A 4-seat cutter with 4-sided inserts engages 1 edge per seat = 4 teeth.
    #[must_use]
    pub fn effective_teeth(&self) -> u32 {
        self.occupied_seats
            .saturating_mul(self.engaged_edges_per_insert)
    }

    /// Radial chip-thinning multiplier `1 / sin(KAPR)` for straight-edged
    /// lead angles (`0 < KAPR <= 90`). Returns `None` for round inserts.
    #[must_use]
    pub fn chip_thinning_factor(&self) -> Option<f64> {
        let k = self.lead_angle_deg?;
        if !(k.is_finite() && k > 0.0 && k <= 90.0) {
            return None;
        }
        Some(1.0 / k.to_radians().sin())
    }

    /// Programmed feed per tooth adjusted for lead-angle chip thinning.
    /// At 90 degrees this equals `target_chip_thickness`; at 45 degrees it
    /// scales by `1 / sin(45 deg) = 1.414`.
    #[must_use]
    pub fn adjusted_feed_per_tooth(&self, target_chip_thickness: f64) -> f64 {
        match self.chip_thinning_factor() {
            Some(factor) => target_chip_thickness * factor,
            None => target_chip_thickness,
        }
    }

    /// True when this cutter can cut a vertical 90-degree wall / square shoulder.
    /// A 45-degree face mill or 15-degree high-feed mill cannot cut a square wall.
    #[must_use]
    pub fn can_cut_square_shoulder(&self) -> bool {
        self.lead_angle_deg.is_none_or(|k| k >= 89.0)
    }

    /// Validate that all numeric fields are finite and within physical bounds.
    #[must_use]
    pub fn why_not_sane(&self) -> Option<String> {
        if !self.nominal_diameter.is_finite() || self.nominal_diameter <= 0.0 {
            return Some(format!(
                "indexable nominal diameter must be positive (got {})",
                self.nominal_diameter
            ));
        }
        if !self.max_diameter.is_finite() || self.max_diameter < self.nominal_diameter - 1e-9 {
            return Some(format!(
                "indexable max diameter ({}) must be at least nominal diameter ({})",
                self.max_diameter, self.nominal_diameter
            ));
        }
        if !self.apmx.is_finite() || self.apmx <= 0.0 {
            return Some(format!(
                "indexable APMX must be positive (got {})",
                self.apmx
            ));
        }
        if let Some(k) = self.lead_angle_deg
            && !(k.is_finite() && k > 0.0 && k <= 90.0)
        {
            return Some(format!(
                "indexable lead angle must be in (0, 90] degrees (got {k})"
            ));
        }
        if let Some(r) = self.max_ramp_angle_deg
            && !(r.is_finite() && (0.0..=90.0).contains(&r))
        {
            return Some(format!(
                "indexable max ramp angle must be in [0, 90] degrees (got {r})"
            ));
        }
        if self.occupied_seats == 0 {
            return Some("indexable cutter must have at least 1 occupied seat".into());
        }
        if self.engaged_edges_per_insert == 0 {
            return Some("indexable cutter must engage at least 1 edge per insert".into());
        }
        None
    }
}

impl Tool {
    /// #8054: why this diameter is not one of the tool's indexable cutter
    /// body, or `None` (inside nominal to maximum, or no such body). The
    /// body's APMX, lead angle, ramp and seats describe no other cutter, so
    /// a tool command refuses it and a saved project holds the tool.
    #[must_use]
    pub fn indexable_diameter_refusal(&self) -> Option<String> {
        let f = self.indexable.as_ref()?;
        let (d, lo, hi) = (self.diameter, f.nominal_diameter, f.max_diameter);
        if d >= lo - RANGE_TOL && d <= hi + RANGE_TOL {
            return None;
        }
        let cuts = if hi - lo <= RANGE_TOL { format!("{lo} mm") } else { format!("{lo} to {hi:.3} mm") };
        Some(format!(
            "diameter {d} mm does not fit its indexable cutter body ({cuts}): the limits of that body are for its own size only - use a body of the correct size, or a plain mill"
        ))
    }
}
