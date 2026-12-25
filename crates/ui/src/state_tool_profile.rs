//! The tool editor's spun-profile draft (#93): the holder of a milling
//! tool drawn as a revolved half-outline - Parametric (the holder
//! cylinder the tool's numbers state, regenerated as they change) or
//! Custom (hand-edited points that survive number edits). The draft is
//! ephemeral pane state like `ToolBodyUi`; Apply profile queues the one
//! command (`SetToolBody::spun`: a drawn body, or a clear back to the
//! cylinder), and its refusal lands on the Tool pane by name; #793's
//! library holder pick queues `SetToolBody::library` the same way. Turning
//! tools are not spun profiles and never get this draft (owner, #93).
//! Provenance: our own pane state over `app::tool_body_view`; no vendor
//! material consulted.

use std::sync::Arc;

use camcraft_app::commands::SetToolBody;
use camcraft_app::holder_library;
use camcraft_app::model;
use camcraft_app::geometry::Triangle;
use camcraft_app::spun::{SpunPoint, SpunProfile};
use camcraft_app::tools::{Tool, ToolKind};

use super::{CommandKind, ErrorScope, State};

/// The head of an Apply profile refusal, so a later valid outline can
/// retire exactly that message.
const PROFILE_REFUSED: &str = "holder profile not set: ";

/// Which section the editor's third column shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolColumn {
    #[default]
    Body,
    Profile,
}

/// The editor's profile draft for the tool it is open on.
#[derive(Clone, Debug, Default)]
pub struct ToolProfileUi {
    /// The tool the draft belongs to (the editor's `tool_ui.name`).
    pub tool: String,
    /// The third column's tab (view state only).
    pub column: ToolColumn,
    /// Custom: `points` are hand edits. Parametric: they are regenerated
    /// from the draft tool's holder numbers every frame.
    pub custom: bool,
    /// The drawn holder outline, tip-up (z, r, arc).
    pub points: Vec<SpunPoint>,
    /// The world body the draft last mirrored (identity): Apply, Undo,
    /// Redo or Open re-mirror.
    pub(super) seen: Option<Arc<[Triangle]>>,
    /// The outline an Apply refused (`None` after any other outcome):
    /// once the draft moves off it and validates, the refusal retires.
    refused: Option<Vec<SpunPoint>>,
    /// #793: the library holder picked for Apply holder, and the gauge
    /// length (gauge line to nose face, mm) it would land at; #792: the
    /// projection (nose face above the tool tip, mm).
    pub library: Option<String>,
    pub gauge: f64,
    pub projection: f64,
    /// #3895 (#808 item 2): the stored tool's stickout the projection was
    /// last seeded from, and whether a tool length change re-seeded it.
    pub seeded: Option<f64>,
    pub reseeded: bool,
}

/// Is `kind` a milling tool - one a spun profile describes?
#[must_use]
pub fn is_spun_kind(kind: ToolKind) -> bool {
    !matches!(kind, ToolKind::Turning | ToolKind::Groove | ToolKind::Thread | ToolKind::Form)
}

/// The parametric holder of `tool` as table points (empty when it has
/// no holder).
#[must_use]
pub fn parametric_points(tool: &Tool) -> Vec<SpunPoint> {
    SpunProfile::holder_of(tool).map(|s| s.points().to_vec()).unwrap_or_default()
}

impl State {
    /// Keep the draft on the editor's tool: a new tool, or a world body
    /// that changed under it, re-mirrors - a drawn body re-edits as
    /// Custom, anything else starts Parametric. In Parametric the points
    /// follow the draft numbers.
    pub(crate) fn sync_tool_profile_ui(&mut self) {
        let landed = self.editor_tool_body();
        let facets = landed.as_ref().map(|b| Arc::clone(&b.facets));
        if self.tool_profile_ui.tool != self.tool_ui.name || !self.tool_profile_ui.mirrors(facets.as_ref()) {
            let column = self.tool_profile_ui.column;
            let mut d = ToolProfileUi { tool: self.tool_ui.name.clone(), column, ..ToolProfileUi::default() };
            // The holder pick is the user's choice for this tool: it
            // survives a re-mirror after its own Apply (#8275).
            let pick = self.tool_profile_ui.library.as_deref();
            if self.tool_profile_ui.tool == self.tool_ui.name && pick.is_some_and(|p| self.holder_pick_landed(&self.tool_ui.name, p, landed.as_ref())) {
                // Its numbers are those of the body that is there now: after an
                // Undo the numbers of the draft are the ones that were undone.
                let r = landed.as_ref().and_then(|b| b.library.as_ref());
                d.library = self.tool_profile_ui.library.take();
                d.gauge = r.map_or(self.tool_profile_ui.gauge, |r| r.gauge_len);
                d.projection = r.map_or(self.tool_profile_ui.projection, |r| r.projection);
                // `seeded` is not copied: the old one would write flute plus shank over this (#8715).
            }
            // #2016: with no pick of the user's, the picker shows the
            // library holder the tool already sits in.
            if d.library.is_none()
                && let Some(r) = landed.as_ref().and_then(|b| b.library.as_ref())
            {
                d.library = Some(r.entry.clone());
                d.gauge = r.gauge_len;
                d.projection = r.projection;
            }
            if let Some(spun) = landed.and_then(|b| b.spun) {
                d.custom = true;
                d.points = spun.points().to_vec();
            }
            d.seen = facets;
            self.tool_profile_ui = d;
        }
        self.reseed_holder_projection();
        if !self.tool_profile_ui.custom {
            self.tool_profile_ui.points = parametric_points(&self.tool_ui.to_tool());
        }
    }

    /// Flip Parametric/Custom. Custom starts from what is drawn now (the
    /// parametric cylinder), so the hand edits begin on the tool's own
    /// holder; Parametric drops the edits (they live on in the history
    /// only once applied).
    pub(crate) fn set_profile_custom(&mut self, custom: bool) {
        let d = &mut self.tool_profile_ui;
        if d.custom == custom {
            return;
        }
        d.custom = custom;
        if custom && d.points.is_empty() {
            // No holder numbers to start from: a 20 mm collar on the
            // shank top, a shape to edit rather than an empty table.
            let t = self.tool_ui.to_tool();
            let zs = (t.flute_len + t.shank_len).max(0.0);
            let r = (t.shank_d * 0.5).max(1.0) + 5.0;
            d.points = vec![SpunPoint::line(zs, 0.0), SpunPoint::line(zs, r), SpunPoint::line(zs + 20.0, r), SpunPoint::line(zs + 20.0, 0.0)];
        }
    }

    /// Insert a point after row `i`, midway to the next (a Custom edit).
    pub(crate) fn insert_profile_point(&mut self, i: usize) {
        let d = &mut self.tool_profile_ui;
        let (Some(a), Some(b)) = (d.points.get(i).copied(), d.points.get(i + 1).copied()) else {
            return;
        };
        let mid = SpunPoint::line((a.z + b.z) * 0.5, (a.r + b.r) * 0.5);
        d.points.insert(i + 1, mid);
        d.custom = true;
    }

    /// Remove row `i` (a Custom edit); the validation names what is left.
    pub(crate) fn remove_profile_point(&mut self, i: usize) {
        let d = &mut self.tool_profile_ui;
        if i < d.points.len() {
            d.points.remove(i);
            d.custom = true;
        }
    }

    /// "Apply profile": Custom lands the drawn holder; Parametric clears
    /// any body back to the cylinder. One command either way.
    pub(crate) fn queue_apply_tool_profile(&mut self) {
        let d = &self.tool_profile_ui;
        let points = d.custom.then(|| d.points.clone());
        self.pending.push_back(CommandKind::SetToolProfile { name: self.tool_ui.name.clone(), points });
    }

    /// The command handler: validate and judge now; a refusal lands on
    /// the Tool pane by name and the draft stays for correction.
    pub(crate) fn run_set_tool_profile(&mut self, name: &str, points: Option<Vec<SpunPoint>>) {
        let clearing = points.is_none();
        self.tool_profile_ui.refused = None;
        let tried = points.clone();
        match SetToolBody::spun(&self.world, name, points) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = if clearing {
                    format!("tool {name}: holder back to its parametric cylinder")
                } else {
                    format!("tool {name}: holder profile set")
                };
            }
            Err(err) => {
                self.tool_profile_ui.refused = tried;
                self.refuse(ErrorScope::Tool, format!("{PROFILE_REFUSED}{err}"));
            }
        }
    }

    /// #793: pick library holder `entry` for Apply holder; the gauge
    /// length starts at the entry's own and (#792) the projection at
    /// the stored tool's stickout (flute plus shank length), the
    /// command's own default. An unknown name clears the pick. #2018: a
    /// taper's Weldon row ("BT40 Weldon") stays the pick as it is named,
    /// its bore the one for the tool's shank (resolved on Apply), and
    /// takes the taper's Weldon gauge length.
    pub(crate) fn pick_library_holder(&mut self, entry: &str) {
        let stickout = self.editor_stored_tool().map(|t| t.flute_len + t.shank_len);
        let key = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase();
        let group = holder_library::picker_rows().into_iter().find_map(|r| match &r {
            holder_library::PickerRow::Weldon { taper, bores } if key(&r.name()) == key(entry) => {
                let e = bores.first().and_then(|b| holder_library::weldon_for(taper.name, *b).ok())?;
                Some((r.name(), e))
            }
            _ => None,
        });
        let pick = group.or_else(|| holder_library::find(entry).ok().map(|e| (e.name(), e)));
        let d = &mut self.tool_profile_ui;
        match pick {
            Some((name, e)) => {
                d.library = Some(name);
                d.gauge = e.gauge_len;
                d.projection = stickout.unwrap_or(d.projection);
                (d.seeded, d.reseeded) = (stickout, false);
            }
            None => d.library = None,
        }
    }

    /// The editor's tool as the document stores it (what Apply holder
    /// judges), not the unapplied draft.
    pub(crate) fn editor_stored_tool(&self) -> Option<Tool> {
        let e = model::find_by_name(&self.world, &self.tool_ui.name)?;
        model::tool_of(&self.world, &e)
    }

    /// #2016: the library holder the editor's stored tool sits in by
    /// reference, and the holder cylinder the laws read for it (the
    /// one enclosing the entry's outline: diameter, length). `None`
    /// for a custom holder or none, and for a machine's assumed
    /// default, which is still floored by the tool's own numbers.
    pub(crate) fn editor_library_holder(&self) -> Option<(String, f64, f64)> {
        let body = self.editor_tool_body()?;
        let reference = body.library.as_ref().filter(|_| !body.machine_default)?;
        let judged = body.profile()?.enclose(&self.editor_stored_tool()?)?;
        Some((reference.entry.clone(), judged.holder_d, judged.holder_len))
    }

    /// "Apply holder": queue the one `SetToolBody::library` for the
    /// pick (nothing when none is picked).
    pub(crate) fn queue_apply_tool_holder(&mut self) {
        let d = &self.tool_profile_ui;
        if let Some(entry) = d.library.clone() {
            let (gauge, projection) = (Some(d.gauge), Some(d.projection));
            self.pending.push_back(CommandKind::SetToolHolder { name: self.tool_ui.name.clone(), entry, gauge, projection });
        }
    }

    /// The command handler: a refusal lands on the Tool pane by name;
    /// a landed holder re-mirrors as a Custom (editable) profile. The
    /// tool keeps the reference to the entry (#2016) until a point of
    /// that profile is edited and applied.
    pub(crate) fn run_set_tool_holder(&mut self, name: &str, entry: &str, gauge: Option<f64>, projection: Option<f64>) {
        match SetToolBody::library(&self.world, name, entry, gauge, projection) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("tool {name}: holder {entry} set");
            }
            Err(err) => self.refuse(ErrorScope::Tool, format!("holder not set: {err}")),
        }
    }

    /// The draft outline validates: an Apply refusal of a DIFFERENT
    /// earlier outline no longer describes it, so it leaves the banner
    /// (and the status line, when that still shows it). A refusal of
    /// this very outline (e.g. the tool is gone) and any other refusal
    /// stand.
    pub(crate) fn retire_profile_refusal(&mut self) {
        let d = &self.tool_profile_ui;
        if d.refused.as_ref().is_none_or(|r| *r == d.points) {
            return;
        }
        self.tool_profile_ui.refused = None;
        if !self.error_for(ErrorScope::Tool).is_some_and(|m| m.starts_with(PROFILE_REFUSED)) {
            return;
        }
        if let Some((_, msg)) = self.feedback.take()
            && self.status == msg
        {
            *self.status = String::from("ready");
        }
        self.feedback_ctx = None;
    }
}

impl State {
    fn clear_tool_scope_refusal(&mut self) {
        if self.feedback.as_ref().is_some_and(|(s, _)| *s == ErrorScope::Tool) {
            if let Some((_, msg)) = self.feedback.take()
                && self.status == msg
            {
                *self.status = String::from("ready");
            }
            self.feedback_ctx = None;
        }
    }

    fn export_profile_dxf_string(&self) -> Result<String, String> {
        if !self.tool_profile_ui.points.is_empty() {
            let spun = SpunProfile::new(self.tool_profile_ui.points.clone())
                .map_err(|e| format!("holder profile invalid: {e}"))?;
            return camcraft_app::tool_profile_dxf::spun_to_dxf(&spun);
        }
        if let Some(body) = self.editor_tool_body() {
            return camcraft_app::tool_profile_dxf::tool_body_to_dxf(&body);
        }
        Err("no holder body or spun profile to export".into())
    }

    fn apply_imported_spun(&mut self, spun: SpunProfile, label: &str) {
        self.sync_tool_profile_ui();
        self.tool_profile_ui.points = spun.points().to_vec();
        self.tool_profile_ui.custom = true;
        self.tool_profile_ui.refused = None;
        self.clear_tool_scope_refusal();
        *self.status = format!("tool {}: loaded half-profile from {label}; edit or Apply profile", self.tool_ui.name);
    }

    /// "Import DXF…": pick an ASCII DXF file and load its half-profile.
    pub(crate) fn import_profile_dxf_dialog(&mut self) {
        if self.refuse_in_browser(crate::browser_files::NEEDS_PICKER) {
            return;
        }
        if let Some(path) = crate::file_dialog::FileDialog::new()
            .add_filter("DXF", &["dxf", "DXF"])
            .pick_file()
        {
            self.import_profile_dxf_from(&path);
        }
    }

    /// Load a DXF half-profile from `path` into the Custom profile editor.
    pub(crate) fn import_profile_dxf_from(&mut self, path: &std::path::Path) {
        let label = path.file_name().and_then(|s| s.to_str()).unwrap_or("DXF");
        match std::fs::read(path)
            .map_err(|e| format!("DXF unreadable: {e}"))
            .and_then(|bytes| camcraft_app::tool_profile_dxf::dxf_to_spun(&bytes))
        {
            Ok(spun) => self.apply_imported_spun(spun, label),
            Err(err) => self.refuse(ErrorScope::Tool, format!("DXF half-profile not imported: {err}")),
        }
    }

    /// "Export DXF…": pick a path and write the current profile as ASCII DXF.
    pub(crate) fn export_profile_dxf_dialog(&mut self) {
        if self.refuse_in_browser(crate::browser_files::NO_EXPORT) {
            return;
        }
        let default_name = format!(
            "{}_holder.dxf",
            if self.tool_ui.name.trim().is_empty() { "tool" } else { self.tool_ui.name.trim() }
        );
        if let Some(path) = crate::file_dialog::FileDialog::new()
            .add_filter("DXF", &["dxf"])
            .set_file_name(&default_name)
            .save_file()
            && let Err(err) = self.export_profile_dxf_to(&path)
        {
            self.refuse(ErrorScope::Tool, format!("DXF not exported: {err}"));
        }
    }

    /// Write the active half-profile or tool body to `path` as ASCII DXF (mm).
    pub(crate) fn export_profile_dxf_to(&self, path: &std::path::Path) -> Result<(), String> {
        let dxf = self.export_profile_dxf_string()?;
        camcraft_app::export_files::write_to(path, dxf).map_err(|e| format!("DXF not exported: {e}"))
    }

    /// "Import STEP…": pick a STEP file with ISO 13399 CSYS and convert to profile.
    pub(crate) fn import_step_profile_dialog(&mut self) {
        if self.refuse_in_browser(crate::browser_files::NEEDS_PICKER) {
            return;
        }
        if let Some(path) = crate::file_dialog::FileDialog::new()
            .add_filter("STEP", &["step", "stp", "STEP", "STP"])
            .pick_file()
        {
            self.import_step_profile_from(&path);
        }
    }

    /// Convert an ISO 13399 aligned STEP body from `path` into the Custom profile editor.
    pub(crate) fn import_step_profile_from(&mut self, path: &std::path::Path) {
        let label = path.file_name().and_then(|s| s.to_str()).unwrap_or("STEP");
        match camcraft_app::tool_profile_dxf::step_to_spun_profile(path) {
            Ok(spun) => self.apply_imported_spun(spun, label),
            Err(err) => self.refuse(ErrorScope::Tool, format!("STEP profile not imported: {err}")),
        }
    }

    /// Body tab "Convert to profile": require an explicit/ISO 13399 axis, envelope
    /// conservatively into an editable half-profile, and land it via `SetToolBody`.
    pub(crate) fn convert_body_draft_to_profile(&mut self) {
        let d = &self.tool_body_ui;
        if d.facets.is_empty() {
            self.refuse(ErrorScope::Tool, "cannot convert body: no body draft loaded".into());
            return;
        }
        if d.lathe.is_some() {
            self.refuse(
                ErrorScope::Tool,
                "cannot convert body: lathe tool bodies have no revolved spindle half-profile".into(),
            );
            return;
        }
        if let Some(reason) = d.align_note.as_deref().and_then(|s| s.strip_prefix("numeric placement (")) {
            let why = reason.strip_suffix(')').unwrap_or(reason);
            self.refuse(
                ErrorScope::Tool,
                format!("cannot convert body to half-profile without a clear tool axis ({why}) - align by ISO 13399 CSYS or set axis and tip first"),
            );
            return;
        }
        let name = self.tool_ui.name.clone();
        let res = SetToolBody::from_placed_profile(
            &self.world,
            &name,
            &d.source,
            &d.facets,
            d.axis,
            d.offset,
        );
        match res {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                self.clear_tool_scope_refusal();
                self.sync_tool_profile_ui();
                self.tool_profile_ui.column = ToolColumn::Profile;
                *self.status = format!("tool {name}: converted body to half-profile");
            }
            Err(err) => self.refuse(ErrorScope::Tool, format!("holder profile not converted: {err}")),
        }
    }
}
