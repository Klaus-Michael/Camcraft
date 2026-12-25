//! Split from `machining3d.rs` by M5.0.1; structure only.


use crate::machining2d::{
    GenError, PassStart, PocketStrategy,
};
use crate::links::Links;
use crate::stock_sim::StockError;
/// The sim's chord budget for arc moves - the sagitta law's own number,
/// the same one `Move::chords` is tested at. Finer than the lattice by
/// four decades, coarser than any gouge tolerance: chords under-sweep
/// the arc, which the stock_sim header makes conservative by law.
pub(super) const CHORD_TOL: f64 = 0.01;

impl From<StockError> for GenError {
    fn from(e: StockError) -> Self {
        match e {
            StockError::Geo(g) => GenError::Geo(g),
            StockError::Invalid(s) => GenError::Invalid(s),
        }
    }
}

/// The entry family and the engagement law moved to the crate's
/// `entry` seam in M5.1 H, so the planar pocket can engage its levels
/// the way the 3-D ladder does; the paths callers always used stay
/// exactly that.
pub use crate::entry::{engagement_step, Entry3D};

/// Everything `pocket3d` needs, all numbers resolved (heights are the
/// operation layer's business, same seam as `machining2d`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pocket3DParams {
    pub tool_diameter: f64,
    pub stepover: f64,
    pub stock_to_leave: f64,
    pub clearance_z: f64,
    pub top_z: f64,
    pub bottom_z: f64,
    pub stepdown: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    pub climb: bool,
    pub strategy: PocketStrategy,
    /// Between-ring hop plane within one level (same law as 2-D).
    pub retract_z: Option<f64>,
    pub entry: Entry3D,
    /// Helix centerline circle radius (mm); validated ≤ tool radius so
    /// successive turns overlap and the dive cuts a clean bore.
    pub helix_radius: f64,
    /// The `Adaptive` and `OffsetRings` strategies' optimal load: radial
    /// width of cut as a fraction of the tool diameter (ae/D, M11.4 B -
    /// `crate::load`; ignored by the other strategies, still validated
    /// finite). Under `Adaptive` it is the HSM planner's load per level
    /// (`hsm`, M11.4's port); under `OffsetRings` the ring step is
    /// `optimal_load x D` - constant-engagement roughing's geometry law
    /// (M2.1c), the contact angle derived.
    pub optimal_load: f64,
    /// Level transitions and links (M11.2 C/D); [`Links::ROUGH3D`] is
    /// the ladder every earlier 3-D rough posted (its pass links have
    /// always stayed down where proved).
    pub links: Links,
    /// Pass starts at (#3361, the shared type of #3316): the side each
    /// level's rings start on under Waterline and Offset rings. Auto is
    /// the core-first order every earlier 3-D rough cut, byte for byte.
    /// The start and exit points of #1448 go beside this field.
    pub pass_start: PassStart,
}

impl Pocket3DParams {
    /// The highest the material stands over the region (#4749): Top Z,
    /// or the carried stock's top where the application stated one above
    /// it (`Approach::entry_top`, #1559). Every descent that starts "over
    /// the material" starts over this plane, never over Top Z alone.
    #[must_use]
    pub fn material_top(&self) -> f64 {
        self.links.approach.entry_top(self.top_z)
    }

    pub(super) fn validate(&self) -> Result<(), GenError> {
        let mut finite = [
            self.tool_diameter,
            self.stepover,
            self.stock_to_leave,
            self.clearance_z,
            self.top_z,
            self.bottom_z,
            self.stepdown,
            self.feed,
            self.plunge_feed,
            self.helix_radius,
            self.optimal_load,
        ]
        .into_iter()
        .all(f64::is_finite);
        finite &= self.retract_z.is_none_or(f64::is_finite);
        if !finite {
            return Err(GenError::Invalid("parameters must be finite".into()));
        }
        if self.tool_diameter <= 0.0 || self.stepdown <= 0.0 {
            return Err(GenError::Invalid("diameter and stepdown must be positive".into()));
        }
        if !self.strategy.steps_by_load() && self.stepover <= 0.0 {
            return Err(GenError::Invalid("stepover must be positive".into()));
        }
        // The reach law of the strategies that space by the stepover, the
        // same as the 2D Pocket's (`machining2d::pocket`). Two parallel
        // rows a step apart cover the floor between them up to the
        // diameter, and grazing rows close its edges: Zigzag, and Auto
        // (it resolves to Waterline only inside the bound under it).
        // A ring's inner floor has no second ring in its middle: a point
        // there can stand a whole step from the last ring, and a corner
        // more than half of one, so Waterline holds to one radius (#8136).
        // Rotary Offset and Multi-Axis Rough lay the same rings from these
        // parameters and take the same law. The app holds rows and rings of a
        // tool whose tip is not flat to less (`operation::waterline_reach`). Adaptive and Offset rings
        // space by the optimal load (`tiling_step`) and the page hides the
        // field, so a stale value left over from Zigzag must not refuse
        // them (#1512).
        if self.strategy == PocketStrategy::Waterline && self.stepover > self.tool_diameter * 0.5 + 1e-9 {
            // Rounded down, so the value in the text is always accepted.
            let most = (self.tool_diameter * 500.0 + 1e-6).floor() * 1e-3;
            return Err(GenError::Invalid(format!(
                "stepover {:.3} mm leaves bands the tool cannot reach (at most {most:.3} mm for the Waterline strategy, half the tool diameter)",
                self.stepover
            )));
        }
        if !self.strategy.steps_by_load() && self.stepover > self.tool_diameter {
            return Err(GenError::Invalid(format!(
                "stepover {} mm must be within the tool diameter ({} mm)",
                self.stepover, self.tool_diameter
            )));
        }
        if self.feed <= 0.0 || self.plunge_feed <= 0.0 {
            return Err(GenError::Invalid("feeds must be positive".into()));
        }
        if self.stock_to_leave < 0.0 {
            return Err(GenError::Invalid("stock to leave must not be negative".into()));
        }
        // #4739: the tip's corner radius, laid over from the tool.
        let c = self.links.approach.tool_corner;
        if !c.is_finite() || c < 0.0 || c > self.tool_diameter * 0.5 {
            return Err(GenError::Invalid(format!(
                "the tool's corner radius {c} mm must be between 0 and the tool radius ({} mm)",
                self.tool_diameter * 0.5
            )));
        }
        // #4976: the flute length the tip's arc stands in, laid over too.
        let f = self.links.approach.tool_flute;
        if f.is_nan() || f < 0.0 {
            return Err(GenError::Invalid(format!("the tool's flute length {f} mm must not be negative")));
        }
        if self.top_z < self.bottom_z {
            return Err(GenError::Invalid("cut top below cut bottom".into()));
        }
        if self.clearance_z < self.top_z {
            return Err(GenError::Invalid("clearance plane below the first cut level".into()));
        }
        if self.retract_z.is_some_and(|rz| rz < self.top_z) {
            return Err(GenError::Invalid("retract plane sits inside the material".into()));
        }
        self.links.validate().map_err(|e| GenError::Invalid(e.into()))?;
        // #4704: the one helix law, capped at the tool radius.
        let cap = Some(self.tool_diameter * 0.5);
        if let Some(why) = crate::entry::helix_radius_refusal(self.entry, &self.links, self.helix_radius, cap) {
            return Err(GenError::Invalid(why));
        }
        if matches!(self.strategy, PocketStrategy::Adaptive | PocketStrategy::OffsetRings) {
            // The law's own bounds: a zero load is a zero step (an
            // infinite ladder), and past half the diameter (90 degrees
            // of contact) the step passes one radius - past where consecutive rings still overlap,
            // which is where the waterline reach law already says
            // rings stop covering honestly.
            if !crate::load::load_in_door(self.optimal_load) {
                return Err(GenError::Invalid(
                    "optimal load must be in (0, 50] % of the tool diameter".into(),
                ));
            }
        }
        Ok(())
    }

    /// What actually spaces the passes at a level: the engagement-law
    /// step under `Adaptive`, the stated stepover otherwise. Everything
    /// that reads the tiling - the pass plan and the sim's cell size -
    /// asks this one function, so a grid can never be coarser than the
    /// law's own bands.
    pub(super) fn tiling_step(&self) -> f64 {
        if self.strategy.steps_by_load() {
            crate::load::load_step(self.tool_diameter, self.optimal_load)
        } else {
            self.stepover
        }
    }
}
