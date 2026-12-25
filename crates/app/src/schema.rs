//! All Flecs component declarations live here (AGENTS.md layering rule).
//!
//! Provenance: our own domain model; no HSMWorks internals involved.
//!
//! Components are native Rust types owned by the ECS: `Vec`/`String` fields
//! are freed by flecs_ecs's registered drop hooks when an entity is deleted
//! or a component removed. Per-type arenas are a later (M4.3-era) perf
//! optimization, not current policy.

use flecs_ecs::prelude::*;

use crate::geometry::{IDENTITY_Q, Point3, Triangle};
use crate::operation::types::{AfterOperation, AreaControls, CoolantMode, GenStamp, GeoSel, OpParams, SrcRef};
use crate::stock::StockShape;
use crate::tools::Tool;

/// Human-unique name of a persistent entity. The project serializer and
/// name-based command lookup both key on this.
#[derive(Component, Debug)]
pub struct Name(pub String);

/// Rigid placement of a model entity: world position plus orientation as a
/// unit quaternion (x, y, z, w). The UI exposes yaw only for now; the data
/// model carries full orientation so stock/fixture alignment later is an
/// editor change, not a schema change. Write it through `model::set_transform`,
/// which guarantees the quaternion is unit.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Location {
    pub pos: Point3,
    pub rot: [f64; 4],
}

impl Default for Location {
    /// Manual: a derived `Default` would store the zero quaternion, which is
    /// not a rotation.
    fn default() -> Self {
        Location {
            pos: Point3::ZERO,
            rot: IDENTITY_Q,
        }
    }
}

/// Triangulated geometry of a model. Rust-owned storage: freed on delete.
#[derive(Component, Debug)]
pub struct Facets {
    pub tris: std::sync::Arc<[Triangle]>,
}

/// How many times geometry has landed on this model. M3.1's shape was `1` at import, `+1` per
/// `UpdateModel`; M5.3 A moved the increment into `model::set_facets`, so EVERY landing moves it - a
/// write can never leave a fresh-looking memo entry behind, because the memo key moves with the write.
/// Restore commands (`UpdateModel::invert`, the project loader) pin the counter back to a past value
/// while landing the exact bytes that value carried - the pairing the memo trusts. Staleness is still
/// derived from the stamp against the live facets, never from this counter (AGENTS.md: no stored stale
/// flags); the counter only says when a derived digest may be REUSED, not what is true. Entities
/// without the component read as revision 0, which is exactly what pre-v20 project files meant.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Revision(pub u64);

/// The newest derived geometry signature of a model, paired with the revision it describes (M5.3 A).
/// Valid exactly while `rev` is the live revision counter (which `set_facets` moves with every landing)
/// and gated on the facets still being mounted. Derived state, never a stored stale flag: correctness
/// is independent of hits (the FEATURES_CACHE law), and as a component it dies with the entity it
/// describes - no cache outlives its subject. Not serialized: a fresh world re-derives on first read.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeoSig {
    pub rev: u64,
    pub sig: u64,
}

/// Derived user-friendly feature name lookup table (#2403), paired with the
/// revision and facet allocation it describes. Valid only while `&Facets`
/// remains mounted at the same revision and allocation; derived only, never
/// serialized, dies with its entity.
#[derive(Component, Debug, Clone)]
pub struct FeatureNamesMemo {
    pub rev: u64,
    pub tris: std::sync::Weak<[Triangle]>,
    pub table: std::sync::Arc<crate::geometry::feature::FeatureNames>,
}

/// Why a STEP import kept a coarser mesh than `step::CHORD_CAP` (#4670).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoarseCause {
    /// Budget-limited or file tolerance; advising a larger STEP facet budget can help.
    #[default]
    General,
    /// A face hit the refinement evaluation cap (#1592); a larger facet budget does not help.
    EvalCap,
    /// A curved face could not be measured (#2733); a larger facet budget does not help.
    Unmeasured,
}

impl CoarseCause {
    #[must_use]
    pub fn is_default(&self) -> bool {
        matches!(self, Self::General)
    }
}

/// A model whose mesh stands for its curved surfaces more coarsely than
/// the STEP importer promises (#864): `chord_mm` is the chord error the
/// import actually kept, always above `step::CHORD_CAP`. Present ONLY on
/// such a model - one that met the promise and an STL or OBJ mesh carry
/// no component and read as full fidelity. A stock copied from such a
/// model carries it too (#1056: the same facets). A mesh of a project
/// saved before v59 with no recorded chord carries the sentinel
/// `model_fidelity::UNKNOWN_MM` (#1056: fidelity unknown, refused). Written by the import, update and
/// stock commands and the project loader, through `model_fidelity::set`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ReducedFidelity {
    pub chord_mm: f64,
    /// File tolerance alone caused this chord; false keeps the strict law.
    pub file_tolerance: bool,
    /// Why the STEP import kept a coarser mesh (#4670).
    pub cause: CoarseCause,
}

/// A person vouched for this model's mesh while it was of unknown fidelity
/// (#1339): `by` is who, `rev` the geometry revision the word was given
/// for. It speaks only while the model still has that revision and no
/// `ReducedFidelity` (`model_vouch::by_of`). Written by
/// `VouchModelFidelity`, its undo and the project loader, through
/// `model_vouch::set`.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct FidelityVouched {
    pub by: String,
    pub rev: u64,
}

/// The STEP facet budget a model's mesh was imported under, when it is not
/// the default (#1054; `step_budget::DEFAULT`). Absent on every model
/// imported at the default, on STL/OBJ meshes and on every model of a
/// project saved before it existed. Written by the import and update
/// commands and the project loader, through `model_fidelity::set_budget`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepBudget {
    pub facets: u64,
}

/// Raw STEP text preserved for models/fixtures imported from STEP (#744).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct StepSource(pub String);

/// The file a model was imported from and the SHA-256 of the bytes that
/// were read (#2463): a linked model. While the project is open, a new
/// hash of that file imports it again under the same name, as one undo
/// step; operations only go Stale. Absent: not linked.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct ModelSource {
    pub path: String,
    pub sha256: String,
    /// #3691: the folder that a relative `path` is read against. `None`
    /// is the folder of the open project file (#3686), which is what each
    /// loaded or new link means. A save into another folder writes the
    /// text again and records the folder here, so an undo, a redo or a
    /// save from another door (live MCP) reads the same file. Never saved:
    /// the project file holds the text, read against its own folder.
    pub base: Option<std::path::PathBuf>,
}

/// The hole of a model imported from a STEP closed shell that meshes open
/// (#1610), said in words: the model rides fidelity unknown
/// (`ReducedFidelity` at `model_fidelity::UNKNOWN_MM`) and every refusal
/// of it names this hole. Read only beside that sentinel. Written by the
/// import, update and delete commands and the project loader, through
/// `mesh_open::set`.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct MeshOpen {
    pub hole: String,
}

/// The closed solids of a model's facets (#917): index ranges, one per
/// solid, as the STEP reader gave them. Valid only at the `Revision` and
/// the facets it was landed with (`rev`, `len`); any other landing makes
/// it stale and every reader then reads the plain soup. Written by the
/// import, update and delete commands and the project loader, through
/// `mesh_solids::set`.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct SolidRanges {
    pub rev: u64,
    pub len: usize,
    pub ranges: std::sync::Arc<[std::ops::Range<usize>]>,
}

/// The SolidCraft source faces of a model's facets (#3915): the name of
/// each face of the design's body and the facets it became. Valid only at
/// the `Revision` and the facet count it was landed with (`rev`, `len`);
/// any other landing makes it stale. Saved under `source_faces`. Written by
/// the import, update and delete commands, read and written only through
/// `source_faces::{of, set}`.
#[derive(Component, Debug, Clone)]
pub struct SourceFaces {
    pub rev: u64,
    pub len: usize,
    pub record: std::sync::Arc<crate::geometry::source_faces::SourceFaces>,
}

/// The B-rep face table of a STEP model (#6594): valid at (`rev`, `len`) as `SourceFaces` is, saved under the optional project key `brep_faces`; read and written only through `brep_faces::{of, set}`.
#[derive(Component, Debug, Clone)]
pub struct BrepFaces { pub rev: u64, pub len: usize, pub table: std::sync::Arc<crate::geometry::brep_faces::BrepFaces>, /* read from a STEP file in this session, with its digest (S3a) */ pub read: Option<u64> }

/// The setup's raw material, stored as parameters (`stock` module). Only
/// `SetStock` writes it, and it always sits on the entity named `STOCK_NAME`,
/// whose `Facets` mirror the meshed shape (render and pick need no special
/// stock paths, only the kind test).
#[derive(Component, Debug)]
pub struct StockDef {
    pub shape: StockShape,
}

/// #1094: the user said the from-model stock's source model is raw stock
/// only - a casting or blank, not the finished part - so the program
/// verdict does not judge it. Rides the stock entity; `source` is the
/// model it was said of, honoured only while the stock is still a copy of
/// that model AND while the model's geometry still carries `print`, the
/// fingerprint taken when the mark was set (third review: the mark is
/// self-validating where it takes effect). Absent (the default, every
/// older file) judges it. Only `SetStockSourceOnly` and the project
/// loader write it.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct StockSourceOnly {
    pub source: String,
    pub print: GeomPrint,
    /// Per-session acknowledgement to report unchanged deficits in
    /// this incoming stock separately. Opening a project clears it.
    pub incoming_stock_print: Option<GeomPrint>,
}

/// Tag on a setup's stock entity created by cloning a datum (`CreateSetup`)
/// before any explicit `SetStock` on that setup (#7741). An un-edited clone
/// is not treated as an explicitly declared stock under `StockSource::FromPrevious`.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct CopiedStock;

/// #2015: the workpiece material a setup's stock states. Rides the stock
/// entity; absent (every older file) states none, and the document's
/// material speaks for the setup. It picks the tool cutting-data row the
/// setup's operations are seeded from. Only `SetStockMaterial`, the
/// project loader and the stock's delete/undo write it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StockMaterial(pub crate::tools::WorkMaterial);

/// A model's geometry as the program verdict reads it (#1094,
/// `stock_print`): its facet count and two independent 64-bit hashes over
/// every vertex coordinate's bits (local frame) and its placement's bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeomPrint {
    pub facets: u64,
    pub hash: [u64; 2],
}

/// The memo of a model's facet hashes (`stock_print`), valid while `rev`,
/// `ptr` and `len` still describe the mounted facets - a 200k-facet model
/// is hashed once per revision, not once per verdict. Derived, never
/// serialized; dies with its entity.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeomPrintMemo {
    pub rev: u64,
    pub ptr: usize,
    pub len: usize,
    pub hash: [u64; 2],
}

/// A DXF profile placed on the stock of a setup (#1862, `crate::sketch`):
/// 2D reference geometry for cutting, not a model. It never has `Facets`,
/// so no 3D solid tool reads it as a mesh, and `model::is_model` is false
/// for it. `setup` follows the declared-vs-effective law of
/// `Operation::setup`. The entity's `Location` is not a world placement:
/// it is relative to the top face of the setup's stock, at the stock
/// origin (`sketch::face_frame`), with Z 0 and a turn about the face
/// normal only. `data` holds the primitives in mm, the layer names, the
/// source units, the join tolerance, the chains and the import summary;
/// it is shared (`Arc`) and freed when the last holder goes. Written only
/// by `ImportDxf`, `InsertText` (#2679: typed text as engraving strokes),
/// `MoveSketch`, `CreateSketchRecipe` and `EditSketchRecipe` (#3194),
/// `MoveChainsToLayer` and `SplitSketch` (#4581), `DeleteEntity` and the
/// project loader. `recipe` is the shape a
/// recipe profile was made from; `data` is always that recipe's outline.
/// A drawing or a text has no recipe.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Sketch {
    pub setup: Option<String>,
    pub data: std::sync::Arc<crate::sketch_data::SketchData>,
    pub recipe: Option<crate::sketch_recipe::SketchRecipe>,
}

/// Unit tag marking an entity as a work coordinate system origin: a
/// setup's one WCS (#342), named by `SetupDef::wcs` (`G54` for a document
/// without setups), its `Location` the transform; there is no payload to
/// drift. The NAME is not the G-word - that is the setup's label
/// (`SetupDef::work_offset`). Never has facets.
#[derive(Component, Debug)]
pub struct Wcs;

/// #1720: the axes of a WCS that run reversed (X+ becomes X-), in X, Y,
/// Z order. Rides the `Wcs` entity beside its `Location`: a unit
/// quaternion cannot hold a mirror. Absent is no flip (every older
/// file); written only through `SetWcsFlip`, the project loader and the
/// undo of a delete (`setup_wcs_flip::set`). The post mirrors a flipped
/// X or Y into the program (#1649) and refuses a flipped Z by name.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WcsFlip(pub [bool; 3]);

/// A cutting tool definition, on the entity named by the catalog or the
/// user. Tools never have facets; operations and the verifier read their
/// numbers through `model::tool_of`.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct ToolDef {
    pub tool: Tool,
    /// The controller's number for this tool (#221, #2442): what the post writes
    /// as `T..` / `H..`, matching the machine's tool table. Assigned on add /
    /// import to the lowest unused number in `1-99999` and frozen at legacy
    /// list position on pre-#2442 load; changed only through `SetToolNumber`.
    pub number: Option<u32>,
}

/// Signals writes to the tool picker inputs. The observers start on first
/// use; neither the counters nor the observers are saved.
#[derive(Component, Clone, Default)]
pub struct ToolPickerRevisions {
    pub(crate) tools: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub(crate) machines: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

/// The cached first-traverse warnings of one revision, keyed by the
/// operation, its path signature and the digest of the mounted post script
/// (#8490).
pub(crate) type FirstTraverseSlots =
    std::sync::Mutex<(u64, std::collections::HashMap<(u64, u64, Option<[u8; 32]>), std::sync::Arc<Vec<crate::verify::Warning>>>)>;

/// Revision-keyed cache of live first-traverse clearance warnings (#5886),
/// shared across UI frames so unchanged frames do not clone meshes.
#[derive(Component, Clone, Default)]
pub struct FirstTraverseCache {
    pub(crate) rev: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub(crate) slots: std::sync::Arc<FirstTraverseSlots>,
}

/// A tool's modelled body (#368): a holder or assembly mesh (a vendor
/// STEP, an STL) placed in the tool's frame, and what the judging laws
/// read off it, derived from those facets at landing and never stored
/// apart from them. A milling tool's frame is the spindle's (tip at the
/// origin, axis +Z toward the spindle; its revolved envelope); a lathe
/// steel's is the turning tool frame (#369: tip at the origin, +x away
/// from the spindle axis, +z along it; its clearance bands) - see
/// [`crate::tool_body::BodyFrame`]. A tool without one judges its
/// `holder_d`/`holder_len` cylinder, as always. Written only through
/// `SetToolBody` (`crate::tool_body`).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct ToolBody {
    /// Where the mesh came from (a file name), for display only.
    pub source: String,
    /// The placed facets, in the frame `frame` names.
    pub facets: std::sync::Arc<[Triangle]>,
    /// The drawn outline when the body is a spun profile (#93): the
    /// facets are its revolve and the spindle frame's `profile` its exact
    /// bands. `None` for an imported mesh (and every lathe-frame body).
    pub spun: Option<camcraft_tools::spun::SpunProfile>,
    /// The frame, the placement it landed with, and the derived read.
    pub frame: crate::tool_body::BodyFrame,
    /// #828: the holder is ASSUMED - a machine's `tooling.default_holder`
    /// landed on a new tool, not a holder the user picked. Judged no
    /// smaller than the tool's stand-in holder cylinder anywhere
    /// (`HolderProfile::floored`, in `tool_body::judged`). `false` for
    /// every body the user lands, and for every older file's.
    pub machine_default: bool,
    /// #2016: the library entry this holder IS, with the two lengths
    /// that place it. The outline, facets and bands above are then
    /// that entry's, drawn by `tool_body::build_library` and by nothing
    /// else, and the file stores this reference in their place. `None`
    /// for a custom holder: a drawn profile, a mesh, a lathe body.
    pub library: Option<camcraft_tools::holder_library::HolderRef>,
    /// #361 / #1040: individual modular pieces (head, adapter, clamping
    /// unit) with their tool-frame facets and coordinate systems. For
    /// single-body imports holds piece 0; empty only for drawn spun profiles.
    pub pieces: Vec<crate::tool_body_assembly::BodyPiece>,
}

/// #93 slice 2: a milling tool's own drawn cutter, neck and shank
/// outline (`SetToolCutter`, `crate::tool_cutter`). It agrees with the
/// tool's numbers by law (`cutter_profile::check`); no generator reads
/// it, and the stack laws and simulation read only its neck where it is
/// narrower than the stated shank (#852, `tool_cutter::neck_of`).
/// Absent = drawn from the numbers.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct ToolCutter {
    pub spun: camcraft_tools::spun::SpunProfile,
}

impl ToolBody {
    /// The revolved envelope of a milling (spindle-frame) body.
    #[must_use]
    pub fn profile(&self) -> Option<&camcraft_tools::holder_profile::HolderProfile> {
        match &self.frame {
            crate::tool_body::BodyFrame::Spindle { profile, .. } => Some(profile),
            crate::tool_body::BodyFrame::Lathe { .. } => None,
        }
    }
}

/// #3644: one shared tool component of the document: the catalog fact
/// (`ToolComponent`, checked when made) and where its ports, cutting
/// point and body sit (`ComponentGeometry`). Not a component itself: the
/// rows of [`DocumentComponents`].
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentComponent {
    pub component: camcraft_tools::component::ToolComponent,
    pub geometry: camcraft_tools::component_geometry::ComponentGeometry,
    /// #3645: the user library copy this row was taken from, if any.
    /// The row itself is what the document judges and posts; the link
    /// only lets the sync status compare it with the library.
    pub library_ref: Option<LibraryRef>,
    /// #3646: the catalog facts of a multi-seat cutter body (`DC`,
    /// `KAPR`, `APMX`, centre cutting, seat count). Only on a tool item;
    /// a tool whose insert sits on such a body takes its whole milling
    /// record from it.
    pub milling: Option<camcraft_tools::milling_cutter::MillingBody>,
    /// #3646: an insert's own tool material and cutting rows. Only on
    /// an insert; each tool that cuts with it takes them.
    pub running: Option<InsertRunning>,
    /// #3643: a lathe component's body (boxes or facets in its own
    /// frame) for a turning stack. A spindle stack refuses a row that
    /// has one by name; it is never dropped in silence.
    pub lathe_body: Option<camcraft_tools::lathe_assembly::LatheBody>,
    /// #3643: the mesh file the row's body was read from. The body itself
    /// is in `geometry` (spindle) or `lathe_body` (lathe); this record
    /// only says where it came from, and holds while those are unchanged.
    pub mesh: Option<ComponentMesh>,
}

impl DocumentComponent {
    /// A row with no library link, no cutter facts, no running data, no
    /// lathe body and no mesh record.
    #[must_use]
    pub fn new(
        component: camcraft_tools::component::ToolComponent,
        geometry: camcraft_tools::component_geometry::ComponentGeometry,
    ) -> Self {
        Self { component, geometry, library_ref: None, milling: None, running: None, lathe_body: None, mesh: None }
    }
}

/// #3643: where a component's body came from: the mesh file's name (for
/// display only; the file is not read again) and the frames the user
/// stored for an STL or OBJ (none for a STEP, which states its own).
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentMesh {
    pub source: String,
    pub frames: Vec<(String, camcraft_tools::frame::Frame)>,
}

/// #3645: a document component's link to the user component library:
/// the library id and the content hash of the copy that was taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryRef {
    pub id: String,
    pub content_hash: String,
}

/// #3646: what an insert gives each tool that cuts with it, over the
/// tool's own running data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InsertRunning {
    pub tool_material: Option<camcraft_tools::cutting::ToolMaterial>,
    /// #6120: insert grade (kept separate from the cutter body material).
    pub insert_grade: Option<String>,
    pub cutting: Vec<camcraft_tools::cutting_rows::CuttingRow>,
}

/// #3644: the document's component table, one row for each id (the
/// singleton). Written only through the component commands
/// (`crate::commands::tool_assembly`) and the project loader.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct DocumentComponents(pub Vec<DocumentComponent>);

/// #3644: one node of a tool's component stack: the id of a row of
/// [`DocumentComponents`] and how it sits on its parent (`None`: the
/// root, on the spindle).
#[derive(Debug, Clone, PartialEq)]
pub struct AssemblyLink {
    pub component: String,
    pub mount: Option<camcraft_tools::tool_assembly::Mount>,
}

/// #3644: the component stack a tool is built from. The tool's
/// `ToolDef` and `ToolBody` are derived from it by `SetToolAssembly` and
/// `EditDocumentComponent`, in the same undo step, never apart.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct ToolAssembly(pub Vec<AssemblyLink>);

/// One machine setup (M3.2 stage A): the named context that says WHICH
/// raw material and WHICH work coordinate system an operation is
/// machined against. The strings are entity NAMES, resolved through
/// [`crate::setup`] - the first setup of a pre-M3.2 document points at
/// the legacy global names (`STOCK_NAME`, `G54`) so nothing is renamed
/// when setups arrive.
/// `wcs` names the setup's ONE work coordinate system (#342): one origin
/// per setup, never a list of slots. An empty name, or one naming an
/// entity that does not exist yet, means "this setup's WCS is not placed"
/// (it sits at the origin). `datum_from` records the setup whose stock
/// and WCS a new setup was cloned from - provenance for the sheet, inert
/// for every stamp (the clones themselves carry the data).
/// `work_offset` is only the setup's post LABEL (#196, #342, #931): the
/// 0-based pick of the work offset the post writes for this setup's WCS
/// (offset `pick + 1`; the setup's post names it and bounds it). It
/// selects no stored origin - changing it moves nothing. `None` - the
/// default - is offset 1 ([`crate::setup::wcs_slot`]).
/// Written only by `SetSetupWorkOffset` and the loader's migrations.
/// `part_alignment` (#326) is how the PART sits in this setup: the rigid
/// transform from the document frame into the setup frame (which face
/// is on the table, which edge runs along X). The stock, the WCS and
/// the fixtures of the setup are placed in that frame already; only the
/// parts read through it (`setup_align`). `None` - the default - is "as
/// modelled", exactly the pre-#326 behaviour. Never `Some(identity)`.
/// Written only by `AlignPartToSetup`, `CreateSetup` (a datum transfer
/// carries it) and the project loader.
/// `machine` and `post` (#343) are the setup's OWN machine and post:
/// `None` - the default, and every file before v55 - follows the
/// document's (`MachineDef` / `PostRef` singletons), so an untouched
/// document mounts and posts exactly as before. Read through
/// [`crate::setup_mount`]; written only by `SetSetupMachine` /
/// `SetSetupPost` and the project loader.
/// `relative_to` (#316) names the setup this one is placed RELATIVE to
/// (a re-clamp of it: flipped, turned). The relation itself is not
/// stored - it is `part_alignment` read against the other setup's
/// ([`crate::setup_relative::transform_between`]); the link only makes
/// a later change of that setup's alignment carry into this one. `None`,
/// the default and every file before v56, links nothing. Written only by
/// `SetSetupRelative` and the project loader.
/// `stock_source` (#320) is where the setup's stock comes from: its own,
/// or what the setup before it leaves. `None`, the default and every
/// file before v57, reads as #317's implicit rule
/// ([`crate::setup_stock::implicit`]). Written only by
/// `SetSetupStockSource` and the project loader.
/// `post_options` (#389) is the setup's own post options; `None`, the
/// default and every earlier file, follows the document's `PostOptions`.
/// Written only by `SetSetupPostOptions` and the project loader.
/// `nose_to_axis` (#821) is the setup's stated spindle-nose-to-rotary-
/// centerline figure, mm, for a rotary raised by a stack (a subplate on a
/// fixture plate): it wins over the machine file's, less any stack
/// (`crate::rotary_stack`). `None`, the default and every earlier file,
/// states none. Written only by `SetSetupNoseToAxis`, the datum transfer
/// and the project loader.
/// `workholding_max_rpm` (#1031) is the rated maximum rpm of the chuck
/// or collet the setup holds the work in; `None`, the default and every
/// earlier file, states none. Read through [`crate::setup_workholding`];
/// written only by `SetSetupWorkholdingRpm` and the project loader.
/// `sheet_job` (#3070) is the guided sheet job's answers (size, Z zero,
/// through-cut allowance, XY zero, clamp clearance); `None`, the default
/// and every earlier file, states none. Read through [`crate::sheet_job`];
/// written only by `SetSheetJob` and the project loader.
/// `part_in_spindle` (#3406) is a mill setup's part-in-spindle mode: the
/// mill spindle holds the stock, and lathe tools stand on the table at
/// their own work offsets. `None`, the default and every earlier file,
/// states none. Read through [`crate::part_in_spindle`]; written only by
/// `SetPartInSpindle`, `SetTableStation` and the project loader.
/// `trunnion_pivot` and `work_datum` (#3592) are the setup's trunnion
/// mount: where the AC trunnion's `A` pivot stands on the table for this
/// setup (machine coordinates, mm; it wins over the machine file's
/// `A.pivot`), and the point the work offset is set on. `None`, the
/// default and every earlier file, states none: the machine file's pivot,
/// the datum on the `C` platter centre. Read through
/// [`crate::setup_trunnion`]; written only by `SetSetupTrunnion`, the
/// datum transfer and the project loader.
/// `wcs_from_pivot` (#5455) is the setup's WCS origin from the point its
/// work-turning rotary pivots about (a point of the rotary line; for two
/// rotaries, where their lines meet), mm along the document axes: the
/// swing clauses measure the sweep from `origin - wcs_from_pivot`.
/// `None`, the default and every earlier file, states none: the clauses
/// read the WCS origin as the pivot, and the post says so. Read through
/// [`crate::posting::swing_pivot`]; written only by
/// `SetSetupWcsFromPivot`, `SetWcsOrigin` (which restates it by the
/// origin's move, so the pivot stays put) and the project loader.
/// `order` (#3447) is the setup's place in the program: `CreateSetup`
/// writes the next number, so a setup added later posts later whatever
/// its name. `None`, every earlier file, sorts first and by name
/// ([`crate::setup::setups`]). Written only by `CreateSetup`,
/// `ReorderSetup` (#3484) and the project loader.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct SetupDef {
    pub stock: String,
    pub wcs: String,
    pub datum_from: String,
    pub work_offset: Option<usize>,
    pub part_alignment: Option<Location>,
    pub machine: Option<MachineDef>,
    pub post: Option<PostRef>,
    /// #6542: who chose `post` (`Default` for every earlier file with a built-in post).
    pub post_source: crate::post_source::PostSource,
    pub relative_to: Option<String>,
    pub stock_source: Option<crate::setup_stock::StockSource>,
    pub post_options: Option<PostOptions>,
    pub post_properties: Option<PostScriptOptions>,
    pub nose_to_axis: Option<f64>,
    pub workholding_max_rpm: Option<f64>,
    pub sheet_job: Option<crate::sheet_job::SheetJob>,
    pub part_in_spindle: Option<crate::part_in_spindle::PartInSpindle>,
    pub trunnion_pivot: Option<[f64; 3]>,
    pub work_datum: Option<crate::setup_trunnion::WorkDatum>,
    pub wcs_from_pivot: Option<[f64; 3]>,
    pub order: Option<u32>,
}

/// The M3.2 stage B marker turning a model entity into a FIXTURE: the
/// solid clamps, sits on, or stands beside the stock, and collision-
/// checks every path in its setup context (M3.2 stage B). There is no
/// synthetic fixture geometry in this program - a fixture is an
/// ordinary named model (its facets are whatever STEP the user loaded),
/// wearing this tag; `setup` follows the declared-vs-effective law of
/// `Operation::setup`. Moving a fixture IS moving a model (the same
/// `Location`), so only the binding rides here. The machine's table is
/// NOT one of these - it is derived from the `.mch` on demand
/// (`fixture::boxes_for`), which is why this component names no kind.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct FixtureDef {
    pub setup: Option<String>,
    /// The workholding stands still while a rotary turns the part (a
    /// table, a tailstock) and is judged in the machine frame; false -
    /// the default, every pre-M13.8 file - turns with it (a chuck) and
    /// is judged in the path's own frame.
    pub fixed: bool,
    /// A built-in vise's parameters (#788): its facets were generated
    /// from these, so the jaw opening can be edited and regenerated.
    /// `None` - every imported fixture - is plain steel.
    pub vise: Option<crate::vise::ViseParams>,
    /// Fixture plates (#819): this fixture IS a plate (its hole grid),
    /// and/or stands ON one at a named location. Default: neither.
    pub plate: crate::plate::PlateLink,
    /// A mod-vise jaw block's parameters (#820): its facets were
    /// generated from these. `None` - every other fixture.
    pub mod_jaw: Option<crate::modvise::JawParams>,
    /// A built-in accessory's parameters (#789: parallels, blocks, a
    /// strap clamp, a soft jaw); `None` - not one.
    pub accessory: Option<crate::accessory::Accessory>,
    /// #744: the editable 2D profile. #8329: the user's word that the gap under this fixture is right. #8305: the user's word that the part hangs in the jaws.
    pub profile: Option<crate::fixture_profile::FixtureProfile>, pub gap_word: Option<crate::fixture_stack::GapWord>, pub hangs: Option<crate::seat_check::Hang>,
}

/// The document's active setup, stored as a flecs singleton like `Units`:
/// the context NEW furniture and NEW operations join, never a browser
/// row and never a saved entity. `None` means no explicit choice, which
/// reads as the first setup by name (the implicit-setup law, M3.2 A) -
/// so a document that never touches setups behaves exactly as it did.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct ActiveSetup(pub Option<String>);

/// A machining operation's definition: which tool, which geometry source
/// (by name), the parameters, and the stamp of the world state the last
/// successful generation saw (`None` until `GenerateOperation` runs).
/// Status is derived from `stamp` vs the live world - nothing here stores
/// "stale". (`gen` would be the obvious name, but it is a reserved keyword
/// in this Rust edition.)
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Operation {
    pub tool: String,
    pub src: SrcRef,
    pub params: OpParams,
    pub stamp: Option<GenStamp>,
    /// The setup this operation machines against (M3.2 stage A). `None`
    /// is not "no setup" - it means "the first setup by name", which in
    /// a document with no setups at all is exactly the old global
    /// behavior (the implicit-setup law).
    pub setup: Option<String>,
    /// The area controls (M11.5): how far past - or short of - the
    /// selection the tool may go. Default is the identity.
    pub area: AreaControls,
    /// The cutting fluid the post switches on for this operation
    /// (#112). Flood by default - what every post emitted before.
    pub coolant: CoolantMode,
    /// What the machine does once this operation is done (#110):
    /// carry on by default - what every post emitted before.
    pub after: AfterOperation,
    /// Left out of the posted program (#110), toolpath and all kept:
    /// the post (and the program sim that judges it) skip it; it still
    /// generates, and un-suppressing restores it as it was.
    pub suppressed: bool,
    /// Optional per-operation spindle speed override in rpm (#5172).
    /// `None` uses the mounted tool's `Tool::rpm` (byte-identical to
    /// existing documents).
    pub spindle_rpm: Option<f64>,
}

/// Why the last generation of an operation failed (#4480). Written only by
/// the `RecordGenerationFailure` command; a successful `GenerateOperation`
/// removes it. The old cache (if any) stays for reference, but the post
/// refuses the operation while the record applies. The record applies only
/// while the live inputs still have its stamp (see `operation::failure`).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct GenFailure {
    /// The stamp of the inputs that the failed run read; inputs that cannot be stamped get no record.
    pub stamp: GenStamp,
    /// The refusal, in the generator's words.
    pub message: String,
    /// The spot that the refusal names, world coordinates, if any.
    pub at: Option<[f64; 3]>,
    /// The program ahead was not ready (previous-operations rest mode): the record applies
    /// only while that stays true, so a repair of the operation ahead ends it.
    pub ahead: bool,
    /// The row label of the page field that the refusal names, if any (#6442); shared, so a clone does not allocate.
    pub field: Option<std::sync::Arc<str>>,
}

/// User-facing operation label, explicit position within its setup, and
/// un-carriable migration notes requiring review (#1517).
/// The entity's `Name` remains a stable key for commands and undo history.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct OperationMeta {
    pub label: Option<String>,
    pub order: Option<u32>,
    pub needs_review: Vec<String>,
    /// True only for the leading operation created by
    /// `SetSetupProbeWorkOffset` (#6645), so user-created `Probe` ops
    /// are never claimed, blocked, or deleted by the setup toggle.
    pub setup_work_offset_probe: bool,
}

/// A standalone Pause or Home entry in the operation list (#155): an
/// after-action with no tool and no toolpath, placed between operations
/// by the same `OperationMeta::order` its siblings use. It is not an
/// `Operation`, so every program walk that needs a tool or a toolpath
/// (`setup::operation_order` and all who walk it) never sees it; the
/// post folds it into the gap it stands in (`program_entry`).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct ProgramEntry {
    /// What the machine does here - never `AfterOperation::None`.
    pub action: AfterOperation,
    /// The setup it stands in, the `Operation::setup` law.
    pub setup: Option<String>,
    /// Left out of the posted program, like a suppressed operation.
    pub suppressed: bool,
}

/// How a pattern folder (#3012) puts its copies in the program.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PatternOrder {
    /// Each member operation cuts every enabled copy in one section,
    /// so its tool changes once.
    #[default]
    ByTool,
    /// Every member operation cuts one copy, then the next copy.
    ByPart,
}

/// The copies of a pattern folder (#3012). Directions are unit vectors
/// in the XY plane of the setup's WCS; spacings are millimetres. Copy 1
/// is the members' own place.
#[derive(Debug, Clone, PartialEq)]
pub enum PatternKind {
    Linear { dir: [f64; 3], count: u32, spacing: f64 },
    Grid { dir1: [f64; 3], count1: u32, spacing1: f64, dir2: [f64; 3], count2: u32, spacing2: f64 },
}

/// A pattern folder (#3012): member operations of one setup, posted again at each enabled copy,
/// all in the setup's WCS. Like a `ProgramEntry` it is not an `Operation` and takes its row
/// by `OperationMeta::order`; its members stand directly after it.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct PatternDef {
    /// The setup it stands in, the `Operation::setup` law.
    pub setup: Option<String>,
    /// Suppressed: no copies; the members post once, as plain operations.
    pub suppressed: bool,
    pub order_mode: PatternOrder,
    pub kind: PatternKind,
    /// Member operation keys, in folder order.
    pub members: Vec<String>,
    /// 1-based copy numbers left out of the program.
    pub disabled_instances: Vec<u32>,
    pub turn: Option<crate::pattern_folder::PatternTurn>, // #8412: the part turned under the directions
}

/// Persistent organisation for ordinary part models. The entity's [`Name`]
/// is the stable key; the label and member list are document data, not CAM
/// geometry. A group has one membership owner and no transform of its own.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct ModelGroupDef {
    /// User-facing Browser label.
    pub label: String,
    /// Stable display position among model groups.
    pub order: u32,
    /// Member model keys, in Browser order.
    pub members: Vec<String>,
}

/// A named pick list of the document (#5985), shared by reference. The
/// entity's [`Name`] is the stable key `GeometryN`; the label is what a
/// person sees. It belongs to the document, not to a setup, and has no
/// type: each operation's kind decides what the picks mean.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct GeometryDef {
    /// User-facing label, unique among geometries.
    pub label: String,
    /// Stable display position among geometries.
    pub order: u32,
    /// The picks, never empty, without repeats.
    pub items: Vec<GeoSel>,
}

#[path = "schema_toolpath.rs"]
mod toolpath;
pub use toolpath::Toolpath;

/// The document's display unit, stored as a flecs singleton (M1.1): on
/// the world, not on any entity - so it can never leak into a browser
/// row, a name lookup, or the saved entity list. Millimeters until a
/// `SetUnits` command or a v8 project file says otherwise; every stored
/// number stays millimeters whatever this says (see `units` module law).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Units(pub crate::geometry::units::Unit);

/// The machine this document posts to (M2.3 stage C), stored as a flecs
/// singleton like `Units`: setup furniture, never a browser row, a name
/// lookup, or a saved entity. `machine: None` means no definition was
/// loaded and the limit checker checks nothing; `path` names the `.mch`
/// it was read from (empty when not read from disk) for display only.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct MachineDef {
    pub path: String,
    pub machine: Option<crate::machine::def::Machine>,
}

pub use crate::post_source::PostRef; // moved with its source record (#6542)

/// Per-post declared script option overrides (`declaredOptions`), keyed by
/// canonical post key (`builtin:<Name>` or `file:<Path>`). Empty maps are pruned
/// so untouched documents store zero extra keys.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct PostScriptOptions {
    pub by_post: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<String, crate::post::options::OptionValue>,
    >,
}

static EMPTY_SCRIPT_OPTIONS: std::sync::LazyLock<
    std::collections::BTreeMap<String, crate::post::options::OptionValue>,
> = std::sync::LazyLock::new(std::collections::BTreeMap::new);

impl PostScriptOptions {
    /// True when every post entry is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_post.values().all(std::collections::BTreeMap::is_empty)
    }

    /// Borrow the overrides map for `key`, or an empty map when none are set.
    #[must_use]
    pub fn for_post(
        &self,
        key: &str,
    ) -> &std::collections::BTreeMap<String, crate::post::options::OptionValue> {
        self.by_post.get(key).unwrap_or(&EMPTY_SCRIPT_OPTIONS)
    }

    /// Replace overrides for `key`, removing the entry when empty.
    pub fn set_for_post(
        &mut self,
        key: &str,
        overrides: std::collections::BTreeMap<String, crate::post::options::OptionValue>,
    ) {
        if overrides.is_empty() {
            self.by_post.remove(key);
        } else {
            self.by_post.insert(key.to_owned(), overrides);
        }
    }

    /// Remove empty per-post maps, and move a hidden alias key to the key
    /// of the registry name it selects (#3537); an entry already under
    /// the registry name wins.
    pub fn normalize(&mut self) {
        self.by_post.retain(|_, v| !v.is_empty());
        let aliased: Vec<String> = self
            .by_post
            .keys()
            .filter(|k| crate::posting::aliases::current_key(k) != **k)
            .cloned()
            .collect();
        for old in aliased {
            if let Some(v) = self.by_post.remove(&old) {
                self.by_post.entry(crate::posting::aliases::current_key(&old)).or_insert(v);
            }
        }
    }
}

/// The user's choices for the document's post (issue #34), a flecs
/// singleton beside `PostRef`: setup furniture, moved only by
/// `SetPostOptions` (undoable) or a document load. A script reads the
/// ones it knows from its `postOptions` global and ignores the rest;
/// the default is every post's own default, so a document that never
/// chose writes no key. `skip_stops` (#110) posts the program without
/// any operation's after-action (no M0 / M1, no trips home) - a
/// debugged program runs straight through, the ops keep their choices.
/// `per_op` (#111) is the Output choice: off (the default) posts one
/// combined program, on writes one standalone program per operation.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PostOptions {
    /// How a lathe post writes a thread (Fanuc Lathe: G32 passes, the
    /// default, or the two-block G76 cycle from the thread record).
    pub threading: ThreadingOutput,
    /// Post without any operation's stop or trip home (#110).
    pub skip_stops: bool,
    /// One standalone program per operation (#111).
    pub per_op: bool,
    /// Per-operation smoothing (#616): off (the default) posts no
    /// smoothing words; on, each op asks its tolerance and the dialect
    /// writes its control's mode (G64 P, G5.1, G187, CYCLE832, CYCL
    /// DEF 32), reset at the op's end. Opt-in because several controls
    /// need an option for it (Fanuc's AI contour control).
    pub smoothing: bool,
    /// The length unit the control is left in after the program (#596).
    pub end_units: EndUnits,
    /// Explain G-code (#1386): off (the default) posts no explanations;
    /// on, a post that declares `explains` appends a short comment to
    /// each block saying what its words do, and one that does not is
    /// refused by name.
    pub explain: bool,
    /// What the post does where the program moves from one setup to the
    /// next (#1532): pause for the operator (the default), an optional
    /// stop, run straight on, or write one file per setup.
    pub between_setups: BetweenSetups,
    /// How a Z-rotated work offset is expressed at post (#760):
    /// `Bake` (the default) posts Setup/table XY coordinates relative to
    /// the work offset origin, without controller rotation. Do not enter
    /// a rotation on the control. `Control` transforms coordinates into
    /// the rotated WCS frame and emits `G68 X0. Y0. R` or `ROT RPL=` when
    /// both machine and post script declare support.
    pub wcs_rotation: WcsRotationOutput,
}

/// How a Z-rotated work offset posts (#760).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WcsRotationOutput {
    /// Post Setup/table XY relative to the origin, without controller rotation.
    /// Do not enter a rotation on the control.
    #[default]
    Bake,
    /// Transform into WCS coordinates and emit controller rotation (`G68` / `ROT`).
    Control,
}

impl WcsRotationOutput {
    pub const ALL: [Self; 2] = [Self::Bake, Self::Control];

    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Bake => "bake",
            Self::Control => "control",
        }
    }

    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.word() == word)
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Bake => "Bake into XY (table coordinates)",
            Self::Control => "Control rotation (G68 / ROT)",
        }
    }
}

/// The between-setups choice of [`PostOptions`] (#1532). A setup is a
/// new clamping (the part flipped, re-clamped, moved to another vise),
/// so a program that runs from one setup's last cut into the next
/// setup's first with no pause cuts a part nobody has re-clamped. The
/// default therefore pauses; running straight on is the user's explicit
/// choice (several vises on one table, each its own work offset).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BetweenSetups {
    /// A program stop (M0) after each setup's last operation, with a
    /// comment naming the next setup.
    #[default]
    Pause,
    /// An optional stop (M1) there instead.
    OptionalStop,
    /// No stop: the program runs on into the next setup (the behaviour
    /// of every post before #1532).
    Continue,
    /// One file per setup, each a whole program of its own.
    FilePerSetup,
}

impl BetweenSetups {
    /// Every choice, in the order the post page lists them.
    pub const ALL: [BetweenSetups; 4] = [Self::Pause, Self::OptionalStop, Self::Continue, Self::FilePerSetup];

    /// The project file's and MCP's word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::OptionalStop => "optional-stop",
            Self::Continue => "continue",
            Self::FilePerSetup => "file-per-setup",
        }
    }

    /// The choice a word names; `None` for a word that names none.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.word() == word)
    }

    /// The post page's words.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Pause => "Pause (M0)",
            Self::OptionalStop => "Optional stop (M1)",
            Self::Continue => "Run straight on",
            Self::FilePerSetup => "One file per setup",
        }
    }
}

/// The document's program identity (#258), a flecs singleton beside
/// `PostOptions`: the program number a numbering dialect writes as its
/// O-word and the program comment (a header comment; the program's
/// name on the Heidenhain ISO and SINUMERIK posts, not on Klartext). Moved only by `SetProgramInfo`
/// (undoable, validated at creation) or a document load. `None` is "not
/// stated": every post then writes exactly what it wrote before #258
/// (O0001 and the machine's name), so the default changes no program.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramInfo {
    /// The program number, 1..=9999 when stated.
    pub number: Option<u32>,
    /// The program comment / name, non-empty when stated.
    pub comment: Option<String>,
}

/// Document work-offset pick when no setup is declared (#6132; 0-based, `None` = offset 1).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DocumentWorkOffset(pub Option<usize>);

#[path = "schema_post_enums.rs"]
mod post_enums;
pub use post_enums::{EndUnits, ThreadingOutput};

/// Which theme the user wears (M6.1 C). Since #877 a user preference,
/// not a document setting: `app::prefs` keeps it per user, no project
/// file carries it, and since #6893 no world holds it (the session's
/// `app::prefs::SessionPrefs` does). `Dark` is the default; `Named` addresses a built-in theme BY NAME (names survive growth,
/// indices don't); `File` names the user's `.json` theme by path. A pick
/// is validated before it is set (`commands::check_theme`, plus the ui
/// seam's JSON parse); a stored `File` reads as written and refuses by
/// name at apply time, never silently swapping back to the default.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum ThemeRef {
    #[default]
    Dark,
    Named(String),
    File(String),
}

/// The colour-vision remap the viewer wears (M13.4), kept per user with
/// the theme (`app::prefs`, #877) and, since #6893, per session in
/// `app::prefs::SessionPrefs` - not a component. `Off` is the
/// default and changes nothing on screen. Like `ThemeRef` it is a VIEW
/// preference, not a document setting: a deficiency belongs
/// to the person at the screen, not to the part - a protan's document
/// opened by a colleague must not wear the protan palette - so the
/// project file never carries it and opening a document leaves it as
/// it was (the session outlives the documents it shows).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ColorVision {
    #[default]
    Off,
    /// Protanopia: the long-wavelength (L) cones absent.
    Protan,
    /// Deuteranopia: the medium-wavelength (M) cones absent.
    Deutan,
    /// Tritanopia: the short-wavelength (S) cones absent.
    Tritan,
}

#[path = "schema_color_vision.rs"]
mod color_vision;

/// The document's workpiece material (M13.2), a flecs singleton set
/// by `SetWorkMaterial` and saved with the project. `None` (and an
/// absent singleton) states no material: nothing is suggested for it
/// and no power estimate is claimed against it.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkMaterialDef(pub Option<crate::tools::WorkMaterial>);

/// Ribbon pins (M6.2): the kind indices the user pinned, in pin order -
/// the ribbon's own Pinned section reads this singleton. A document
/// SETTING like the theme reference (saved with the project), so like
/// the theme it changes only through a command - `SetRibbonPins`
/// (issue #143), undoable and counted as a document change. The
/// indices are registry-stable - the row order is the product order -
/// so a pin names its kind the way the theme names its built-in;
/// an index past the table (a document from a larger registry) is
/// dropped at read, never shown dark.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct RibbonPins(pub Vec<usize>);

/// The single stock entity's name. Identity by name, like everything else:
/// tree, undo, and save all reach stock through this.
pub const STOCK_NAME: &str = "Stock";

pub(crate) use crate::operation::types::LEGACY_WCS_NAMES;

/// Registers every schema component with a fresh world. Called by
/// `world::new_world()` so every binary (and every test) gets identical
/// registration.
pub fn register_schema(world: &World) {
    world.component::<Name>();
    world.component::<Location>();
    world.component::<Facets>();
    world.component::<Revision>();
    world.component::<GeoSig>();
    world.component::<FeatureNamesMemo>();
    world.component::<ReducedFidelity>();
    world.component::<FidelityVouched>();
    world.component::<StepBudget>();
    world.component::<StepSource>();
    world.component::<ModelSource>();
    world.component::<MeshOpen>();
    world.component::<SolidRanges>();
    world.component::<SourceFaces>();
    world.component::<BrepFaces>();
    world.component::<StockDef>();
    world.component::<CopiedStock>();
    world.component::<StockSourceOnly>();
    world.component::<StockMaterial>();
    world.component::<GeomPrintMemo>();
    world.component::<Wcs>();
    world.component::<Sketch>();
    world.component::<WcsFlip>();
    world.component::<ToolDef>();
    world.component::<ToolPickerRevisions>();
    world.component::<FirstTraverseCache>();
    world.component::<ToolBody>();
    world.component::<ToolCutter>();
    world.component::<DocumentComponents>();
    world.component::<ToolAssembly>();
    world.component::<Operation>();
    world.component::<OperationMeta>();
    world.component::<ProgramEntry>();
    world.component::<PatternDef>();
    world.component::<ModelGroupDef>();
    world.component::<GeometryDef>();
    world.component::<Toolpath>();
    world.component::<GenFailure>();
    world.component::<Units>();
    world.component::<MachineDef>();
    world.component::<PostRef>();
    world.component::<crate::post_source::PostSource>();
    world.component::<PostOptions>();
    world.component::<PostScriptOptions>();
    world.component::<ProgramInfo>();
    world.component::<DocumentWorkOffset>();
    world.component::<WorkMaterialDef>();
    world.component::<RibbonPins>();
    world.component::<SetupDef>();
    world.component::<ActiveSetup>();
    world.component::<FixtureDef>();
}
