//! The shell's document state: world + history + deferred actions.
//!
//! Provenance: our own app state, specced from public CAM session behavior.
//! Panel code never mutates the world directly - it queues a `CommandKind`,
//! which is executed once per frame outside the ImGui borrow (dialog code
//! must not run mid-frame).
//!
//! File imports run the parse/tessellation on a worker thread so a heavy
//! STEP never freezes the window; the resulting `ImportModel` command is
//! executed on this thread, so the history stays the single source of truth.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use camcraft_app::clock::Instant;
use std::time::Duration;
use crate::shortcut_keys::chord;

use camcraft_app::commands::{
    ActivateSetup, SetSetupRelative, SetSetupStockSource, AddTool, HolderPick, ApplyCuttingData, ChangeOperationKind, ChangeTool, CommandError, CreateOperation,
    ClearToolpath, DeleteFixture, DeleteOperation, DeleteSetup, DeleteTool,
    EditOperationLinks, EditOperationParams, History,
    MoveModel, PasteOperation, MarkOperationReviewed, RenameOperation, ReorderOperation, RepairModel,
    SetFixtureFixed, SetOperationSetup, SetToolNumber, SetUnits, SetWcsOrigin,
    SetWorkMaterial, TagFixture, UntagFixture, from_euler_degrees, theme_of,
};
use camcraft_app::cut_recipe::CutRecipe;
use camcraft_app::geometry::{
    Point3, feature, quat_to_euler, transform_point,
};
use camcraft_app::operation::{
    self, AreaControls, FeatureSel, GeoSel, OpParams, SrcRef,
};
use camcraft_app::schema::{ColorVision, Location, Operation as OperationDef, PostRef, ThemeRef};
use camcraft_app::sketch_recipe::SketchRecipe;
use camcraft_app::geometry::stock_axis::{StockAxis, stock_axis_of};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_fit::FitKind as StockFitKind;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::units::{self, Unit};
use camcraft_app::{machine, model, posting::{self, job::PostRequest}, project, world::new_world};
use camcraft_i18n::Lang;

#[path = "state_model_group.rs"]
mod model_group_ui;
#[path = "state_documents.rs"]
mod documents_ui;
#[cfg(test)]
#[path = "state_documents_tests.rs"]
mod documents_tests;
#[path = "state_duplicate_model.rs"]
mod duplicate_model_ui;
#[path = "state_linked_import.rs"]
mod linked_import_ui;
#[path = "state_import.rs"]
mod import_ui;
#[path = "state_import_run.rs"]
mod import_run;
#[path = "state_import_fields.rs"]
mod import_fields;
use import_fields::ImportState;
#[path = "state_per_op.rs"]
mod per_op;
#[path = "state_operation_create.rs"]
mod operation_create;
#[path = "state_op_edits.rs"]
mod op_edits;
#[path = "state_paste.rs"]
mod paste;
pub use model_group_ui::{ModelGroupAction, ModelGroupPicker, ModelGroupViewState};
pub use documents_ui::{DocumentId, DocumentSummary, Documents};
#[path = "state_stock_pose.rs"]
mod stock_pose;
pub use stock_pose::SIM_NOTE_TILTED;
#[path = "state_browser.rs"]
mod browser;
#[path = "state_setup_offset.rs"]
mod setup_offset;
#[path = "state_exports.rs"]
mod exports;
#[path = "state_picked.rs"]
mod picked;
#[cfg(test)]
pub(crate) use picked::opens_a_chooser;
#[cfg(test)]
#[path = "state_test_import.rs"]
mod test_import;
#[path = "state_program_info.rs"]
mod program_info;
#[path = "state_tool_library.rs"]
mod tool_library_io;
#[path = "state_holder_files.rs"]
mod holder_files;
#[path = "state_tool_library_dialog.rs"]
mod tool_library_dialog;
#[path = "state_tool_rename.rs"]
mod tool_rename;
pub use tool_rename::RenameDraft;
#[path = "state_tool_drafts.rs"]
mod tool_drafts;
pub use tool_drafts::LeaveEditor;
pub use tool_library_dialog::{
    EditorFace, HoldersView, LibraryPage, PreviewMode, ToolCategory, ToolEditorTab, ToolLibraryView, ToolSource,
};
pub use tool_library_dialog::{DerivedKey, RecipesView};
#[path = "state_tool_convert.rs"]
mod tool_convert_ui;
pub use tool_convert_ui::ConvertView;
#[path = "state_indexable_mill.rs"]
mod indexable_mill_ui;
pub use indexable_mill_ui::{IndexableMillDraft, first_compatible_insert, suggested_name};
#[path = "state_components.rs"]
mod components_ui;
pub use components_ui::{
    ComponentAction, ComponentDraft, ComponentGroup, ComponentLib, ComponentsView, LoadedLibrary, StackDraft,
};
#[cfg(test)]
pub(crate) use components_ui::library_loads;
pub(crate) use components_ui::{draft_of, gauge_of, group_of, holder_entry};
#[path = "state_holder_form.rs"]
mod holder_form;
#[cfg(test)]
pub(crate) use holder_form::shape_reads;
pub(crate) use holder_form::shape_of;
#[path = "state_holder_search.rs"]
mod holder_search;
pub(crate) use holder_search::{HolderHits, HolderItem, holder_hits};
#[cfg(test)]
pub(crate) use holder_search::holder_searches;
#[path = "state_component_mesh.rs"]
mod component_mesh_ui;
pub use component_mesh_ui::{MeshDraft, MeshFrameDraft, MeshJob};
#[path = "state_component_views.rs"]
mod component_views;
pub use component_views::{
    ComponentRow, ComponentViews, Derived as ComponentDerived, StackValues, StackView, SwapOffer, ViewBuilds, candidates,
};
#[cfg(test)]
pub(crate) use component_views::innermost_overhang;
#[path = "state_tool_list.rs"]
mod tool_list;
pub use tool_list::{HolderKind, ListBuilds, RowHolder, ToolHits, ToolListCache, ToolRow};
#[path = "state_guided_tool.rs"]
pub(crate) mod guided_tool;
#[path = "state_setup_mount.rs"]
mod setup_mount;
#[path = "state_guided_setup.rs"]
pub(crate) mod guided_setup;
#[path = "state_pockets.rs"]
mod pockets;
pub use pockets::PocketScan;
#[path = "state_holes.rs"]
mod holes;
pub use holes::HoleScan;
#[path = "state_setup_post_options.rs"]
mod setup_post_options;
#[path = "state_setup_workholding.rs"]
mod setup_workholding;
#[path = "state_face_to_size.rs"]
mod face_to_size;
#[path = "state_sheet_job.rs"]
mod sheet_job;
#[path = "state_part_in_spindle.rs"]
mod part_in_spindle;
#[path = "state_fixture.rs"]
mod fixture_view;
#[path = "state_locate.rs"]
mod locate_ui;
#[path = "state_move_by.rs"]
mod move_by;
#[path = "state_fixture_turn.rs"]
mod fixture_turn_ui;
pub(crate) use fixture_turn_ui::euler_deg;
#[path = "state_align.rs"]
mod align_ui;
use locate_ui::with_warning;
#[path = "state_fixture_library.rs"]
mod fixture_library;
pub use fixture_library::{FixtureLibDialog, InsertFixtureDraft, LibraryRow, SaveFixtureDraft};
#[path = "state_vise.rs"]
mod vise_ui;
pub use vise_ui::{ViseDraft, ViseOpeningDraft};
#[path = "state_plate.rs"]
mod plate_ui;
pub use plate_ui::{PlateDraft, PlatePlaceDraft};
#[path = "state_modvise.rs"]
mod modvise_ui;
pub use modvise_ui::ModViseDraft;
#[path = "state_accessory.rs"]
mod accessory_ui;
pub use accessory_ui::{AccessoryDraft, AccessorySizeDraft};
#[path = "state_fixture_profile.rs"]
mod fixture_profile_ui;
#[path = "state_sketch.rs"]
mod sketch_ui;
pub use sketch_ui::{DxfSource, DxfUnitsPrompt, SketchUi};
pub(crate) use sketch_ui::off_stock_warning;
#[path = "state_text.rs"]
mod text_ui;
pub(crate) use text_ui::{TextDraft, TypedText};
pub use fixture_profile_ui::{FixtureProfileDraft, ProfileEditDraft, ProfileKindChoice};
#[path = "state_program_entry.rs"]
mod program_entry;
pub use program_entry::EntryVerb;
#[path = "state_tool_body.rs"]
mod tool_body_ui;
pub use tool_body_ui::{BodyDraft, BodyPickMode, Orbit, ToolBodyUi, ZOOM_MAX, ZOOM_MIN, clamp_zoom};
#[path = "state_tool_body_lathe.rs"]
mod tool_body_lathe_ui;
pub use tool_body_lathe_ui::{LatheBodyDraft, LatheDraft};
#[path = "state_tool_body_assembly.rs"]
mod tool_body_assembly_ui;
pub use tool_body_assembly_ui::AssemblyUi;
#[path = "state_tool_profile.rs"]
mod tool_profile_ui;
#[path = "state_tool_cutter.rs"]
mod tool_cutter_ui;
pub use tool_cutter_ui::ToolCutterUi;
#[path = "state_recent.rs"]
mod recent_ui;
#[path = "state_read_only.rs"]
mod read_only_ui;
#[path = "state_save.rs"]
mod save_ui;
#[path = "state_wcs.rs"]
mod wcs_ui;
#[path = "state_view.rs"]
mod view_prefs_ui;
#[path = "state_components_location.rs"]
mod components_location_ui;
#[path = "state_prefs.rs"]
mod prefs_ui;
#[path = "state_prefs_language.rs"]
mod prefs_language_ui;
#[path = "state_settings.rs"]
mod settings_ui;
pub use settings_ui::{PrefsHold, SettingsSnapshot};
pub use prefs_ui::theme_label;
#[path = "state_setups.rs"]
mod setups_ui;
#[path = "state_step_budget.rs"]
mod step_budget_ui;
#[path = "state_step_units.rs"]
mod step_units_ui;
#[path = "state_vouch.rs"]
mod vouch_ui;
#[path = "state_file_dialogs.rs"]
mod file_dialogs;
pub(crate) use file_dialogs::{save_program_dialog, save_project_dialog};
use file_dialogs::{mesh_dialog, pick_machine_file, pick_mesh_file, pick_post_file, pick_theme_file, project_dialog};
pub use step_budget_ui::StepBudgetUi;
pub use step_units_ui::StepUnitsAsk;
pub use tool_profile_ui::{ToolColumn, ToolProfileUi, is_spun_kind, parametric_points};
pub(crate) use flecs_ecs::prelude::World;

use crate::egui_app::{theme, theme_files};
use crate::viewport::Camera;

#[derive(Debug)]
pub enum CommandKind {
    OpenModelDialog,
    ImportFile(PathBuf),
    NewDocument,
    ActivateDocument(DocumentId),
    CloseDocument(DocumentId),
    OpenProjectDialog,
    OpenProjectFile(PathBuf),
    /// `camcraft-ui --read-only job.camproj` (#3609): the same open, then a
    /// save over the file is refused until Save As writes another file.
    OpenProjectReadOnly(PathBuf),
    /// A model or project the browser's async picker read (#31): its
    /// name and bytes, landed through the same import / open laws.
    OpenPicked(crate::file_pick::PickedFile),
    SaveProjectDialog,
    SaveProjectAsDialog,
    SaveProjectFile(PathBuf),
    /// One recent project or model (#662): the same open / import the
    /// dialogs run, a missing file refused by name.
    OpenRecent(camcraft_app::recent::RecentKind, PathBuf),
    /// "Clear recent" (#662): empty one list (preference state, not undoable).
    ClearRecent(camcraft_app::recent::RecentKind),
    /// Post NC through the save-dialog law (M1.7b): path via rfd, gate
    /// via `posting::post_setup`.
    PostProgramDialog,
    ExportAgieInspection(String),
    ImportInspectionDrawing,
    CreateAgieInspection {
        name: String, tool: String, drawing: String,
        chain: camcraft_app::geometry::sketch_chains::ChainId, start: [f64; 2], setup: Option<String>,
    },
    /// The same post at a known path - what the headless tests run.
    PostProgramFile(PathBuf),
    /// One file per operation into a known folder (#111) - the
    /// headless twin of the folder dialog.
    PostProgramFolder(PathBuf),
    Undo,
    Redo,
    DeleteSelected,
    DeleteByName(String),
    DuplicateModel(String),
    Select(Option<String>),
    ModelGroup(ModelGroupAction),
    FrameAll,
    Quit,
    /// The answer to the unsaved-changes prompt (#107): Close or Quit over
    /// a dirty document is held in `unsaved_prompt` until this lands.
    ResolveUnsaved(crate::unsaved::UnsavedChoice),
    /// The answer to the machine-mode prompt (#5489): `true` mounts the
    /// held mode's machine, `false` keeps the document's machine.
    ResolveMachineMode(bool),
    /// The answer to the length-unit question of a STEP file that states
    /// none (#1874): import it again in the unit, or (`None`) import
    /// nothing.
    ResolveStepUnits(Option<camcraft_app::units::Unit>),
    /// The Setup pane's shape+placement draft; the command itself is built
    /// here, so validation and status reporting live in one place.
    SetStock {
        shape: StockShape,
        pos: [f64; 3],
        yaw_deg: f64,
    },
    /// #2576: the Stock page's Apply - the shape, its place and its whole
    /// turn (a unit quaternion from the axis choice), one `SetStock`.
    SetStockPose {
        shape: StockShape,
        pos: [f64; 3],
        rot: [f64; 4],
    },
    /// #1094: the stock page's "raw stock only" checkbox for a from-model
    /// stock's source model, one undo unit (`SetStockSourceOnly`).
    SetRawStockOnly(bool),
    /// #2015: the active setup stock's workpiece material (`None` clears).
    SetStockMaterial(Option<camcraft_app::tools::WorkMaterial>),
    /// Stock that wraps every model's world AABB plus `margin` mm, shaped
    /// like the pane's radio selection at click time (0 box, 1 cylinder).
    StockFit {
        margin: f64,
        shape: i32,
    },
    /// Box stock that wraps every model's world AABB by a separate
    /// allowance per side (#198): `[-X, +X, -Y, +Y, bottom, top]`, mm.
    StockFitSides {
        sides: [f64; 6],
    },
    /// The document's display unit (M1.1): a lens over numbers that all
    /// stay millimeters in the world. Undo restores the previous lens.
    SetUnits(Unit),
    /// The document's machine (M2.3 C): setup furniture like the units.
    /// The dialog arm reads a `.mch` through the file-pick law; the path
    /// arm is what tests run. Clearing states the absence - undo puts
    /// the previous machine back.
    LoadMachineDialog,
    LoadMachineFile(PathBuf),
    ClearMachine,
    /// M3.3 stage C, the machine group's other two hands: pick a
    /// machine from the built-in library BY NAME (a name missing from
    /// the library refuses, it never mounts a neighbor), or open/apply
    /// the editor. Editing is a command too - the draft in the window
    /// is ephemeral, and only Apply writes through `LoadMachine`, so
    /// undo puts the machine's previous numbers back exactly.
    LoadBuiltinMachine(String),
    EditMachineDialog,
    EditMachineApply {
        path: String,
        machine: Box<camcraft_app::machine::Machine>,
    },
    /// The Machines pane's "Use for this setup" (#384): re-read and
    /// re-validate a catalogue machine (a refused file never mounts),
    /// then route it like every machine verb (`state_setup_mount`).
    UseCatalogueMachine(camcraft_app::machine::library::MachineSource),
    /// The post script (M3.3 A): the built-in arm ships, the dialog arm
    /// picks a user `.cps` through the file-pick law, and the path arm
    /// is what the headless tests run. Selection is a command like
    /// every other piece of setup furniture - undo puts the previous
    /// script back, and the file is compiled at selection, refused by
    /// name if it does not run.
    SelectPostBuiltin,
    SelectPostDialog,
    SelectPostFile(PathBuf),
    /// #2950: the browser's folder picker - every `.mch` and `.cps` of
    /// one folder joins the session's machine and post lists (read-only).
    LoadSetupFolderDialog,
    /// Pick a built-in from the shipped registry by NAME (M3.3 B) -
    /// the combo's index is screen furniture; what the document stores
    /// is the name, so a registry re-growth never re-points a saved
    /// file's post.
    SelectPostNamed(String),
    /// #343: a setup takes its own machine / post (a copy of what it
    /// mounts now) or follows the document's again. Undoable
    /// (`SetSetupMachine` / `SetSetupPost`).
    SetupOwnMachine {
        setup: String,
        own: bool,
    },
    SetupOwnPost {
        setup: String,
        own: bool,
    },
    /// #389: a setup takes its own post options (a copy of what it posts
    /// with now) or follows the document's again (`SetSetupPostOptions`).
    SetupOwnPostOptions {
        setup: String,
        own: bool,
    },
    /// #821: a setup states its own nose-to-rotary figure, mm, or clears
    /// it (`SetSetupNoseToAxis`).
    SetupNoseToAxis {
        setup: String,
        value: Option<f64>,
    },
    /// #5465: a setup states its WCS origin less its rotary pivot, mm
    /// along the document axes, or clears it (`SetSetupWcsFromPivot`).
    SetupWcsFromPivot { setup: String, value: Option<[f64; 3]> },
    /// #3592: a setup states (or clears) where its trunnion A pivot stands
    /// and the point its work offset is set on (`SetSetupTrunnion`).
    SetupTrunnion {
        setup: String,
        pivot: Option<[f64; 3]>,
        datum: Option<camcraft_app::setup_trunnion::WorkDatum>,
    },
    /// #1031: state (`Some`) or clear a setup's workholding maximum rpm
    /// (`SetSetupWorkholdingRpm`).
    SetSetupWorkholdingRpm { setup: String, max_rpm: Option<f64> },
    /// #3070: set up (`Some`) or clear the setup's sheet job (`SetSheetJob`).
    SetSheetJob { setup: String, job: Option<camcraft_app::sheet_job::SheetJob> },
    /// #4487: set (`Some`) or clear part-in-spindle mode on a mill setup (`SetPartInSpindle`).
    SetPartInSpindle {
        setup: String,
        holding: Option<camcraft_app::part_in_spindle::Holding>,
    },
    /// #4487: put (`Some`) or remove a table station on a part-in-spindle setup (`SetTableStation`).
    SetTableStation {
        setup: String,
        tool: String,
        station: Option<camcraft_app::part_in_spindle::TableStation>,
    },
    /// #3196: face a block to height from numbers (`FaceToSize`), one undo step.
    FaceToSize(camcraft_app::commands::FaceToSizeSpec),
    /// The post's user options (issue #34): the undoable
    /// `SetPostOptions` with the picked value.
    SetPostOptions(camcraft_app::schema::PostOptions),
    /// Per-post declared script option overrides (#258), routed by setup target.
    SetPostScriptOptions {
        setup: Option<String>,
        post: camcraft_app::schema::PostRef,
        overrides: std::collections::BTreeMap<String, camcraft_app::post::options::OptionValue>,
    },
    /// Commit settings staged in the desktop Post dialog as one undo unit, optionally posting afterwards (#258).
    ApplyPostDialog {
        edit: camcraft_app::commands::PostSettingsEdit,
        post_path: Option<PathBuf>,
        per_op_dir: Option<PathBuf>,
        program_prefix: Option<String>,
    },
    /// The user's theme (M6.1 C; a preference since #877, never on the
    /// history): the two built-ins and a discovered file arrive as a
    /// reference (what the headless tests queue too), and the dialog arm
    /// opens the picker. A `File` theme is parse-checked before it is
    /// set - the surface holds the JSON parser (layering), so a corrupt
    /// theme refuses at the pick and is never stored.
    SelectTheme(ThemeRef),
    SelectThemeDialog,
    /// The viewer's colour-vision remap (M13.4), `SelectTheme`'s twin:
    /// gated (separation + readability through the simulated eye)
    /// before it is set, so a failing mode is never worn or stored.
    SelectColorVision(ColorVision),
    /// #853 Part 2: the interface language (`en`, `zh-CN` ...). A pick sets
    /// `ViewPrefs.language` and `language_pinned` and writes the file at once.
    /// `CAMCRAFT_LANG` wins over a pick for this run and is never written
    /// back; the bundled CJK face is always installed as a fallback, so no
    /// face switch rides on the language.
    SelectLanguage(Lang),
    /// The active setup's WCS (#342: one per setup): origin plus full
    /// orientation as yaw-pitch-roll degrees (R = Rz ⊗ Ry ⊗ Rx). The world
    /// stores a unit quaternion; pure-yaw setups use roll = pitch = 0.
    SetWcs {
        pos: [f64; 3],
        roll_deg: f64,
        pitch_deg: f64,
        yaw_deg: f64,
    },
    /// #739: the active setup's WCS on the centre of a picked circular
    /// edge (`SetWcsAtCircleCentre`), at the pane's angles.
    SetWcsCircle { pick: GeoSel, roll_deg: f64, pitch_deg: f64, yaw_deg: f64 },
    /// #1720: the active setup's WCS axis flips (X, Y, Z) as one undoable
    /// `SetWcsFlip`; the origin and rotation do not change.
    SetWcsFlip { flip: [bool; 3] },
    /// Tool library: create a tool entity (hand-typed page, or a new draft).
    AddTool { name: String, tool: Tool },
    /// #6537: the tool library's Catalog Add: `AddTool`, with its speed held to the machine's spindle limit.
    AddCatalogTool { name: String, tool: Tool },
    /// Add the reviewed guide draft through the existing AddTool command.
    FinishGuidedTool,
    /// Tool library: replace a tool entity's numbers (referencing
    /// operations read Stale from their stamp - no cascade writes).
    ChangeTool {
        name: String,
        tool: Tool,
    },
    /// #221: set (`Some`) or clear (`None`) a tool's controller number.
    SetToolNumber {
        name: String,
        number: Option<u32>,
    },
    DeleteTool(String),
    /// #4340: copy a stored tool with its holder and component stack
    /// (`DuplicateTool`) and open the copy in the tool library's editor.
    DuplicateTool(String),
    /// #4370: rename a stored tool and each operation that uses it
    /// (`RenameTool`) - the tool library editor's Apply of its Name field.
    RenameTool {
        from: String,
        to: String,
    },
    /// Run the editor's Apply steps in order and stop at the first refusal.
    ApplyLibraryTool {
        name: String,
        steps: Vec<CommandKind>,
    },
    /// #371: set (`Some`) or clear (`None`) a tool's modelled body - the
    /// tool editor's Apply body / Clear body, one `SetToolBody`.
    SetToolBody {
        name: String,
        body: Option<BodyDraft>,
    },
    /// #361: set a lathe-held tool's body in the turning tool frame -
    /// the tool editor's Apply body on a lathe draft, one
    /// `SetToolBody::lathe`. (Clear body stays `SetToolBody` with `None`.)
    SetLatheToolBody {
        name: String,
        body: LatheBodyDraft,
    },
    /// #361 / #1040: attach a modular piece onto a tool's landed body
    /// as one `SetToolBody::attach_piece`.
    AttachToolBodyPiece {
        name: String,
        path: PathBuf,
        place: camcraft_app::tool_body_assembly::PiecePlace,
    },
    /// #361 / #1040: remove a piece from a multi-piece tool body
    /// assembly as one `SetToolBody::remove_piece`.
    RemoveToolBodyPiece {
        name: String,
        index: usize,
    },
    /// #93: set a milling tool's drawn spun holder (`Some` points) or
    /// return it to its parametric cylinder (`None`) - the tool editor's
    /// Apply profile, one `SetToolBody::spun`.
    SetToolProfile {
        name: String,
        points: Option<Vec<camcraft_app::spun::SpunPoint>>,
    },
    /// #93 slice 2: set a milling tool's drawn cutter outline (`Some`)
    /// or clear it back to the numbers' outline (`None`) - the tool
    /// editor's Apply cutter, one `SetToolCutter`.
    SetToolCutter {
        name: String,
        points: Option<Vec<camcraft_app::spun::SpunPoint>>,
    },
    /// #93 slice 3: a milling tool's numbers and its drawn cutter landed
    /// together (`Some`: the outline carried onto the numbers; `None`:
    /// the numbers' own) - the outline editor's parameter edits, one
    /// `ReshapeTool`.
    ReshapeTool {
        name: String,
        tool: Tool,
        points: Option<Vec<camcraft_app::spun::SpunPoint>>,
    },
    /// #793: drop a built-in library holder ("BT30 ER20") into a milling
    /// tool's holder at a gauge length (`None`: the entry's own) and a
    /// projection (#792: nose face above the tip; `None`: the tool's
    /// stickout) - the tool editor's Apply holder, one
    /// `SetToolBody::library`.
    SetToolHolder {
        name: String,
        entry: String,
        gauge: Option<f64>,
        projection: Option<f64>,
    },
    /// #3898: a component action of the tool library window (the
    /// component table, a tool's component stack, the user library file).
    Component(ComponentAction),
    /// #3643: the component editor's "Body from file…" - one `SetComponentMesh`.
    SetComponentMesh(Box<MeshJob>),
    /// The document's workpiece material (M13.2); `None` states none.
    SetWorkMaterial(Option<camcraft_app::tools::WorkMaterial>),
    /// The op page's "Apply suggestion" (M13.2): feed + spindle speed
    /// from the cutting-data table, one undo unit.
    ApplyCuttingData(String),
    /// New operation entity; deliberately never generated until
    /// [`CommandKind::GenerateOperation`] runs.
    CreateOperation {
        name: String,
        tool: String,
        src: SrcRef,
        params: OpParams,
    },
    /// One undoable batch of hole operations from grouped detection (#6131).
    CreateHoleOperations {
        doc_version: u64,
        plans: Vec<camcraft_app::operation::PlannedHoleOp>,
    },
    ApplyCutRecipe { recipe: Box<CutRecipe>, src: SrcRef },
    PasteOperation { name: String, operation: OperationDef, needs_review: Vec<String> },
    /// The properties page's parameter draft.
    EditOperationParams {
        name: String,
        params: OpParams,
    },
    /// Detect holes' list (#1556): the same edit, with a sentence per
    /// hole left out that the status line names once it is stored.
    DetectedHoles {
        name: String,
        params: OpParams,
        /// The skipped and the undersize holes' sentences (#1556, #2496).
        notes: Vec<String>,
    },
    /// #6098: one picked hole in or out of the list; #5319: one picked tab.
    PickedHole(crate::hole_pick::Picked),
    /// The same draft with its Boundary group (M11.5): one undo unit.
    EditOperationBoundary {
        name: String,
        params: OpParams,
        area: AreaControls,
    },
    /// The op page's Coolant row (#112): the post's fluid word for one
    /// operation, one undo unit through `EditOperationParams`.
    EditOperationCoolant {
        name: String,
        coolant: camcraft_app::operation::CoolantMode,
    },
    /// The op menu's "After this operation" rows (#110): continue, an
    /// optional or program stop, or a trip home - one undo unit.
    EditOperationAfter {
        name: String,
        after: camcraft_app::operation::AfterOperation,
    },
    /// The op menu's Suppress / Unsuppress row (#110): left out of the
    /// posted program, toolpath kept - one undo unit.
    SuppressOperation { name: String, suppressed: bool },
    /// Per-operation spindle speed override on the Feeds tab (#5172):
    /// `None` clears the override so the operation posts the tool's speed.
    EditOperationSpindleRpm { name: String, spindle_rpm: Option<f64>, note: Option<String> },
    /// The operation list's Pause / Home entries (#155): add, change,
    /// suppress - each one undo unit.
    ProgramEntry(EntryVerb),
    /// The post page's "Skip pauses and homes" switch (#110).
    SetSkipStops(bool),
    /// The post page's Output choice (#111): `true` = one file per op.
    SetPerOpOutput(bool),
    /// The post page's Program number field (#258), as typed: blank
    /// clears it, anything else is parsed and refused by name.
    SetProgramNumber(String),
    /// The post page's Program comment field (#258), as typed: blank
    /// clears it.
    SetProgramComment(String),
    /// The op's context-menu retype (M9.1): change the operation's kind
    /// in place, numbers carried by the one retype law, one undo unit.
    ChangeOperationKind {
        name: String,
        kind: usize,
    },
    /// Retarget an operation's tool and/or source (combo changes).
    EditOperationLinks {
        name: String,
        tool: Option<String>,
        src: Option<SrcRef>,
    },
    /// The op's full feature pick list (Geometry section, M1.5 step 7
    /// drives this; adding a chip sends the list with it appended).
    SetOperationGeometry {
        name: String,
        items: Vec<GeoSel>,
    },
    /// The second click of a double-click (#5890): undo the pick step the
    /// first click made, then set the list, so the pair is one undo step.
    ReplaceOperationGeometry {
        name: String,
        items: Vec<GeoSel>,
    },
    DeleteOperation(String),
    RenameOperation { name: String, label: String },
    ReorderOperation { name: String, target: String, after: bool },
    MarkOperationReviewed(String),
    /// Throw away the operation's generated path and keep the operation
    /// (undoable: the cache comes back byte for byte).
    ClearToolpath(String),
    /// Generate and verify the cached path. The command does the work at
    /// construction, synchronously; status arrives with the result.
    GenerateOperation(String),
    /// Read the visible draft after rendering has committed pending numeric
    /// text. Menu and ribbon actions can run before the properties pane.
    GenerateOperationDraft(String),
    /// The batch fix (M3.1 C): regenerate every Stale operation in one
    /// undo unit. What it finds stale at dispatch is what it fixes.
    RegenerateAll,
    /// #6827: rebuild every path, fresh or not, in one undo unit.
    RegenerateProgram,
    /// Setups (M3.2 A): the context a clamping creates. `datum_from`
    /// clones a setup's stock and work offsets into the new one's own
    /// entities (the transfer law); `None` starts with empty furniture -
    /// except on a document with no setups at all, where the command is
    /// by law the MATERIALIZATION of the implicit first setup.
    CreateSetup {
        name: Option<String>,
        datum_from: Option<String>,
    },
    FinishGuidedSetup,
    DeleteSetup(String),
    /// Move the active-setup cursor. Inert for every stamp - it decides
    /// where NEW things join, never what already cuts.
    ActivateSetup(Option<String>),
    /// Pick the program offset a setup posts at (#196, #931): `Some(i)` is
    /// offset `i + 1`, `None` clears the pick - an unset setup is offset 1.
    /// Undoable (`SetSetupWorkOffset`).
    SetSetupWorkOffset {
        setup: String,
        slot: Option<usize>,
    },
    /// Pick the document's work offset when no setup is declared (#6132).
    /// Undoable (`SetSetupWorkOffset::for_context(world, None, slot)`).
    SetDocumentWorkOffset {
        slot: Option<usize>,
    },
    /// #6645: toggle a setup's leading Probe work-offset operation.
    SetSetupProbeWorkOffset {
        setup: Option<String>,
        enabled: bool,
    },
    /// Turn the part in a setup (#326): about X, then Y, then Z, degrees,
    /// about `pivot` (#606: the setup's WCS origin, or the centre of the
    /// parts' bounds - the presets'). All zero is "As modelled".
    /// Undoable (`AlignPartToSetup`). Never touches the work offset.
    AlignPart {
        setup: String,
        angles: [f64; 3],
        pivot: camcraft_app::setup_turn::TurnPivot,
    },
    /// #738: turn the part BY these angles from where it sits now (the
    /// Setups page's preset and "Turn by" rows): composed onto every
    /// earlier move, so it never wipes a face, three-point or axis pick.
    /// Undoable (`AlignPartToSetup::turn_by`).
    TurnPart {
        setup: String,
        angles: [f64; 3],
        pivot: camcraft_app::setup_turn::TurnPivot,
    },
    /// Place a setup relative to another (#316): `to` the setup it is a
    /// re-clamp of, turned by `angles` (about X, then Y, then Z, degrees)
    /// from how that setup holds the part; `to: None` unlinks (the part
    /// stays). Undoable (`SetSetupRelative`). Never touches the work offset.
    SetSetupRelative {
        setup: String,
        to: Option<String>,
        angles: [f64; 3],
    },
    /// Pick where a setup's stock comes from (#320): its own, or what the
    /// setup before it leaves behind. Undoable (`SetSetupStockSource`).
    SetSetupStockSource {
        setup: String,
        source: camcraft_app::setup_stock::StockSource,
    },
    /// Lay the part on a G17 / G18 / G19 plane in a setup (#330): one
    /// flat face (#554: faces only), read by the app. Undoable
    /// (`AlignPartToSetup`). Never touches the work offset.
    LayPartOnPlane {
        setup: String,
        picks: Vec<camcraft_app::operation::GeoSel>,
        lay: camcraft_app::pick::PlaneLay,
    },
    /// Align the part from its picked axes (#769, was #557's in-plane
    /// turn): with both +Y and +X picked, their directions define the
    /// full 3D frame (+Z by the right-hand rule); one picked axis
    /// keeps the in-plane turn. Undoable (`AlignPartToSetup`). Never
    /// touches the work offset.
    AlignPartFromAxes {
        setup: String,
        axes: camcraft_app::pick::InPlaneAxes,
    },
    /// Align the part from a picked cylinder (#771): one curved-wall
    /// pick names a bore's or cylinder's axis; it lands on the chosen
    /// world axis, turned by an angle about it. Undoable
    /// (`AlignPartToSetup`). Never touches the work offset.
    AlignPartCylinder {
        setup: String,
        pick: camcraft_app::operation::GeoSel,
        target: camcraft_app::pick::TargetAxis,
        angle_deg: f64,
        flip: bool,
    },
    /// Place a named setup's WCS origin (#771): a picked vertex, or a
    /// box reading - the parts' bounds or the setup's stock. The
    /// rotation is kept: the frame comes from the plane side. Undoable
    /// (`SetWcsOrigin`).
    PlaceSetupOrigin {
        setup: String,
        at: camcraft_app::commands::OriginAt,
    },
    /// Lay the part on a G17 / G18 / G19 plane through three picked
    /// points (#555), read by the app through the face pick's apply
    /// path; optionally the 3-2-1 frame. Undoable (`AlignPartToSetup`).
    /// Never touches the work offset.
    LayPartOnPoints {
        setup: String,
        picks: Vec<camcraft_app::operation::GeoSel>,
        lay: camcraft_app::pick::PointsLay,
    },
    /// Which setup an operation machines in (the Properties page's Setup
    /// combo). Keeps the operation's stamp; the resolved-Z digest answers
    /// Ok-or-Stale from the two setups' placements.
    SetOperationSetup {
        name: String,
        setup: Option<String>,
    },
    /// Fixtures (M3.2 stage B): the marker is the whole fixture, so these
    /// are the marker and placement verbs a model already knows - tag
    /// marks one as the setup context's workholding steel, untag demotes
    /// it (the solid stays put, the collision law stops seeing it),
    /// `MoveFixture` is the placement every part shares, `DeleteFixture`
    /// removes the solid. `ImportFixtureDialog` rides the model-import
    /// worker and tags the landed name on finish - a command constructor
    /// never reads disk, so the STEP tessellates off-thread as always.
    TagFixture {
        name: String,
        setup: Option<String>,
    },
    UntagFixture(String),
    /// #2463: the Browser's Unlink on a linked model, one undo step: its
    /// file is no longer checked.
    UnlinkModel(String),
    /// Whether the steel stands still while a rotary turns the part
    /// (M13.8 (2)): the fixtures page's check row, one undo unit.
    SetFixtureFixed {
        name: String,
        fixed: bool,
    },
    /// The place draft's Apply: position plus the Model page's three
    /// angles (#2174 added roll and pitch to the yaw).
    MoveFixture {
        name: String,
        pos: [f64; 3],
        roll_deg: f64,
        pitch_deg: f64,
        yaw_deg: f64,
    },
    /// A quarter-turn button (#2174): one `TurnFixture` about world X, Y
    /// or Z (`axis` 0, 1, 2) through the fixture's origin.
    TurnFixture {
        name: String,
        axis: usize,
        degrees: f64,
    },
    DeleteFixture(String),
    ImportFixtureDialog,
    /// Locate the part in a fixture, or the fixture on the part, by mates
    /// (#561): one undoable `Locate` (`LocatePart` / `LocateFixture`).
    Locate {
        spec: camcraft_app::fixture_locate::LocateSpec,
        mover: camcraft_app::fixture_locate::Mover,
    },
    /// #339 slice 6: open the fixture library's Save / Insert dialog over
    /// a setup's Fixtures node (`""` - the implicit setup). View state;
    /// saving and deleting entries are confirmed file edits, not undo
    /// entries (the #383 machine-file law).
    FixtureLibrarySaveDialog(String),
    FixtureLibraryInsertDialog(String),
    /// Insert library entry `entry` as a fixture of `setup`, its datum
    /// at `pos` (mm) turned by roll/pitch/yaw degrees (R = Rz ⊗ Ry ⊗ Rx):
    /// one `InsertFixture`, one undo unit.
    InsertFixtureFromLibrary {
        entry: String,
        setup: Option<String>,
        pos: [f64; 3],
        rpy_deg: [f64; 3],
    },
    /// #788: open the "Add built-in vise…" dialog over a setup's
    /// Fixtures node (`""` - the implicit setup). View state.
    BuiltinViseDialog(String),
    /// Place built-in vise `params` into `setup`: fitted to its stock, or
    /// its frame at `pos` (mm) turned `yaw_deg` - one `InsertVise`.
    InsertBuiltinVise {
        setup: Option<String>,
        params: camcraft_app::vise::ViseParams,
        fit_stock: bool,
        pos: [f64; 3],
        yaw_deg: f64,
    },
    /// Change placed vise `name` to `params` (its jaw opening, or the
    /// opening from the setup's stock) - one `SetVise`.
    SetVise {
        name: String,
        params: camcraft_app::vise::ViseParams,
        from_stock: bool,
    },
    /// #819: open "Add fixture plate…" over a setup's Fixtures node.
    FixturePlateDialog(String),
    /// Place built-in plate `params` into `setup`: centred on the machine
    /// table, or its frame at `pos` (mm) turned `yaw_deg` - one `InsertPlate`.
    InsertFixturePlate {
        setup: Option<String>,
        params: camcraft_app::plate::PlateParams,
        on_table: bool,
        pos: [f64; 3],
        yaw_deg: f64,
    },
    /// Put fixture `fixture` on plate `plate` at `at` - one `PlaceOnPlate`.
    PlaceOnPlate {
        fixture: String,
        plate: String,
        at: camcraft_app::plate::MountAt,
        yaw_deg: f64,
    },
    /// Detect fixture `name`'s plate grid from its holes, or (`clear`)
    /// stop it being a plate - one `SetPlateGrid`.
    DetectPlateGrid { name: String, clear: bool },
    /// #820: a mod vise pair on plate `plate`, the fixed block at hole
    /// `at` turned `yaw_deg`, fitted to the stock - one `PlaceModVisePair`.
    PlaceModVisePair {
        plate: String,
        fixed: camcraft_app::modvise::JawParams,
        adjustable: camcraft_app::modvise::JawParams,
        at: String,
        yaw_deg: f64,
    },
    /// #832: change placed jaw block `name`'s figures - one `SetModJaw`.
    SetModJaw {
        name: String,
        params: camcraft_app::modvise::JawParams,
    },
    /// #832: re-fit adjustable jaw block `adjustable` to the stock as it
    /// stands, against the fixed block on its plate - one `RefitModVise`.
    RefitModVise { adjustable: String },
    /// #789: open the "Add accessory…" dialog over a setup's Fixtures
    /// node (`""` - the implicit setup). View state.
    AccessoryDialog(String),
    /// Place built-in accessory `params` into `setup` - one
    /// `InsertAccessory`.
    InsertAccessory {
        setup: Option<String>,
        params: camcraft_app::accessory::Accessory,
        placement: camcraft_app::commands::AccessoryPlacement,
    },
    /// Resize placed accessory `name` to `params` - one `SetAccessory`.
    SetAccessory {
        name: String,
        params: camcraft_app::accessory::Accessory,
    },
    /// #744: open "Add profile / DXF fixture…" dialog over a setup's Fixtures node.
    ProfileFixtureDialog(String),
    /// Place spun or extruded DXF/profile fixture - one `InsertProfileFixture`.
    InsertProfileFixture {
        setup: Option<String>,
        name: String,
        profile: camcraft_app::fixture_profile::FixtureProfile,
        pos: [f64; 3],
        yaw_deg: f64,
    },
    /// Edit placed profile fixture `name` and regenerate its mesh - one `SetFixtureProfile`.
    SetFixtureProfile {
        name: String,
        profile: camcraft_app::fixture_profile::FixtureProfile,
    },
    /// Derive reference profile from STEP/mesh fixture `name` without replacing STEP source/facets.
    DeriveFixtureProfile {
        name: String,
        axis: Option<camcraft_app::fixture_profile::ExtrudeAxis>,
    },
    /// Export fixture `name`'s profile to ASCII DXF path.
    ExportFixtureDxf { name: String, path: PathBuf },
    /// #1863: the Stock page's "Add DXF profile…" picker.
    AddDxfProfileDialog,
    /// #1863: place a DXF drawing on the active setup's stock - one
    /// `ImportDxf`; `units` answers a drawing that states none.
    ImportDxf { source: DxfSource, units: Option<camcraft_app::units::Unit> },
    /// #1863: the units prompt's answer (`None` - Cancel).
    ResolveDxfUnits(Option<camcraft_app::units::Unit>),
    /// #2679: place typed text on the setup's stock top - one `InsertText`.
    InsertTextProfile { setup: Option<String>, options: camcraft_app::commands::TextOptions },
    /// #7195: the Engrave page places a text and makes it operation `op`'s Source (one undo step).
    EngraveText { op: String, setup: Option<String>, options: camcraft_app::commands::TextOptions },
    /// #7195: the Engrave page updates the typed-text profile `name` (one undo step).
    UpdateEngraveText { name: String, options: camcraft_app::commands::TextOptions },
    /// #1863: move and turn a DXF profile on its stock top - one `MoveSketch`.
    MoveSketch { name: String, x: f64, y: f64, angle_deg: f64 },
    /// #5049: move chains of a DXF or SVG profile to a layer - one `MoveChainsToLayer`.
    MoveChainsToLayer { name: String, chains: Vec<camcraft_app::geometry::sketch_chains::ChainId>, layer: String },
    /// #5049: split a profile into one profile for each part - one `SplitSketch`.
    SplitSketch { name: String },
    /// #4464: place a recipe profile and a 2D Contour in one undo step. Depth is in mm below stock top.
    AddQuickOp { recipe: Result<SketchRecipe, CommandError>, tool: String, depth: f64 },
    /// #4464: give an existing recipe profile new dimensions.
    EditSketchRecipe { name: String, recipe: Result<SketchRecipe, CommandError> },
    /// Part orientation (M5.2 G): a model's full rigid placement -
    /// position plus yaw-pitch-roll degrees (R = Rz ⊗ Ry ⊗ Rx, the
    /// `SetWcs` voice). The world stores a unit quaternion; the
    /// M3.2 flip is this arm with roll = pitch = 0.
    MoveModel {
        name: String,
        pos: [f64; 3],
        roll_deg: f64,
        pitch_deg: f64,
        yaw_deg: f64,
    },
    /// A viewport handle drag's release (#1198 b): slide part `name` by
    /// `delta` mm in the SHOWN frame (the active setup's). The drain turns
    /// it into the one `MoveModel` the Model page runs, rotation kept bit
    /// for bit - one undo step per drag, no new placement path.
    MoveModelBy {
        name: String,
        delta: [f64; 3],
    },
    /// The Model page's "Apply alignment" (#4565): turn `model` so the
    /// picked face looks down or up along the active setup's Z, and set
    /// it on Z = 0 when `lay.place`. One `AlignModelToZPlane`.
    AlignModelToZ {
        model: String,
        picks: Vec<camcraft_app::operation::GeoSel>,
        lay: camcraft_app::pick::ModelLay,
    },
    /// A viewport ring drag's release (#2047): turn part `name` by
    /// `angle_rad` about SHOWN axis `axis` (0 X, 1 Y, 2 Z) through its
    /// bounding-box centre. The drain turns it into the one `MoveModel`
    /// the Model page's rotation fields run - one undo step per drag.
    TurnModelBy {
        name: String,
        axis: usize,
        angle_rad: f64,
    },
    /// Mesh repair (M13.11): weld within `weld_tol` (mm) and fill every
    /// boundary loop of at most `max_hole_edges` edges, one undo unit
    /// over the model's facets. Only ever by this verb - never on
    /// import - and refused by name when there is nothing to repair.
    RepairModel {
        name: String,
        weld_tol: f64,
        max_hole_edges: usize,
    },
    /// #1339: `by` vouches for the mesh of the model `name`, which is of
    /// unknown fidelity; one undo unit, refused by name on any other mesh.
    VouchModelFidelity {
        name: String,
        by: String,
    },
    /// Setup sheets (M3.2 stage D): render every setup and write the
    /// flip chart, one page per setup, form feeds as page breaks. The
    /// export is a VIEW of the document - no command, no history, no
    /// world write, exactly like posting a program. The dialog arm is
    /// the save-dialog law; the path arm is what headless tests run.
    SetupSheetDialog,
    SetupSheetFile(PathBuf),
    /// #389: one setup's tool list (`None` - the implicit setup) as CSV
    /// or text, the sheet's law: a view, no history. Dialog arm and the
    /// headless path arm.
    ToolListExportDialog(Option<String>),
    ToolListExportFile { setup: Option<String>, path: PathBuf },
    /// #4590: a setup's sheet job report (a view, no history); no path asks.
    SheetReportExport { setup: Option<String>, path: Option<PathBuf> },
    /// M7.2 D: what the program leaves, as binary STL - the traced
    /// stock's field iso-extracted. A view of the document like the
    /// sheet: no command, no history; dialog arm and headless path arm.
    ExportStockDialog,
    ExportStockFile(PathBuf),
}

#[path = "state_ui_drafts.rs"]
mod ui_drafts;
pub use ui_drafts::{FixtureUi, ModelUi, OpUi, RepairUi, SetupsUi, StockUi, WcsUi};

#[path = "state_geo_chips.rs"]
mod geo_chips;
pub use geo_chips::GeoChip;

#[path = "state_tool_ui.rs"]
mod tool_ui;
pub use tool_ui::ToolUi;

#[path = "state_new.rs"]
mod new_state;
#[path = "state_sync.rs"]
mod pane_sync;
#[path = "state_visibility.rs"]
mod visibility;
#[path = "state_ai.rs"]
mod ai_seam;
#[path = "state_theme.rs"]
mod theme_switch;
#[path = "state_project_open.rs"]
mod project_open;

/// Yaw in degrees of a (pure-yaw) quaternion: the exact inverse of
/// `quat_from_yaw`, and the Z-twist of any other rotation. Display/draft
/// only - the data model keeps the full quaternion through Apply.
#[must_use]
pub fn quat_yaw_deg(q: [f64; 4]) -> f64 {
    (2.0 * q[2].atan2(q[3])).to_degrees()
}

#[path = "state_viewport_pick.rs"]
mod viewport_pick;
pub use viewport_pick::{BoundaryPick, DragMode, GeoPick};

#[path = "state_view_types.rs"]
mod view_types;
pub use view_types::{DisplayMode, ErrorScope, HoverHit, LayoutRequest, OperationClipboard, Panel, PanelSetupAsk, PanelsOpen, PostView, SetupPage, Sim, TreeMenuTarget, UiTarget};

pub struct State {
    pub(crate) documents: Documents,
    pub world: World,
    pub history: History,
    /// The status message; each write bumps its serial (#5955).
    pub status: crate::status_text::StatusText,
    /// Last successfully opened or saved project in this window.
    pub project_path: Option<PathBuf>,
    /// `project_path` is open read-only (`--read-only`, #3609): a save
    /// over it is refused, and a save to another file ends it.
    pub project_read_only: bool,
    /// #1431: the browser build - Save, Save As and Post download, and
    /// the file commands a page cannot run are refused by name. Set from
    /// the target; the tests turn it on to drive the browser's law.
    pub browser_build: bool,
    /// #225: the Feeds tab shows the spindle speed as surface (cutting)
    /// speed instead of rpm. View state - never a command, never saved.
    pub spindle_as_vc: bool,
    /// #4335: the tool library's search text - view state, outside the
    /// document and the history; it holds between two openings.
    pub tool_search: String,
    /// #899: how the Tool library page's Import treats a name the
    /// document already has. View state - the import itself is the command.
    pub tool_import_mode: camcraft_app::commands::ImportMode,
    /// Bumped whenever documents changed; drives GPU re-upload of meshes.
    pub doc_version: u64,
    /// Bumped whenever selection changed; re-sends the vertex stream (the
    /// selection tint is baked per vertex) without re-uploading geometry.
    pub selection_version: u64,
    /// The picked entities: view state, never saved, never a step (#6894).
    pub selection: camcraft_app::selection::Selection,
    /// Viewport image rect in logical screen coords; the shell publishes it
    /// each frame, `interact` hit-tests pointer events against it.
    pub viewport_rect: ([f32; 2], [f32; 2]),
    /// #5354: the workspace ground in logical screen coords - the whole
    /// central area the 3D target covers, under the cards. Only drawing
    /// reads it (`egui_app::view_lens`); picks read `viewport_rect`.
    pub ground_rect: ([f32; 2], [f32; 2]),
    /// #5354 review: the frame's one lens decision, made right after the
    /// 3D target is sized; the 3D pass and the viewport pane both read it.
    pub(crate) view_cut: crate::egui_app::view_lens::Cut,
    /// Live viewport drag (orbit/pan/zoom), driven by the shell's pointer layer.
    pub drag: Option<DragMode>,
    /// A two-finger viewport gesture owns the pointer until every touch lifts.
    /// View state like `drag`, never undoable and never saved.
    pub touch_navigation: bool,
    /// A precision-trackpad gesture is active over the viewport.
    /// View state only; the hint returns to mouse mode when it ends.
    pub trackpad_navigation: bool,
    /// The nav tool latched on the viewport's control ribbon: `None`
    /// keeps the stock gestures (LMB bends into orbit, MMB orbits, RMB
    /// pans); `Some` hands the next mouse drag to that tool regardless of
    /// the mouse button (#1198's tool-mode buttons). Direct touch keeps its
    /// own tap/orbit/pan/pinch law. View state like `drag` - not undoable,
    /// never saved.
    pub nav_tool: Option<DragMode>,
    /// #979: the live box-select rubber band (press point, current point),
    /// logical px. View state like `drag` - its release queues one command.
    pub pick_box: Option<[[f32; 2]; 2]>,
    /// Facet currently under the cursor (`interact` refreshes it from the
    /// shell's pointer events with a filtered raycast; it clears when the
    /// pointer leaves the viewport). View state like the camera and the
    /// drag - not undoable, not saved.
    pub hover: Option<HoverHit>,
    /// The machined mesh's facet under the pointer (#25), world space:
    /// set with `hover` when the mesh answers a stock hover, cleared on
    /// every hover refresh. View state - not undoable, not saved.
    pub hover_mesh: Option<camcraft_app::geometry::Triangle>,
    /// True when the viewport panel was under the pointer last frame (the
    /// shell writes it, and gates pointer drags on it - a click on a menu
    /// or popup over the image must never orbit).
    pub viewport_hot: bool,
    pub cam: Camera,
    /// Models hidden in the viewport (eye toggle in the browser). View
    /// state like the camera - not undoable, not saved; a hidden model
    /// still cuts: visibility is display, not suppression (a toolpath
    /// computed from it keeps running - hiding geometry must never
    /// silently change what the machine does).
    pub hidden_models: Vec<String>,
    pub model_groups: ModelGroupViewState,
    /// #1863: a DXF drawing that states no unit, held for the units prompt.
    pub dxf_units_prompt: Option<DxfUnitsPrompt>,
    /// #1863: the Stock page's DXF profile placement drafts.
    pub sketch_ui: SketchUi,
    /// Stock entities hidden from the viewport by the browser eye.
    pub hidden_stocks: Vec<String>,
    /// Work-offset gizmos hidden by their browser eyes.
    pub hidden_offsets: Vec<String>,
    /// Operations whose cached path stays undrawn (eye toggle per op).
    /// Same rule: the path still exists and posts.
    pub hidden_paths: Vec<String>,
    /// Setups other than the active one whose eye is on (#1494); the active
    /// setup is always drawn. View state, never saved: display only.
    pub shown_setups: Vec<String>,
    /// The Browser's "Show work envelope" box (#1567): view state, never
    /// saved, never a command; display only.
    pub show_work_envelope: bool,
    /// The Browser's "Show machine" box (#6868): view state like the
    /// envelope box; display only.
    pub show_machine: bool,
    /// The "Show operator side" box (#2632): the arrow and the text at the
    /// work envelope. View state like the envelope box; on by default.
    pub show_operator_side: bool,
    /// The kept operator-side arrow, built when its input changes (#2632).
    pub operator_side_cache: std::sync::Mutex<crate::operator_side::Cache>,
    pub operation_clipboard: Option<OperationClipboard>,
    /// #3393: the menu asked for the cut recipe list. Ephemeral.
    pub cut_recipe_apply: bool,
    /// Open and closed Browser rows by key (#5952). View state, never a command.
    pub browser_folds: solidcraft_ui_kit::browser::FoldMemory,

    /// Show the dimmed world origin axes (view state, not undoable, not saved;
    /// the triads of real work offsets always show: they are setup).
    pub show_world_axes: bool,
    /// Viewport picks may reach the far side of the part (#692): when on,
    /// a click sends `through: true` and can pick a hidden edge or point.
    /// Off by default, shown as off. View state like the axes toggle -
    /// not undoable, not saved; flipped from the viewport's nav column.
    pub pick_through: bool,
    /// The undo step the last geometry pick made (#5890): a double-click
    /// folds its second pick into it. View state, never saved.
    pub last_pick_entry: Option<(String, u64)>,
    /// The selection before the last Models click in an open operation (#6934).
    pub selection_undo: Option<crate::selection_undo::SelectionUndo>,
    /// The bar's Move mode (#1198 b): the one selected part wears drag
    /// handles. View state like the pick-through toggle - not undoable,
    /// not saved; off by default so a plain click-drag still orbits.
    pub move_handles: bool,
    /// A handle drag in flight (#1198 b): the ephemeral preview. Only
    /// its release reaches history, as one `MoveModelBy`.
    pub body_drag: Option<crate::move_drag::BodyDrag>,
    /// The bar's Rotate mode (#2047): the one selected part wears turn
    /// rings. View state, off by default; never on with Move mode.
    pub rotate_handles: bool,
    /// A ring drag in flight (#2047): the ephemeral preview. Only its
    /// release reaches history, as one `TurnModelBy`.
    pub body_turn: Option<crate::turn_drag::TurnDrag>,
    /// The bottom bar's Move / Rotate strip state (#1198 d): axis, typed
    /// distance/angle draft and Shift-snap steps (view state, never saved).
    pub handle_bar: crate::egui_app::viewport_bar::HandleBarState,
    /// Do the origin gizmos wear their names (#727 drew them, #645
    /// asked for the switch)? View state like the camera - never a
    /// command, never on the history - but unlike the camera it is a
    /// kept preference: read at startup from the per-user view file
    /// and written back when the browser checkbox flips it. Default
    /// ON, the #727 decision; the `X`/`Y`/`Z` axis letters never
    /// depend on it - only the names (`World`, each offset's entity
    /// name) do.
    pub show_gizmo_names: bool,
    /// #2958: the viewport overlay line width and multisample
    /// anti-aliasing, kept in the same per-user view file.
    pub line_width: camcraft_app::view::LineWidth,
    pub antialias: camcraft_app::view::Antialias,
    /// #4563: the zoom of the whole UI, kept in the same per-user view file.
    pub ui_scale: camcraft_app::view::UiScale,
    /// #2958: the sample counts the graphics device offers for the 3D
    /// targets, set by the windowed shell at bring-up. Headless and the
    /// browser keep WebGPU's guaranteed pair, 1 and 4.
    pub samples_offered: Vec<u32>,
    /// Show cached toolpaths beyond the selected operation's: with this on,
    /// every generated path draws (dimmed where unselected) instead of only
    /// the one the tree highlights. View state like the camera - not
    /// undoable, not saved; the overlay rebuild gate reads it.
    pub show_all_paths: bool,
    /// How solids paint: one of the four display modes. View state like
    /// the camera - not undoable; the render call reads it, nothing in the
    /// document does. A kept preference since #2818 (`state_view`).
    pub display: DisplayMode,
    /// The viewport's Display menu is open (#2818). Ephemeral.
    pub display_menu_open: bool,
    /// "Look at a face" waits for one click in the viewport (#2818).
    /// Ephemeral view state, never a command.
    pub look_at_armed: bool,
    /// "Look at a work plane" waits for one click on an origin axis
    /// (#2834). Ephemeral view state, never a command.
    pub look_at_plane_armed: bool,
    /// Draw the soft shadow of the model on the floor (#2834). View state
    /// and a kept preference (`state_view`).
    pub ground_shadow: bool,
    /// Darken the model faces in their corners (#2834). View state and a
    /// kept preference (`state_view`).
    pub ambient_occlusion: bool,
    /// Show the ground grid (#2818). View state and a kept preference;
    /// the grid does not depend on `show_world_axes` (#3322).
    pub show_grid: bool,
    /// M1.7c move simulation: None while off, [`Sim`] while the
    /// transport bar is up. View state like the camera - what it holds
    /// is only the playhead; the timeline is rebuilt from the world
    /// each frame, so editing or switching documents never strands it.
    pub sim: Option<Sim>,
    /// M1.7d G-code viewer: None after any document switch or refused
    /// post, `Some` while a posted program is being reviewed.
    pub post_view: Option<PostView>,
    /// #265: the last post's refusal, `Some` from a refused post until a
    /// later post succeeds or the document is switched (#5955: the toast
    /// has no close). The status says it too, but the next click or
    /// command writes over the status; this keeps the reason.
    pub post_refusal: Option<crate::egui_app::post_refusal::PostRefusal>,
    /// #157, #2262: the Debug info panel is in the dock (docked or
    /// floating). Mirrored from the dock each frame by `Workspace::settle`;
    /// view state - never a command.
    pub debug_info_open: bool,
    /// #1696: the Report an issue window is open. View state - never a
    /// command, never saved.
    pub report_open: bool,
    /// #1696: the title typed into the Report window, kept between visits
    /// so a mis-click does not lose it. View state, never saved.
    pub report_title: String,
    /// #2262: the frame-rate reading and its log rule, fed once a frame.
    pub frame_rate: crate::egui_app::frame_rate::FrameRate,
    /// #157: the GPU the window came up on (`gpu::describe`'s line),
    /// set once by the windowed shell; `None` headless.
    pub gpu_line: Option<String>,
    /// The native window uses the in-app application bar as its title bar.
    /// A failed Windows hook or the OpenGL fallback keeps the system frame.
    pub custom_titlebar: bool,
    /// M2.3 program material sim: None while the Deviate cell is dark,
    /// `Some` while its sheet paints the stock's place. Frozen evidence of one
    /// program state, like [`PostView`]'s text: never a command, never saved,
    /// retired by a document switch; only re-arming re-judges an edit.
    pub program_sim: Option<camcraft_app::stock_sim::ProgramSim>,
    pub(crate) play_elsewhere: bool, // #8304: the view shows another setup than the active one (`play_setup`)
    /// M7.2 B3b: the program walked through the field arm, for the
    /// traced viewport stock. `None` until a GPU-backed frame asks for
    /// it (`actions::ensure_field_view`), then the view or its refusal -
    /// computed once per arming, retired with `program_sim`.
    pub field_view: Option<Result<std::sync::Arc<camcraft_app::stock_view::FieldView>, String>>,
    /// M7.2 C: the playback field while the transport is up - the stock
    /// cut to the playhead on a worker thread, its newest picture
    /// feeding `field_view` (dropping it stops and joins the worker).
    pub field_play: Option<camcraft_app::stock_play_worker::PlayWorker>,
    /// #3336: the layer playback of `field_play` (GPU cutter, eye frames).
    pub layer_play: crate::play_layer::LayerPlayback,
    /// The transport's timeline, built once per `doc_version` (never
    /// per frame: it walks every op's path) - see `shell::cached_script`.
    pub sim_script_cache: Option<(u64, std::sync::Arc<camcraft_app::sim::Script>)>,
    pub(crate) sim_readout_cache: crate::sim_readout::ReadoutCache,
    /// #2608: the operation starts of that timeline, with a `Weak` of the
    /// script they belong to - see `sim_steps::cached_op_starts`.
    pub sim_op_starts: Option<(std::sync::Weak<camcraft_app::sim::Script>, std::sync::Arc<camcraft_app::sim::OpStarts>)>,
    /// #743: the revolved mesh of the tool at the playhead, as the collision
    /// laws read it - rebuilt only when its judged outline changes, emptied
    /// when the tool, its operation or the transport is gone. Display-only
    /// (a Mutex: the scene is collected from `&State`).
    pub sim_tool_cache: std::sync::Mutex<camcraft_app::sim_tool_body::SimToolCache>,
    /// The move handles' centre of the dragged body (#1198, #2238): walked
    /// only when the facets or the shown pose change. Display-only (a Mutex
    /// because the handles are read from `&State`).
    pub move_center: std::sync::Mutex<crate::move_drag::CenterCache>,
    /// What `field_view` was walked for: (transport up, Deviate armed,
    /// the document version a playback plan was frozen at). A change
    /// retires the view and the playback - never a stale picture.
    pub field_mode: Option<(bool, bool, u64)>,
    /// M7.2 D: the machined stock's mesh, one extraction per field view.
    pub stock_mesh: camcraft_app::stock_export::MeshCache,
    /// The open ribbon section dropdown (M6.2): while `Some`, that
    /// section's overflow button stands pressed and its folded kinds
    /// draw as a popup column. View state like the sim's playhead -
    /// not undoable, not saved; the ribbon's draw retires it when a
    /// machine or document change takes the section away.
    pub ribbon_more: Option<camcraft_app::operation::Section>,
    /// The View door's open flag. At most one ribbon dropdown is open.
    pub ribbon_view_open: bool,
    /// The Theme door's open flag (#441): the same dropdown law as
    /// `ribbon_view_open` - a frame fact, one door open at a time.
    pub ribbon_theme_open: bool,
    /// #5500: the ribbon's workflow tab and mode list (view state).
    pub ribbon_view: crate::ribbon_tabs::RibbonView,
    /// #2384: the start page is up, opened over this `doc_version`; a
    /// changed document closes it (`egui_app::home::is_open`). View state.
    pub home_page: Option<u64>,
    /// #3030: manual Help window, ephemeral and never saved in a project.
    pub tips_open: bool,
    pub shortcuts_open: bool,
    /// #3030: per-user start-page tip preference.
    pub show_start_tip: bool,
    /// #7552: reopen the last open saved project at startup.
    pub reopen_last_project: bool,
    /// The open recent-files drop-down (#662) under the Open (projects)
    /// or Model (models) button - the same door law, one open at a time.
    pub ribbon_recent_open: Option<camcraft_app::recent::RecentKind>,
    /// The recent projects and models (#662): user preference state,
    /// never document state and never on the history.
    pub recent: camcraft_app::recent::RecentFiles,
    /// Where the recents are written back; `None` (every headless
    /// State) keeps them in memory only.
    pub recent_store: Option<PathBuf>,
    /// Where the view preferences (#645) are written back; `None`
    /// (every headless State) keeps them in memory only.
    pub view_store: Option<PathBuf>,
    /// Where the theme and colour-vision preferences (#877) are written
    /// back; `None` (every headless State) keeps them in memory only.
    pub prefs_store: Option<PathBuf>,
    /// #6893: the theme and colour vision in force - the session's, never a world's.
    pub session_prefs: camcraft_app::prefs::SessionPrefs,
    /// #6303: the reason of the last preferences write that failed, `Some`
    /// until a write lands. Its row stands in the Issues card; the status
    /// line names the refusal at the pick and at Apply.
    pub prefs_save_failure: Option<String>,
    /// #889: the Tool library page's "Import tool holders" - a per-user
    /// preference (kept beside the theme), the `holders` parameter of
    /// the `ImportTools` command an import runs. On by default.
    pub import_tool_holders: bool,
    /// #7045: keep a library file's tool numbers when they are free in
    /// the document (renumbering collisions cleanly for `.camtools`).
    /// On by default.
    pub keep_tool_numbers: bool,
    /// #2428: check GitHub for a newer release once per day on startup.
    pub check_for_updates: bool,
    /// #6721: regenerate the operations a linked model's re-import left
    /// Stale (`model_link_watch`). A per-user preference, off by default.
    pub regenerate_linked: bool,
    /// #7382: "DEBUGGING V2 PATHS" - the path kernel (v2) plans the
    /// phase-1 kinds. A per-user preference, off (v1) by default.
    pub debug_v2_paths: bool,
    /// #6717: a 3D mouse moves the 3D view (`space_mouse`). A per-user
    /// preference, on by default: nothing changes without a device.
    pub space_mouse_enabled: bool,
    /// #6717: the cap's roll axis (Ry) spins the view about the line of
    /// sight; on by default, off: the roll axis does nothing.
    pub space_mouse_roll: bool,
    /// #6717: the overall 3D mouse speed, 0.1 to 5; 1 is the default.
    pub space_mouse_speed: f32,
    /// #6717: invert each of the six cap axes (X, Y, Z, Rx, Ry, Rz);
    /// none inverted is the default.
    pub space_mouse_invert: [bool; 6],
    /// #7534: "DEBUG Operation graph" - lists the Operation graph panel
    /// under View > Panels. A per-user preference, off by default; while it
    /// is off the panel is not built and its row is not listed.
    pub debug_op_graph: bool,
    /// #853 Part 2: the interface language (`None` follows the system locale).
    /// View state: worn this session, written back on a deliberate pick.
    pub language: Option<camcraft_i18n::Lang>,
    /// #853 Part 2: true when the person deliberately picked a language.
    /// An unrelated save never clears it; an environment override never sets it.
    pub language_pinned: bool,
    /// #7534: the node positions of the Operation graph pane. Layout only:
    /// a node move writes here, never to the document.
    pub op_graph_layout: crate::egui_app::operation_graph::Layout,
    /// #5892: the floating viewport toolbar's buttons by command-table id,
    /// a per-user preference. `None` is the default set.
    pub viewport_toolbar: Option<Vec<String>>,
    /// #7549: the mouse mapping's id (`nav_presets`); `None` is the default.
    pub mouse_mapping: Option<String>,
    /// #7558: the mouse wheel and zoom settings (Settings > Navigation).
    pub wheel: camcraft_app::prefs::WheelPrefs,
    /// #2428: UTC Unix timestamp (seconds) of the last update check.
    pub last_update_check_utc: Option<u64>,
    /// #2428: strictly newer release discovered by the startup check (or test injection).
    pub update_available: Option<camcraft_app::update_check::ReleaseInfo>,
    /// #4493, #5957: the Settings window (the kit's Preferences window):
    /// open, the page shown, the search and the snapshot Cancel puts back.
    pub settings: solidcraft_ui_kit::prefs_window::State<SettingsSnapshot>,
    /// #5957: the per-user files wait for Apply while the window is open.
    pub prefs_hold: PrefsHold,
    /// #2428: non-blocking watcher for the one-shot startup update check.
    pub(crate) update_watcher: crate::update_check::UpdateWatcher,
    /// The dock's closable panels as of this frame (see [`PanelsOpen`]).
    pub panels_open: PanelsOpen,
    /// The View door's pending dock ask (see [`LayoutRequest`]).
    pub layout_request: Option<LayoutRequest>,
    /// #2339: the saved panel arrangements. Application settings like the
    /// theme - the screen's, never the project file's.
    pub panel_setups: camcraft_app::prefs::PanelSetups,
    /// Where the saved arrangements are written back; `None` (every
    /// headless State) keeps them in memory only.
    pub panel_setups_store: Option<PathBuf>,
    /// The Panel setups window's open flag - a frame fact like the doors.
    pub panel_setups_open: bool,
    /// The window's name field, as typed.
    pub setup_name_draft: String,
    /// The window's pending dock ask (see [`PanelSetupAsk`]).
    pub panel_setup_ask: Option<PanelSetupAsk>,
    /// The browser row whose menu was opened last (M9.1, #5952): the kit's
    /// Browser draws and closes the menu itself, so this is the target
    /// that its picks act on - a frame fact, not a document fact; a pick
    /// retires it.
    pub tree_menu: Option<TreeMenuTarget>,
    /// Inline rename editor: stable key and current draft.
    pub rename_draft: Option<(String, String)>,
    /// The kit Browser's drag, cursor and search (#5952); gesture state only.
    pub browser: solidcraft_ui_kit::browser::BrowserState,
    pub pending: VecDeque<CommandKind>,
    /// #31: true while `run_click_actions` runs the queue inside the browser's
    /// click (pointerup) handler, so a file chooser opens in the user's activation.
    pub picker_in_click: bool,
    /// #183: the live MCP inbox (`--mcp-port`), drained with `pending`.
    pub mcp: Option<camcraft_app::mcp::Inbox>,
    /// #3751: the UI link's inbox (`camcraft-cli --ui`; `CAMCRAFT_UI_LINK=off` closes it).
    pub ui_link: Option<camcraft_app::mcp::Inbox>,
    /// #7033: the gated call of the CLI or an MCP client that waits for the operator.
    pub live_approval: camcraft_app::mcp::LiveApproval,
    /// #1946: in-app AI chat panel state (conversations, worker handle, toggles).
    pub ai_chat: crate::egui_app::ai_chat::AiChatState,
    /// Sender used by the AI chat worker to dispatch MCP requests in-process.
    pub ai_mcp_tx: mpsc::Sender<camcraft_app::mcp::Request>,
    /// In-process AI chat MCP inbox drained alongside `mcp` inside `mcp_host::pump`.
    pub ai_mcp_inbox: Option<camcraft_app::mcp::Inbox>,
    pub request_quit: bool,
    /// #107: a Close / Quit held back because the document has
    /// unsaved changes; while Some, the shell shows the Save / Don't Save
    /// / Cancel prompt. Ephemeral UI state - never on the history.
    pub unsaved_prompt: Option<CommandKind>,
    /// #5489: a machine-mode switch held for the Switch / Cancel prompt
    /// because the document has operations. Never on the history.
    pub mode_prompt: Option<crate::machine_modes::ModeSwitch>,
    /// Set only while a held action runs after the user chose to discard
    /// (or saved first), so the guard lets it through once.
    pub(crate) discard_confirmed: bool,
    /// #3608: the disk stamp of the project file, and a Save held because
    /// that file on disk changed after the open or the last save (the
    /// Overwrite prompt).
    pub save_guard: crate::save_guard::SaveGuard,
    /// #6166: the import worker, queue and status state (see [`ImportState`]).
    import: ImportState,
    /// #2463: the check of the linked models' files (view state).
    pub(crate) link_watch: crate::model_link_watch::LinkWatch,
    /// #2257: toolpath generation on a worker, for the viewport's
    /// progress overlay (`crate::gen_worker`).
    pub gen_jobs: crate::gen_worker::GenJobs,
    /// #7054: the post that is checked on a worker (`crate::post_job`).
    pub post_jobs: crate::post_job::PostJobs,
    /// #5504: the Issues card's Checks rows, keyed by their inputs.
    pub(crate) checks_cache: crate::egui_app::issues_card::checks_cache::ChecksCache,
    /// Setup pane drafts (ephemeral; see [`StockUi`]).
    pub stock_ui: StockUi,
    pub wcs_ui: WcsUi,
    /// Setups page draft (ephemeral; see [`SetupsUi`]).
    pub setups_ui: SetupsUi,
    /// Fixtures section placement draft (ephemeral; see [`FixtureUi`]).
    pub fixture_ui: FixtureUi,
    /// Model page placement draft (ephemeral; see [`ModelUi`]).
    pub model_ui: ModelUi,
    /// The Model page's repair draft (M13.11).
    pub repair_ui: RepairUi,
    /// The Model page's last Detect pockets / slots pass (#511).
    pub pocket_scan: PocketScan,
    /// The Model page's last grouped Detect holes pass (#6131).
    pub hole_scan: HoleScan,
    /// The setups-page context (setup binding) the next finished import
    /// gets tagged with - `Some` only between ImportFixtureDialog and the
    /// import's finish; discarded with the import itself.
    /// Set by the import-fixture dialog, consumed by `finish_import`: the
    /// binding the landed model is tagged with. `Some(None)` is the
    /// implicit first setup. Public so tests run the dialog hand-off
    /// without a modal file picker.
    pub import_as_fixture: Option<Option<String>>,
    /// #1874: a STEP import that waits for its length unit (the prompt
    /// shows while it is set). View state, never on the history.
    pub step_units_ask: Option<StepUnitsAsk>,
    /// Later files that wait for their unit question, in the order they were
    /// opened (#3659); each is asked after the answer to the one before.
    pub step_units_waiting: std::collections::VecDeque<StepUnitsAsk>,
    /// #1874: the unit chosen for the next import of that file.
    pub(crate) step_units_next: Option<(PathBuf, camcraft_app::units::Unit)>,
    /// #1054: the STEP facet budget the next import runs under (an import
    /// setting, not on the history; the import that uses it is).
    pub step_budget: StepBudgetUi,
    /// #1339: the name typed on the model page's vouch row (a draft; the
    /// vouch itself is `CommandKind::VouchModelFidelity`).
    pub vouch_by: String,
    /// #789: each built-in accessory row's size draft, by name - view
    /// state; Apply lands it through `SetAccessory`.
    pub accessory_sizes: HashMap<String, AccessorySizeDraft>,
    /// #744: per-fixture profile edit / STEP derive draft, by name.
    pub profile_edits: HashMap<String, ProfileEditDraft>,
    /// #339 slice 4: each fixture's mesh state, per document version
    /// (view cache - never truth, never saved).
    pub fixture_mesh_cache: camcraft_app::fixture_view::MeshStateCache,
    /// #339 slice 6: the open fixture library dialog (view state).
    pub fixture_lib: Option<FixtureLibDialog>,
    /// The fixture library folder override (tests; `None` = the user
    /// folder, `CAMCRAFT_FIXTURES` first).
    pub fixture_lib_dir: Option<PathBuf>,
    /// #788: each built-in vise row's jaw-opening draft, by vise name -
    /// view state; Set lands it through `SetVise`. See
    /// [`State::vise_opening_draft`].
    pub vise_opening: HashMap<String, ViseOpeningDraft>,
    /// #819: each fixture row's "Place on plate" draft, by fixture name.
    pub plate_place: HashMap<String, PlatePlaceDraft>,
    /// #820: each plate row's "Add mod vise pair" draft, by plate name.
    pub mod_vise: HashMap<String, ModViseDraft>,
    /// #832: each jaw block row's figure-edit draft, by block name.
    pub mod_jaw_edit: HashMap<String, camcraft_app::modvise::JawParams>,
    /// The selected op's struck fixtures, per (version, op, path sig).
    pub struck_cache: camcraft_app::fixture_view::StruckCache,
    /// Properties / Tool Library pane drafts (ephemeral; see [`OpUi`]).
    pub op_ui: OpUi,
    /// Viewport click routing: whole models vs feature faces vs edge
    /// chains. Ephemeral view state like the drafts above - the mode is
    /// set from the Operations page radio row, never saved or undone.
    pub geo_pick: GeoPick,
    /// The Boundary group's pick target (M11.5); `None` routes picks to
    /// the selection as always.
    pub boundary_pick: Option<BoundaryPick>,
    /// The Setups page's lay-on-a-plane draft (#330); `Some` routes
    /// Face picks into it ahead of the boundary and the selection.
    pub plane_pick: Option<crate::plane_pick::PlanePick>,
    /// The Model page's align-to-Z-plane draft (#4565): the picked face,
    /// its options and the previewed pose. View state, never saved.
    pub model_align: Option<crate::model_align_pick::ModelAlignDraft>,
    /// The Tilted plane group's face pick (#6918): the face taken for the
    /// open operation and its preview. View state, never saved.
    pub tilt_face: Option<crate::tilt_face_pick::TiltFaceDraft>,
    /// The locate-in-fixture mate draft (#561); `Some` routes Face and
    /// Vertex picks into it ahead of everything else.
    pub locate_pick: Option<crate::locate_pick::LocateDraft>,
    /// Was the locate form drawn this frame? Reset before the dock, set
    /// by the form; a draft whose form is off screen is dropped after
    /// the dock (`locate_pick::sweep`) - a kept draft must never capture
    /// picks with no form to show them (review of #566).
    pub locate_form_drawn: bool,
    /// The Setups page's axes-in-the-plane draft (#557); while it is
    /// collecting, Edge/Vertex picks land in it ahead of everything else.
    pub axis_pick: Option<crate::axis_pick::AxisDraft>,
    /// The Setups page's three-points draft (#555); `Some` routes Vertex
    /// picks into it (and refuses faces and edges by name).
    pub points_pick: Option<crate::points_pick::PointsPick>,
    /// The Wire Contour page's sync-point pick (#1171); armed, Vertex
    /// picks state the draft's sync pairs.
    pub wire_sync: crate::wire_sync_pick::WireSync,
    /// The Setups page's cylinder-angle draft (#771); while it is
    /// collecting, Face picks land in it ahead of everything else.
    pub cylinder_pick: Option<crate::cylinder_pick::CylinderPick>,
    /// The Setups page's orientation-point draft (#771); while it is
    /// collecting, Vertex picks land in it ahead of everything else.
    pub origin_pick: Option<crate::origin_pick::OriginPick>,
    /// The axes-in-the-plane rows were drawn this frame (#557): a
    /// feature click with no axis armed says what to do, never falls
    /// through to the operation pick.
    pub axis_rows_shown: bool,
    /// The setups whose pick rows (plane, axes) were drawn this frame
    /// (#664): any other setup's armed pick is disarmed at frame end.
    pub setup_pick_rows: Vec<String>,
    /// The Setups page's WCS-from-features role draft (#701); while it
    /// is collecting, feature picks land in it ahead of everything else.
    pub wcs_pick: Option<crate::wcs_pick::WcsPick>,
    /// The Boundary group's view state and caches (M11.5 UX): open this
    /// frame, the draft's machined-area preview, the entries' shapes.
    pub boundary_view: crate::boundary_draft::BoundaryView,
    /// Incoming stock sheet (#406) and the stock-corner read (#8438).
    pub incoming_view: crate::incoming_view::IncomingView,
    pub stock_corners: crate::stock_corner_cache::CornerCache,
    /// The Geometry list row under the pointer this frame, if any: the
    /// pane answers "which one is that?" by lighting the feature in the
    /// viewport, like pointer hover does. Ephemeral view state (the
    /// hover itself is the precedent) - refreshed every frame, never a
    /// command, never an overlay rebuild.
    pub geo_hover: Option<GeoSel>,
    /// `geo_hover` as the previous frame left it: the viewport pane draws
    /// before the properties pane sets the row hover, so the strong row
    /// highlight (#1507) reads last frame's answer - a one-frame lag, with a
    /// repaint requested whenever the two differ. Ephemeral, never a command.
    pub geo_hover_drawn: Option<GeoSel>,
    /// The Geometry-tab rows marked this frame because the viewport pointer
    /// is over their picked face, chain or vertex (#1519, the reverse of
    /// `geo_hover`). Cleared at the frame edge, set by the page as it draws
    /// each row. Ephemeral view state, never a command.
    pub geo_row_marked: Vec<GeoSel>,
    /// Which named section of the operation page is open (the M1.4 tab
    /// bar, restored after M9.1 B's stack on user feedback). An index into
    /// `egui_app::op_tabs::SECTIONS`. Ephemeral pane state like the drafts
    /// it reveals - never a command, never saved; a kind without the
    /// section falls back to the first tab. Deliberately NOT inside
    /// [`OpUi`]: the drafts rebuild on every sync, and a tab reset on
    /// Apply or on reselecting the same op would read as a bug.
    pub op_tab: usize,
    /// The open fold groups of a plan-B operation page (#5502); view state.
    pub op_groups: crate::op_groups::OpGroups,
    /// Whether Properties is the visible dock tab this frame.
    pub properties_shown: bool,
    pub tool_ui: ToolUi,
    /// #2397: the tool shape editor window - `None` closed, `Some(name)`
    /// editing that tool's body, profile and holder. The settings stay in
    /// Properties; this window is the shape surface alone. Ephemeral
    /// window state - never a command, never saved, never undoable; the
    /// edits it drives are. `State::drain_actions` closes it when the named
    /// tool vanishes (the ghost law, mirrored from
    /// [`State::pane_target`]).
    pub tool_shape_editor: Option<String>,
    /// #3892: the tool library window - `None` closed (view state).
    pub tool_library: Option<ToolLibraryView>,
    pub(crate) guided_tool: Option<guided_tool::GuidedTool>,
    /// #3898: the component library the tool library window reads (a
    /// cached read of the built-ins and the user's file).
    pub component_lib: ComponentLib,
    /// #3898: the component pages' derived sets, keyed on their inputs.
    pub component_views: ComponentViews,  pub(crate) stock_dims: crate::egui_app::browser_stock_dims::StockDims, // #7018 Browser Stock row text
    /// #4335: the tool list's rows and the search's hits.
    pub tool_list: ToolListCache,
    /// #2397: Properties is showing the blank new-tool form. The Tool
    /// target with the empty name is the destination; this says which of
    /// its two faces shows - the pointer to the library, or the draft.
    /// Ephemeral like [`State::tool_ui`]; a retarget drops it.
    pub new_tool_form: bool,
    /// #371: the tool editor's body draft (imported mesh, placement,
    /// pick mode). Ephemeral like `tool_ui`; Apply body is the command.
    pub tool_body_ui: ToolBodyUi,
    /// #93: the tool editor's spun-profile draft (Parametric/Custom, the points); Apply profile is the command.
    pub tool_profile_ui: ToolProfileUi,
    /// #93 slice 2: the tool editor's drawn-cutter draft; Apply cutter is the command.
    pub tool_cutter_ui: ToolCutterUi,
    /// The machine editor window (M3.3 stage C): `None` closed. An
    /// ephemeral draft like [`State::tool_shape_editor`] - the numbers under
    /// edit are a copy of the machine until Apply pushes `LoadMachine`,
    /// which is the command, which is the undo.
    pub machine_editor: Option<crate::egui_app::machine_editor::MachineEditor>,
    /// Floating desktop Post dialog draft state (#258): `None` when closed.
    pub post_dialog: Option<crate::egui_app::post_dialog::PostDialogState>,
    /// #6571: the Post process window - `None` closed, `Some(setup)` open (view state, never saved).
    pub post_window: Option<String>,
    /// #6571: the Post process window's Library page (view state).
    pub post_pane: crate::egui_app::post_process_window::pane::PostPane,
    /// Remembered desktop Post dialog output folder for this document (#258).
    pub post_last_dir: Option<PathBuf>,
    /// Remembered Post dialog output file name (#258).
    pub post_last_name: Option<String>,
    /// The Machines pane's view state (#287): the cached catalogue and the selected row.
    /// Ephemeral like the dock itself - browsing a machine is not a command; assigning one will be.
    pub machines_pane: crate::egui_app::machines_pane::MachinesPane,
    /// M6.1 C's resolution furniture (never a command, never saved): the parse cache for `File`
    /// themes, the theme files behind the switcher, and the last reference the tokens were resolved
    /// for - the guard that keeps resolve/refuse work off the per-frame path. The live table is
    /// `theme::current()`'s cell; the key only says whether that cell still matches the document.
    pub(crate) theme_cache: theme_files::Cache,
    pub(crate) theme_paths: Vec<PathBuf>,
    theme_key: ThemeRef,
    /// `doc_version` the setup drafts were last refetched at.
    ui_synced_doc: u64,
    /// (draft identity, `doc_version` it was fetched at) per pane; see
    /// [`State::sync_ops_ui`] for the rule.
    pub(crate) op_synced: (String, u64),
    tool_synced: (String, u64),
    /// Which entity the docked context panes edit right now. Ephemeral view
    /// state like the camera - not a command, not undoable (AGENTS.md); the
    /// selection its clicks mirror is the command. [`State::pane_target`]
    /// validates it against the world every frame, so a target that
    /// disappears under it (delete, undo) falls back to the selection on
    /// its own. Replaces the old per-pane show-flags and the `.opened()`
    /// dance: the panes are persistent, what changes is their subject.
    pub ui_target: UiTarget,
    /// The last command's refusal, tagged with the pane it belongs to, so
    /// the failing pane can show the reason inline. The bottom status strip
    /// alone was invisible enough that "Add does nothing" read as a dead
    /// button. Cleared by every command that runs (see [`State::run`]).
    pub feedback: Option<(ErrorScope, String)>,
    /// What an operation-scope refusal described when it fired (the op,
    /// the document version, the page draft): once any of it moves, the
    /// refusal retires - see [`crate::feedback`].
    pub feedback_ctx: Option<crate::feedback::FeedbackCtx>,
    /// #261 part 2: the world spot a refused generation named, beside
    /// [`State::feedback`]; read only through [`State::refusal_focus`],
    /// which retires it with the refusal it belongs to.
    pub feedback_at: Option<[f64; 3]>,
    /// #261 part 3: the moves a refused generation had built, beside
    /// [`State::feedback`]; read only through [`State::refusal_ghost`].
    /// Display-only and ephemeral: never cached on the operation, freed
    /// with the refusal it belongs to.
    pub feedback_ghost: Option<camcraft_app::machining2d::Ghost>,
    /// #5887: the Issues card's marked row and the ask to open it there.
    pub issues_view: crate::issues_view::IssuesView,
    /// #2201: the resolved pick outlines, keyed by their inputs (the picks,
    /// each body's features and pose), not by a document counter.
    pub(crate) pick_highlight: crate::pick_highlight::HighlightCache,
    /// #2201: each body's world-space vertices, keyed by its facet
    /// allocation and its pose.
    pub(crate) frame_cache: crate::frame_cache::FrameCache,
}

fn timed_import_status(secs: f64, verb: &str, note: &str) -> String {
    if secs >= 2.0 {
        format!("{verb}{note} in {secs:.1}s")
    } else {
        format!("{verb}{note}")
    }
}

impl State {
    /// The refusal a pane of this scope should show inline, if the last
    /// command to run was a refusal that belongs to it.
    #[must_use]
    pub fn error_for(&self, scope: ErrorScope) -> Option<&str> {
        self.feedback
            .as_ref()
            .filter(|(s, _)| *s == scope)
            .filter(|_| self.feedback_live())
            .map(|(_, msg)| msg.as_str())
    }

    /// A blank tool page with a numbered name: New starts a real draft,
    /// not an empty field the Add button would only refuse.
    #[must_use]
    pub fn new_tool_draft(&self) -> ToolUi {
        let n = self.tool_names().len() + 1;
        let starter = catalog().remove(0);
        ToolUi::from_tool(&format!("Tool{n}"), &starter.1, false)
    }

    /// Place a fitted stock (#198 shared it between the single-margin and
    /// per-side fits): the size and XY/Z placement from the fit, the
    /// stock's own rotation kept, through the undoable `SetStock`.
    /// #1538: the fit is `stock_fit`'s - the same parts-only rule and
    /// the same undoable `SetStock` the MCP `fit_stock` tool runs.
    fn apply_stock_fit(&mut self, kind: StockFitKind) {
        match camcraft_app::stock_fit::fit_command(&self.world, kind) {
            Ok((command, _)) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = String::from("stock fitted to models");
            }
            Err(err) => self.refuse(ErrorScope::Setup, err),
        }
    }

    /// Record a refusal: status strip for everyone, tagged message for the
    /// pane that caused it. An operation-scope refusal is stamped with the
    /// page it was raised on, so it retires with that state.
    /// A refused file drop (#1450): said on the status line, the document untouched.
    pub(crate) fn refuse_drop(&mut self, msg: String) {
        diag_warn!("{msg}");
        *self.status = msg;
    }

    pub(crate) fn refuse(&mut self, scope: ErrorScope, msg: String) {
        self.status.clone_from(&msg);
        // The page's draft as the next frame will show it: a document
        // bump earlier in this drain re-mirrors now, not after the
        // snapshot (else the re-mirror would read as a user edit).
        if scope == ErrorScope::Operation {
            self.sync_ops_ui();
        }
        self.feedback_ctx = self.feedback_ctx_for(scope);
        self.feedback = Some((scope, msg));
        // A new refusal names no spot until its caller says so (#261).
        self.feedback_at = None;
        self.feedback_ghost = None;
    }

    /// The document's display unit - a read of the flecs singleton, so it
    /// is always current whatever ran (Apply, Undo, Open): there is no
    /// mirror to go stale. Millimeters until `SetUnits` or a v8 file says
    /// otherwise (M1.1).
    #[must_use]
    pub fn units(&self) -> Unit {
        units::of(&self.world)
    }

    /// Refetch the Tool Library pane's draft after document changes. The
    /// name decides the mode: it resolves to a tool entity (mirror it,
    /// `exists = true` - even after an undo brought it back), to nothing
    /// (keep the typed numbers with `exists = false`, so a deleted tool's
    /// page doubles as re-add), or is empty (the untouched New page).
    pub fn sync_tool_ui(&mut self) {
        if self.tool_synced == (self.tool_ui.name.clone(), self.doc_version) {
            return;
        }
        let ident = self.tool_ui.name.clone();
        self.tool_synced = (ident.clone(), self.doc_version);
        if ident.is_empty() {
            return;
        }
        match model::find_by_name(&self.world, &ident).and_then(|e| model::tool_of(&self.world, &e))
        {
            Some(tool) => {
                self.tool_ui = ToolUi::from_tool(&ident, &tool, true);
                // #221: the number lives beside the geometry, on ToolDef.
                self.tool_ui.number = model::find_by_name(&self.world, &ident)
                    .and_then(|e| model::tool_number_of(&self.world, &e))
                    .unwrap_or(0);
            }
            None => self.tool_ui.exists = false,
        }
    }

    pub(crate) fn close_operation_editor(&mut self, name: &str) {
        self.close_property_editor();
        *self.status = format!("closed operation {name}");
    }

    /// Close the tool shape editor window and drop its shape drafts
    /// (#2397). The settings draft in Properties is not touched: it
    /// belongs to that page, not to this window.
    pub(crate) fn close_tool_shape_editor(&mut self) {
        self.tool_shape_editor = None;
        self.tool_body_ui = ToolBodyUi::default();
        self.tool_profile_ui = ToolProfileUi::default();
        self.tool_cutter_ui = ToolCutterUi::default();
    }

    pub(crate) fn copy_operation(&mut self, name: &str) {
        let Some(entity) = model::find_by_name(&self.world, name) else {
            *self.status = format!("copy failed: operation '{name}' was not found");
            return;
        };
        let Some(operation) = model::operation_of(&self.world, &entity) else {
            *self.status = format!("copy failed: '{name}' is not an operation");
            return;
        };
        let meta = model::operation_meta_of(&self.world, &entity);
        if meta.setup_work_offset_probe {
            *self.status = format!("copy refused: '{name}' is managed by Setup 'Probe work offset'");
            return;
        }
        let label = model::operation_label(&self.world, name, &entity);
        self.operation_clipboard = Some(OperationClipboard {
            places: camcraft_app::commands::turn_places::Places::copy(&self.world, &operation), label: label.clone(), operation,
            needs_review: meta.needs_review,
        });
        *self.status = format!("copied operation {label}");
    }

    /// Names of the tool entities, in document order.
    #[must_use]
    pub fn tool_names(&self) -> Vec<String> {
        model::named_entities(&self.world)
            .into_iter()
            .filter(|(_, e)| model::is_tool(&self.world, e))
            .map(|(name, _)| name)
            .collect()
    }

    /// Run every queued action, then poll the import worker once. Safe to
    /// call every frame; never blocks.
    pub(crate) fn drain_frame_actions(&mut self) {
        use crate::frame_cost::span;
        // #4370: the views follow a tool that a command renames.
        let views = self.tool_views();
        self.drain_window_commands();
        let s = span("commands/mcp+chat");
        self.ai_chat.poll(&mut self.history);
        // #183: an agent's live calls, after the user's own clicks.
        crate::mcp_host::pump(self);
        self.ai_chat.poll(&mut self.history);
        drop(s);
        let s = span("commands/import+files");
        self.poll_import();
        // #2463: a linked model whose file changed is imported again.
        crate::model_link_watch::check(self, Instant::now());
        // #2257: a background generation that finished since the last frame.
        self.poll_generation();
        // #31: a file the browser's picker has read since the last frame.
        self.take_picked_files();
        // #2428: non-blocking check for the one-shot startup update result.
        self.poll_update_check(); self.sync_model_group_view();
        drop(s);
        // A refusal that no longer describes the page retires, with its
        // status-strip mirror (crate::feedback).
        crate::frame_cost::time("commands/retire_feedback", || self.retire_stale_feedback());
        // #406: the incoming stock's sheet follows the open setup page.
        crate::frame_cost::time("commands/incoming_view", || crate::incoming_view::refresh(self));
        self.follow_renamed_tools(views);
        let _s = span("commands/tool_shape_editor");
        // The editor window's ghost law, mirroring `pane_target`: an open
        // editor never keeps pointing at a name the document lost under it
        // - deleted, undone, or swapped by New/Open all land here.
        if let Some(name) = &self.tool_shape_editor
            && !name.is_empty()
            && !model::find_by_name(&self.world, name)
                .is_some_and(|e| model::is_tool(&self.world, &e))
        {
            self.tool_shape_editor = None;
        }
    }

    /// Drive the queue and the import worker to completion, blocking. For
    /// tests and headless runs only - the interactive loop never calls this.
    pub fn settle(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            self.drain_actions();
            if self.pending.is_empty() && self.import.rx.is_none() && self.import.queue.is_empty() && !self.gen_jobs.busy() && !self.post_jobs.busy() {
                return;
            }
            if Instant::now() >= deadline {
                self.abandon_imports();
                *self.status = String::from("import timed out");
                diag_warn!("settle: queued work did not finish before the deadline");
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub(crate) fn run(&mut self, action: CommandKind) {
        self.run_action_with_model_groups(action);
    }

    fn run_action(&mut self, action: CommandKind) {
        // Whatever ran, the banner shows only the newest outcome.
        self.feedback = None;
        self.feedback_ctx = None;
        self.feedback_at = None;
        self.feedback_ghost = None;
        match &action {
            CommandKind::ActivateDocument(id) => {
                self.activate_document(*id);
                return;
            }
            CommandKind::CloseDocument(id) => {
                self.request_close_document(*id);
                return;
            }
            CommandKind::Quit => {
                self.request_quit_documents();
                return;
            }
            _ => {}
        }
        // #107: New, Open and Quit over unsaved changes wait for the
        // prompt's answer instead of discarding the document.
        // #1431: a file command the browser cannot run says why instead
        // of doing nothing - before the unsaved prompt, which it never needs.
        if self.refused_in_browser(&action) {
            return;
        }
        let Some(action) = self.hold_if_unsaved(action) else {
            return;
        };
        match action {
            CommandKind::OpenModelDialog => self.open_model_dialog(),
            CommandKind::ImportFile(path) => self.import_path(path),
            CommandKind::NewDocument => self.new_document(),
            CommandKind::OpenProjectDialog => self.open_project_dialog(),
            CommandKind::OpenProjectFile(path) => { self.open_project_path(path); }
            CommandKind::OpenProjectReadOnly(path) => self.open_project_read_only(path),
            CommandKind::OpenPicked(file) => self.open_picked(file),
            CommandKind::SaveProjectDialog if self.browser_build => {
                self.download_project(false);
            }
            CommandKind::SaveProjectAsDialog if self.browser_build => {
                self.download_project(true);
            }
            CommandKind::SaveProjectDialog => {
                if let Some(path) = self.save_target() {
                    self.save_project_path(path);
                }
            }
            CommandKind::SaveProjectAsDialog => {
                if let Some(path) = save_project_dialog(self.project_path.as_deref()) {
                    self.save_project_path(path);
                }
            }
            CommandKind::SaveProjectFile(path) => self.save_project_path(path),
            CommandKind::OpenRecent(kind, path) => self.open_recent(kind, path),
            CommandKind::ClearRecent(kind) => self.clear_recent(kind),
            CommandKind::ImportInspectionDrawing => self.import_inspection_drawing(),
            CommandKind::CreateAgieInspection { name, tool, drawing, chain, start, setup } => {
                self.create_agie_inspection(name, tool, drawing, chain, start, setup);
            }
            CommandKind::ExportAgieInspection(name) => self.export_agie_inspection(&name),
            CommandKind::PostProgramDialog => self.post_program_dialog(),
            CommandKind::PostProgramFile(path) => self.post(PostRequest::Program(path)),
            CommandKind::PostProgramFolder(dir) => self.post(PostRequest::PerOp { dir, program: self.program_name() }),
            CommandKind::Undo => self.apply_undo(),
            CommandKind::Redo => self.apply_redo(),
            CommandKind::DeleteSelected => self.delete_selected_entities(),
            CommandKind::Select(name) => self.select(name.as_deref()),
            CommandKind::ModelGroup(action) => self.run_model_group_action(action),
            CommandKind::FrameAll => self.frame_all(),
            CommandKind::ActivateDocument(_)
            | CommandKind::CloseDocument(_)
            | CommandKind::Quit => {}
            CommandKind::ResolveUnsaved(choice) => self.resolve_unsaved(choice),
            CommandKind::ResolveMachineMode(switch) => crate::machine_modes::resolve_machine_mode(self, switch),
            CommandKind::ResolveStepUnits(unit) => self.resolve_step_units(unit),
            CommandKind::DeleteByName(name) => self.delete_by_name(&name),
            CommandKind::DuplicateModel(name) => self.run_duplicate_model(&name),
            CommandKind::SetStock { shape, pos, yaw_deg } => self.dispatch_set_stock_yaw(shape, pos, yaw_deg),
            CommandKind::SetStockPose { shape, pos, rot } => self.dispatch_set_stock(shape, pos, rot),
            CommandKind::SetStockMaterial(m) => {
                match camcraft_app::commands::SetStockMaterial::new(&self.world, m) {
                    Ok(command) => {
                        let ops = command.seeded();
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        let mut status = format!("stock material: {}", m.map_or("as the document", |m| m.label()));
                        if ops > 0 {
                            status.push_str(&format!(" - cutting data seeded on {ops} operation(s)"));
                        }
                        *self.status = status;
                    }
                    Err(err) => self.refuse(ErrorScope::Setup, format!("stock material not set: {err}")),
                }
            }
            CommandKind::SetRawStockOnly(on) => {
                match camcraft_app::commands::SetStockSourceOnly::new(&self.world, on) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = String::from(if on {
                            "the stock's source model is raw stock only"
                        } else {
                            "the stock's source model is judged as the part"
                        });
                    }
                    Err(err) => self.refuse(ErrorScope::Setup, format!("not changed: {err}")),
                }
            }
            CommandKind::SetUnits(next) => match SetUnits::new(&self.world, next) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("units: {}", next.label());
                }
                Err(err) => self.refuse(ErrorScope::Setup, format!("units not set: {err}")),
            },
            CommandKind::LoadMachineDialog => self.load_machine_dialog(),
            CommandKind::LoadMachineFile(path) => self.load_machine_path(path),
            // #343: the machine verbs land on the active setup's own
            // machine when it has one (`setup_mount`).
            CommandKind::ClearMachine => self.mount_clear(),
            CommandKind::LoadBuiltinMachine(name) => self.mount_builtin(&name),
            CommandKind::SetupOwnMachine { setup, own } => self.own_machine(&setup, own),
            CommandKind::SetupOwnPost { setup, own } => self.own_post(&setup, own),
            CommandKind::SetupOwnPostOptions { setup, own } => self.own_post_options(&setup, own),
            CommandKind::SetupNoseToAxis { setup, value } => self.set_setup_nose(&setup, value),
            CommandKind::SetupTrunnion { setup, pivot, datum } => self.set_setup_trunnion(&setup, pivot, datum),
            CommandKind::SetupWcsFromPivot { setup, value } => self.set_setup_wcs_from_pivot(&setup, value),
            CommandKind::SetSetupWorkholdingRpm { setup, max_rpm } => self.set_workholding_rpm(&setup, max_rpm),
            CommandKind::SetSheetJob { setup, job } => self.set_sheet_job(&setup, job),
            CommandKind::SetPartInSpindle { setup, holding } => self.set_part_in_spindle(&setup, holding),
            CommandKind::SetTableStation { setup, tool, station } => self.set_table_station(&setup, &tool, station),
            CommandKind::FaceToSize(spec) => self.face_to_size(&spec),
            CommandKind::EditMachineDialog => {
                let (path, m) = machine::of(&self.world);
                match m {
                    Some(m) => {
                        self.machine_editor =
                            Some(crate::egui_app::machine_editor::MachineEditor {
                                path,
                                machine: m,
                            });
                    }
                    None => self.refuse(
                        ErrorScope::Setup,
                        String::from("no machine to edit - load one first"),
                    ),
                }
            }
            CommandKind::EditMachineApply { path, machine } => self.mount_edited(path, *machine),
            // #384: the Machines pane's "Use for this setup" - routed
            // like every machine verb (`setup_mount`).
            CommandKind::UseCatalogueMachine(source) => self.mount_catalogue(&source),
            CommandKind::SelectPostBuiltin => self.select_post(PostRef::Builtin),
            CommandKind::SelectPostDialog => self.select_post_dialog(),
            CommandKind::LoadSetupFolderDialog => self.load_setup_folder_dialog(),
            CommandKind::SelectPostFile(path) => {
                self.select_post(PostRef::File(path.display().to_string()));
            }
            CommandKind::SelectPostNamed(name) => self.select_post(PostRef::Named(name)),
            // #389: routed to the active setup's own options when it has them.
            CommandKind::SetPostOptions(next) => {
                self.route_post_options(next, "post options set", "post options not set", ErrorScope::Setup);
            }
            CommandKind::SetPostScriptOptions { setup, post, overrides } => {
                self.route_post_script_options(setup.as_deref(), &post, overrides);
            }
            CommandKind::ApplyPostDialog { edit, post_path, per_op_dir, program_prefix } => {
                self.apply_post_dialog(edit, post_path, per_op_dir, program_prefix);
            }
            CommandKind::SelectTheme(next) => self.select_theme(next),
            CommandKind::SelectColorVision(next) => self.select_color_vision(next),
            CommandKind::SelectLanguage(next) => self.select_language(next),
            CommandKind::SelectThemeDialog => {
                if let Some(path) = pick_theme_file() {
                    self.select_theme(ThemeRef::File(path.display().to_string()));
                }
            }
            CommandKind::StockFit {
                margin,
                shape: radio,
            } => {
                if radio == 2 {
                    // From-model stock IS its source's shape; there is
                    // nothing to wrap. Refuse visibly, never guess.
                    self.refuse(
                        ErrorScope::Setup,
                        String::from(
                            "from-model stock follows its source: choose Box or Cylinder to fit",
                        ),
                    );
                    return;
                }
                // #326/#1538: the PARTS as the active setup holds them,
                // never its fixtures - the stock is square to the setup
                // frame and wraps the part, not the vise.
                let kind = if radio == 1 { StockFitKind::Cylinder(margin) } else { StockFitKind::Box(margin) };
                self.apply_stock_fit(kind);
            }
            CommandKind::StockFitSides { sides } => {
                // #1538: the per-side fit wraps the parts too; a negative
                // or non-finite allowance is refused by name.
                self.apply_stock_fit(StockFitKind::Sides(sides));
            }
            CommandKind::SetWcs { pos, roll_deg, pitch_deg, yaw_deg } => {
                self.dispatch_set_wcs(pos, [roll_deg, pitch_deg, yaw_deg]);
            }
            CommandKind::SetWcsCircle { pick, roll_deg, pitch_deg, yaw_deg } => {
                self.dispatch_set_wcs_circle(&pick, [roll_deg, pitch_deg, yaw_deg]);
            }
            CommandKind::SetWcsFlip { flip } => self.dispatch_set_wcs_flip(flip),
            // #828: a new tool starts with the machine's default holder,
            // named in the status line (or why it was left off).
            CommandKind::AddTool { name, tool } => {
                let command = AddTool::with_holder(&self.world, &name, tool, HolderPick::MachineDefault);
                self.land_added_tool(&name, command);
            }
            CommandKind::AddCatalogTool { name, tool } => self.add_catalog_tool(&name, tool),
            CommandKind::FinishGuidedTool => self.finish_guided_tool(),
            CommandKind::SetToolNumber { name, number } => {
                match SetToolNumber::new(&self.world, &name, number) {
                    Ok(command) => {
                        let n = command.number();
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = format!("tool {name} is now T{n}");
                    }
                    Err(err) => self.refuse(ErrorScope::Tool, format!("tool number not set: {err}")),
                }
            }
            CommandKind::SetToolBody { name, body } => self.run_set_tool_body(&name, body),
            CommandKind::SetLatheToolBody { name, body } => self.run_set_lathe_tool_body(&name, body),
            CommandKind::AttachToolBodyPiece { name, path, place } => {
                self.run_attach_tool_body_piece(&name, &path, place)
            }
            CommandKind::RemoveToolBodyPiece { name, index } => {
                self.run_remove_tool_body_piece(&name, index)
            }
            CommandKind::SetToolProfile { name, points } => self.run_set_tool_profile(&name, points),
            CommandKind::SetToolCutter { name, points } => self.run_set_tool_cutter(&name, points),
            CommandKind::ReshapeTool { name, tool, points } => self.run_reshape_tool(&name, tool, points),
            CommandKind::SetToolHolder { name, entry, gauge, projection } => {
                self.run_set_tool_holder(&name, &entry, gauge, projection)
            }
            CommandKind::Component(action) => self.run_component(action),
            CommandKind::SetComponentMesh(job) => self.run_set_component_mesh(*job),
            CommandKind::ChangeTool { name, tool } => {
                match ChangeTool::new(&self.world, &name, tool) {
                    Ok(command) => {
                        let note = command.hold_note(); // #6878: the hold's line replaces the status
                        if command.unchanged() {
                            // #7569: the edit lands on the tool as it is - show
                            // the note, add no history entry, clear no redo.
                            *self.status = note.unwrap_or_else(|| format!("tool {name} already runs that speed"));
                        } else {
                            self.history.execute(&self.world, command);
                            self.doc_version += 1;
                            *self.status = note.unwrap_or_else(|| format!("tool {name} updated"));
                        }
                    }
                    Err(err) => self.refuse(ErrorScope::Tool, format!("tool not updated: {err}")),
                }
            }
            CommandKind::SetWorkMaterial(m) => match SetWorkMaterial::new(&self.world, m) {
                Ok(command) => {
                    let (tools, ops) = command.seeded();
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    let mut status = format!("workpiece material: {}", m.map_or("not stated", |m| m.label()));
                    // #890: say what the tools' material rows moved.
                    if tools + ops > 0 {
                        status.push_str(&format!(" - cutting data seeded on {tools} tool(s), {ops} operation(s)"));
                    }
                    *self.status = status;
                }
                Err(err) => self.refuse(ErrorScope::Operation, format!("material not set: {err}")),
            },
            CommandKind::ApplyCuttingData(name) => match ApplyCuttingData::new(&self.world, &name) {
                Ok(command) => {
                    let s = command.suggestion();
                    let u = self.units();
                    *self.status = format!(
                        "{name}: suggestion applied - {:.0} rpm, {} {}",
                        s.rpm,
                        units::feed(s.feed, u),
                        u.feed_suffix()
                    );
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                }
                Err(err) => self.refuse(ErrorScope::Operation, format!("suggestion not applied: {err}")),
            },
            CommandKind::DeleteTool(name) => match DeleteTool::new(&self.world, &name) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("deleted tool {name}");
                }
                Err(err) => self.refuse(ErrorScope::Tool, format!("tool not deleted: {err}")),
            },
            CommandKind::DuplicateTool(name) => self.run_duplicate_tool(&name),
            CommandKind::RenameTool { from, to } => self.run_rename_tool(&from, &to),
            CommandKind::ApplyLibraryTool { name, steps } => self.run_library_tool_apply(&name, steps),
            CommandKind::CreateOperation {
                name,
                tool,
                src,
                params,
            } => match CreateOperation::new(&self.world, &name, &tool, src, params) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("operation {name} created");
                }
                Err(err) => {
                    self.refuse(
                        ErrorScope::Operation,
                        format!("operation not created: {err}"),
                    );
                }
            },
            CommandKind::CreateHoleOperations { doc_version, plans } => {
                self.run_create_hole_operations(doc_version, plans)
            }
            CommandKind::ApplyCutRecipe { recipe, src } => self.apply_cut_recipe(&recipe, src),
            CommandKind::PasteOperation { name, operation, needs_review } => {
                match PasteOperation::new(&self.world, &name, operation, needs_review) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.select(Some(name.as_str()));
                        self.ui_target = UiTarget::Operation(name.clone());
                        self.doc_version += 1;
                        *self.status = format!("pasted operation {name}; generate its toolpath when ready");
                    }
                    Err(err) => self.refuse(ErrorScope::Operation, format!("paste failed: {err}")),
                }
            }
            CommandKind::EditOperationParams { name, params } => {
                match EditOperationParams::new(&self.world, &name, params) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = format!("parameters updated for {name}");
                    }
                    Err(err) => {
                        self.refuse(
                            ErrorScope::Operation,
                            format!("parameters not updated: {err}"),
                        );
                    }
                }
            }
            CommandKind::PickedHole(picked) => crate::hole_pick::apply(self, picked),
            CommandKind::DetectedHoles { name, params, notes } => {
                match EditOperationParams::new(&self.world, &name, params) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = if notes.is_empty() {
                            format!("parameters updated for {name}")
                        } else {
                            format!("holes detected for {name}; {}", notes.join("; "))
                        };
                    }
                    Err(err) => {
                        self.refuse(ErrorScope::Operation, format!("parameters not updated: {err}"));
                    }
                }
            }
            CommandKind::EditOperationBoundary { name, params, area } => {
                match EditOperationParams::with_area(&self.world, &name, params, area) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = format!("parameters and boundary updated for {name}");
                    }
                    Err(err) => {
                        self.refuse(ErrorScope::Operation, format!("parameters not updated: {err}"));
                    }
                }
            }
            CommandKind::EditOperationCoolant { name, coolant } => {
                match EditOperationParams::with_coolant(&self.world, &name, coolant) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = format!("coolant set to {} for {name}", coolant.label());
                    }
                    Err(err) => self.refuse(ErrorScope::Operation, format!("coolant not changed: {err}")),
                }
            }
            CommandKind::EditOperationAfter { name, after } => {
                match EditOperationParams::with_after(&self.world, &name, after) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = format!("after {name}: {}", after.label());
                    }
                    Err(err) => self.refuse(ErrorScope::Operation, format!("after-action not changed: {err}")),
                }
            }
            CommandKind::SuppressOperation { name, suppressed } => self.suppress_operation(name, suppressed),
            CommandKind::EditOperationSpindleRpm { name, spindle_rpm, note } => {
                self.edit_operation_spindle_rpm(name, spindle_rpm, note);
            }
            CommandKind::SetPerOpOutput(per_op) => self.set_per_op_output(per_op),
            CommandKind::SetProgramNumber(text) => self.set_program_number(&text),
            CommandKind::SetProgramComment(text) => self.set_program_comment(text),
            CommandKind::ProgramEntry(verb) => self.program_entry_verb(verb),
            CommandKind::SetSkipStops(skip) => {
                let next = camcraft_app::schema::PostOptions { skip_stops: skip, ..posting::post_options(&self.world) };
                let done = if skip { "post skips every pause and home" } else { "post writes the operations' pauses and homes" };
                self.route_post_options(next, done, "post options not changed", ErrorScope::Operation);
            }
            CommandKind::ChangeOperationKind { name, kind } => {
                match ChangeOperationKind::new(&self.world, &name, kind) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = format!("operation {name} retyped");
                    }
                    Err(err) => {
                        self.refuse(
                            ErrorScope::Operation,
                            format!("operation kind not changed: {err}"),
                        );
                    }
                }
            }
            CommandKind::EditOperationLinks { name, tool, src } => {
                let links = EditOperationLinks::new(&self.world, &name, tool.as_deref(), src);
                match links {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = format!("links updated for {name}");
                    }
                    Err(err) => {
                        self.refuse(ErrorScope::Operation, format!("links not updated: {err}"));
                    }
                }
            }
            CommandKind::SetOperationGeometry { name, items } => self.set_geometry(&name, items, false),
            CommandKind::ReplaceOperationGeometry { name, items } => self.set_geometry(&name, items, true),
            CommandKind::DeleteOperation(name) => match DeleteOperation::new(&self.world, &name) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("deleted operation {name}");
                }
                Err(err) => {
                    self.refuse(
                        ErrorScope::Operation,
                        format!("operation not deleted: {err}"),
                    );
                }
            },
            CommandKind::RenameOperation { name, label } => match RenameOperation::new(&self.world, &name, &label) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("operation renamed to {label}");
                }
                Err(err) => self.refuse(ErrorScope::Operation, format!("rename failed: {err}")),
            },
            CommandKind::ReorderOperation { name, target, after } => match ReorderOperation::new(&self.world, &name, &target, after) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("operation {name} moved");
                }
                Err(err) => self.refuse(ErrorScope::Operation, format!("reorder failed: {err}")),
            },
            CommandKind::MarkOperationReviewed(name) => match MarkOperationReviewed::new(&self.world, &name) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("marked {name} reviewed");
                }
                Err(err) => self.refuse(ErrorScope::Operation, format!("mark reviewed failed: {err}")),
            },
            CommandKind::GenerateOperationDraft(name) => self.generate_operation(&name),
            CommandKind::GenerateOperation(name) => {
                // Generation happens in the constructor (a refusal writes
                // nothing); the status line reports what was produced.
                // #2257: in the interactive app it runs on a worker and
                // lands in `poll_generation` (`crate::gen_worker`).
                self.generate_now_or_queue(name);
            }
            CommandKind::ClearToolpath(name) => match ClearToolpath::new(&self.world, &name) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("cleared the toolpath of {name} - {} restores it", chord("Z"));
                }
                Err(err) => {
                    self.refuse(ErrorScope::Operation, format!("toolpath not cleared: {err}"))
                }
            },
            CommandKind::RegenerateAll => {
                // Construction decides everything, so an empty batch touches
                // no history; the rounds run on a worker (`crate::gen_batch`).
                self.regenerate_all();
            }
            CommandKind::RegenerateProgram => self.regenerate_program(),
            CommandKind::CreateSetup { name, datum_from } => {
                self.create_setup(name.as_deref(), datum_from.as_deref());
            }
            CommandKind::FinishGuidedSetup => self.finish_guided_setup(),
            CommandKind::DeleteSetup(name) => match DeleteSetup::new(&self.world, &name) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("deleted setup {name}");
                }
                Err(err) => {
                    self.refuse(ErrorScope::Setup, format!("setup not deleted: {err}"));
                }
            },
            CommandKind::ActivateSetup(name) => {
                match ActivateSetup::new(&self.world, name.as_deref()) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = match &name {
                            Some(n) => format!("setup {n} active"),
                            None => "active-setup cursor cleared".to_owned(),
                        };
                    }
                    Err(err) => {
                        self.refuse(ErrorScope::Setup, format!("setup not activated: {err}"));
                    }
                }
            }
            CommandKind::SetSetupWorkOffset { setup, slot } => self.set_setup_work_offset(&setup, slot),
            CommandKind::SetDocumentWorkOffset { slot } => self.set_document_work_offset(slot),
            CommandKind::SetSetupProbeWorkOffset { setup, enabled } => {
                match camcraft_app::commands::SetSetupProbeWorkOffset::run(
                    &self.world,
                    &mut self.history,
                    setup.as_deref(),
                    enabled,
                ) {
                    Ok(setup_name) => {
                        self.doc_version += 1;
                        *self.status = if enabled {
                            format!("{setup_name} probe work offset enabled")
                        } else {
                            format!("{setup_name} probe work offset disabled")
                        };
                    }
                    Err(err) => self.refuse(ErrorScope::Setup, format!("probe work offset not changed: {err}")),
                }
            }
            k @ (CommandKind::AlignPart { .. }
            | CommandKind::TurnPart { .. }
            | CommandKind::LayPartOnPlane { .. }
            | CommandKind::LayPartOnPoints { .. }
            | CommandKind::AlignPartFromAxes { .. }
            | CommandKind::AlignPartCylinder { .. }) => self.dispatch_align(k), // #738: state_align.rs
            CommandKind::SetSetupRelative { setup, to, angles } => {
                let built = match &to {
                    Some(parent) => SetSetupRelative::link(&self.world, &setup, parent, angles),
                    None => SetSetupRelative::unlink(&self.world, &setup),
                };
                match built {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = match camcraft_app::setup_relative::describe(&self.world, &setup) {
                            Some(words) => format!("{setup}: {words}"),
                            None => format!("{setup} is no longer placed relative to another setup"),
                        };
                    }
                    Err(err) => {
                        self.refuse(ErrorScope::Setup, format!("setup not re-placed: {err}"));
                    }
                }
            }
            CommandKind::SetSetupStockSource { setup, source } => {
                match SetSetupStockSource::new(&self.world, &setup, source) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        let words = camcraft_app::setup_stock::describe(&self.world, &setup).unwrap_or_default();
                        *self.status = format!("{setup} stock: {words}");
                    }
                    Err(err) => {
                        self.refuse(ErrorScope::Setup, format!("stock source not changed: {err}"));
                    }
                }
            }
            CommandKind::PlaceSetupOrigin { setup, at } => {
                match camcraft_app::commands::place_setup_origin(&self.world, &setup, &at) {
                    Ok(location) => match SetWcsOrigin::moved_for_setup(&self.world, &setup, location) {
                        Ok(command) => {
                            let label = camcraft_app::setup::wcs_label(&self.world, Some(&setup));
                            self.history.execute(&self.world, command);
                            self.doc_version += 1;
                            *self.status = format!(
                                "{setup} {label} origin placed: {:.3} {:.3} {:.3} (rotation kept)",
                                location.pos.x,
                                location.pos.y,
                                location.pos.z
                            );
                        }
                        Err(err) => {
                            self.refuse(ErrorScope::Setup, format!("origin not placed: {err}"));
                        }
                    },
                    Err(err) => {
                        self.refuse(ErrorScope::Setup, format!("origin not placed: {err}"));
                    }
                }
            }
            CommandKind::SetOperationSetup { name, setup } => {
                match SetOperationSetup::new(&self.world, &name, setup.as_deref()) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = format!(
                            "moved {name} to {}",
                            setup.as_deref().map_or_else(
                                || "the first setup".to_owned(),
                                |s| format!("'{s}'"),
                            )
                        );
                    }
                    Err(err) => {
                        self.refuse(ErrorScope::Operation, format!("setup not moved: {err}"));
                    }
                }
            }
            CommandKind::TagFixture { name, setup } => {
                if self.refuse_grouped_fixture(&name) { return; }
                match TagFixture::new(&self.world, &name, setup.as_deref()) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = match &setup {
                            Some(s) => format!("marked {name} as {s}'s fixture"),
                            None => format!("marked {name} as a fixture"),
                        };
                    }
                    Err(err) => {
                        self.refuse(ErrorScope::Setup, format!("fixture not marked: {err}"));
                    }
                }
            }
            CommandKind::UntagFixture(name) => match UntagFixture::new(&self.world, &name) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("unmarked {name} - the solid is a plain model again");
                }
                Err(err) => {
                    self.refuse(ErrorScope::Setup, format!("fixture not unmarked: {err}"));
                }
            },
            CommandKind::UnlinkModel(name) => match camcraft_app::commands::SetModelSource::unlink(&self.world, &name) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("unlinked {name} - its file is no longer checked");
                }
                Err(err) => self.refuse_drop(format!("not unlinked: {err}")),
            },
            CommandKind::SetFixtureFixed { name, fixed } => {
                match SetFixtureFixed::new(&self.world, &name, fixed) {
                    Ok(command) => {
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = if fixed {
                            format!("{name} is fixed - it does not turn with the part")
                        } else {
                            format!("{name} turns with the part")
                        };
                    }
                    Err(err) => {
                        self.refuse(ErrorScope::Setup, format!("fixture not changed: {err}"));
                    }
                }
            }
            CommandKind::MoveFixture { name, pos, roll_deg, pitch_deg, yaw_deg } => {
                self.dispatch_move_fixture(&name, pos, [roll_deg, pitch_deg, yaw_deg]);
            }
            CommandKind::TurnFixture { name, axis, degrees } => self.dispatch_turn_fixture(&name, axis, degrees),
            CommandKind::Locate { spec, mover } => self.dispatch_locate(&spec, mover),
            CommandKind::DeleteFixture(name) => match DeleteFixture::new(&self.world, &name) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("deleted fixture {name}");
                }
                Err(err) => {
                    self.refuse(ErrorScope::Setup, format!("fixture not deleted: {err}"));
                }
            },
            CommandKind::MoveModel {
                name,
                pos,
                roll_deg,
                pitch_deg,
                yaw_deg,
            } => {
                // #6884: the finite-angle law is the app's. The axis-angle
                // builders quietly substitute identity for a non-finite
                // angle, so `from_euler_degrees` refuses it by name first.
                let rot = match from_euler_degrees([roll_deg, pitch_deg, yaw_deg]) {
                    Ok(rot) => rot,
                    Err(err) => {
                        self.refuse(ErrorScope::Setup, format!("part not moved: {err}"));
                        return;
                    }
                };
                let location = Location {
                    pos: Point3::new(pos[0], pos[1], pos[2]),
                    rot,
                };
                match MoveModel::new(&self.world, &name, location) {
                    Ok(command) => {
                        let warning = command.warning().map(str::to_owned);
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        self.model_ui = ModelUi {
                            name: name.clone(),
                            x: pos[0],
                            y: pos[1],
                            z: pos[2],
                            roll_deg,
                            pitch_deg,
                            yaw_deg,
                        };
                        *self.status = with_warning(format!("moved {name}"), warning);
                    }
                    Err(err) => self.refuse(ErrorScope::Setup, format!("part not moved: {err}")),
                }
            }
            CommandKind::MoveModelBy { name, delta } => self.move_model_by(&name, delta),
            CommandKind::AlignModelToZ { model, picks, lay } => self.align_model_to_z(&model, &picks, lay),
            CommandKind::TurnModelBy { name, axis, angle_rad } => self.turn_model_by(&name, axis, angle_rad),
            CommandKind::RepairModel { name, weld_tol, max_hole_edges } => {
                match RepairModel::new(&self.world, &name, weld_tol, max_hole_edges) {
                    Ok(command) => {
                        let summary = command.summary();
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        self.repair_ui.last = Some((name.clone(), summary.clone()));
                        *self.status = format!("repaired {name}: {summary}");
                    }
                    Err(err) => self.refuse(ErrorScope::Setup, format!("{name} not repaired: {err}")),
                }
            }
            CommandKind::VouchModelFidelity { name, by } => self.vouch_model(&name, &by),
            CommandKind::ImportFixtureDialog => {
                if let Some(path) = pick_mesh_file() {
                    // Bind to the context the page shows: the active
                    // setup, or the implicit-first `None` of a document
                    // with no setups at all.
                    self.import_as_fixture = Some(camcraft_app::setup::active(&self.world));
                    self.import_path(path);
                }
            }
            CommandKind::FixtureLibrarySaveDialog(setup) => self.open_fixture_library_save(setup),
            CommandKind::FixtureLibraryInsertDialog(setup) => self.open_fixture_library_insert(setup),
            CommandKind::InsertFixtureFromLibrary { entry, setup, pos, rpy_deg } => {
                self.insert_fixture_from_library(&entry, setup, pos, rpy_deg);
            }
            CommandKind::BuiltinViseDialog(setup) => self.open_vise_dialog(setup),
            CommandKind::AccessoryDialog(setup) => self.open_accessory_dialog(setup),
            CommandKind::InsertAccessory { setup, params, placement } => {
                self.insert_accessory(setup, &params, placement);
            }
            CommandKind::SetAccessory { name, params } => self.set_accessory(&name, params),
            CommandKind::ProfileFixtureDialog(setup) => self.open_profile_fixture_dialog(setup),
            CommandKind::InsertProfileFixture { setup, name, profile, pos, yaw_deg } => {
                self.insert_profile_fixture(setup, name, profile, pos, yaw_deg);
            }
            CommandKind::SetFixtureProfile { name, profile } => self.set_fixture_profile(&name, profile),
            CommandKind::DeriveFixtureProfile { name, axis } => self.derive_fixture_profile(&name, axis),
            CommandKind::ExportFixtureDxf { name, path } => self.export_fixture_dxf_path(&name, path),
            CommandKind::AddDxfProfileDialog => self.add_dxf_profile_dialog(),
            CommandKind::ImportDxf { source, units } => self.import_dxf(source, units),
            CommandKind::ResolveDxfUnits(units) => self.resolve_dxf_units(units),
            CommandKind::InsertTextProfile { setup, options } => self.insert_text_profile(setup.as_deref(), &options),
            CommandKind::EngraveText { op, setup, options } => self.engrave_text(&op, setup.as_deref(), &options),
            CommandKind::UpdateEngraveText { name, options } => self.update_engrave_text(&name, &options),
            CommandKind::MoveSketch { name, x, y, angle_deg } => self.move_sketch(&name, x, y, angle_deg),
            CommandKind::MoveChainsToLayer { name, chains, layer } => self.move_chains_to_layer(&name, &chains, &layer),
            CommandKind::SplitSketch { name } => self.split_sketch(&name),
            CommandKind::AddQuickOp { recipe, tool, depth } => self.add_quick_op(recipe, &tool, depth),
            CommandKind::EditSketchRecipe { name, recipe } => self.edit_sketch_recipe(&name, recipe),
            CommandKind::InsertBuiltinVise { setup, params, fit_stock, pos, yaw_deg } => {
                self.insert_builtin_vise(setup, &params, fit_stock, pos, yaw_deg);
            }
            CommandKind::SetVise { name, params, from_stock } => self.set_builtin_vise(&name, params, from_stock),
            CommandKind::FixturePlateDialog(setup) => self.open_plate_dialog(setup),
            CommandKind::InsertFixturePlate { setup, params, on_table, pos, yaw_deg } => {
                self.insert_fixture_plate(setup, &params, on_table, pos, yaw_deg);
            }
            CommandKind::PlaceOnPlate { fixture, plate, at, yaw_deg } => self.place_fixture_on_plate(&fixture, &plate, at, yaw_deg),
            CommandKind::DetectPlateGrid { name, clear } => self.detect_plate_grid(&name, clear),
            CommandKind::PlaceModVisePair { plate, fixed, adjustable, at, yaw_deg } => {
                self.place_mod_vise_pair(&plate, &fixed, &adjustable, &at, yaw_deg);
            }
            CommandKind::SetModJaw { name, params } => self.set_mod_jaw(&name, params),
            CommandKind::RefitModVise { adjustable } => self.refit_mod_vise(&adjustable),
            CommandKind::SetupSheetDialog => self.setup_sheet_dialog(),
            CommandKind::SetupSheetFile(path) => self.setup_sheet_path(path),
            CommandKind::ToolListExportDialog(setup) => self.tool_list_export_dialog(setup),
            CommandKind::ToolListExportFile { setup, path } => self.tool_list_export_path(setup.as_deref(), &path),
            CommandKind::SheetReportExport { setup, path } => self.sheet_report_export(setup, path),
            CommandKind::ExportStockDialog => self.export_stock_dialog(),
            CommandKind::ExportStockFile(path) => self.export_stock_path(path),
        }
    }

    /// Mount a `.mch` machine definition on the document (M2.3 C). The
    /// parse lives in `LoadMachine::from_file` - command-construction
    /// validation, so a bad file is a visible refusal, never a
    /// half-written setup.
    fn load_machine_path(&mut self, path: PathBuf) {
        self.mount_file(&path);
    }

    /// Choose the post script (M3.3 A) - routed to the active setup's
    /// own post when it has one (#343, `setup_mount`).
    fn select_post(&mut self, next: PostRef) {
        self.choose_post(next);
    }
}

/// Short human name for a file path, for status text.
fn file_label(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("model")
        .to_string()
}

/// A built-in theme name as the switcher shows it: a kit theme's own
/// name, else the name capitalised (#5964).
fn titled(s: &str) -> String {
    theme_files::named_label(s)
}
