//! The contour's parameter model (moved out of `contour.rs` by M11.2,
//! structure only): leads, side, the numbers, and the door that refuses
//! nonsense before any geometry is touched. Provenance: published CAM
//! practice for lead-in families and multi-depth profiling (see
//! `contour.rs`); the model is ours, no vendor material.

use crate::entry::Entry3D;
use crate::links::Links;
use crate::path_picks::PathPicks;

use super::face::GenError;

/// The largest stock to leave a 2D Contour accepts, in mm (#5979). No
/// machine travels a metre past the part, so a larger value is a typo or a
/// hostile file. Provenance: a command-door bound for a fuzz finding; no
/// vendor text.
pub const MAX_STOCK_TO_LEAVE_MM: f64 = 1000.0;

/// The by-name refusal of a stock to leave past [`MAX_STOCK_TO_LEAVE_MM`].
#[must_use]
pub fn stock_to_leave_refusal(stock_to_leave: f64) -> Option<String> {
    (stock_to_leave.is_finite() && stock_to_leave > MAX_STOCK_TO_LEAVE_MM).then(|| {
        format!("stock_to_leave must be at most {MAX_STOCK_TO_LEAVE_MM} mm (got {stock_to_leave})")
    })
}

/// #7434: a negative stock to leave cuts the wall past the drawn chain (an
/// undersize wall). The tool centre must still stand off the chain: minus
/// the tool radius or less is refused by name. Provenance: published CAM
/// practice (a negative wall allowance limited by the tool radius); no
/// vendor text.
#[must_use]
pub fn wall_stock_refusal(stock_to_leave: f64, tool_radius: f64) -> Option<String> {
    (stock_to_leave < 0.0 && tool_radius + stock_to_leave <= 0.0).then(|| {
        format!(
            "stock_to_leave {stock_to_leave} mm is as deep as the tool radius {tool_radius} mm or deeper - \
             an undersize wall needs a value above -{tool_radius} mm"
        )
    })
}

/// Entry/exit motion appended to each contour subpath. Every lead that
/// is not [`Lead::None`] keeps the tool from dwelling (and gouging) at a
/// plunge point directly on the finished wall: it starts the cut already
/// moving, in air, and joins the wall tangent-continuous. Specced from
/// published CAM practice (lead-in families: linear, quarter-arc and the
/// tangential half-arc that enters parallel to the path), no vendor
/// material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lead {
    /// Plunge straight onto the path.
    None,
    /// Start `length` behind the path along its tangent, run in, and
    /// overrun the same way on exit.
    Linear { length: f64 },
    /// Quarter arc of `radius`, tangent to the path at entry and exit,
    /// bulging to the air side. The tool starts the arc moving normal to
    /// the path. Posted as one arc move; chord error at `tolerance` only
    /// appears where a path gets flattened downstream (verification,
    /// display, the golden dump).
    Arc { radius: f64 },
    /// Half arc of `radius` (a semicircle), tangent to the path at the
    /// join: the tool plunges `2 * radius` off the wall, in air, moving
    /// *parallel* to the path, curves over and merges into the cut at the
    /// join still moving along it - G1 continuous end to end, which is
    /// what earns the name. Lead-out mirrors it: the tool overruns the
    /// end tangentially and leaves the wall moving parallel to the path.
    /// One posted arc move like [`Lead::Arc`].
    Tangential { radius: f64 },
    /// Straight in along the wall's normal from `length` out in the air,
    /// meeting the wall square (M11.3 C); lead-out mirrors it. Appended:
    /// no earlier file holds it.
    Perpendicular { length: f64 },
}

/// Which side of a contour boundary the cutter runs on - a sign law on
/// the offset and one traversal flip, nothing else. Auto is resolved by
/// the selection layer (only there does anything know what a picked ring
/// bounds); inside the generator Auto means Outside, so every
/// explicit-region caller - goldens, direct tests - keeps cutting today's
/// law byte-for-byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Side {
    /// Generator: the Outside law. The app's fill-ratio check on picked
    /// rings may resolve Auto to Inside, and says so in a note.
    #[default]
    Auto,
    /// Cutter inside the boundary: the region erodes by `r + leave` and
    /// each loop's traversal reverses, so material stays on the left and
    /// leads bulge into the bounded air - the wall of a bore. That
    /// bounded air is exactly what certifies the entry family's descents
    /// across the level planes (M8.2 A).
    Inside,
    /// Today's law: the region grows by `r + leave`, the tool grazes the
    /// boundary from the material side - a boss or an outside wall.
    Outside,
}

/// A cut level this near the tab top is the tab top (mm, #2579).
const TAB_LEVEL_TOL: f64 = 1e-6;

/// A tab taller than the cut, refused by name (#5978): its top stands above
/// Top Z, and the tab hop would follow it, past the clearance plane too. The
/// command door and `validate` both ask here. `None` without tabs.
#[must_use]
pub fn tab_depth_refusal(tab_count: u32, tab_height: f64, top_z: f64, bottom_z: f64) -> Option<String> {
    let depth = top_z - bottom_z;
    // The tolerance: 0.3 - 0.1 is one float step under 0.2.
    if tab_count == 0 || tab_height <= depth + TAB_LEVEL_TOL {
        return None;
    }
    let mm = |v: f64| (v * 1e6).round() / 1e6;
    Some(format!(
        "tab height {} mm is more than the cut depth {} mm (top minus bottom)",
        mm(tab_height),
        mm(depth)
    ))
}

/// 2D contouring: trim a material region's boundary at successive depths.
#[derive(Clone, Debug, PartialEq)]
pub struct ContourParams {
    pub tool_diameter: f64,
    /// Thickness of material deliberately left on the finished faces for
    /// a later finishing pass.
    pub stock_to_leave: f64,
    pub clearance_z: f64,
    /// Plane tab hops travel in, between the cut and `clearance_z`.
    pub retract_z: f64,
    /// First cut level; material is engaged from here down.
    pub top_z: f64,
    pub bottom_z: f64,
    pub stepdown: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    /// Climb milling under the M3 spindle every 2D op posts (#1555): the
    /// material stays on the RIGHT of travel - an outside ring runs
    /// clockwise, an inside ring counter-clockwise, and control
    /// compensation is G41; conventional reverses all three. The field
    /// means the process, not a winding: the generator applies the side.
    pub climb: bool,
    /// Which side of the boundary to cut; see [`Side`]. Only the offset
    /// sign and the traversal follow from it - hops, leads and tabs are
    /// side-agnostic.
    pub side: Side,
    pub lead: Lead,
    /// Chord tolerance for arcs: bounds how far a fitted arc may sit
    /// from the tessellation it replaces (both directions), and is the
    /// chord error arcs flatten to wherever a law needs segments.
    pub tolerance: f64,
    /// Tabs: `tab_count` bridges of `tab_width`, holding the part until
    /// the cut drops below `bottom_z + tab_height`.
    pub tab_count: u32,
    pub tab_width: f64,
    pub tab_height: f64,
    /// How a level crossing engages (M8.2 A): the family the pocket
    /// ladders already read. It applies where the descent can be
    /// certified - `Side::Inside`, whose bounded air the eroded region
    /// states exactly. On the wall side it is refused by name in the
    /// path's notes, and the graze this generator has always posted
    /// stands (the grown region would certify a chord across the
    /// part's own interior - a lie, and M8.1's distance law is the
    /// reason it is not told).
    pub entry: Entry3D,
    /// Helix centerline circle radius (mm); read only when `entry` is
    /// Helix, and certified per level by `dive_room`'s margin, not by
    /// the roughing overlap law: a contour orbit descends air, so a
    /// radius above the tool's is legal wherever the bore holds it.
    pub helix_radius: f64,
    /// Turning-point blends (M11.1 B): corners (line or arc on either
    /// side) that turn toward the air ride one tangent fillet where the
    /// law of `fillet.rs` / `fillet_arc.rs` proves it; corners toward the part, and every other refusal,
    /// stay sharp and are named in the notes with the worst corner
    /// rest. `false` - every pre-M11.1 file - is unchanged to the byte.
    pub blend_turns: bool,
    /// The corner arc's radius (#1759), read only with `blend_turns`:
    /// `None` is the tool radius every earlier file blends at; a radius
    /// is held to `corner_arc_radius`'s door.
    pub blend_radius: Option<f64>,
    /// Level transitions and links (M11.2 C/D, `contour_link`): the
    /// descent between levels, and how the tool travels between levels
    /// and between rings - clearance, the retract plane, or keep down
    /// (between levels: ring by ring, descending on the ring itself).
    /// The user's choice - nothing here is premade; [`Links::PLANAR`] is
    /// every file before the option (the old `level_link` stay-down ramp
    /// is level Keep down with a Ramp transition).
    pub links: Links,
    /// The user's start and exit picks (#1448, #3339).
    pub picks: PathPicks,
    /// Optional 2D stock footprint for entry-plunge clearance (#5438).
    /// When `Some` and non-empty, a plunge whose entire tool disc
    /// (`tool_diameter * 0.5`) stays clear of the footprint falls
    /// through air even if the tool is not centre-cutting. When `None`
    /// or empty, every plunge treats the space as solid.
    pub stock_footprint: Option<crate::geo2d::Region>,
    /// The setup's stock solid (#2658), read by the whole-model contour
    /// only: the ring of a new outline starts at the first level where
    /// stock stands in its reach. `None` - every file and caller before
    /// #2658, an unproven mesh error, carried stock - takes the material
    /// outside the part to stand up to Top Z (#2597).
    pub stock_solid: Option<super::contour_stock_start::StockSolid>,
}

impl ContourParams {
    pub(super) fn validate(&self) -> Result<(), GenError> {
        let finite = [
            self.tool_diameter,
            self.stock_to_leave,
            self.clearance_z,
            self.retract_z,
            self.top_z,
            self.bottom_z,
            self.stepdown,
            self.feed,
            self.plunge_feed,
            self.tolerance,
            self.tab_width,
            self.tab_height,
        ]
        .into_iter()
        .all(f64::is_finite);
        if !finite {
            return Err(GenError::Invalid("parameters must be finite".into()));
        }
        if self.tool_diameter <= 0.0 || self.stepdown <= 0.0 {
            return Err(GenError::Invalid("diameter and stepdown must be positive".into()));
        }
        if self.feed <= 0.0 || self.plunge_feed <= 0.0 {
            return Err(GenError::Invalid("feeds must be positive".into()));
        }
        if let Some(why) = wall_stock_refusal(self.stock_to_leave, self.tool_diameter * 0.5) {
            return Err(GenError::Invalid(why));
        }
        if let Some(why) = stock_to_leave_refusal(self.stock_to_leave) {
            return Err(GenError::Invalid(why));
        }
        if self.top_z < self.bottom_z {
            return Err(GenError::Invalid("cut top below cut bottom".into()));
        }
        if self.clearance_z < self.top_z {
            return Err(GenError::Invalid("clearance plane below the first cut level".into()));
        }
        if self.retract_z < self.top_z {
            // Hops travel at the retract plane; one at or below the
            // material top would drag across solid - a gouge by
            // definition, refused by name. Above clearance is legal in
            // old files and gets clamped, not refused (see `contour`).
            return Err(GenError::Invalid("retract plane sits inside the material".into()));
        }
        if self.tolerance <= 0.0 {
            return Err(GenError::Invalid("tolerance must be positive".into()));
        }
        match self.lead {
            Lead::None => {}
            Lead::Linear { length } if length >= 0.0 && length.is_finite() => {}
            Lead::Arc { radius } if radius > 0.0 => {}
            Lead::Tangential { radius } if radius > 0.0 => {}
            Lead::Perpendicular { length } if length >= 0.0 && length.is_finite() => {}
            _ => return Err(GenError::Invalid("bad lead-in parameters".into())),
        }
        if self.tab_count > 0 && (self.tab_width <= 0.0 || self.tab_height < 0.0) {
            return Err(GenError::Invalid("tabs need positive width".into()));
        }
        if let Some(why) = tab_depth_refusal(self.tab_count, self.tab_height, self.top_z, self.bottom_z) {
            return Err(GenError::Invalid(why));
        }
        if let Some(why) = super::contour_tab_at::door(self.tab_count, &self.picks) {
            return Err(GenError::Invalid(why));
        }
        self.links.validate().map_err(|e| GenError::Invalid(e.into()))?;
        if let Some(why) = self.picks.refusal() {
            return Err(GenError::Invalid(why));
        }
        if self.blend_turns {
            super::fillet_tally::corner_arc_radius(self.blend_radius, self.tool_diameter).map_err(GenError::Invalid)?;
        }
        // #4704's one helix law, positivity only
        if let Some(why) = crate::entry::helix_radius_refusal(self.entry, &self.links, self.helix_radius, None) {
            // Only positivity: the roughing ladders cap the radius at
            // the tool's so successive turns overlap, but a contour
            // orbit descends an already-open bore and cuts nothing on
            // the way down - fit is certified per level by `dive_room`
            // against the wall, which is where a too-wide disc is
            // refused (loudly, as a substitution).
            return Err(GenError::Invalid(why));
        }
        Ok(())
    }

    /// The lead-out's shape (M11.3 C): the approach's own, or the
    /// lead-in mirrored - every file before the option.
    pub(super) fn lead_out_shape(&self) -> Lead {
        self.links.approach.lead_out.unwrap_or(self.lead)
    }

    /// Attach an optional 2D stock footprint for entry-plunge checks.
    pub fn with_stock_footprint(mut self, footprint: Option<crate::geo2d::Region>) -> Self {
        self.stock_footprint = footprint;
        self
    }

    /// The material's top over the first level (#1559): the top of the
    /// cut, or the stock the application says is carried above it.
    pub(super) fn entry_top(&self) -> f64 {
        self.links.approach.entry_top(self.top_z)
    }

    /// Safe traverse plane over carried stock (`entry_top + plunge_height`,
    /// capped at `clearance_z`), never below `plane` (#8810).
    pub(super) fn carried_hop(&self, plane: f64) -> f64 {
        super::start_plane::carried_hop(self.entry_top(), self.links.approach.plunge_height, self.clearance_z, plane)
    }

    /// True if the tool disc centred at `xy` overlaps known stock, or if
    /// no stock footprint was provided ("unseen stock is solid").
    pub(super) fn over_stock(&self, xy: crate::geo2d::Point2) -> bool {
        if !xy.x.is_finite() || !xy.y.is_finite() {
            return true;
        }
        crate::plunge_law::Solid {
            top: self.entry_top(),
            footprint: self.stock_footprint.as_ref().filter(|r| !r.is_empty()),
        }
        .under(xy, self.tool_diameter * 0.5)
    }

    /// Cut levels from `top_z` down to `bottom_z`, always ending exactly
    /// at the bottom (same snap rule as facing rows).
    pub(super) fn levels(&self) -> Result<Vec<f64>, GenError> {
        super::equal_steps::cut_levels_for(self.top_z, &self.links.approach,self.bottom_z, self.stepdown)
    }

    /// [`Self::levels`] for a closed ring, with the tab top as a level
    /// (#2579): a ring is cut whole down to `bottom_z + tab_height` and
    /// with tab windows below it, so the tab is `tab_height` tall for any
    /// stepdown. Without that level the last whole ring was the stepdown
    /// level above the tab top, and the tab stood up to it. A level
    /// within [`TAB_LEVEL_TOL`] of the tab top becomes the tab top itself
    /// (a float one step under it would carry the tabs). A tab top at Top
    /// Z adds nothing: every level carries the tabs. An open run has no
    /// tabs and reads [`Self::levels`].
    pub(super) fn ring_levels(&self) -> Result<Vec<f64>, GenError> {
        let mut zs = self.levels()?;
        if self.tab_count == 0 || self.tab_height <= TAB_LEVEL_TOL {
            return Ok(zs);
        }
        // The same sum the tabbed-level test reads (`contour::emit_band`).
        let tab_top = self.bottom_z + self.tab_height;
        if let Some(z) = zs.iter_mut().find(|z| (**z - tab_top).abs() <= TAB_LEVEL_TOL) {
            *z = tab_top;
        } else if tab_top < self.top_z - TAB_LEVEL_TOL {
            let at = zs.iter().position(|&z| z < tab_top).unwrap_or(zs.len());
            zs.insert(at, tab_top);
        }
        Ok(zs)
    }
}

#[cfg(test)]
#[path = "contour_stock_extreme_tests.rs"]
mod contour_stock_extreme_tests;
