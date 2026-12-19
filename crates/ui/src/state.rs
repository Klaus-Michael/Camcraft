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
    ClearToolpath, CreateSetup, DeleteEntity, DeleteFixture, DeleteOperation, DeleteSetup, DeleteTool,
    EditOperationLinks, EditOperationParams, History,
    MoveModel, PasteOperation, MarkOperationReviewed, RenameOperation, ReorderOperation, RepairModel,
    SetFixtureFixed, SetOperationSetup, SetToolNumber, SetUnits, SetWcsOrigin,
    SetWorkMaterial, TagFixture, UntagFixture, theme_of,
};
use camcraft_app::cut_recipe::CutRecipe;
use camcraft_app::geometry::{
    Point3, feature, quat_from_euler, quat_from_yaw, quat_to_euler, transform_point,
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
use camcraft_app::{machine, model, posting, project, world::new_world};

#[path = "state_model_group.rs"]
mod model_group_ui;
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
pub use tool_list::{ListBuilds, ToolHits, ToolListCache, ToolRow};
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
use flecs_ecs::prelude::World;

use crate::egui_app::{theme, theme_files};
use crate::viewport::Camera;

#[derive(Debug)]
pub enum CommandKind {
    OpenModelDialog,
    ImportFile(PathBuf),
    NewDocument,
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
    /// The answer to the unsaved-changes prompt (#107): New, Open or Quit
    /// over a dirty document is held in `unsaved_prompt` until this lands.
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
    /// #6098: one picked hole in or out of the list.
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
    /// #6098: the Geometry tab's hole pick is armed.
    pub hole_pick: bool,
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
            hole_pick: false,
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
            hole_pick: false,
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

/// One Geometry-section row: the pane-facing view of a pick-list entry.
/// `label` is the whole display text - a readable descriptor of the
/// geometry the pick names, falling back to entity and short id when the
/// id no longer resolves; `missing` is the amber flag for exactly that.
#[derive(Clone, Debug, PartialEq)]
pub struct GeoChip {
    pub sel: GeoSel,
    pub label: String,
    pub missing: bool,
}

/// XY vertex set of a ring, quantized and sorted: the identity a patch
/// chip dedupes coincident rims by (top and bottom rims of a vertical
/// wall share it; a cone's differ, as they must). Display-only helper -
/// the generator's dedupe is exact and lives in `operation::push_loop`.
fn xy_set_key(pts: &[[f64; 3]]) -> Vec<(i64, i64)> {
    let mut k: Vec<(i64, i64)> = pts
        .iter()
        .map(|p| {
            (
                (p[0] * 1e6).round().clamp(i64::MIN as f64, i64::MAX as f64) as i64,
                (p[1] * 1e6).round().clamp(i64::MIN as f64, i64::MAX as f64) as i64,
            )
        })
        .collect();
    k.sort_unstable();
    k.dedup();
    k
}

/// XY footprint span (w × h) of a point run; 0.0 if it has no extent.
fn span(pts: &[[f64; 3]]) -> f64 {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in pts {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (hi[0] - lo[0]).max(0.0) * (hi[1] - lo[1]).max(0.0)
}

/// |Area| of a closed XY ring by the shoelace sum.
fn shoelace(pts: &[[f64; 3]]) -> f64 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..pts.len() {
        let (p, q) = (&pts[i], &pts[(i + 1) % pts.len()]);
        a += p[0] * q[1] - q[0] * p[1];
    }
    (a * 0.5).abs()
}

/// Kåsa circle fit (mean-radius refinement): Some((center, r)) when the
/// points are too many and too non-collinear to leave the fit undefined.
/// Display only, for the chip's "bore Ø" descriptor.
fn fit_circle(pts: &[[f64; 3]]) -> Option<([f64; 2], f64)> {
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let (mut sx, mut sy) = (0.0, 0.0);
    for p in pts {
        sx += p[0];
        sy += p[1];
    }
    let (mx, my) = (sx / n as f64, sy / n as f64);
    let (mut sxx, mut sxy, mut syy, mut bxx, mut byy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for p in pts {
        let (x, y) = (p[0] - mx, p[1] - my);
        let z = x * x + y * y;
        sxx += x * x;
        sxy += x * y;
        syy += y * y;
        bxx += x * z;
        byy += y * z;
    }
    let det = sxx * syy - sxy * sxy;
    if !det.is_finite() || det.abs() <= f64::EPSILON {
        return None;
    }
    let u = (0.5 * bxx * syy - 0.5 * sxy * byy) / det;
    let v = (0.5 * byy * sxx - 0.5 * sxy * bxx) / det;
    let c = [mx + u, my + v];
    let r = pts
        .iter()
        .map(|p| ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt())
        .sum::<f64>()
        / n as f64;
    (r.is_finite() && r > 0.0).then_some((c, r))
}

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
    /// #898 catalog facts as typed: blank = not stated. The helix is
    /// text so a half-typed number is refused by name at Apply, not
    /// silently dropped.
    pub part_number: String,
    pub vendor: String,
    pub coating: String,
    pub helix_deg: String,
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
}

impl Default for ToolUi {
    fn default() -> Self {
        // An unnamed copy of the catalog's smallest mill: plausible
        // starting numbers beat zeros the commands would only refuse.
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
            notes: t.catalog.notes.clone().unwrap_or_default(),
            cutting: t.cutting.clone(),
            turning: t.turning,
            outline: t.outline.clone(),
            tip_form: t.tip_form,
            tip_diameter: t.tip_diameter,
            form: t.form.clone(),
            indexable: t.indexable.clone(),
            manual_load: t.manual_load,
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

    /// The catalog facts the draft states: trimmed, blank = not stated.
    /// A helix that is not a number reads as NaN, which the tool
    /// commands refuse by name.
    #[must_use]
    pub fn catalog(&self) -> camcraft_app::catalog_fields::ToolCatalog {
        let some = |s: &str| Some(s.to_owned());
        let helix = self.helix_deg.trim();
        camcraft_app::catalog_fields::ToolCatalog {
            part_number: some(&self.part_number),
            vendor: some(&self.vendor),
            coating: some(&self.coating),
            helix_deg: (!helix.is_empty()).then(|| helix.parse::<f64>().unwrap_or(f64::NAN)),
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

/// How the viewport paints solid geometry. View state - like the camera
/// and [`GeoPick`], never a command; a kept preference since #2818, never
/// in the project file. The wire is
/// always the same feature-edge set (`geometry::feature`, crease and
/// boundary); the modes differ in what happens *behind* it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisplayMode {
    /// Flat-shaded faces with the CAD wire over them - the default look.
    #[default]
    ShadedEdges,
    /// Flat-shaded faces only (#2818): no wire on the model or the stock.
    Shaded,
    /// Wireframe only: faces go to the depth buffer and nowhere else, so
    /// the model reads as a hidden-line drawing; the stock - never a
    /// surface you trust to occlude anything - draws as its full wire.
    Wireframe,
    /// Shaded with the wire, and the edges behind the faces draw too, in a
    /// lighter tone (#2818).
    ShadedHiddenEdges,
    /// Wireframe with no hidden-line removal (#2636): each edge draws,
    /// front and back, and no face goes to the depth buffer, so the model
    /// hides nothing behind it.
    WireframeSeeThrough,
}

/// The thing under the cursor, from the viewport hover pass: the named
/// entity, the facet index the raycast resolved (into `model::facets_of`'s
/// order for that entity), and - in Face/Edge pick mode - the feature the
/// hover resolves to, so the highlight draws the face boundary loops or the
/// chain instead of one triangle. Ephemeral view state, not a command
/// (AGENTS.md) - it only drives the screen-space highlight, never selection.
#[derive(Clone, Debug, PartialEq)]
pub struct HoverHit {
    pub entity: String,
    pub facet: usize,
    pub feature: Option<FeatureSel>,
}

/// M1.7c move-simulation playhead. View state like the camera and
/// [`DisplayMode`] - never a command, never saved (AGENTS.md exempts
/// playback position explicitly). The timeline itself is not stored
/// here: the viewport pass rebuilds it from the world every frame, so
/// a document switch needs no reset - the same `t` simply indexes the
/// new program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sim {
    /// Playhead, seconds into the script.
    pub t: f64,
    pub playing: bool,
    /// Playback multiplier; real programs run minutes, so watching one
    /// at 1× is not a workflow - 1/2/4/8 are the transport's entries.
    pub speed: f64,
}

impl Sim {
    /// Arm the simulation at the start of the timeline, playing.
    #[must_use]
    pub fn new() -> Self {
        Self {
            t: 0.0,
            playing: true,
            speed: 1.0,
        }
    }

    /// The playback law, pure so the ui tests pin it deterministically
    /// (frames under the harness advance by ~0): time moves only while
    /// playing, clamps at the timeline's end, and stops there - no
    /// wrap. Pathological seconds (NaN dt or total) freeze the
    /// playhead rather than poison it.
    pub fn advance(&mut self, dt: f64, total: f64) {
        if !self.playing || !(dt.is_finite() && total.is_finite()) {
            return;
        }
        self.t = (self.t + dt.max(0.0) * self.speed.max(0.0)).min(total.max(0.0));
        if self.t >= total {
            self.playing = false;
        }
    }
}

impl Default for Sim {
    fn default() -> Self {
        Self::new()
    }
}

/// The M1.7d G-code viewer's content: the program one successful post
/// wrote, plus its scroll cursor. Unlike [`Sim`] - which is a clock over
/// live toolpaths and rebuilds itself every frame - this holds frozen
/// evidence of one specific file, so a document switch retires it (New
/// and Open clear it; an in-document edit does not: the program still
/// truthfully says what was posted, and re-posting replaces it).
#[derive(Clone, Debug)]
pub struct PostView {
    /// The file the program went to - the window's title.
    pub path: std::path::PathBuf,
    pub program: String,
    /// Per program line, the world position of the move it writes
    /// (`posting::Posted::line_pos`).
    pub line_pos: Vec<Option<[f64; 3]>>,
    /// Window visibility (egui::Window::open).
    pub open: bool,
    /// Sync cursor: the program line at the viewer's middle. Immediate
    /// view state like the playhead (AGENTS.md), written by the window's
    /// pass and read by the viewport's highlight.
    pub line: usize,
    /// The block-by-block trace of this same run (M3.3 stage D): which
    /// record wrote which lines. Frozen evidence like the text beside
    /// it - the viewer shows the trace the post actually did, never a
    /// re-derivation.
    pub blocks: Vec<camcraft_app::post::TraceBlock>,
    /// The trace pane's visibility. View state like the camera - not
    /// undoable, not saved; the block list belongs to the one program
    /// on screen, so a document switch retires the whole viewer.
    pub trace: bool,
    /// The material sim's not-judged line for this program
    /// (`posting::Posted::not_judged`), shown in the viewer's header
    /// row; `None` when the sim judged it.
    pub not_judged: Option<String>,
}

/// A dock panel the ribbon's View door can close and reopen. The
/// viewport is not one of them: it is permanent (the dock refuses to
/// close it), so the type cannot even name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Browser,
    Properties,
    /// The Machines pane (#287): closed by default, opened from the View
    /// door beside the properties pane.
    Machines,
    /// The in-app AI Chat pane (#1946): closed by default, opened from the
    /// View door beside the properties pane.
    AiChat,
}

/// A dock-layout ask from the View door, applied by the shell on the
/// same frame (the dock lives beside `State`, not in it). Layout is
/// view state like the camera - immediate-mode, never a command, never
/// saved - so this is a one-frame mailbox, not a history entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutRequest {
    /// Close the panel if open, reopen it at its default side if not.
    Toggle(Panel),
    /// Open and focus a panel without toggling it closed.
    Show(Panel),
    /// Open the Debug info panel (#2262) as a dock tab, or close it.
    ToggleDebugInfo,
    /// Rebuild the default three-pane dock.
    Reset,
}

/// A saved-setup ask from the Panel setups window (#2339). The dock lives
/// beside `State` in the shell, so the window cannot read or swap it: the
/// window files one ask and the shell answers on the same frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelSetupAsk {
    /// Save this frame's arrangement under the typed name.
    Save(String),
    /// Put a saved arrangement back.
    Load(String),
    /// Forget a saved arrangement.
    Delete(String),
}

/// Which closable panels the dock holds this frame - mirrored from the
/// dock by the shell before the ribbon draws, so the View door's
/// checkmarks read the truth without the ribbon touching the dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelsOpen {
    pub browser: bool,
    pub properties: bool,
    pub machines: bool,
    pub ai_chat: bool,
}

impl PanelsOpen {
    #[must_use]
    pub fn get(self, p: Panel) -> bool {
        match p {
            Panel::Browser => self.browser,
            Panel::Properties => self.properties,
            Panel::Machines => self.machines,
            Panel::AiChat => self.ai_chat,
        }
    }
}

/// Snapshot held by Copy until another operation is copied. Generated
/// toolpaths are intentionally absent: Paste creates a fresh operation.
#[derive(Clone)]
pub struct OperationClipboard {
    pub needs_review: Vec<String>,
    pub label: String,
    pub operation: OperationDef,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeMenuTarget {
    Operation(String),
    Operations,
    /// #339 slice 4: a model row (Models section, or a setup's Fixtures
    /// child) - "Use as fixture" / "Stop using as fixture". `row` is the
    /// clicked row's index, so the menu anchors on the row clicked even
    /// when the name stands in the tree twice.
    Model { name: String, row: usize },
    ModelGroup { name: String, row: usize },
    /// A tool row, anchored on the clicked occurrence.
    Tool { name: String, row: usize },
    /// A setup's Fixtures node (`""` - the implicit setup): "Import
    /// fixture…".
    Fixtures(String),
    /// A Pause / Home entry row (#155).
    Entry(String),
}

pub struct State {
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
    /// `Some` while its sheet paints the stock's place. Frozen evidence
    /// of one program state, exactly like [`PostView`]'s text - never a
    /// command, never saved, retired by a document switch; an edit does
    /// not silently re-run it, re-arming re-judges.
    pub program_sim: Option<camcraft_app::stock_sim::ProgramSim>,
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
    /// #5892: the floating viewport toolbar's buttons by command-table id,
    /// a per-user preference. `None` is the default set.
    pub viewport_toolbar: Option<Vec<String>>,
    /// #7549: the mouse mapping's id (`nav_presets`); `None` is the default.
    pub mouse_mapping: Option<String>,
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
    /// #107: a New / Open / Quit held back because the document has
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
    /// The incoming stock's viewport sheet (#406), cached per document
    /// version while a carried setup's settings page is open.
    pub incoming_view: crate::incoming_view::IncomingView,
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
    /// Remembered desktop Post dialog output folder for this document (#258).
    pub post_last_dir: Option<PathBuf>,
    /// Remembered Post dialog output file name (#258).
    pub post_last_name: Option<String>,
    /// The Machines pane's view state (#287): the cached catalogue and the selected row.
    /// Ephemeral like the dock itself - browsing a machine is not a command; assigning one will be.
    pub machines_pane: crate::egui_app::machines_pane::MachinesPane,
    /// M6.1 C's resolution furniture (never a command, never saved -
    /// the camera's law): the parse cache for `File` themes, the
    /// discovered theme files behind the switcher's rows, and the last
    /// reference the tokens were resolved for - the guard that keeps
    /// resolve/refuse work off the per-frame path. The live table
    /// itself is `theme::current()`'s cell; the key here only says
    /// whether that cell still matches the document.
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

/// Which page of the Operations pane a refused command's message belongs
/// to (so a refusal lands where the user is looking, not only in the
/// status strip).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorScope {
    /// The Tool page (add/update/delete a tool).
    Tool,
    /// The Operation page (create/edit/generate/delete an operation).
    Operation,
    /// The Stock and WCS pages.
    Setup,
}

/// What the docked context panes should edit. Set by browser-tree and
/// ribbon clicks and the menu through [`crate::actions::target`]; view
/// state, never a command (the `Select` a click mirrors into the world is
/// the command).
#[derive(Clone, Debug, PartialEq)]
pub enum UiTarget {
    /// Nothing targeted: panes fall back to the world selection.
    None,
    /// The stock solid (its page doubles as the creation form).
    Stock,
    /// The active setup's one WCS (#342).
    Wcs,
    /// A model entity: the info page.
    Model(String),
    ModelGroup(String),
    /// A tool entity, or the empty name for the tool page as destination
    /// (the catalog / new-draft form, e.g. CAM > Tool Library).
    Tool(String),
    /// An operation entity: its properties.
    Operation(String),
    /// The Setups page (M3.2 A): always resolves - it doubles as the
    /// creation form, like Stock and the empty-name Tool page.
    Setups,
    /// One setup's own page from its browser node (#343): the setup's
    /// settings, machine, post, fixtures or tool list. The empty name is
    /// the implicit context of a document without setups.
    SetupNode(String, SetupPage),
}

/// Which of a setup's browser nodes a [`UiTarget::SetupNode`] opens (#343).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupPage {
    Settings,
    Machine,
    Post,
    Fixtures,
    Tools,
}

impl UiTarget {
    /// Whether this target still has something to show: named entities
    /// must exist with the component they were targeted for (an undone
    /// operation stops holding the pane), slot indexes must be real, and
    /// the pages that double as creation forms - Stock, and the tool page
    /// with an empty name - survive having no entity yet.
    #[must_use]
    pub fn resolves_in(&self, world: &World) -> bool {
        match self {
            UiTarget::None => false,
            UiTarget::Stock => true,
            UiTarget::Wcs => true,
            UiTarget::Model(name) => model::model_entities(world)
                .into_iter()
                .any(|(n, _)| *name == n),
            UiTarget::ModelGroup(name) => model::find_by_name(world, name).is_some_and(|entity| camcraft_app::model_group::is_group(world, &entity)),
            UiTarget::Tool(name) => {
                name.is_empty()
                    || model::find_by_name(world, name).is_some_and(|e| model::is_tool(world, &e))
            }
            UiTarget::Operation(name) => {
                model::find_by_name(world, name).is_some_and(|e| model::is_operation(world, &e))
            }
            UiTarget::Setups => true,
            UiTarget::SetupNode(name, _) => {
                if name.is_empty() {
                    camcraft_app::setup::names(world).is_empty()
                } else {
                    camcraft_app::setup::exists(world, name)
                }
            }
        }
    }
}

fn timed_import_status(secs: f64, verb: &str, note: &str) -> String {
    if secs >= 2.0 {
        format!("{verb}{note} in {secs:.1}s")
    } else {
        format!("{verb}{note}")
    }
}

impl State {
    #[must_use]
    pub fn new() -> Self {
        // The theme folder is a run-time lookup (M13.3): beside the exe
        // in the zip, the repo on a dev run. None found is said ONCE,
        // here, on the status line - the built-in rows stand regardless.
        let themes = crate::theme_dir::from_process();
        let status = crate::theme_dir::startup_status(&themes, cfg!(target_arch = "wasm32"));
        let (ai_mcp_tx, ai_mcp_inbox) = camcraft_app::mcp::Inbox::channel();
        State {
            world: new_world(),
            history: History::default(),
            status: status.into(),
            project_path: None,
            project_read_only: false,
            browser_build: cfg!(target_arch = "wasm32"),
            debug_info_open: false,
            report_open: false,
            report_title: String::new(),
            frame_rate: crate::egui_app::frame_rate::FrameRate::default(),
            gpu_line: None,
            custom_titlebar: false,
            spindle_as_vc: false,
            tool_search: String::new(),
            tool_import_mode: camcraft_app::commands::ImportMode::default(),
            doc_version: 0,
            selection_version: 0, selection: Default::default(),
            viewport_rect: ([0.0, 0.0], [0.0, 0.0]),
            ground_rect: ([0.0, 0.0], [0.0, 0.0]),
            view_cut: crate::egui_app::view_lens::Cut::default(),
            drag: None,
            touch_navigation: false,
            trackpad_navigation: false,
            nav_tool: None,
            pick_box: None,
            hover: None,
            hover_mesh: None,
            viewport_hot: false,
            geo_pick: GeoPick::Model,
            boundary_pick: None,
            plane_pick: None,
            model_align: None,
            tilt_face: None,
            locate_pick: None,
            locate_form_drawn: false,
            axis_pick: None,
            points_pick: None,
            wire_sync: crate::wire_sync_pick::WireSync::default(),
            cylinder_pick: None,
            origin_pick: None,
            axis_rows_shown: false,
            setup_pick_rows: Vec::new(),
            wcs_pick: None,
            boundary_view: Default::default(),
            incoming_view: Default::default(),
            geo_hover: None,
            geo_hover_drawn: None,
            properties_shown: true,
            geo_row_marked: Vec::new(),
            op_tab: 0,
            op_groups: Default::default(),
            hidden_models: Vec::new(),
            model_groups: ModelGroupViewState::default(),
            dxf_units_prompt: None,
            sketch_ui: SketchUi::default(),
            hidden_stocks: Vec::new(),
            hidden_offsets: Vec::new(),
            hidden_paths: Vec::new(),
            shown_setups: Vec::new(),
            show_work_envelope: false,
            show_machine: false,
            show_operator_side: true,
            operator_side_cache: std::sync::Mutex::default(),
            operation_clipboard: None,
            cut_recipe_apply: false,
            browser_folds: solidcraft_ui_kit::browser::FoldMemory::default(),
            cam: Camera::default(),
            show_world_axes: true,
            pick_through: false,
            last_pick_entry: None,
            selection_undo: None,
            move_handles: false,
            body_drag: None,
            rotate_handles: false,
            body_turn: None,
            handle_bar: crate::egui_app::viewport_bar::HandleBarState::default(),
            show_gizmo_names: true,
            line_width: camcraft_app::view::LineWidth::default(),
            antialias: camcraft_app::view::Antialias::default(),
            ui_scale: camcraft_app::view::UiScale::default(),
            samples_offered: crate::viewport::GUARANTEED_SAMPLES.to_vec(),
            show_all_paths: false,
            display: DisplayMode::default(),
            display_menu_open: false,
            look_at_armed: false,
            look_at_plane_armed: false,
            ground_shadow: false,
            ambient_occlusion: false,
            show_grid: true,
            sim: None,
            post_view: None,
            post_refusal: None,
            program_sim: None,
            field_view: None,
            field_play: None,
            layer_play: crate::play_layer::LayerPlayback::default(),
            sim_script_cache: None,
            sim_readout_cache: Default::default(),
            sim_op_starts: None,
            sim_tool_cache: std::sync::Mutex::default(),
            move_center: std::sync::Mutex::default(),
            field_mode: None,
            stock_mesh: camcraft_app::stock_export::MeshCache::default(),
            ribbon_more: None,
            ribbon_view_open: false,
            ribbon_theme_open: false,
            ribbon_view: crate::ribbon_tabs::RibbonView::default(),
            settings: solidcraft_ui_kit::prefs_window::State::default(),
            prefs_hold: PrefsHold::default(),
            home_page: None,
            tips_open: false,
            shortcuts_open: false,
            show_start_tip: true,
            ribbon_recent_open: None,
            recent: camcraft_app::recent::RecentFiles::default(),
            recent_store: None,
            view_store: None,
            prefs_store: None,
            session_prefs: camcraft_app::prefs::SessionPrefs::default(),
            prefs_save_failure: None,
            import_tool_holders: true,
            check_for_updates: true,
            regenerate_linked: false,
            debug_v2_paths: false,
            space_mouse_enabled: true,
            space_mouse_roll: true,
            space_mouse_speed: 1.0,
            space_mouse_invert: [false; 6],
            viewport_toolbar: None,
            mouse_mapping: None,
            last_update_check_utc: None,
            update_available: None,
            update_watcher: crate::update_check::UpdateWatcher::default(),
            panels_open: PanelsOpen { browser: true, properties: true, machines: false, ai_chat: false },
            layout_request: None,
            panel_setups: camcraft_app::prefs::PanelSetups::default(),
            panel_setups_store: None,
            panel_setups_open: false,
            setup_name_draft: String::new(),
            panel_setup_ask: None,
            tree_menu: None,
            rename_draft: None,
            browser: solidcraft_ui_kit::browser::BrowserState::default(),
            pending: VecDeque::new(),
            picker_in_click: false,
            mcp: None,
            ui_link: None,
            live_approval: camcraft_app::mcp::LiveApproval::default(),
            ai_chat: crate::egui_app::ai_chat::AiChatState::new(),
            ai_mcp_tx,
            ai_mcp_inbox: Some(ai_mcp_inbox),
            request_quit: false,
            unsaved_prompt: None,
            mode_prompt: None,
            discard_confirmed: false,
            save_guard: crate::save_guard::SaveGuard::default(),
            import: ImportState::default(),
            link_watch: crate::model_link_watch::LinkWatch::default(),
            gen_jobs: crate::gen_worker::GenJobs::default(),
            checks_cache: Default::default(),
            stock_ui: StockUi::default(),
            wcs_ui: WcsUi {
                // Neutral highlight: center-middle, before any pick.
                anchor_xy: 4,
                anchor_z: 1,
                ..WcsUi::default()
            },
            setups_ui: SetupsUi::default(),
            fixture_ui: FixtureUi::default(),
            model_ui: ModelUi::default(),
            repair_ui: RepairUi::default(),
            pocket_scan: PocketScan::default(),
            hole_scan: HoleScan::default(),
            import_as_fixture: None,
            step_units_ask: None,
            step_units_waiting: std::collections::VecDeque::new(),
            step_units_next: None,
            step_budget: StepBudgetUi::default(),
            vouch_by: String::new(),
            accessory_sizes: HashMap::new(),
            profile_edits: HashMap::new(),
            fixture_mesh_cache: Default::default(),
            fixture_lib: None,
            fixture_lib_dir: None,
            vise_opening: HashMap::new(),
            plate_place: HashMap::new(),
            mod_vise: HashMap::new(),
            mod_jaw_edit: HashMap::new(),
            struck_cache: Default::default(),
            // The tool draft carries a plausible name from the first
            // frame: an empty Name field made Add look dead (refused
            // silently). The operation draft has no form to prefill
            // since M9.1 - the page mirrors a real operation or shows
            // the empty state - so it starts blank and stays blank
            // until a target gives it a reality to mirror.
            op_ui: OpUi::default(),
            tool_ui: ToolUi {
                name: String::from("Tool1"),
                ..ToolUi::default()
            },
            tool_shape_editor: None,
            tool_library: None,
            guided_tool: None,
            component_lib: ComponentLib::default(),
            component_views: ComponentViews::default(), stock_dims: Default::default(),
            tool_list: ToolListCache::default(),
            new_tool_form: false,
            tool_body_ui: ToolBodyUi::default(),
            tool_profile_ui: ToolProfileUi::default(),
            tool_cutter_ui: ToolCutterUi::default(),
            machine_editor: None,
            post_dialog: None,
            post_window: None,
            post_last_dir: None,
            post_last_name: None,
            machines_pane: Default::default(),
            theme_cache: theme_files::Cache::new(),
            // One walk per window, at construction: the switcher's file
            // rows are furniture, not live filesystem polling (the
            // parse cache re-stats per file on the sync's change edge).
            theme_paths: themes.map(|dir| theme_files::discover(&dir).0).unwrap_or_default(),
            theme_key: ThemeRef::Dark,
            ui_synced_doc: 0,
            op_synced: (String::new(), 0),
            tool_synced: (String::new(), 0),
            ui_target: UiTarget::None,
            feedback: None,
            feedback_ctx: None,
            feedback_at: None,
            feedback_ghost: None,
            issues_view: Default::default(),
            pick_highlight: Default::default(),
            frame_cache: Default::default(),
        }
    }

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

    /// Refetch the Setup pane's drafts from the world after any document
    /// change (Apply, Undo, Open...). Between bumps the user's in-progress
    /// typing is left alone; a refused command changes nothing, so the
    /// offending values stay visible for correction (Prime Directive).
    pub fn sync_setup_ui(&mut self) {
        if self.ui_synced_doc == self.doc_version {
            return;
        }
        self.ui_synced_doc = self.doc_version;
        // The drafts mirror the ACTIVE setup's furniture (M3.2 A): with
        // no setups declared this is the legacy `Stock`/`G54` entities,
        // byte for byte; with them, the pane edits where the user works.
        let active = camcraft_app::setup::active(&self.world);
        let stock_name = camcraft_app::setup::stock_entity_name(&self.world, active.as_deref());
        if let Some(entity) = model::find_by_name(&self.world, &stock_name)
            && model::is_stock(&self.world, &entity)
        {
            if let Some(loc) = model::transform_of(&self.world, &entity) {
                self.stock_ui.x = loc.pos.x;
                self.stock_ui.y = loc.pos.y;
                self.stock_ui.z = loc.pos.z;
                // #2576: the whole turn reads back, not only its Z twist.
                (self.stock_ui.axis, self.stock_ui.angles_deg) = stock_axis_of(loc.rot);
            }
            match model::stock_def_of(&self.world, &entity) {
                Some(StockShape::Box { dx, dy, dz }) => {
                    self.stock_ui.shape = 0;
                    self.stock_ui.dx = dx;
                    self.stock_ui.dy = dy;
                    self.stock_ui.dz = dz;
                }
                Some(StockShape::Cylinder { diameter, height }) => {
                    self.stock_ui.shape = 1;
                    self.stock_ui.diameter = diameter;
                    self.stock_ui.height = height;
                }
                Some(StockShape::FromModel { source }) => {
                    self.stock_ui.shape = 2;
                    self.stock_ui.source = source;
                }
                None => {}
            }
        }
        let placed =
            camcraft_app::setup::wcs_entity(&self.world, active.as_deref())
                .and_then(|entity| model::transform_of(&self.world, &entity));
        match placed {
            Some(loc) => {
                self.wcs_ui.x = loc.pos.x;
                self.wcs_ui.y = loc.pos.y;
                self.wcs_ui.z = loc.pos.z;
                let (roll, pitch, yaw) = quat_to_euler(loc.rot);
                self.wcs_ui.roll_deg = roll.to_degrees();
                self.wcs_ui.pitch_deg = pitch.to_degrees();
                self.wcs_ui.yaw_deg = yaw.to_degrees();
                self.wcs_ui.placed = true;
            }
            None => {
                // Show zero only when an origin this slot *had* disappeared
                // (undo): stale numbers for a deleted entity are a lie.
                // Typing into a never-placed slot survives other edits.
                if self.wcs_ui.placed {
                    self.wcs_ui.x = 0.0;
                    self.wcs_ui.y = 0.0;
                    self.wcs_ui.z = 0.0;
                    self.wcs_ui.roll_deg = 0.0;
                    self.wcs_ui.pitch_deg = 0.0;
                    self.wcs_ui.yaw_deg = 0.0;
                    self.wcs_ui.placed = false;
                }
            }
        }
        // The Model page's placement draft (M5.2 G) follows the same
        // law as the WCS one: whenever the document moves under the
        // pane - an undo, a sibling command - the world's numbers
        // re-enter the draft for the model actually on screen.
        if let UiTarget::Model(name) = self.pane_target()
            && let Some(entity) = model::find_by_name(&self.world, &name)
            && let Some(loc) = model::transform_of(&self.world, &entity)
        {
            self.model_ui.name = name;
            self.model_ui.x = loc.pos.x;
            self.model_ui.y = loc.pos.y;
            self.model_ui.z = loc.pos.z;
            let (roll, pitch, yaw) = quat_to_euler(loc.rot);
            self.model_ui.roll_deg = roll.to_degrees();
            self.model_ui.pitch_deg = pitch.to_degrees();
            self.model_ui.yaw_deg = yaw.to_degrees();
        }
    }

    /// What the context panes actually edit this frame: the explicit
    /// target while it resolves, else the world selection, else nothing
    /// (the creation forms). Panes and drafts route through this instead
    /// of reading the raw target - a vanished one never leaves them
    /// pointing at a ghost.
    #[must_use]
    pub fn pane_target(&self) -> UiTarget {
        if self.ui_target.resolves_in(&self.world) {
            return self.ui_target.clone();
        }
        match self.selected_operation() {
            Some(name) => UiTarget::Operation(name),
            None => UiTarget::None,
        }
    }

    /// Refetch the Properties pane's draft after any document or selection
    /// change. Since M9.1 the operation page's target is always a real
    /// operation - the "new operation" draft form died with its Type
    /// dropdown and Add footer, creation goes through the ribbon's doors
    /// or the tree - so this only ever mirrors the world into the pane.
    pub fn sync_ops_ui(&mut self) {
        let ident = match self.pane_target() {
            UiTarget::Operation(name) => name,
            _ => String::new(),
        };
        if self.op_synced == (ident.clone(), self.doc_version) {
            return;
        }
        self.op_synced = (ident, self.doc_version);
        let name = self.op_synced.0.clone();
        if name.is_empty() {
            return;
        }
        if let Some(entity) = model::find_by_name(&self.world, &name)
            && let Some(op) = model::operation_of(&self.world, &entity)
        {
            crate::hole_pick::remirror(self, &name, &op);
        }
    }

    /// Arm the Operations page's Apply click: a draft that differs from
    /// the operation queues the edit for the next drain (validated,
    /// undoable, as always); a draft that does not differ changes nothing,
    /// so nothing goes into the history - but the click still answers
    /// through the status strip. Silence on a click reads as a dead
    /// button; this is the same ephemeral-ack pattern the feature picks
    /// use, not a command.
    pub fn apply_operation_params(&mut self, name: &str) {
        let live = model::find_by_name(&self.world, name).and_then(|e| model::operation_of(&self.world, &e));
        let unchanged = live
            .as_ref()
            .is_some_and(|op| op.params == self.op_ui.params && op.area == self.op_ui.area);
        if unchanged {
            *self.status = String::from("parameters already applied - nothing changed");
        } else {
            self.push_param_edit(name, live.is_some_and(|op| op.area != self.op_ui.area));
        }
    }

    /// Queue the page draft as one edit: the plain parameter edit, or -
    /// when the Boundary group moved too - the edit that carries both.
    fn push_param_edit(&mut self, name: &str, area_dirty: bool) {
        let (name, params) = (name.to_string(), self.op_ui.params.clone());
        self.pending.push_back(if area_dirty {
            CommandKind::EditOperationBoundary { name, params, area: self.op_ui.area.clone() }
        } else {
            CommandKind::EditOperationParams { name, params }
        });
    }

    /// Arm the Generate click (the pane's button and the menu's item for
    /// the selected operation both route here): a draft that differs from
    /// the operation's committed parameters is applied first - one click,
    /// two honest commands - so the path is never generated from stale
    /// numbers while the panel shows edited ones. A draft that mirrors a
    /// different page (another op's mirror, the new-op form) never flushes
    /// into this operation; it generates the committed parameters alone.
    pub fn generate_operation(&mut self, name: &str) {
        let dirty = name == self.op_ui.name
            && model::find_by_name(&self.world, name)
                .and_then(|e| model::operation_of(&self.world, &e))
                .is_some_and(|op| op.params != self.op_ui.params || op.area != self.op_ui.area);
        let area_dirty = dirty
            && model::find_by_name(&self.world, name)
                .and_then(|e| model::operation_of(&self.world, &e))
                .is_some_and(|op| op.area != self.op_ui.area);
        // A Boundary draft the Apply door would refuse (an open chain in an
        // include / exclude, M11.5 UX) stops here, named, before anything
        // generates from the committed boundary behind the user's back.
        if area_dirty {
            let setup = model::find_by_name(&self.world, name)
                .and_then(|e| model::operation_of(&self.world, &e))
                .and_then(|op| op.setup);
            if let Some(why) =
                operation::area_pick_issue(&self.world, setup.as_deref(), &self.op_ui.area, &self.op_ui.params)
            {
                self.refuse(ErrorScope::Operation, format!("not generated: {why}"));
                return;
            }
        }
        if dirty {
            self.push_param_edit(name, area_dirty);
        }
        self.pending
            .push_back(CommandKind::GenerateOperation(name.to_string()));
    }

    /// Arm the Drill page's "Detect holes" click: recognize against the
    /// operation's source geometry *now* - one pass per click, never per
    /// paint frame - and commit the result as an undoable parameter edit.
    /// The geometry comes from the draft when this pane targets the
    /// operation (what the user sees is what gets stored, so a dirty
    /// draft's other edits ride along and the panel never shows holes the
    /// world does not have); a click aimed at another operation refetches
    /// from the world instead of silently flushing some other pane's
    /// unsaved typing.
    pub fn detect_holes(&mut self, name: &str) {
        let Some(entity) = model::find_by_name(&self.world, name) else {
            self.refuse(
                ErrorScope::Operation,
                format!("no operation named '{name}'"),
            );
            return;
        };
        let Some(op) = model::operation_of(&self.world, &entity) else {
            self.refuse(
                ErrorScope::Operation,
                format!("'{name}' is not an operation"),
            );
            return;
        };
        let draft = name == self.op_ui.name;
        let current = if draft { &self.op_ui.params } else { &op.params };
        // The rule (which list, the turret's radial half, the refusals)
        // lives in the app, shared with the MCP `detect_holes` tool
        // (#312), so a click and an agent store the same holes.
        match operation::detect_holes(&self.world, name, current, op.setup.as_deref(), &op.src) {
            Err(why) => self.refuse(ErrorScope::Operation, why),
            Ok(operation::DetectedHoles { params, skipped, undersize, counterbores }) => {
                if draft {
                    self.op_ui.params = params.clone();
                }
                self.pending.push_back(CommandKind::DetectedHoles {
                    name: name.to_string(),
                    params,
                    notes: skipped.into_iter().chain(undersize).chain(counterbores).collect(),
                });
            }
        }
    }

    /// The document's display unit - a read of the flecs singleton, so it
    /// is always current whatever ran (Apply, Undo, Open): there is no
    /// mirror to go stale. Millimeters until `SetUnits` or a v8 file says
    /// otherwise (M1.1).
    #[must_use]
    pub fn units(&self) -> Unit {
        units::of(&self.world)
    }

    /// The Geometry section's list: one row per pick-list entry, in order,
    /// resolved against the model as it stands now. Each row *describes*
    /// its pick in machining terms - a face says where it is and how big
    /// ("Face part · z=5.00 · 100.0 mm²"), a chain says whether it closes
    /// and how long ("Chain part · open · 10.0 mm · 2 of 3") - so the
    /// list answers "what did I select?" without a hash decoder. A row
    /// whose id no longer resolves (the model was deleted, or re-imported
    /// with new geometry) reads amber and falls back to its short id with
    /// "missing" - removing it is always safe, because the reduced list
    /// only gets shorter.
    pub fn geo_chips(&self) -> Vec<GeoChip> {
        // Open runs are pieces of one loop the user watches get
        // completed: the "2 of 3" in a run's label counts chain picks
        // of the same entity, in pick order.
        let mut run_totals: HashMap<String, usize> = HashMap::new();
        for g in &self.op_ui.geo {
            if matches!(g.feature, FeatureSel::Chain(_)) {
                *run_totals.entry(g.entity.clone()).or_default() += 1;
            }
        }
        let mut run_seq: HashMap<String, usize> = HashMap::new();
        // Which stitched ring each pick took part in, from the stitcher's
        // own walk - the same one the region geometry is built through,
        // so a row's `· → ring k` cannot disagree with the preview.
        let stitched = operation::stitched_rings(&self.world, &self.op_ui.geo);
        // #6076: the Rotary Flow's guides read as the grouped sides -
        // the same walk generation joins the picks through, so a
        // chip's side name is the side the program cuts with.
        // #6463: the Rotary Guided's picks read as the guides they join.
        let sides = match self.op_ui.params {
            OpParams::RotaryFlow { .. } => Some(operation::rotary_flow_sides(&self.world, &self.op_ui.geo)),
            OpParams::RotaryGuided { .. } => Some(operation::rotary_guided_guides(&self.world, &self.op_ui.geo)),
            _ => None,
        };
        // One lens for the whole row set: chip numbers follow the
        // document's unit (M1.1); the mm law underneath is untouched.
        let unit = units::of(&self.world);
        self.op_ui
            .geo
            .iter()
            .enumerate()
            .map(|(gi, g)| {
                let pick_name = camcraft_app::pick::geo_label(&self.world, g);
                let (mut label, missing) = match &g.feature {
                    FeatureSel::Face(id) => {
                        let face = model::find_by_name(&self.world, &g.entity)
                            .and_then(|e| model::features_of(&self.world, &e))
                            .and_then(|f| f.faces.iter().find(|fa| fa.id == *id).cloned());
                        match face {
                            Some(f) => {
                                // Which axis the face sits at, on the
                                // sign-canonical normal's own axis: the
                                // offset is signed, so top and bottom
                                // both read as plain z.
                                let (axis, v) = if f.normal[2].abs()
                                    >= f.normal[0].abs().max(f.normal[1].abs())
                                {
                                    ('z', f.offset)
                                } else if f.normal[0].abs() >= f.normal[1].abs() {
                                    ('x', f.offset)
                                } else {
                                    ('y', f.offset)
                                };
                                let mut label = format!(
                                    "{pick_name} · {axis}={} · {} {}",
                                    units::len(v, unit, 2),
                                    units::area(f.area, unit),
                                    unit.area_suffix()
                                );
                                if f.loops.len() > 1 {
                                    label.push_str(&format!(" · {} loops", f.loops.len()));
                                }
                                (label, false)
                            }
                            None => (format!("{pick_name} · missing"), true),
                        }
                    }
                    FeatureSel::Chain(id) => {
                        let found = model::find_by_name(&self.world, &g.entity)
                            .and_then(|e| model::features_of(&self.world, &e))
                            .map(|f| {
                                let c = camcraft_app::model::resolve_chain(&f, *id)?;
                                let pts = feature::chain_points(&f, &c);
                                Some((c, pts))
                            })
                            .unwrap_or(None);
                        match found {
                            Some((c, pts)) => {
                                // Length along the polyline; a closed
                                // chain's points do not repeat the start
                                // vertex, so the ring closure counts too.
                                let mut len = 0.0;
                                for w in pts.windows(2) {
                                    let (dx, dy, dz) =
                                        (w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]);
                                    len += (dx * dx + dy * dy + dz * dz).sqrt();
                                }
                                if c.closed && pts.len() > 1 {
                                    let (a, b) = (&pts[0], &pts[pts.len() - 1]);
                                    let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
                                    len += (dx * dx + dy * dy + dz * dz).sqrt();
                                }
                                let label = if c.closed {
                                    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
                                    for p in &pts {
                                        for k in 0..2 {
                                            lo[k] = lo[k].min(p[k]);
                                            hi[k] = hi[k].max(p[k]);
                                        }
                                    }
                                    format!(
                                        "{pick_name} · closed · {} {} · {} × {}",
                                        units::len(len, unit, 1),
                                        unit.suffix(),
                                        units::len(hi[0] - lo[0], unit, 1),
                                        units::len(hi[1] - lo[1], unit, 1)
                                    )
                                } else {
                                    let i = run_seq.entry(g.entity.clone()).or_default();
                                    *i += 1;
                                    format!(
                                        "{pick_name} · open · {} {} · {} of {}",
                                        units::len(len, unit, 1),
                                        unit.suffix(),
                                        i,
                                        run_totals.get(&g.entity).copied().unwrap_or(1)
                                    )
                                };
                                (label, false)
                            }
                            None => (format!("{pick_name} · missing"), true),
                        }
                    }
                    FeatureSel::Patch(id) => {
                        // Resolve everything while the features live:
                        // the rings come back as plain point runs,
                        // XY-deduped by vertex set so a closed wall's
                        // coincident rims read as the one outline they
                        // are. Display only - the generator applies the
                        // same dedupe exactly, through `push_loop`.
                        let found = model::find_by_name(&self.world, &g.entity)
                            .and_then(|e| model::features_of(&self.world, &e))
                            .and_then(|f| {
                                // #2247: both memoized per feature set.
                                let strips = model::patches(&f).iter().find(|p| p.id == *id)?.faces.len();
                                let mut seen: Vec<Vec<(i64, i64)>> = Vec::new();
                                let mut closed: Vec<Vec<[f64; 3]>> = Vec::new();
                                let mut open = false;
                                for r in model::patch_rings(&f, *id)?.iter() {
                                    let pts: Vec<[f64; 3]> = r
                                        .verts
                                        .iter()
                                        .filter_map(|&v| f.verts.get(v as usize).copied())
                                        .collect();
                                    open |= !r.closed;
                                    if !r.closed || pts.len() < 3 {
                                        continue;
                                    }
                                    let key = xy_set_key(&pts);
                                    if seen.contains(&key) {
                                        continue;
                                    }
                                    seen.push(key);
                                    closed.push(pts);
                                }
                                Some((strips, closed, open))
                            });
                        match found {
                            Some((strips, closed, _open)) => {
                                let label = match closed
                                    .iter()
                                    .max_by(|a, b| span(a).total_cmp(&span(b)))
                                {
                                    Some(rim) => {
                                        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
                                        for p in rim {
                                            for k in 0..2 {
                                                lo[k] = lo[k].min(p[k]);
                                                hi[k] = hi[k].max(p[k]);
                                            }
                                        }
                                        let shape = match fit_circle(rim) {
                                            Some((c, r))
                                                if rim.iter().all(|p| {
                                                    let d = ((p[0] - c[0]).powi(2)
                                                        + (p[1] - c[1]).powi(2))
                                                    .sqrt();
                                                    (d - r).abs() <= r.max(1e-3) * 0.02
                                                }) =>
                                            {
                                                format!("bore Ø{}", units::len(2.0 * r, unit, 1))
                                            }
                                            _ => format!(
                                                "{} × {}",
                                                units::len(hi[0] - lo[0], unit, 1),
                                                units::len(hi[1] - lo[1], unit, 1)
                                            ),
                                        };
                                        format!(
                                            "{pick_name} · {shape} · {} {} · {strips} strips",
                                            units::area(shoelace(rim), unit),
                                            unit.area_suffix()
                                        )
                                    }
                                    None => format!("{pick_name} · open band"),
                                };
                                (label, false)
                            }
                            None => (format!("{pick_name} · missing"), true),
                        }
                    }
                    FeatureSel::Vertex(id) => {
                        match crate::vertex_pick::vertex_world(self, &g.entity, *id) {
                            Some(p) => (
                                format!(
                                    "{pick_name} · ({}, {}, {}) {}",
                                    units::len(p[0], unit, 2),
                                    units::len(p[1], unit, 2),
                                    units::len(p[2], unit, 2),
                                    unit.suffix()
                                ),
                                false,
                            ),
                            None => (format!("{pick_name} · missing"), true),
                        }
                    }
                    // #2238 frame cost: the sketch chip text is cached by
                    // drawing, entity, pick and display unit.
                    FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => {
                        match crate::sketch_chip_memo::sketch_chip(&self.world, &g.entity, &g.feature, unit) {
                            Some((tail, missing)) => (format!("{pick_name} · {tail}"), missing),
                            None => (format!("{pick_name} · missing"), true),
                        }
                    }
                };
                if !missing && let Some(k) = stitched.get(gi).copied().flatten() {
                    label.push_str(&format!(" · -> ring {}", k + 1));
                }
                // #6076: the side the grouping gave the pick, in front
                // of the pick's own description - the two guide slots
                // read Side A / Side B in the grouping order.
                if !missing && let Some(side) = sides.as_ref().and_then(|s| s.get(gi)).and_then(|s| s.as_ref()) {
                    label = format!("{side} · {label}");
                }
                GeoChip {
                    sel: g.clone(),
                    label,
                    missing,
                }
            })
            .collect()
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

    /// Dismiss the current properties page without changing the document.
    /// Clear selection so pane_target cannot reopen a selected operation.
    pub(crate) fn close_property_editor(&mut self) {
        self.ui_target = UiTarget::None;
        self.new_tool_form = false;
        self.pending.push_back(CommandKind::Select(None));
        self.op_ui.name.clear();
        self.op_synced = (String::new(), self.doc_version);
        self.boundary_pick = None;
        self.boundary_view.shown = false;
        crate::start_exit_pick::disarm(self);
        crate::hole_pick::disarm(self);
        self.rename_draft = None;
        self.close_model_group_editors();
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
        let label = model::operation_label(&self.world, name, &entity);
        self.operation_clipboard = Some(OperationClipboard {
            label: label.clone(), operation,
            needs_review: model::operation_meta_of(&self.world, &entity).needs_review,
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

    /// Flip one name's visibility in a browser eye list.
    pub(crate) fn toggle_visibility(list: &mut Vec<String>, name: &str) {
        match list.iter().position(|n| n == name) {
            Some(i) => drop(list.remove(i)),
            None => list.push(name.to_string()),
        }
    }

    #[must_use]
    pub(crate) fn hidden_in_view(&self, name: &str) -> bool {
        self.model_hidden_in_view(name)
            || self.hidden_stocks.iter().any(|n| n == name)
            || self.fixture_hidden_by_setup(name)
    }

    #[must_use]
    pub(crate) fn active_stock_hidden(&self) -> bool {
        let name = camcraft_app::setup::stock_entity_name(
            &self.world,
            camcraft_app::setup::active(&self.world).as_deref(),
        );
        self.hidden_stocks.iter().any(|n| n == &name)
    }

    /// Show every cached operation path, including paths hidden by their
    /// browser eyes. This only changes viewport state.
    pub(crate) fn show_all_toolpaths(&mut self) {
        self.hidden_paths.clear();
        self.show_all_paths = true;
    }

    /// Hide every operation path, including the selected operation's path.
    /// Keeping the names in the eye list makes each row reflect the result.
    pub(crate) fn hide_all_toolpaths(&mut self) {
        self.hidden_paths = model::named_entities(&self.world)
            .into_iter()
            .filter(|(_, entity)| model::is_operation(&self.world, entity))
            .map(|(name, _)| name)
            .collect();
        self.show_all_paths = false;
    }

    pub(crate) fn toggle_all_toolpaths(&mut self) {
        if self.show_all_paths {
            self.hide_all_toolpaths();
        } else {
            self.show_all_toolpaths();
        }
    }

    pub fn set_ai_wake(&mut self, wake: crate::egui_app::ai_chat::WakeFn) {
        self.ai_chat.set_wake(wake);
    }

    /// Snapshot active viewport pick mode and geometry picks (#1942) for the
    /// live `get_selection` MCP tool while keeping `ui -> app` layering.
    #[must_use]
    pub fn selection_context(&self) -> camcraft_app::mcp::SelectionContext {
        let pick_mode = match self.geo_pick {
            GeoPick::Model => camcraft_app::mcp::PickMode::Model,
            GeoPick::Face => camcraft_app::mcp::PickMode::Face,
            GeoPick::Edge => camcraft_app::mcp::PickMode::Edge,
            GeoPick::Vertex => camcraft_app::mcp::PickMode::Vertex,
        };
        camcraft_app::mcp::SelectionContext {
            pick_mode: Some(pick_mode),
            geometry_picks: self.op_ui.geo.clone(),
            active_operation: (!self.op_ui.name.is_empty()).then(|| self.op_ui.name.clone()),
            selected_entities: self.selected_names(),
        }
    }

    pub(crate) fn submit_ai_prompt(&mut self) {
        if self.ai_chat.is_running() {
            return;
        }
        while self.history.in_group() {
            let _ = self.history.cancel_group();
        }
        // Each turn owns a fresh receiver. Old worker senders cannot reach a later turn.
        self.reset_ai_inbox();
        let snapshot = if self.ai_chat.selected_preset().fallback_mode
            != camcraft_app::mcp::provider::FallbackMode::Native
        {
            self.project_snapshot_json()
        } else {
            serde_json::Value::Null
        };
        self.ai_chat.submit(
            &self.world,
            (self.selected_names(), self.selected_operation()),
            &self.history,
            &self.ai_mcp_tx,
            None,
            snapshot,
        );
        if self.ai_chat.is_running() {
            let label = self
                .ai_chat
                .turns()
                .last()
                .map_or_else(|| "AI chat turn".to_owned(), |t| format!("AI chat: {}", t.prompt));
            self.history.begin_group(label);
        }
    }

    fn reset_ai_inbox(&mut self) {
        let (tx, inbox) = camcraft_app::mcp::Inbox::channel();
        self.ai_mcp_tx = tx;
        self.ai_mcp_inbox = Some(inbox);
    }

    /// Retire pending work and drafts for the document being replaced.
    fn reset_document_work(&mut self) {
        self.ai_chat.invalidate_document();
        self.reset_ai_inbox();
        self.abandon_imports();
        self.sketch_ui.text = None;
        self.sketch_ui.typed.clear();
        self.mode_prompt = None;
    }

    fn project_snapshot_json(&mut self) -> serde_json::Value {
        let req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "tools/call",
            "params": { "name": "get_job", "arguments": {} }
        })
        .to_string();
        let ans = camcraft_app::mcp::answer_live(
            &self.world,
            &mut self.history,
            self.project_path.as_deref(),
            &req,
        );
        let Some(reply) = ans.reply else {
            return serde_json::json!({});
        };
        serde_json::from_str::<serde_json::Value>(&reply)
            .ok()
            .and_then(|v| v.get("result")?.get("structuredContent").cloned())
            .unwrap_or_else(|| serde_json::json!({}))
    }

    /// Run every queued action, then poll the import worker once. Safe to
    /// call every frame; never blocks.
    pub fn drain_actions(&mut self) {
        use crate::frame_cost::span;
        // #4370: the views follow a tool that a command renames.
        let views = self.tool_views();
        // #7382: the planner choice rides the world that a generate reads.
        self.sync_planner_choice();
        while let Some(action) = self.pending.pop_front() {
            let _s = span("commands/run");
            self.run(action);
        }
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
            if self.pending.is_empty() && self.import.rx.is_none() && self.import.queue.is_empty() && !self.gen_jobs.busy() {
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
        // Whatever ran, the banner shows only the newest outcome: a later
        // command (even a successful one) retires an old refusal.
        self.feedback = None;
        self.feedback_ctx = None;
        self.feedback_at = None;
        self.feedback_ghost = None;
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
            CommandKind::NewDocument => {
                // #6880: the blank is one app function - a fresh world, so no
                // document singleton can outlive the last document by a missed
                // line here. MCP's new_document calls it too. The window's own
                // state (#6893: theme, colour vision) retires as on Open.
                let blank = camcraft_app::world::blank_document();
                self.reset_for_open(blank);
                self.doc_version += 1;
                *self.status = String::from("new document");
            }
            CommandKind::OpenProjectDialog => self.open_project_dialog(),
            CommandKind::OpenProjectFile(path) => self.open_project_path(path),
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
            CommandKind::PostProgramFile(path) => self.post_program_path(path),
            CommandKind::PostProgramFolder(dir) => self.post_program_folder(dir),
            CommandKind::Undo => self.apply_undo(),
            CommandKind::Redo => self.apply_redo(),
            CommandKind::DeleteSelected => {
                let names = self.selected_names();
                let mut done = 0usize;
                for name in names {
                    match DeleteEntity::new(&self.world, &name) {
                        Ok(command) => {
                            self.history.execute(&self.world, command);
                            done += 1; self.clear_reason("Delete");
                        }
                        Err(err) => self.fail("Delete", "delete failed", err.to_string()),
                    }
                }
                if done > 0 {
                    self.doc_version += 1; self.drop_gone_picks();
                    *self.status = format!("deleted {done} model(s)");
                }
            }
            CommandKind::Select(name) => self.select(name.as_deref()),
            CommandKind::ModelGroup(action) => self.run_model_group_action(action),
            CommandKind::FrameAll => self.frame_all(),
            CommandKind::Quit => self.request_quit = true,
            CommandKind::ResolveUnsaved(choice) => self.resolve_unsaved(choice),
            CommandKind::ResolveMachineMode(switch) => crate::machine_modes::resolve_machine_mode(self, switch),
            CommandKind::ResolveStepUnits(unit) => self.resolve_step_units(unit),
            CommandKind::DeleteByName(name) => match DeleteEntity::new(&self.world, &name) {
                Ok(command) => {
                    self.history.execute(&self.world, command);
                    self.doc_version += 1;
                    *self.status = format!("deleted {name}");
                }
                Err(err) => self.refuse(ErrorScope::Setup, format!("delete failed: {err}")),
            },
            CommandKind::DuplicateModel(name) => self.run_duplicate_model(&name),
            CommandKind::SetStock {
                shape,
                pos,
                yaw_deg,
            } => self.dispatch_set_stock(shape, pos, quat_from_yaw(yaw_deg.to_radians())),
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
                match CreateSetup::new(&self.world, name.as_deref(), datum_from.as_deref()) {
                    Ok(command) => {
                        let made = command.name().to_owned();
                        self.history.execute(&self.world, command);
                        self.doc_version += 1;
                        *self.status = format!("setup {made} created and active");
                    }
                    Err(err) => {
                        self.refuse(ErrorScope::Setup, format!("setup not created: {err}"));
                    }
                }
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
                // The `SetWcs` guard: the axis-angle builders quietly
                // substitute identity for non-finite angles, so refuse
                // here rather than silently drop a NaN rotation.
                if !roll_deg.is_finite() || !pitch_deg.is_finite() || !yaw_deg.is_finite() {
                    self.refuse(
                        ErrorScope::Setup,
                        "part not moved: rotation angles must be finite".to_string(),
                    );
                    return;
                }
                let location = Location {
                    pos: Point3::new(pos[0], pos[1], pos[2]),
                    rot: quat_from_euler(
                        roll_deg.to_radians(),
                        pitch_deg.to_radians(),
                        yaw_deg.to_radians(),
                    ),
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

    /// Is there anything to simulate: an operation carrying a cached
    /// path. The walk mirrors the post gate's exactly
    /// (`posting::stream_records`: `named_entities` filtered by
    /// `is_operation`) - and display-hidden paths are included, by
    /// the same law that keeps them posted: hidden is display, not
    /// suppression, and the simulation rehearses the machine's
    /// program, not the picture.
    #[must_use]
    pub fn has_toolpaths(&self) -> bool {
        model::named_entities(&self.world)
            .into_iter()
            .filter(|(_, e)| model::is_operation(&self.world, e))
            .any(|(_, e)| model::has_toolpath(&self.world, &e))
    }

    /// Center the orbit camera on the document's bounding sphere.
    fn frame_all(&mut self) {
        let mut min = [f64::MAX; 3];
        let mut max = [f64::MIN; 3];
        let mut any = false;
        for (_, entity) in model::named_entities(&self.world) {
            let Some(tris) = model::facets_of(&self.world, &entity) else {
                continue;
            };
            let loc = camcraft_app::setup_align::view_pose(&self.world, &entity).unwrap_or_default(); // #326
            for t in tris.iter() {
                for p in [t.a, t.b, t.c] {
                    let p = transform_point(p, loc.pos, loc.rot);
                    for axis in 0..3 {
                        let v = [p.x, p.y, p.z][axis];
                        if v.is_finite() {
                            min[axis] = min[axis].min(v);
                            max[axis] = max[axis].max(v);
                            any = true;
                        }
                    }
                }
            }
        }
        // A work offset parked far from the parts is still "all": frame
        // their origins even though they carry no geometry.
        for (_, entity) in model::named_entities(&self.world) {
            if !model::is_wcs(&self.world, &entity) {
                continue;
            }
            let Some(loc) = model::transform_of(&self.world, &entity) else {
                continue;
            };
            for axis in 0..3 {
                let v = [loc.pos.x, loc.pos.y, loc.pos.z][axis];
                if v.is_finite() {
                    min[axis] = min[axis].min(v);
                    max[axis] = max[axis].max(v);
                    any = true;
                }
            }
        }
        if !any {
            self.cam = Camera {
                projection: self.cam.projection,
                ..Camera::default().with_frame(self.cam.frame)
            };
            *self.status = String::from("nothing to frame");
            return;
        }
        let center = std::array::from_fn(|i| (min[i] + max[i]) * 0.5);
        let half: [f64; 3] = std::array::from_fn(|i| (max[i] - min[i]) * 0.5);
        let radius = half
            .iter()
            .fold(0.0f64, |acc, r| acc.max(*r))
            .max(f64::EPSILON)
            * 3.0f64.sqrt();
        self.cam = Camera {
            projection: self.cam.projection,
            ..Camera::frame(center, radius).with_frame(self.cam.frame)
        };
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

    /// Install the user's theme (M6.1 C, #877): the world singleton is
    /// the truth, and this frame's job is to say whether it changed
    /// since the last - a pick or the startup preferences read can
    /// move it between frames, and none of them reaches into
    /// egui from app (layering; the command-law's other half). A
    /// refused reference - the file vanished, a corrupt parse, a
    /// stranger name - names itself in the status line ONCE per change
    /// and leaves the live tokens untouched: the screen never loses
    /// its look to a missing accessory mid-session, and never
    /// half-applies.
    pub fn sync_theme(&mut self, ctx: &egui::Context) {
        let next = theme_of(&self.session_prefs);
        if next == self.theme_key {
            return;
        }
        self.theme_key = next.clone();
        match theme_files::resolve(&mut self.theme_cache, &next) {
            Ok((tokens, notes)) => {
                // #5964: the colour-vision gate holds on every theme. A
                // theme that the active remap cannot read (its warning or
                // refusal text, as that eye sees it) is refused by name,
                // as a remap that the theme cannot carry is refused.
                let mode = camcraft_app::commands::color_vision_of(&self.session_prefs);
                if let Some(why) = crate::egui_app::colorvision::gate(mode, &tokens) {
                    // A backstop: `select_theme` gates every pick; this is
                    // reached only by a reference set another way (a test).
                    self.refuse(ErrorScope::Setup, format!("theme refused: {why} (keeping the current look)"));
                    return;
                }
                theme::set_current(&tokens);
                theme::apply(ctx);
                if !notes.is_empty() {
                    // Reported, never silently dropped (B's law, kept
                    // through C's swap path): the first note rides the
                    // status line beside the theme's name.
                    *self.status = format!("theme: {} - {}", theme_label(&self.session_prefs), notes[0]);
                }
            }
            Err(why) => {
                *self.status = format!("theme refused: {why} (keeping the current look)");
            }
        }
    }

    /// The switcher's rows (M6.1 C): the two built-ins, the kit's
    /// built-in themes (#5964), the discovered
    /// files (label: the descriptor name when it parses, the file stem
    /// when it does not - a listed file is pickable enough to name why
    /// not), and Browse for anywhere else. Labels are screen furniture;
    /// what the document stores is the reference each row queues.
    #[must_use]
    pub fn theme_options(&self) -> Vec<(String, CommandKind)> {
        let mut rows: Vec<(String, CommandKind)> = vec![
            ("Dark".into(), CommandKind::SelectTheme(ThemeRef::Dark)),
            (
                "Light".into(),
                CommandKind::SelectTheme(ThemeRef::Named("light".into())),
            ),
        ];
        // #5964: the kit's built-in themes, in the kit's order.
        theme_files::install();
        for k in theme_files::kit_themes() {
            rows.push((k.name.clone(), CommandKind::SelectTheme(ThemeRef::Named(k.id.clone()))));
        }
        for path in &self.theme_paths {
            let label = match self.theme_cache.peek_label(path) {
                Some(name) => name,
                None => path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_owned(),
            };
            rows.push((
                label,
                CommandKind::SelectTheme(ThemeRef::File(path.display().to_string())),
            ));
        }
        rows.push(("Browse...".into(), CommandKind::SelectThemeDialog));
        rows
    }

    /// The rows of the short theme lists (the ribbon's Theme door and View >
    /// Theme): `theme_options` without the kit's themes (#5964), which only
    /// the Settings window's list offers - thirty rows would run the door's
    /// list off a 720-point window. The door adds one row that opens it.
    #[must_use]
    pub fn theme_door_options(&self) -> Vec<(String, CommandKind)> {
        self.theme_options()
            .into_iter()
            .filter(|(_, cmd)| {
                !matches!(cmd, CommandKind::SelectTheme(ThemeRef::Named(id)) if theme_files::kit_theme(id).is_some())
            })
            .collect()
    }

    /// The switcher's selected text: which row the document matches.
    /// A file not in the discovered list still shows its path - the
    /// `post_label` law, one truth for what the screen wears.
    #[must_use]
    pub fn theme_selection_text(&self) -> String {
        match theme_of(&self.session_prefs) {
            ThemeRef::Dark => "Dark".to_owned(),
            ThemeRef::Named(name) => titled(&name),
            ThemeRef::File(path) => {
                for p in &self.theme_paths {
                    if p.display().to_string() == path {
                        return self.theme_cache.peek_label(p).unwrap_or_default();
                    }
                }
                path
            }
        }
    }

    fn open_project_path(&mut self, path: PathBuf) {
        let loaded = new_world();
        // #3608: stamped before the read, so a write during the load asks at the next Save.
        let stamp = camcraft_app::project::DiskStamp::of(&path);
        match project::load_noted(&loaded, &path) {
            Ok(notes) => {
                self.reset_for_open(loaded);
                self.project_path = Some(path.clone());
                self.save_guard.stamp = stamp;
                self.note_recent(camcraft_app::recent::RecentKind::Project, &path);
                // The loaded document is the new clean point (#107).
                self.history.mark_clean();
                self.doc_version += 1;
                // #342: what a migration changed is said, never silent.
                *self.status = if notes.is_empty() {
                    format!("opened {}", path.display())
                } else {
                    format!("opened {} - {}", path.display(), notes.join("; "))
                };
            }
            Err(err) => self.fail("Open", "open failed", format!("{}: {err}", path.display())),
        }
    }

    /// Install a fully loaded replacement (disk or browser bytes, #1613).
    /// User preferences belong to the session (#6893), not to either document.
    fn reset_for_open(&mut self, loaded: World) {
        self.guided_tool = None;
        self.reset_document_work();
        self.setups_ui.guide = None;
        self.project_path = None;
        self.project_read_only = false;
        self.hidden_stocks.clear();
        self.hidden_offsets.clear();
        self.shown_setups.clear();
        model::clear_named(&self.world);
        self.history.clear();
        self.post_view = None; // the old document's program is not this one's
        self.post_refusal = None; self.clear_reasons(); // nor its refused post
        self.program_sim = None; // and neither is its stock verdict
        self.field_view = None; // nor its traced stock
        self.field_play = None; // nor its playback
        self.stock_mesh.clear(); // nor the mesh extracted from it
        self.machine_editor = None; // nor a draft over its machine's numbers
        self.post_dialog = None;
        self.post_last_dir = None; self.post_last_name = None;
        self.rename_draft = None;
        self.selection.clear(); self.selection_undo = None; // #6894: ids do not cross worlds
        self.live_approval.new_document(); // #7033: no approval of the old document applies
        self.hole_scan = HoleScan::default();
        self.reset_model_group_view();
        self.browser = solidcraft_ui_kit::browser::BrowserState::default();
        // #3608: the old document's stamp and a held Save are dropped; a
        // desktop open stamps its own file after this.
        self.save_guard = crate::save_guard::SaveGuard::default();
        self.world = loaded;
        self.forget_closed_document();
        // #1997: the orbit pivot is the new document's part and stock, never
        // the old document's target (the envelope is not in the bounds).
        self.frame_all();
    }

    #[must_use]
    pub fn window_title(&self) -> String {
        let filename = self.project_path.as_ref().and_then(|path| path.file_name());
        // A leading '*' while the document has unsaved changes (#107).
        let mark = if self.history.is_dirty() { "*" } else { "" };
        // #3609: a project open read-only says so.
        let read_only = if self.project_read_only { " (read-only)" } else { "" };
        match filename {
            Some(name) => format!("{mark}CamCraft - {}{read_only}", name.to_string_lossy()),
            None => format!("{mark}CamCraft - Untitled"),
        }
    }

    /// The file law's third effect (M1.7b): post, or be refused by name.
    /// Like save/open, the outcome is a status line, not a pane error -
    /// and the gate writes nothing on refusal (posting's own law), so a
    /// refused post leaves both the document and any previous program on
    /// disk exactly as they were.
    fn post_program_path(&mut self, path: PathBuf) {
        // #388: setups on different machines or posts write one file each.
        match posting::post_mounts(&self.world, &path) {
            Ok(files) if files.len() > 1 => {
                // A program went out: an earlier refusal no longer
                // describes the document's post (#265).
                self.post_last_dir = path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(PathBuf::from);
                self.post_last_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(str::to_owned);
                self.post_refusal = None; self.clear_reason("Post warning");
                self.show_posted_mounts(files);
            }
            Ok(files) => {
                let Some(first) = files.into_iter().next() else { return };
                let (path, posted) = (first.path, first.posted);
                self.post_last_dir = path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(PathBuf::from);
                self.post_last_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(str::to_owned);
                // A program went out: an earlier refusal no longer
                // describes the document's post (#265).
                self.post_refusal = None; self.clear_reason("Post warning");
                if !posted.bundle_files.is_empty() {
                    self.post_view = None;
                    *self.status = format!(
                        "Agie Wire EDM job prepared in {} ({} controller files, zero working steps)",
                        path.display(), posted.bundle_files.len()
                    );
                    if let Some(review) = posted.controller_review {
                        self.status.push_str(&format!(" — {review}"));
                    }
                    if let Some(note) = posted.not_judged {
                        self.warn_post(&note);
                    }
                    return;
                }
                *self.status = format!(
                    "posted {} op(s), {} lines in {} to {}",
                    posted.ops,
                    posted.lines,
                    posting::unit_word(self.units()),
                    path.display()
                );
                // A program the material sim refused to judge posts
                // only on its generator-time verdicts - and says so on
                // the status line, never silently.
                if let Some(line) = &posted.not_judged {
                    self.warn_post(line);
                }
                self.append_post_warnings(posted.warnings.iter().map(String::as_str));
                // The viewer shows what the gate just wrote - text and
                // positions from the same engine run, so highlighting a
                // line highlights the move that line posts.
                self.post_view = Some(PostView {
                    path,
                    program: posted.program,
                    line_pos: posted.line_pos,
                    open: true,
                    line: 0,
                    blocks: posted.blocks,
                    trace: false,
                    not_judged: posted.not_judged,
                });
            }
            // A refused post leaves any previous program (file and viewer)
            // exactly as it was - the gate writes nothing on refusal. The
            // reason also goes to its own window (#265), because the
            // status line is overwritten by the next click or command.
            Err(err) => {
                let reason = err.to_string();
                *self.status = camcraft_app::post_refusal_note::status_line(&reason);
                self.post_refusal = Some(crate::egui_app::post_refusal::PostRefusal::new(self, path, reason));
            }
        }
    }
}

/// Short human name for a file path, for status text.
fn file_label(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("model")
        .to_string()
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

/// A built-in theme name as the switcher shows it: a kit theme's own
/// name, else the name capitalised (#5964).
fn titled(s: &str) -> String {
    theme_files::named_label(s)
}
