//! The entry, lead and engagement parameters of a level ladder (M11.3
//! B/C/D): how each entry motion is shaped (ramp angle and leg length,
//! ramp per level or from the top of the cut; helix radius range, pitch
//! or angle, direction; arc radius and sweep; plunge feed height), the
//! contour's lead geometry (lead-out shape, extensions, vertical lead-in
//! height, overlap, an axis-aligned lead start), and the feeds and the
//! engagement limit at entry. Every field's zero / default is the
//! pre-M11.3 behaviour, so a default `Approach` posts today's moves byte
//! for byte.
//!
//! Provenance: the standard entry/lead parameter vocabulary of published
//! CAM practice and machining handbooks (ramp angle and length, helical
//! entry radius and pitch, tangent-arc and linear leads with extensions,
//! closed-contour overlap, reduced entry feeds); the feed-vs-engagement
//! law is the material-removal-rate reading of radial engagement (MRR
//! ~ ae * vf, held at the limit's value) on top of the M2.1 / M11.4
//! engagement geometry. Our own model; no vendor material consulted.

use crate::machining2d::Lead;

mod params;
mod typed_hole;

pub use typed_hole::{HOLE_EXISTS, TypedHole};

/// Where the cutter radius is taken off the contour (M13.11). In the
/// computer, the generator walks the cutter-centre path and the control
/// runs it verbatim (every file before the option). In the control, the
/// post writes the PART contour under G41/G42 with the tool's offset
/// register, the control offsets by the radius it holds, and the
/// operator can shim a worn cutter at the pendant. The engage and cancel
/// must ride straight leads at least a radius long (RS-274 / ISO 6983
/// startup and cancel block behaviour); the generator refuses control
/// compensation by name where the leads cannot carry it. In wear
/// (#38), the generator walks the cutter-centre path at the nominal
/// radius as in computer, and the post writes THAT path under
/// G41/G42 Dn with the register holding only the wear delta (zero on
/// a new cutter) - the same engage / cancel leads and the same lead
/// law as in control, since the control builds and withdraws the
/// (small) offset over the same blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Compensation {
    #[default]
    Computer,
    Control,
    Wear,
}

impl Compensation {
    /// Does the control take an offset (G41/G42) at all?
    #[must_use]
    pub fn in_control(self) -> bool {
        self != Compensation::Computer
    }

    /// The mode's name in refusals: "control" or "wear".
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Compensation::Computer => "computer",
            Compensation::Control => "control",
            Compensation::Wear => "wear",
        }
    }
}

/// The parameter set. `Approach::DEFAULT` is the identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Approach {
    // --- B: entry shapes ---
    /// Maximum descent angle (degrees) of the entry Ramp; `0` keeps the
    /// one straight chord every pre-M11.3 ramp posted. Set, the ramp
    /// zig-zags along the first cut at no more than this angle.
    pub ramp_angle: f64,
    /// Longest leg (mm, XY) of any ramp - the chord or each zig-zag leg;
    /// `0` is no limit.
    pub ramp_max_len: f64,
    /// `true` ramps every level from the top of the cut (down through the
    /// levels already cleared); `false` - the default - from the plane
    /// above (per level).
    pub ramp_to_depth: bool,
    /// Smallest helix radius tried (mm) when the op's radius fits
    /// nowhere: the radius halves toward it before the plunge stands in.
    /// `0` tries the op's radius only.
    pub helix_min_radius: f64,
    /// Entry helix Z per turn (mm); `0` keeps the entry's law (one turn
    /// per helix diameter of drop).
    pub helix_pitch: f64,
    /// Entry helix descent angle (degrees); `0` uses the pitch. Set, the
    /// pitch is `2 pi r tan(angle)` at the radius flown.
    pub helix_angle: f64,
    /// Helix sense: `false` is counter-clockwise (G3), every pre-M11.3
    /// helix.
    pub helix_cw: bool,
    /// Arc entry radius (mm); `0` asks the kind's nominal (the tool
    /// diameter).
    pub arc_radius: f64,
    /// Arc entry sweep (degrees, at most 90); `0` sweeps whatever covers
    /// the drop. A shorter sweep covers less of the drop: the rest is an
    /// axial feed at the arc's start.
    pub arc_sweep: f64,
    /// The pocket's horizontal arc entry (M11.3, owed): the chosen entry
    /// descends at the arc's start - in the pocket's legal area - and a
    /// G17 arc at [`Self::arc_radius`] / [`Self::arc_sweep`] (a quarter
    /// turn when `0`) runs tangentially onto the first pass. `false` -
    /// the default - descends onto the pass start itself, as before.
    pub arc_xy: bool,
    /// Enter down holes an earlier drilling operation opened (#1449, the
    /// 2-D pocket only): where the application has PROVED a hole open
    /// under the tool's disc to a level's depth, the level's entry is a
    /// straight plunge down it instead of the chosen helix or ramp. The
    /// holes themselves ride the generator call, never this flag.
    /// `false` - the default - never reads a hole.
    pub predrilled: bool,
    /// "Pre-drilled only" (#1449), read with [`Self::predrilled`]: a
    /// descent into material that no proved hole serves refuses the
    /// operation by name ([`PREDRILLED_ONLY_REFUSAL`]); it never stands
    /// down to the helix or ramp. `false` - the default - keeps the asked
    /// entry there, named.
    pub predrilled_only: bool,
    /// Height above the material (mm) a plunge rapids down to before it
    /// feeds (held under the retract plane); also where an angle-bounded
    /// ramp starts on the first level. `0` feeds the whole way from the
    /// traverse plane, as every pre-M11.3 path did; the default is
    /// [`DEFAULT_PLUNGE_HEIGHT`].
    pub plunge_height: f64,
    /// Where a 2-D vertical plunge changes from rapid to feed (#4720):
    /// `Auto` - the default - reads [`Self::plunge_height`]; a stated
    /// offset or absolute Z replaces it for plunges only. Helix, ramp and
    /// arc entries keep their own start heights.
    pub feed_start: crate::feed_start::FeedStart,
    /// Approach distance (mm, #3745): how far outside the stock boundary
    /// the entry of a pass that starts Inside or Outside descends, in air,
    /// before it moves in the cut plane onto the first ring. The entry
    /// sub-issue of #3741 reads it; the default is
    /// [`DEFAULT_APPROACH_DISTANCE`].
    pub approach_distance: f64,
    /// The top of the setup's stock in the generator's frame, when the
    /// application knows it (#2004): the input of the level law. Above
    /// Top Z, the law keeps a level at Top Z (`machining2d::cut_levels_under`).
    /// `None` - the default - reads Top Z as the stock top. Set for every
    /// operation; the entry never reads it (that is
    /// [`Approach::material_top`], #1559, set only where the entry carries
    /// stock).
    pub stock_top: Option<f64>,
    /// #4131: a clipped contour whose lead was refused may rapid down only
    /// as far as [`Self::stock_top`], and only when this is set. Generation
    /// sets it for a tilted frame. `false` — the default, every upright
    /// job — keeps the scalar entry stop. `stock_top` is still set on that
    /// job (#2004); it must not move the rapid.
    pub rapid_at_stock_cap: bool,
    /// The depth ladder's mode (#2012): `true` cuts the same number of
    /// levels in equal steps (`machining2d::equal_stepdown`); `false` -
    /// the default, every earlier file - steps by the full stepdown and
    /// keeps the remainder in the last step.
    pub equal_steps: bool,
    /// A typed pre-drilled entry point (#1449, the 2-D pocket only, read
    /// with [`Self::predrilled`]): a hole that no drilling operation of
    /// the program proves, taken on the user's explicit choice
    /// [`TypedHole::exists`] only. `None` - the default - is no typed
    /// point.
    pub typed_hole: Option<TypedHole>,
    // --- D: feeds and engagement at entry ---
    /// Feed of ramp, helix and arc descents (mm/min); `0` is the cutting
    /// feed.
    pub ramp_feed: f64,
    /// Feed of the entry's plunges (mm/min); `0` is the op's plunge feed.
    pub plunge_feed: f64,
    /// Optional feed rate (mm/min) for vertical retracts out of a cut level
    /// up to that level's rapid-to-feed switch height (#4719, 2D Pocket only).
    /// `None` (default) keeps rapid vertical retracts unchanged.
    pub retract_feed: Option<f64>,
    /// Lead-in feed as a percentage of the cutting feed (the contour's
    /// lead-in, a ladder's dive link onto the first cut); `100` is today.
    pub lead_feed_pct: f64,
    /// Radial engagement limit at entry, as a fraction of the tool
    /// diameter; `0` is off. A descent and the cut out of it engage the
    /// full diameter, so over the limit their feeds scale by the limit.
    pub max_engagement: f64,
    // --- C: the contour's lead geometry ---
    /// The lead-out's shape; `None` mirrors the lead-in (today).
    pub lead_out: Option<Lead>,
    /// Straight extension before the lead-in (mm), along its start.
    pub ext_in: f64,
    /// Straight extension after the lead-out (mm), along its end.
    pub ext_out: f64,
    /// The lead-in starts this far (mm) above the cut plane and descends
    /// along itself onto the cut; `0` is a flat lead.
    pub lead_height: f64,
    /// Overlap (mm) past the start on closed rings before the lead-out.
    pub overlap: f64,
    /// #7479: a level of the wrap ladder (Rotary Offset) ends in a
    /// quarter arc rising tangent to its last cut, proved in the level's
    /// own room, instead of the straight lift; `false` - every earlier
    /// file - lifts straight. Read by the 3-D ladder's level end only.
    pub level_exit_arc: bool,
    /// Prefer a ring start whose tangent is X- or Y-aligned (within
    /// [`Self::axis_tol`]): an arc entry there posts as a true G18/G19.
    pub axis_start: bool,
    /// The axis-alignment tolerance (degrees).
    pub axis_tol: f64,
    /// Where the cutter radius is compensated (M13.11, the contour's
    /// choice; every other ladder reads it as `Computer`).
    pub compensation: Compensation,
    /// Can the tool plunge axially into solid (M11.3, the user's safety
    /// call)? Not a saved parameter: the application lays the tool's own
    /// `center_cutting` over it for each generation, so a stored op
    /// always holds `true`. A tool that is not centre-cutting never dives
    /// into the level's solid - the helix, then the ramp, stand in, or
    /// the operation is refused by name.
    pub center_cutting: bool,
    /// The corner radius of the tool's tip (mm, #4739): 0 for a square
    /// end, the radius for a ball, between for a bull nose. Not a saved
    /// parameter: laid over from the tool for each generation, as
    /// `center_cutting` is. The 3-D ladder's level fit reads it.
    pub tool_corner: f64,
    /// The tool's flute length (mm, #4976), laid over as `tool_corner`
    /// is. The tip's corner arc stands only up to it: a shorter flute
    /// has the body above it. Infinite: the arc is whole.
    pub tool_flute: f64,
    /// The top of the material standing over the operation's region when
    /// it is above the top of the cut (#1559): the stock a Top set below
    /// the faced or raw top carries. Not a saved parameter: the
    /// application lays it over each generation's copy, read from the
    /// stock and the program ahead. `Some` starts the first descent at the
    /// plunge height over it and feeds down through the carried stock to
    /// the first level - never a rapid into it. `None` (every stored op):
    /// the top of the cut is the material's top, as before.
    pub material_top: Option<f64>,
    /// #6548: the contour's closed rings step down in place between levels
    /// where the stay-down proof holds (`machining2d::contour_stay_default`).
    /// Not a saved parameter: the application lays it over a 2D Contour
    /// generation's copy where the stored level link is `Auto`, and reads
    /// the link as `Clearance`. `false` - every other op - keeps the level
    /// link as stated.
    pub stay_down_closed: bool,
}

/// The note prefix of a non-centre-cutting fallback.
pub const NOT_CENTER_CUTTING: &str = "entry: the tool is not centre-cutting and may not plunge into solid";
/// The note that refuses an operation: no legal entry arm for a tool
/// that is not centre-cutting. Generators turn it into their error.
pub const CENTER_CUT_REFUSAL: &str = "entry refused: the tool is not centre-cutting";

/// #5612: an entry Ramp with no ramp angle rides the default angle
/// (`links::DEFAULT_RAMP_ANGLE`) along the first cut; where that ramp is
/// too short and no helix stands in, the operation is refused by name -
/// never a steep chord or a plunge into solid. The text does not advise
/// "set a ramp angle": with an angle set a pass restart with no clear ramp or
/// helix still takes the old named plunge until #5730 lands.
pub const RAMP_ENTRY_REFUSAL: &str =
    "entry refused: no ramp at the default ramp angle and no helix fits; try a smaller helix radius or another entry";

/// A low return crossed an earlier feed and has no proved rapid landing.
pub const MICROLIFT_REFUSAL: &str = "entry refused: a crossing microlift has no proved rapid landing; use another entry or pocket strategy";

/// #3746: a start-side pass (Inside or Outside) has no air entry and no
/// named stand-in that is not a plunge into material.
pub const AIR_ENTRY_REFUSAL: &str = "entry refused: the start-side pass has no safe entry";

/// #3884 (the maintainer's rule on #3741: an Outside pass goes down in air
/// outside the stock, never by a helix or a ramp): a selected Arc on an
/// Outside ring pass that has no entry in air.
pub const OUTSIDE_AIR_REFUSAL: &str =
    "entry refused: no air room for an Outside entry: set a stock, or choose an Inside start or a Helix, Ramp or Plunge entry";

/// #1449: "pre-drilled only" is on, and a descent into material has no
/// proved hole to go down.
pub const PREDRILLED_ONLY_REFUSAL: &str = "entry refused: pre-drilled only is on";

/// #8368: a 2D Contour keep-down ring-to-ring link that lifted for stock
/// the level above did not cut, with no column at the next ring's lead-in
/// that the level above opened.
pub const KEEP_DOWN_DIVE_REFUSAL: &str = "entry refused: the keep-down ring-to-ring dive has no opened column";

/// #8368: a 2D Contour bore-side level whose asked entry did not fit and
/// whose stand-in axial dive finds no point (its own, nor the lead-in's
/// start) where the level above cleared the tool disc.
pub const CONTOUR_DIVE_REFUSAL: &str = "entry refused: the stand-in axial dive has no column the level above opened";

/// #8610: a 3-D rough's straight feed would take more than one stepdown of
/// the stock that stands there now, no helix or ramp stands in, and the tool
/// is not centre-cutting, so it may not go down in steps.
pub const DEEP_PLUNGE_REFUSAL: &str = "entry refused: a straight plunge would take more than one stepdown of standing stock";

/// The refusal a ladder raises for an unsafe entry or return.
#[must_use]
pub fn refusal(path: &crate::cl::Toolpath) -> Option<String> {
    path.notes
        .iter()
        .find(|n| {
            [
                CENTER_CUT_REFUSAL,
                MICROLIFT_REFUSAL,
                RAMP_ENTRY_REFUSAL,
                AIR_ENTRY_REFUSAL,
                OUTSIDE_AIR_REFUSAL,
                PREDRILLED_ONLY_REFUSAL,
                KEEP_DOWN_DIVE_REFUSAL,
                CONTOUR_DIVE_REFUSAL,
                DEEP_PLUNGE_REFUSAL,
                crate::feed_start::FEED_START_REFUSAL,
            ]
            .iter()
            .any(|r| n.starts_with(r))
        })
        .cloned()
}

/// The default axis-alignment tolerance, degrees.
pub const DEFAULT_AXIS_TOL: f64 = 1.0;

/// The default plunge height (M11.3, the user's hand-test: "why does the
/// path first plunge straight into the material?"): a plunge rapids to
/// 2 mm over the material under it - or the retract plane, if lower - and
/// feeds only that last stretch, never tens of millimetres of air.
pub const DEFAULT_PLUNGE_HEIGHT: f64 = 2.0;

/// The default approach distance (#3745, the maintainer: "starting outside
/// the stock boundary with a given value"): 2 mm of clear air between the
/// tool's edge and the stock boundary, the same clearance as
/// [`DEFAULT_PLUNGE_HEIGHT`] keeps above the material.
pub const DEFAULT_APPROACH_DISTANCE: f64 = 2.0;

/// The refusal of an approach distance that is negative or not finite.
pub const APPROACH_DISTANCE_REFUSAL: &str = "the approach distance outside the stock must be zero or a positive length in mm";

impl Default for Approach {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The note an over-limit entry leaves, said once.
pub const ENGAGEMENT_NOTE: &str = "entry: a descent and the cut out of it engage the full tool diameter";
