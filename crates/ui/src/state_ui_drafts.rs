//! The editable pane drafts: stock, WCS, setups, fixture, model, repair and operation (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

/// Editable fields of the Setup pane's stock group. Transient UI state,
/// never authoritative: the world's `StockDef` is, refetched by
/// [`State::sync_setup_ui`] whenever the document moves under the pane.
#[derive(Clone, Debug)]
pub struct StockUi {
    /// 0 = box, 1 = cylinder, 2 = from model (radio order in the pane).
    pub shape: i32,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub diameter: f64,
    pub height: f64,
    pub source: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// #2576: which way the stock's own Z runs (Z, X, Y or Custom).
    pub axis: StockAxis,
    /// #2576: `[yaw, pitch, roll]` in degrees, read for Custom only.
    pub angles_deg: [f64; 3],
    pub fit_margin: f64,
    /// #198: fit a box by a separate allowance per side instead of the
    /// one margin.
    pub fit_per_side: bool,
    /// #198: `[-X, +X, -Y, +Y, bottom, top]`, mm.
    pub fit_sides: [f64; 6],
    /// #8276: Close was clicked while edits are not applied yet.
    pub(crate) close_ask: bool,
    /// #8276: the draft was read from a stock of the document, so it
    /// resets when that stock is gone.
    pub(crate) mirrored: bool,
}

impl Default for StockUi {
    fn default() -> Self {
        // A billet that fits a hand-held part: plausible first numbers beat
        // zeros, which the command layer would only refuse.
        StockUi {
            shape: 0,
            dx: 60.0,
            dy: 60.0,
            dz: 30.0,
            diameter: 40.0,
            height: 20.0,
            source: String::new(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            axis: StockAxis::Z,
            angles_deg: [0.0; 3],
            fit_margin: 2.0,
            fit_per_side: false,
            fit_sides: [2.0; 6],
            close_ask: false,
            mirrored: false,
        }
    }
}

/// Editable fields of the Setup pane's WCS group; see [`StockUi`] for the
/// transient-ness rule. The draft is the active setup's one WCS (#342).
#[derive(Clone, Debug, Default)]
pub struct WcsUi {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Orientation as yaw-pitch-roll degrees (see [`CommandKind::SetWcs`]).
    /// The quick-turn buttons in the pane compose onto these, so the draft
    /// always round-trips with the world's quaternion.
    pub roll_deg: f64,
    pub pitch_deg: f64,
    pub yaw_deg: f64,
    /// XY grid point last clicked (row-major north-to-south, west-to-east;
    /// 4 = center). Display-only highlight; the world stores the position.
    pub anchor_xy: usize,
    /// Z level grid clicks use: 0 bottom, 1 middle, 2 top of the anchor box.
    pub anchor_z: usize,
    /// Which box the anchor points live on: 0 = stock box, 1 = model bounds.
    /// The pane states it explicitly; a chosen source that doesn't exist
    /// falls back to the other, with a note (interact::anchor_reference).
    pub anchor_source: usize,
    /// Viewport picking mode: the anchor points of the current level show as
    /// clickable markers in the viewport. Transient UI mode, not undoable
    /// (AGENTS.md) - the origin change it triggers is the command.
    pub pick_anchor: bool,
    /// #739: viewport picking of a circular edge for the "Circle centre"
    /// anchor (anchor_source 2). Transient like `pick_anchor`.
    pub pick_circle: bool,
    /// The last circle the pick read (what the page shows), or the
    /// refusal it named. Display only; the world stores the origin.
    pub circle: Option<Result<camcraft_app::pick::Circle, String>>,
    /// Whether the selected slot currently has a placed origin entity. Lets
    /// `sync_setup_ui` zero the readout when an origin is undone without
    /// wiping typing into a never-placed slot.
    pub(crate) placed: bool,
    /// Display-only refusal, shared by the flip status and the WCS page.
    pub(crate) flip_note: wcs_ui::FlipNote,
    /// #7665: the compass cell that placed the origin last, so a change of
    /// the Z level places it again. Display memory; the world is checked.
    pub(crate) cell_place: Option<crate::wcs_anchor_z::CellPlace>,
}

/// Editable fields of the Setups page (M3.2 A). Transient like [`StockUi`]:
/// the world's SetupDef entities and the active singleton are the truth.
/// `pick` indexes the page's setup list (clamped at draw); `datum` rides
/// the New button's checkbox - transfer the current setup's stock and
/// WCS into the new one, the shop's
/// re-clamp law.
#[derive(Clone, Debug, Default)]
pub struct SetupsUi {
    pub pick: usize,
    pub datum: bool,
    pub(crate) guide: Option<guided_setup::GuidedSetup>,
}

/// The fixtures section's placement draft (M3.2 stage B): one fixture's
/// pose, editable before Apply queues the `MoveFixture` - the [`StockUi`]
/// law, and re-synced from the world whenever the row or document moves
/// under the pane.
#[derive(Clone, Debug, Default)]
pub struct FixtureUi {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// #2174: the Model page's tilt angles, beside the yaw.
    pub roll_deg: f64,
    pub pitch_deg: f64,
    pub yaw_deg: f64,
}

/// The Model page's placement draft (M5.2 G): one part's full rigid
/// pose - position plus yaw-pitch-roll degrees - editable before Apply
/// queues the `MoveModel`, the [`FixtureUi`] law with the two angles
/// the parts page adds. Re-synced from the world whenever the
/// selection or the document moves under the pane; a draft whose
/// model vanished retires with it (the pane never edits a ghost).
#[derive(Clone, Debug, Default)]
pub struct ModelUi {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub roll_deg: f64,
    pub pitch_deg: f64,
    pub yaw_deg: f64,
}

/// The Model page's repair draft (M13.11): the weld tolerance (mm) and
/// the largest hole the fill may close, plus the last report so the
/// page can show what the command did. Transient, never authoritative.
#[derive(Clone, Debug)]
pub struct RepairUi {
    pub weld_tol: f64,
    pub max_hole_edges: usize,
    /// `(model name, report line)` of the last successful repair.
    pub last: Option<(String, String)>,
}

impl Default for RepairUi {
    fn default() -> Self {
        RepairUi {
            weld_tol: 0.001,
            max_hole_edges: 256,
            last: None,
        }
    }
}

/// Editable fields of the Properties pane's operation page. Transient UI
/// state, never authoritative: the world's `Operation` component is,
/// refetched by [`State::sync_ops_ui`] whenever the selection or the
/// document moves under the pane (same typing rule as [`StockUi`]). Since
/// M9.1 it is only ever a mirror: the "new operation" form it once doubled
/// as is gone, and creation rides the ribbon doors and the tree.
#[derive(Clone, Debug)]
pub struct OpUi {
    /// Operation this draft mirrors; empty = nothing selected.
    pub name: String,
    /// Tool entity the operation cuts with.
    pub tool: String,
    /// 0 = the stock solid, 1 = a named model, 2 = feature picks (`SrcRef`).
    pub src_kind: usize,
    /// Model name when `src_kind == 1`.
    pub src_name: String,
    /// The pick list when `src_kind == 2`, mirrored for the Geometry
    /// section's chips and for `src` below. Never edited through the pane
    /// fields: viewport picks and chip removal queue commands, and the
    /// next sync re-mirrors what the world actually holds.
    pub geo: Vec<GeoSel>,
    /// The parameter set; the kind the fields show is `params.kind()`.
    pub params: OpParams,
    /// The Boundary group's draft (M11.5): rides the same Apply as the
    /// parameters, one undo unit.
    pub area: AreaControls,
    /// #1448 / #1473 item 2: armed Contour start/exit viewport pick role.
    pub start_exit_pick: Option<crate::start_exit_pick::StartExitRole>,
    /// #6098 / #5319: the armed op-page picks (Pick holes, Pick tabs).
    pub picks: crate::op_picks::OpPicks,
}

impl Default for OpUi {
    fn default() -> Self {
        OpUi {
            name: String::new(),
            tool: String::new(),
            src_kind: 0,
            src_name: String::new(),
            geo: Vec::new(),
            area: AreaControls::default(),
            start_exit_pick: None,
            picks: Default::default(),
            // #6887: the draft is the app seed itself, never a copy of it.
            // The hand-kept facing literal that stood here drifted from
            // `operation::seed_params` every time the seed moved, and the
            // panes - which read this draft for their previews and queue it
            // as the applied params (`push_param_edit` below) - then worked
            // from the old defaults. The ribbon's quick-add does not read
            // this draft: since #6882 it calls `seed_params(kind)` on its
            // own. One seed, several readers, no copy between them.
            params: operation::seed_params(operation::OpType::Face.ordinal()),
        }
    }
}

impl OpUi {
    /// Snapshot an operation component into draft form.
    #[must_use]
    pub fn from_op(name: &str, op: &OperationDef) -> Self {
        let (src_kind, src_name, geo) = match &op.src {
            SrcRef::Stock => (0, String::new(), Vec::new()),
            SrcRef::Entity(n) => (1, n.clone(), Vec::new()),
            // Feature picks mirror as kind 2 plus the list itself: the
            // combo cannot express them (the Geometry section draws the
            // chips from `geo`), but a links edit must never rewrite a
            // selection's source by accident - `src` below round-trips it.
            SrcRef::Selection(items) => (2, String::new(), items.clone()),
        };
        OpUi {
            name: name.to_string(),
            tool: op.tool.clone(),
            src_kind,
            src_name,
            geo,
            params: op.params.clone(),
            area: op.area.clone(),
            start_exit_pick: None,
            picks: Default::default(),
        }
    }

    /// The source the drafts describe, for the queue.
    #[must_use]
    pub fn src(&self) -> SrcRef {
        match self.src_kind {
            0 => SrcRef::Stock,
            2 => SrcRef::Selection(self.geo.clone()),
            _ => SrcRef::Entity(self.src_name.clone()),
        }
    }
}
