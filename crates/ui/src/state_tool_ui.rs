//! The Tool Library pane's tool draft (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

/// Editable fields of the Tool Library pane's tool page; see [`StockUi`]
/// for the transient-ness rule. `exists` records whether `name` resolved
/// to a tool entity when the draft was fetched: Apply edits, Add creates.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolUi {
    pub name: String,
    pub exists: bool,
    /// The tool's controller number (#221) as the editor shows it: 0 = not
    /// set, and the tool posts as its position in the tool list.
    pub number: u32,
    /// 0 end mill, 1 ball nose, 2 bull nose, 3 drill, 4 tap, 5 bore,
    /// 6 turning insert, 7 grooving blade, 8 threading insert,
    /// 9 form gauge, 10 chamfer mill.
    pub kind: usize,
    pub diameter: f64,
    pub corner_r: f64,
    /// Included degrees of a drill's conical point; inert on the other
    /// kinds (the same rule the app's `Tool` field follows).
    pub tip_angle: f64,
    /// A thread mill's form (#987), carried through an edit as the tool
    /// states it; no row edits it yet.
    pub thread_form: camcraft_app::thread_mill::ThreadForm,
    /// Thread pitch, mm per turn; the tap cycle feeds at rpm x pitch.
    pub pitch: f64,
    /// A single-form thread mill's finest pitch (#894); inert elsewhere.
    pub pitch_min: f64,
    /// Tap thread hand; older tools default to right-hand.
    pub thread_hand: camcraft_app::tools::ThreadHand,
    /// The cutter's hand (#4031): right runs M3, left needs the spindle
    /// reversed (M4) - the app's `Tool` field's law, mirrored.
    pub cutter_hand: camcraft_app::tools::CutterHand,
    /// Insert nose radius; the turning kind's cutting ball, inert on
    /// the mills (the app's `Tool` field's law, mirrored).
    pub nose_radius: f64,
    /// Blade width; the groove kind's cutting edge along the axis -
    /// the kerf's width IS the tool, inert on the others (the app's
    /// `Tool` field's law, mirrored a fourth time).
    pub width: f64,
    pub flute_len: f64,
    pub shank_d: f64,
    pub shank_len: f64,
    pub holder_d: f64,
    pub holder_len: f64,
    pub material_group: String,
    pub rpm: f64,
    pub feed: f64,
    /// M13.2: carried through the draft so an editor Apply never wipes
    /// what the op page's Feeds section stated.
    pub tool_material: Option<camcraft_app::tools::ToolMaterial>,
    pub flutes: Option<u32>,
    /// M11.3: may the tool plunge axially into solid?
    pub center_cutting: bool,
    /// #630: the lathe tool orientation (LinuxCNC 1-9), None = the
    /// kind's default - carried so an Apply never rewrites it.
    pub orientation: Option<u8>,
    /// #898 catalog facts as typed: blank = not stated. The helix and the maximum ramp angle (#5447) are
    /// text so a half-typed number is refused by name at Apply, not silently dropped.
    pub part_number: String,
    pub vendor: String,
    pub coating: String,
    pub helix_deg: String,
    pub max_ramp_deg: String,
    pub notes: String,
    /// #890 cutting data per workpiece material, as edited; Apply / Add
    /// carry it through `ChangeTool` / `AddTool`, which refuse a bad row
    /// by the tool's name.
    pub cutting: Vec<camcraft_app::tool_cutting_rows::CuttingRow>,
    /// #891: the turning cutting data (Vc, f/rev, max rpm), None = not
    /// stated - carried so an Apply never drops it.
    pub turning: Option<camcraft_app::tools::TurningData>,
    /// #1152: a sinker body electrode's section - carried so an Apply
    /// never turns the body into the rectangle of its two sizes.
    pub outline: Vec<[f64; 2]>,
    /// #3368: a chamfer mill's tip form and flat-tip diameter.
    pub tip_form: camcraft_app::tools::TaperTip,
    pub tip_diameter: f64,
    /// #3369: a form mill's outline, pilot and preset numbers.
    pub form: Option<camcraft_app::tools::FormSpec>,
    pub indexable: Option<camcraft_app::milling_cutter::IndexableFacts>,
    /// #7127: carried through the editor so that an edit keeps it.
    pub manual_load: bool,
    /// #6137: the stated maximum chip load, mm per tooth; `None` = not
    /// stated. The Recipes tab edits it; the held edits are judged by it.
    pub max_chip_load: Option<f64>,
}

impl Default for ToolUi {
    fn default() -> Self {
        // An unnamed copy of the catalog's smallest mill: plausible starting numbers beat zeros the commands would only refuse.
        let starter = catalog().remove(0);
        ToolUi::from_tool("", &starter.1, false)
    }
}

impl ToolUi {
    #[must_use]
    pub fn from_tool(name: &str, t: &Tool, exists: bool) -> Self {
        ToolUi {
            name: name.to_string(),
            exists,
            number: 0,
            kind: match t.kind {
                ToolKind::EndMill => 0,
                ToolKind::BallNose => 1,
                ToolKind::BullNose => 2,
                ToolKind::Drill => 3,
                ToolKind::Tap => 4,
                ToolKind::Bore => 5,
                ToolKind::Turning => 6,
                ToolKind::Groove => 7,
                ToolKind::Thread => 8,
                ToolKind::Form => 9,
                ToolKind::Taper => 10,
                ToolKind::Probe => 11,
                ToolKind::Torch => 12,
                ToolKind::Electrode => 13,
                ToolKind::ThreadMill => 14,
                ToolKind::ThreadMillSingle => 15,
                ToolKind::Waterjet => 16,
                ToolKind::Wire => 17,
                ToolKind::TSlot => 18,
                ToolKind::Keyseat => 19,
                ToolKind::Dovetail => 20,
                ToolKind::Lollipop => 21,
                ToolKind::FormMill => 22,
                ToolKind::Laser => 23,
                // #3573, #897: the reamer, the counterbore, the spot drill and the center drill append.
                ToolKind::Reamer => 24, ToolKind::Counterbore => 25,
                ToolKind::SpotDrill => 26, ToolKind::CenterDrill => 27,
            },
            diameter: t.diameter,
            corner_r: t.corner_r,
            tip_angle: t.tip_angle,
            thread_form: t.thread_form,
            pitch: t.pitch,
            pitch_min: t.pitch_min,
            thread_hand: t.thread_hand,
            cutter_hand: t.cutter_hand,
            nose_radius: t.nose_radius,
            width: t.width,
            flute_len: t.flute_len,
            shank_d: t.shank_d,
            shank_len: t.shank_len,
            holder_d: t.holder_d,
            holder_len: t.holder_len,
            material_group: t.material_group.clone(),
            rpm: t.rpm,
            feed: t.feed,
            tool_material: t.tool_material,
            flutes: t.flutes,
            center_cutting: t.center_cutting,
            orientation: t.orientation,
            part_number: t.catalog.part_number.clone().unwrap_or_default(),
            vendor: t.catalog.vendor.clone().unwrap_or_default(),
            coating: t.catalog.coating.clone().unwrap_or_default(),
            helix_deg: t.catalog.helix_deg.map(|h| h.to_string()).unwrap_or_default(),
            max_ramp_deg: t.catalog.max_ramp_deg.map(|a| a.to_string()).unwrap_or_default(),
            notes: t.catalog.notes.clone().unwrap_or_default(),
            cutting: t.cutting.clone(),
            turning: t.turning,
            outline: t.outline.clone(),
            tip_form: t.tip_form,
            tip_diameter: t.tip_diameter,
            form: t.form.clone(),
            indexable: t.indexable.clone(),
            manual_load: t.manual_load,
            max_chip_load: t.max_chip_load,
        }
    }

    /// The draft's kind as the app names it: the inverse of the numbering
    /// [`ToolUi::from_tool`] writes (anything unknown reads as an end mill).
    #[must_use]
    pub fn tool_kind(&self) -> ToolKind {
        match self.kind {
            1 => ToolKind::BallNose,
            2 => ToolKind::BullNose,
            3 => ToolKind::Drill,
            4 => ToolKind::Tap,
            5 => ToolKind::Bore,
            6 => ToolKind::Turning,
            7 => ToolKind::Groove,
            8 => ToolKind::Thread,
            9 => ToolKind::Form,
            10 => ToolKind::Taper,
            11 => ToolKind::Probe,
            12 => ToolKind::Torch,
            13 => ToolKind::Electrode,
            14 => ToolKind::ThreadMill,
            15 => ToolKind::ThreadMillSingle,
            16 => ToolKind::Waterjet,
            17 => ToolKind::Wire,
            18 => ToolKind::TSlot,
            19 => ToolKind::Keyseat,
            20 => ToolKind::Dovetail,
            21 => ToolKind::Lollipop,
            22 => ToolKind::FormMill,
            23 => ToolKind::Laser,
            24 => ToolKind::Reamer, 25 => ToolKind::Counterbore,
            26 => ToolKind::SpotDrill, 27 => ToolKind::CenterDrill,
            _ => ToolKind::EndMill,
        }
    }

    /// The catalog facts the draft states: trimmed, blank = not stated. A helix or a
    /// ramp angle that is not a number reads as NaN, which the tool commands refuse by name.
    #[must_use]
    pub fn catalog(&self) -> camcraft_app::catalog_fields::ToolCatalog {
        let some = |s: &str| Some(s.to_owned());
        let num = |s: &str| (!s.trim().is_empty()).then(|| s.trim().parse::<f64>().unwrap_or(f64::NAN));
        camcraft_app::catalog_fields::ToolCatalog {
            part_number: some(&self.part_number),
            vendor: some(&self.vendor),
            coating: some(&self.coating),
            helix_deg: num(&self.helix_deg),
            max_ramp_deg: num(&self.max_ramp_deg),
            notes: some(&self.notes),
        }
        .normalized()
    }

    /// The tool this draft states. A ball's corner is saved as its ball
    /// (#263, [`Tool::tip_corner_r`]), so the document holds the radius
    /// the readers cut with, not whatever the draft carried over from
    /// another kind.
    #[must_use]
    pub fn to_tool(&self) -> Tool {
        let mut tool = Tool {
            kind: self.tool_kind(),
            diameter: self.diameter,
            corner_r: self.corner_r,
            tip_angle: self.tip_angle,
            thread_form: self.thread_form,
            pitch: self.pitch,
            pitch_min: self.pitch_min,
            thread_hand: self.thread_hand,
            cutter_hand: self.cutter_hand,
            nose_radius: self.nose_radius,
            width: self.width,
            flute_len: self.flute_len,
            shank_d: self.shank_d,
            shank_len: self.shank_len,
            holder_d: self.holder_d,
            holder_len: self.holder_len,
            material_group: self.material_group.clone(),
            rpm: self.rpm,
            feed: self.feed,
            tool_material: self.tool_material,
            flutes: self.flutes,
            center_cutting: self.center_cutting,
            orientation: self.orientation,
            catalog: self.catalog(),
            cutting: self.cutting.clone(),
            turning: self.turning,
            outline: self.outline.clone(),
            tip_form: self.tip_form,
            tip_diameter: self.tip_diameter,
            form: self.form.clone(),
            indexable: self.indexable.clone(),
            manual_load: self.manual_load,
            max_chip_load: self.max_chip_load,
        };
        tool.corner_r = tool.tip_corner_r();
        // #3369: a form mill's preset writes its outline, diameter and
        // flute length.
        tool.settle_form();
        // #2015: the shown Unknown row, untouched, stays derived.
        camcraft_app::tool_cutting_rows::canonical(&mut tool);
        tool
    }
}
