//! Thin-wall geometric & stiffness policy, engagement-coupled feed scaling,
//! and shared thin-feature / wall-monitor data structures.
//!
//! Provenance: Euler-Bernoulli cantilever plate compliance (Timoshenko &
//! Woinowsky-Krieger) and our own roughing policy rules ported from our earlier
//! open-source prototype. No vendor material consulted.

use crate::geo2d::{Point2, Region};

/// Policy defining when a standing wall/island/remnant counts as thin and how
/// stepover/feed and height-band advisories respond.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ThinWallPolicy {
    /// Minimum thin threshold as a fraction of exposed axial height (`h / 10`).
    pub height_ratio: f64,
    /// Minimum thin threshold as a fraction of tool diameter (`0.25 * D`).
    pub diameter_ratio: f64,
    /// Wrap angle (degrees) above which a weakly attached thin remnant risks
    /// peeling if cut without balanced opposing backing.
    pub wrap_trigger_deg: f64,
    /// Optional elastic modulus `E` (GPa) for cantilever deflection sizing.
    pub modulus_gpa: Option<f64>,
    /// Representative radial cutting force `F` (N) when `modulus_gpa` is set.
    pub side_force_n: Option<f64>,
    /// Allowable elastic wall deflection `delta_max` (mm) when `modulus_gpa` is set.
    pub deflection_limit_mm: Option<f64>,
}

impl Default for ThinWallPolicy {
    fn default() -> Self {
        Self {
            height_ratio: 0.10,
            diameter_ratio: 0.25,
            wrap_trigger_deg: 185.0,
            modulus_gpa: None,
            side_force_n: None,
            deflection_limit_mm: None,
        }
    }
}

impl ThinWallPolicy {
    /// Attach cantilever stiffness criteria (`E` in GPa, side force in N, max
    /// deflection in mm) so tall compliant walls scale threshold and emit a Z
    /// height-band advisory.
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn with_stiffness(mut self, modulus_gpa: f64, side_force_n: f64, deflection_limit_mm: f64) -> Self {
        self.modulus_gpa = Some(modulus_gpa);
        self.side_force_n = Some(side_force_n);
        self.deflection_limit_mm = Some(deflection_limit_mm);
        self
    }

    /// Geometric thin threshold (mm): `min(D * diameter_ratio, h * height_ratio)`.
    #[must_use]
    pub(crate) fn geometric_threshold(&self, height_mm: f64, tool_diameter_mm: f64) -> f64 {
        if !(height_mm.is_finite() && tool_diameter_mm.is_finite() && height_mm > 0.0 && tool_diameter_mm > 0.0) {
            return 0.0;
        }
        (self.diameter_ratio * tool_diameter_mm).min(self.height_ratio * height_mm).max(0.0)
    }

    /// Thin-feature detection threshold (mm), combining the geometric threshold,
    /// cantilever stiffness threshold (when set), and a freestanding tall-wall
    /// slenderness screen (`min(height / 6, 0.5 * D)`).
    #[must_use]
    pub(crate) fn feature_threshold(&self, height_mm: f64, tool_diameter_mm: f64, span_mm: Option<f64>) -> f64 {
        let base = self.threshold(height_mm, tool_diameter_mm, span_mm);
        let slender = (height_mm / 6.0).min(0.5 * tool_diameter_mm);
        base.max(slender)
    }

    /// Cantilever bending compliance (um/N) of a wall of height `h`, thickness `t`,
    /// span `L` (mm), and elastic modulus `E` (GPa):
    /// `delta/F = 4 * h^3 / (E * L * t^3)` (mm/N) = `4e3 * h^3 / (E_MPa * L * t^3)`.
    #[must_use]
    pub(crate) fn cantilever_compliance_um_per_n(height_mm: f64, thickness_mm: f64, span_mm: f64, modulus_gpa: f64) -> f64 {
        if !(height_mm > 0.0 && thickness_mm > 0.0 && span_mm > 0.0 && modulus_gpa > 0.0) {
            return 0.0;
        }
        let e_mpa = modulus_gpa * 1_000.0;
        (4.0 * height_mm.powi(3) / (e_mpa * span_mm * thickness_mm.powi(3))) * 1_000.0
    }

    /// Tip deflection (mm) under radial cutting force `side_force_n` (N).
    #[must_use]
    pub(crate) fn cantilever_deflection_mm(
        height_mm: f64,
        thickness_mm: f64,
        span_mm: f64,
        modulus_gpa: f64,
        side_force_n: f64,
    ) -> f64 {
        if !side_force_n.is_finite() || side_force_n <= 0.0 {
            return 0.0;
        }
        Self::cantilever_compliance_um_per_n(height_mm, thickness_mm, span_mm, modulus_gpa) * side_force_n * 1e-3
    }

    /// Minimum wall thickness (mm) whose cantilever tip deflection stays within
    /// `deflection_limit_mm`. Returns `0.0` when stiffness parameters are unset.
    #[must_use]
    pub(crate) fn stiffness_threshold_mm(&self, height_mm: f64, span_mm: f64) -> f64 {
        let (Some(e_gpa), Some(force_n), Some(limit_mm)) = (self.modulus_gpa, self.side_force_n, self.deflection_limit_mm) else {
            return 0.0;
        };
        if !(height_mm > 0.0 && span_mm > 0.0 && e_gpa > 0.0 && force_n > 0.0 && limit_mm > 0.0) {
            return 0.0;
        }
        let e_mpa = e_gpa * 1_000.0;
        let t3 = 4.0 * force_n * height_mm.powi(3) / (e_mpa * span_mm * limit_mm);
        if t3.is_finite() && t3 > 0.0 { t3.cbrt() } else { 0.0 }
    }

    /// Active thin threshold (mm): `max(geometric_threshold, stiffness_threshold)`.
    #[must_use]
    pub(crate) fn threshold(&self, height_mm: f64, tool_diameter_mm: f64, span_mm: Option<f64>) -> f64 {
        let geom = self.geometric_threshold(height_mm, tool_diameter_mm);
        let stiff = span_mm.map_or(0.0, |l| self.stiffness_threshold_mm(height_mm, l));
        geom.max(stiff)
    }

    /// Whether a wall/piece of `thickness_mm` at exposed `height_mm` is thin.
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn is_thin(&self, thickness_mm: f64, height_mm: f64, tool_diameter_mm: f64, span_mm: Option<f64>) -> bool {
        thickness_mm < self.threshold(height_mm, tool_diameter_mm, span_mm)
    }

    /// Maximum axial band height (mm) keeping a wall within `deflection_limit_mm`.
    #[must_use]
    pub(crate) fn recommended_band_height_mm(&self, height_mm: f64, thickness_mm: f64, span_mm: f64) -> Option<f64> {
        let (Some(e_gpa), Some(force_n), Some(limit_mm)) = (self.modulus_gpa, self.side_force_n, self.deflection_limit_mm) else {
            return None;
        };
        if !(height_mm > 0.0 && thickness_mm > 0.0 && span_mm > 0.0 && e_gpa > 0.0 && force_n > 0.0 && limit_mm > 0.0) {
            return None;
        }
        if Self::cantilever_deflection_mm(height_mm, thickness_mm, span_mm, e_gpa, force_n) <= limit_mm {
            return None;
        }
        let h_band = (limit_mm * e_gpa * span_mm * thickness_mm.powi(3) / (4.0 * force_n * 1e-3)).cbrt();
        (h_band.is_finite() && h_band > 0.0 && h_band < height_mm).then_some(h_band)
    }

    /// Reduced `(load_scale, feed_scale)` near a thin wall or compliant section.
    /// Returns `(1.0, 1.0)` when the wall thickness meets the active threshold.
    #[must_use]
    pub(crate) fn cut_scales(&self, thickness_mm: f64, height_mm: f64, tool_diameter_mm: f64, span_mm: Option<f64>) -> (f64, f64) {
        let thr = self.threshold(height_mm, tool_diameter_mm, span_mm);
        if thr <= 1e-9 || thickness_mm >= thr {
            return (1.0, 1.0);
        }
        let ratio = (thickness_mm / thr).clamp(0.25, 1.0);
        let load_scale = (0.5 + 0.5 * ratio).clamp(0.5, 1.0);
        let feed_scale = (0.5 + 0.5 * ratio * ratio).clamp(0.5, 1.0);
        (load_scale, feed_scale)
    }
}

/// Feed modulation factor holding cut cross-section `ae * ap` to `target_section`,
/// capped at `1.0` (never exceeds nominal feed) and floored at `min_scale`.
#[must_use]
pub(crate) fn section_feed_scale(section_mm2: f64, target_section_mm2: f64, min_scale: f64) -> f64 {
    if !(section_mm2.is_finite() && target_section_mm2.is_finite() && target_section_mm2 > 0.0 && section_mm2 > 1e-10) {
        return 1.0;
    }
    (target_section_mm2 / section_mm2).clamp(min_scale.clamp(0.1, 1.0), 1.0)
}

/// Measurements of one 4-connected standing uncut stock component.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct PieceMetrics {
    pub label: u32,
    pub area_mm2: f64,
    pub thickness_mm: f64,
    pub height_mm: f64,
    pub wrap_deg: f64,
    pub attachment_mm: f64,
    pub thin: bool,
    pub backed: bool,
    pub centroid: Point2,
    pub bounds: (Point2, Point2),
    pub grid_bbox: (usize, usize, usize, usize),
}

/// A thin protected feature (rib, narrow island, tall web / peninsula) found
/// in the part geometry prior to cutting, localized to its thin ridge cells.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct ThinFeature {
    pub thickness_mm: f64,
    pub span_mm: f64,
    pub height_mm: f64,
    pub centroid: Point2,
    pub axis: Point2,
    pub normal: Point2,
    pub bounds: (Point2, Point2),
    pub compliance_um_per_n: Option<f64>,
    pub recommended_band_mm: Option<f64>,
}

/// A reserved half-disc ("half-moon") attached along its diameter to a real
/// part wall, used as a fallback when even-front rebalancing cannot avoid a
/// wrapped thin remnant.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct SupportCap {
    pub shape: Region,
    pub center: Point2,
    pub radius_mm: f64,
    pub attachment_mm: f64,
    pub wrap_arc: Vec<Point2>,
}

/// Summary of an independent sequence replay audit over an adaptive plan.
#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub(crate) struct AuditSummary {
    pub sliver_events: usize,
    pub singularity_events: usize,
    pub unresolved_unsafe_pieces: usize,
    pub peel_events: usize,
    pub max_wrap_deg: f64,
    pub min_attachment_mm: f64,
    pub min_thickness_mm: f64,
    pub checkpoints: usize,
    pub max_side_imbalance_mm: f64,
}
