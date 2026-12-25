//! The area controls of an operation (M11.5): the selection says WHERE,
//! these say HOW FAR - tool containment against the boundary, a grow /
//! shrink offset, an extension past exterior edges, extra include /
//! exclude boundaries, and an open (or closed) boundary with a side.
//! Plain data only; the law that applies them is
//! `operation::boundary`, the world reads are `operation::boundary_ctx`.
//!
//! Provenance: our own design notes on 2.5D machining boundaries (tool
//! inside / on / outside a boundary and offset-with-corner-style are the
//! textbook vocabulary of any machining handbook's 2D toolpath chapter);
//! no vendor material consulted.

use super::params::OpParams;
use super::sel::{GeoSel, OpType};

/// Where the tool may stand relative to the boundary. `None` on
/// [`AreaControls::containment`] is the kind's own law, unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Containment {
    /// The whole tool stays inside the boundary (its edge touches it).
    Inside,
    /// The tool centre rides the boundary.
    On,
    /// The tool passes the boundary until its edge touches it from
    /// outside - the area is cleared past its own edge.
    Outside,
}

/// Corner style of a grow / shrink offset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CornerStyle {
    /// Arcs round the convex corners - the offset's exact law.
    #[default]
    Round,
    /// Corners stay sharp (mitred), as a rectangle grows into a rectangle.
    Sharp,
}

/// Whether an extra boundary adds to the area or keeps the tool out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryMode {
    Include,
    Exclude,
    /// 2D Contour only: the rings it rides are cut only inside this
    /// boundary - a ring that crosses it is cut open there, and each
    /// stretch inside is cut as an open run with leads past its ends.
    /// It shapes no area (`machining2d::confine_to_limit`).
    Limit,
}

impl BoundaryMode {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Include => "include",
            Self::Exclude => "exclude",
            Self::Limit => "limit",
        }
    }
}

/// Why a Limit boundary cannot apply to `kind`, or `None` on a 2D Contour.
#[must_use]
pub fn limit_unsupported(kind: OpType) -> Option<String> {
    (kind != OpType::Contour).then(|| {
        format!("a Limit boundary trims the rings a 2D Contour rides - a {kind} has none; use Include or Exclude")
    })
}

/// What an extra boundary is drawn from.
#[derive(Clone, Debug, PartialEq)]
pub enum BoundaryShape {
    /// Picked faces / closed edge chains (their XY loops).
    Picks(Vec<GeoSel>),
    /// The setup stock's outline.
    Stock,
    /// The silhouette of the operation's source part.
    Silhouette,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExtraBoundary {
    pub mode: BoundaryMode,
    pub shape: BoundaryShape,
}

/// Inside/Outside select a closed contour or Boundary material side.
/// Left/Right select an open sketch Contour's tool side along its authored
/// direction after explicit reversal. Boundary controls refuse Left/Right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChainSide {
    Inside,
    Outside,
    /// Cutter left of an open sketch chain, after its explicit reversal.
    Left,
    /// Cutter right of an open sketch chain, after its explicit reversal.
    Right,
}

impl ChainSide {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Inside => "inside",
            Self::Outside => "outside",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    /// Boundary controls choose an enclosed material side, not an authored run side.
    #[must_use]
    pub const fn is_material_side(self) -> bool {
        match self {
            Self::Inside | Self::Outside => true,
            Self::Left | Self::Right => false,
        }
    }
}

/// A boundary the user draws instead of the selection's own: an open
/// chain (closed off by the stock outline) or a closed ring.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenBoundary {
    pub picks: Vec<GeoSel>,
    pub side: ChainSide,
}

/// The area controls. `Default` is the identity: every region, every
/// stamp byte and every saved word is exactly what it was before M11.5.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AreaControls {
    pub containment: Option<Containment>,
    /// Grow (+) or shrink (-) the boundary, mm: the selection's area, or
    /// the line the user picked for an open boundary.
    pub offset: f64,
    /// #3338: grow (+) or shrink (-) only the outer boundary of an open
    /// boundary (the stock side it runs on to), mm. A closed area has no
    /// outer boundary and ignores it. An old project's one `offset`
    /// loads into both (`project::area`).
    pub outer_offset: f64,
    pub corner: CornerStyle,
    /// Extend past exterior edges (edges with no part material beyond
    /// them), mm; 0 is off.
    pub extension: f64,
    pub extra: Vec<ExtraBoundary>,
    pub open: Option<OpenBoundary>,
    pub do_not_touch: super::avoid::DoNotTouch,
}

/// Largest offset / extension the door accepts, mm: far past any
/// machine table, far inside the region kernel's horizon.
pub const AREA_DISTANCE_MAX: f64 = 10_000.0;

impl AreaControls {
    /// Any 2D Boundary region control differs from the identity.
    #[must_use]
    pub fn has_boundary_edits(&self) -> bool {
        self.containment.is_some()
            || self.offset != 0.0
            || self.outer_offset != 0.0
            || self.corner != CornerStyle::Round
            || self.extension != 0.0
            || !self.extra.is_empty()
            || self.open.is_some()
    }

    /// #5678: the distance (mm) and corner style by which the Boundary
    /// offset grows a selection's own area, where a positive offset is
    /// the only region control that is set; None otherwise. A closed
    /// area ignores `outer_offset`.
    #[must_use]
    pub fn grows_selection(&self) -> Option<(f64, CornerStyle)> {
        (self.offset_alone() && self.offset.is_finite() && self.offset > 0.0).then_some((self.offset, self.corner))
    }

    /// #5998: the distance (mm, positive) and corner style by which a
    /// negative Boundary offset shrinks a selection's own area, under the
    /// same rule as `grows_selection`; None otherwise.
    #[must_use]
    pub fn shrinks_selection(&self) -> Option<(f64, CornerStyle)> {
        (self.offset_alone() && self.offset.is_finite() && self.offset < 0.0).then_some((-self.offset, self.corner))
    }

    /// No region control but the offset (and its corner style) is set.
    fn offset_alone(&self) -> bool {
        self.containment.is_none() && self.extension == 0.0 && self.extra.is_empty() && self.open.is_none()
    }

    /// Any extra boundary is a Limit (2D Contour only).
    #[must_use]
    pub fn has_limit(&self) -> bool {
        self.extra.iter().any(|b| b.mode == BoundaryMode::Limit)
    }

    /// The identity - nothing stamped, nothing saved, nothing changed.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == AreaControls::default()
    }

    /// Door sanity, no world: finite in-range distances, no empty pick
    /// list, and nothing but the identity on a kind without support.
    #[must_use]
    pub fn is_sane_for(&self, params: &OpParams) -> bool {
        if !self.do_not_touch.is_default()
            && (!super::avoid::do_not_touch_applies(params.kind()) || !self.do_not_touch.is_sane())
        {
            return false;
        }
        if !self.has_boundary_edits() {
            return true;
        }
        if !area_applies(params.kind()) {
            return false;
        }
        if self.has_limit() && limit_unsupported(params.kind()).is_some() {
            return false;
        }
        let dist = |v: f64| v.is_finite() && v.abs() <= AREA_DISTANCE_MAX;
        dist(self.offset)
            && dist(self.outer_offset)
            && dist(self.extension)
            && self.extension >= 0.0
            && self.extra.iter().all(|b| match &b.shape {
                BoundaryShape::Picks(p) => !p.is_empty(),
                BoundaryShape::Stock | BoundaryShape::Silhouette => true,
            })
            && self.open.as_ref().is_none_or(|o| !o.picks.is_empty() && o.side.is_material_side())
    }

    /// Every pick the controls reference (boundaries, open chain, and Do not touch),
    /// for the stamp and the stale-reason walk.
    pub fn picks(&self) -> impl Iterator<Item = &GeoSel> {
        self.extra
            .iter()
            .filter_map(|b| match &b.shape {
                BoundaryShape::Picks(p) => Some(p.iter()),
                _ => None,
            })
            .flatten()
            .chain(self.open.iter().flat_map(|o| o.picks.iter()))
            .chain(self.do_not_touch.picks.iter())
    }
}

/// The kinds whose region IS the area the tool works in, so the area
/// controls mean something: the facing and clearing kinds, the contour
/// ride, the 3D pocket ladder, the 3D finishing family (every
/// pattern of `Finish3D` - its path is clipped to the area) and the
/// outline rides Trace / Engrave (tool centre on the chain). Every
/// other kind refuses non-default controls by name: [`area_unsupported`]
/// is the one list, and this is its `is_none`.
#[must_use]
pub fn area_applies(kind: OpType) -> bool {
    area_unsupported(kind).is_none()
}

/// Why the Boundary settings cannot apply to `kind` - the reason the
/// page shows, the Apply door and the generator refuse with - or `None`
/// for a kind with a machining area the boundary law can clip. One
/// source of truth for app and UI alike (M11.5 owed).
#[must_use]
pub fn area_unsupported(kind: OpType) -> Option<String> {
    Some(match kind {
        OpType::Face
        | OpType::Contour
        | OpType::Pocket
        | OpType::Adaptive2D
        | OpType::Offset2D
        | OpType::Pocket3D
        | OpType::Finish3D
        // The outline rides (M13.10): the tool centre ON the chain is
        // their native, so containment, offset and the extra boundaries
        // move or shape the ring they ride (`Native::ToolOn`).
        | OpType::Trace
        | OpType::Engrave => return None,
        // Authored geometry: the numbers ARE the area.
        // #1504: a Slot's picks (two opposite edges or a face) seed its
        // endpoints and width and bound where it may cut.
        OpType::Slot => format!("a {kind} is authored by its two endpoints and width, seeded from two picked opposite edges or a face and kept inside them - move those instead of a boundary"),
        OpType::TrochoidalSlot => format!("a {kind} is authored by its two endpoints and width - move those instead of a boundary"),
        // #1443: the carved region is the pick itself.
        OpType::VCarve => format!("a {kind} carves the closed region that is picked - pick the region instead of a boundary"),
        OpType::Circular => format!("a {kind} is authored by its centre and radius, typed or fitted to a picked round rim or face - set those instead of a boundary"),
        // The cone's ride is the wall itself: an offset or clipped
        // outline would be ridden where nothing was picked.
        OpType::Chamfer2D => {
            format!("a {kind}'s cone lies on the picked wall - its ride cannot be offset or clipped; pick other edges instead")
        }
        // Hole lists.
        OpType::Drill | OpType::Bore | OpType::Thread => {
            format!("{kind} rides its hole list - edit the holes instead of a boundary")
        }
        OpType::Probe => format!("a {kind} touches its picked feature - there is no area to bound"),
        OpType::PlasmaProfile | OpType::WaterjetProfile | OpType::LaserProfile => {
            format!("a {kind} cuts its picked contours through the plate - pick the contours instead of a boundary")
        }
        OpType::CenterPunch => {
            format!("a {kind} marks the centres of its picked circles - pick the circles instead of a boundary")
        }
        OpType::WireContour => {
            format!("a {kind} cuts its picked profile through the workpiece - pick the profile instead of a boundary")
        }
        OpType::Deburr | OpType::MultiAxisDeburr => format!("{kind} breaks the model's own exposed edges - there is no area to bound"),
        OpType::SinkerBurn | OpType::SinkerSideBurn => format!("a {kind} burns its electrode's own face - there is no area to bound"),
        OpType::SlotUndercut => format!("a {kind} cuts its authored slot at depth - there is no area to bound"),
        // Mesh-driven with a moving tool axis: the model's own shadow.
        OpType::Contour5D
        | OpType::Parallel5D
        | OpType::Swarf
        | OpType::AdvancedSwarf
        | OpType::RotaryContour
        | OpType::RotaryParallel
        | OpType::RotaryOffset
        | OpType::MultiAxisRough
        | OpType::Flow5D
        | OpType::MultiAxisContour => {
            format!("{kind} is mesh-driven with a moving tool axis - its area is the model's own shadow, not a boundary")
        }
        // The flow band's picks ARE its pattern (#2826): the ground
        // between the chains is the model's own skin.
        OpType::RotaryFlow => {
            format!("a {kind} machines the helical band its picked guide chains span - there is no boundary to edit")
        }
        // #6462: the guides steer and never bound; the area is the
        // model's axial extent, clipped by the op's own axial window.
        OpType::RotaryGuided => {
            format!("a {kind} machines the model's whole axial extent all the way around - set its axial window instead of a boundary")
        }
        // The turning family: the limit is the turned silhouette.
        OpType::Facing
        | OpType::ProfileRough
        | OpType::ProfileFinish
        | OpType::GrooveRough
        | OpType::GrooveFinish
        | OpType::Part
        | OpType::Threading
        | OpType::Chamfering
        | OpType::TaperTurning
        | OpType::MultiPassTurning
        | OpType::FormTurning
        | OpType::BoringTurning => {
            format!("{kind} is a turning ride - its limit is the turned profile's own silhouette, not a boundary")
        }
    })
}
