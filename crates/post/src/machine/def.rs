//! The machine-definition types: what a `.mch` file states, as data.
//!
//! Provenance: our own reader for the machine-definition JSON layout
//! (field semantics ours, nothing from any vendor parser); the limit
//! shapes are general machine-tool practice. The unstated-limit law
//! (absent reads as "not stated", never as zero) lives with the types.
//!
//! Crate-boundary home (M4.1 R0): pure data - no flecs, no world. The
//! document glue and the program checker stay in the parent module.

use super::direction::AxisDirection;
// #669: the kind moved to its own seam; re-exported so `def::*` (and
// every `machine::Kind` path) reads as before.
pub use super::kind::{can_tilt, is_router, is_router_word, kind, Kind};
pub use super::trunnion::RotarySignConvention;
use serde::{Deserialize, Serialize};

/// One axis as the machine file describes it - prismatic or, since
/// M3.3 stage C, rotary (`type: "rotary"`): the same name/spaces
/// reading, with travel in degrees and rates in degrees per minute.
/// Nothing judges a rotary yet (no move in the stream turns a part),
/// but the kind inventory and the setup sheet need them stated.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AxisLimits {
    pub name: String,
    /// True for a rotary part (M3.3 C). Stated, not guessed from the
    /// letter: a linear axis named A is a slide, and a rotary named Q
    /// still turns.
    #[serde(default, skip_serializing_if = "is_false")]
    pub rotary: bool,
    /// G1 ceiling, mm/min. The feed a program asks for is checked
    /// against the SLOWEST moving axis of a coordinated move - an
    /// interpolation has to feed every axis it drives.
    pub feed: Option<f64>,
    /// G0 rate, mm/min. Programs never ask for a rapid rate, so this
    /// is carried for the setup sheet (stage E), not for a check.
    pub rapid: Option<f64>,
    /// Stroke in program coordinates, [min, max]. `None` = the file
    /// does not say (which is every stock vendor file - see the
    /// module's travel note). Rotary: the turning range, degrees.
    pub travel: Option<(f64, f64)>,
    /// The physical length of a linear slide, mm (#5767): the most that
    /// a program may span along the axis in one set-up. `travel` judges each
    /// position against `-L..L` about the work origin because the preset is
    /// not known; `stroke` judges the whole excursion (`machine::span`).
    /// `None` = the file does not say, and no span is judged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<f64>,
    /// Positioning resolution (stage C's "the numbers"): the smallest
    /// step the axis states it can hold, mm or degrees. A display
    /// and sheet number; nothing in a toolpath is judged against it -
    /// a move either reaches its coordinate or the file lied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<f64>,
    /// The rotary's axis of rotation in machine coordinates (M3.3
    /// stage D, RTCP): the part's stated `axis` vector, kept as
    /// written - a direction is a ratio, never scaled by the file's
    /// length units. A table trunnion says [1,0,0] (an A that tilts);
    /// a spindle-column C says [0,0,1] (a turn that never tilts).
    /// Absent = the file states no geometry, and no post may claim
    /// one for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<[f64; 3]>,
    /// Which way a linear axis moves for a positive command (#373), the
    /// file's `"direction": 1 | -1`; the program frame never changes.
    #[serde(default, skip_serializing_if = "AxisDirection::is_standard")]
    pub direction: AxisDirection,
    /// A rotary that turns the WORK, not the spindle (#804): the file
    /// places it outside the head's chain (no `head` part below it), as
    /// a 4th-axis table bolted to the bed is. Read by the index-swing
    /// clause of the program gate. `Some(false)` for a head's own tilt,
    /// `None` for every linear axis - and for a rotary read back from a
    /// project saved before #804, which never stated it (#813: the load
    /// names such a machine so it is reloaded, never silently unjudged).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns_part: Option<bool>,
    /// How far the spindle nose sits above this rotary's centerline
    /// with Z at the post's `safe_retract`, mm (#804): the file's
    /// `"nose_to_axis"`. With WCS Y0 Z0 on the centerline (the indexed
    /// post's setup law) it puts the retracted tool tip in program Z.
    /// `None` = unstated, and an index on a work-turning A is refused
    /// by name rather than guessed clear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nose_to_axis: Option<f64>,
    /// How far this work-turning rotary's centerline stands above the
    /// face it is bolted to, mm (#1107): the file's `"axis_to_table"`
    /// (its centre height). The index-swing clause judges the swept work
    /// against it - the table, plate or subplate the rotary stands on is
    /// this far under the line, whatever stack lifts the rotary. `None`
    /// = unstated: the work-vs-table swing is named not judged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_to_table: Option<f64>,
    /// Nearest enclosing rotary ancestor in `kinematics.default.parts` (#1962).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Zero-based rotary order in `kinematics.default.parts` (#1962).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_order: Option<u32>,
    /// Rotary pivot position in machine coordinates, mm (#1962).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<[f64; 3]>,
    /// Child rotary offset from parent rotary reference, mm (#1962).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f64; 3]>,
    /// Kinematic zero offset from machine home, degrees (#1962).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zero_offset: Option<f64>,
    /// Whether controller wraps this rotary 0..360 deg (#1962).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollover: Option<bool>,
    /// Explicit rotary sign convention (`tool_rh` vs `table_rh`, #1962).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_convention: Option<RotarySignConvention>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// A coolant the machine can deliver, and the M-code that asks for
/// it (M3.3 C). Provenance: none/mist/flood/high-pressure/through-
/// spindle are the public option families of machine-tool coolant
/// practice; the CODE is whatever the machine file states - nothing
/// here invents one, and a name with no code posts nothing (the
/// posts' guards read the code, and silence is the honest output).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Coolant {
    pub name: String,
    /// The M word, `M8`-shaped. Empty means the file named the
    /// option without a code - visible on the setup sheet, silent
    /// in the program.
    #[serde(rename = "mCode", skip_serializing_if = "String::is_empty")]
    pub m_code: String,
}

/// The coolant names the shipped posts read (#150), in editor order:
/// `Flood` serves a Flood op, `Mist` a Mist op, `Air` an Air op (#869;
/// `Air blast` reads too), `Through-spindle` or
/// `Through-tool` a Through-tool op. The posts compare case-blind with
/// spaces and underscores read as hyphens ("Through spindle" reads); any
/// other name is a shop's own flood (the first coded one serves).
pub const COOLANT_KINDS: [&str; 5] = ["Flood", "Mist", "Air", "Through-spindle", "Through-tool"];

/// A machine, as parsed from a `.mch` file. The identity strings are
/// display data; every limit is optional by the unstated-limits law.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Machine {
    pub model: String,
    pub vendor: String,
    pub spindle_min: Option<f64>,
    pub spindle_max: Option<f64>,
    /// In X, Y, Z order (the file's `coordinate` index decides);
    /// empty when the file names no linear axes.
    pub axes: Vec<AxisLimits>,
    pub max_tool_length: Option<f64>,
    pub max_tool_diameter: Option<f64>,
    /// The changer's drop, `tool_station.change_drop`: how far an
    /// automatic change pulls a tool's gauge line below the spindle nose
    /// at the bottom of its stroke, mm (a side-mount arm pulls the tool
    /// down out of the taper before it turns). With a rotary that turns
    /// the work, every change happens over the work: the program gate
    /// judges the dropped tool against it (`posting_index_swing`).
    /// Unstated: tool changes are not judged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_drop: Option<f64>,
    /// `tool_station.change_reach`: how far the changer's own steel (the
    /// arm and its grippers) stands below the spindle nose at the bottom
    /// of its stroke, mm. Judged with `change_drop`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_reach: Option<f64>,
    /// The spindle BODY (M3.2 stage B): diameter, and how far the
    /// housing stands proud above the tool holder, mm. Not the speed
    /// range above - the geometry the rotating house occupies, for the
    /// collision band that runs past the holder. Unstated by the
    /// unstated-limit law (files that name nothing check nothing);
    /// when both are stated the band is a cylinder of `spindle_d`
    /// rising `spindle_len` above the holder top.
    pub spindle_d: Option<f64>,
    pub spindle_len: Option<f64>,
    /// `spindle.body_nose_only` (#7251): the stated body is the spindle
    /// NOSE only - a wider head the file does not state stands above it.
    /// The nose is judged; the head above it is named as not checked,
    /// never read as clear.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spindle_nose_only: bool,
    /// The declared kind word (M3.3 stage C): the file's own answer to
    /// "what is this machine". `None` = the file says nothing, and the
    /// axis inventory decides (M3.2 stage E's law, kept as the
    /// fallback). The WORD is stored, not the enum, so a project file
    /// round-trips exactly what was written and `is_sane` is the
    /// single place that decides what is statable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Spindle motor power, kW (stage C's numbers). Since M13.2 the
    /// machine check judges each op's estimated cutting power (the
    /// document material's Kienzle constants over the op's removal
    /// rate, `app::cutting`) against it; unstated checks nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spindle_power: Option<f64>,
    /// Tool changer capacity, slots (stage C): `tooling`'s
    /// `number_of_tools`. A program asking for more distinct tools
    /// than the drum holds is a limit violation the checker names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_count: Option<usize>,
    /// The coolant the machine states it can deliver (stage C) - the
    /// set the posts' `machine.coolants` reads, so a mounted `.mch`
    /// speaks its own M-codes instead of the default's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub coolants: Vec<Coolant>,
    /// The coolant a new operation starts on (#3124): the tool station's
    /// `default_coolant`, read and judged against [`Self::coolants`] by
    /// the reader. Unstated reads `None`, and a new op then takes
    /// `CoolantMode::machine_default` of the list, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_coolant: Option<crate::post::CoolantMode>,
    /// How many spindles the file states (M5.3 C): the count of
    /// `type: "head"` parts carrying a spindle. The limit numbers
    /// still read the first head (the first-match law); this count
    /// answers a different question - whether a program's handoff
    /// step (`PART TRANSFER 1 2`) has a second spindle to talk
    /// about at all. Unstated (no spindle-carrying head anywhere)
    /// reads `None`, and unstated checks nothing: an empty machine
    /// claims no inventory of steel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spindles: Option<usize>,
    /// The length unit the file states (#131): `Some("inch")` when its
    /// kinematics are in inches, `None` for mm (the default). Every
    /// number above is mm whatever this says - the parser scales on the
    /// way in - so this only tells a post which unit the machine is
    /// programmed in (`machine.units`, G20 vs G21).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<String>,
    /// The spindle's speed ranges, rpm, `(low, high)` each (#170): the
    /// belt or gear positions a machine changes by hand. A post names
    /// the range a speed needs when only one serves it. Empty = unstated
    /// (one range, or the file says nothing): no range is named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spindle_ranges: Vec<(f64, f64)>,
    /// Whether the spindle can rigid-tap (#170): `Some(false)` when the
    /// file says it cannot, and a post refuses a rigid tap cycle by name.
    /// Unstated reads as "not limited", the unstated-limit law.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rigid_tapping: Option<bool>,
    /// Whether the spindle can stop oriented (#1445, `spindle.orientation`):
    /// `Some(false)` refuses a fine-bore cycle by name. Unstated: not limited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spindle_orientation: Option<bool>,
    /// The direction the control shifts a fine bore (#2886,
    /// `spindle.fine_bore_shift`: `+X`, `-X`, `+Y` or `-Y`), for a control
    /// whose G76 takes it from a parameter. Unstated: such a post refuses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fine_bore_shift: Option<String>,
    /// Whether the control has a spindle direction output (#4292,
    /// `spindle.direction_output`): only `Some(true)` lets the Grbl 1.1
    /// post write M4. Unstated is not a yes - the post refuses by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spindle_direction_output: Option<bool>,
    /// The builder's codes for C-axis live-tool work (issue #33), or
    /// None - unstated, and a post refuses a C-axis section by name
    /// rather than guess a builder-specific M word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_tool: Option<LiveToolCodes>,
    /// The Z a post retracts to in MACHINE coordinates (`G53 G0 Z..`)
    /// before a tool change and at program end (#495), mm: the Z axis
    /// part's `safe_retract`. A stated 0 is a statement (machine Z0 is
    /// the top of travel, Tormach's convention), so this is the one
    /// number where zero is not "unstated". `None` = unstated, and a
    /// post that needs it refuses rather than guess where up is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safe_retract_z: Option<f64>,
    /// Arc endpoint tolerance in millimeters (#4086), e.g. MP 7431 on Heidenhain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc_tolerance: Option<f64>,
    /// `controller.path_tolerance` (#5763): the largest corner blending the work allows, mm.
    /// Read by the post read-back only; not mirrored to a script, so posted output cannot change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_tolerance: Option<f64>,
    /// `general.operator_side` (#2632): the stated side; `None` takes the kind's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operator_side: Option<super::operator_side::OperatorSide>,
    /// The `edm` section of a wire or sinker EDM machine (#530), or
    /// None: unstated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edm: Option<super::edm::Edm>,
    /// The EDM control's own words, `edm.codes` (#533, #290 D5): name ->
    /// the text the control reads. Empty = none stated; a post that
    /// needs one refuses by its name.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub edm_codes: std::collections::BTreeMap<String, String>,
    /// The holder system the spindle takes (#828): `tooling.spindle_mount`,
    /// one of [`super::SPINDLE_MOUNTS`]. Unstated reads `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spindle_mount: Option<String>,
    /// The built-in library holder a NEW tool on this machine starts
    /// with (#828): `tooling.default_holder`, the library's own name
    /// ("BT30 ER20"). Never applied to an existing tool; `None` adds a
    /// tool with no holder body, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_holder: Option<String>,
    /// The marking head of a 2D sheet machine (#4587):
    /// `tooling.marking_head`, its offset from the cutting head (mm)
    /// and its on / off M codes. `None` = the machine states none, and
    /// a path that marks with one is refused by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marking_head: Option<super::marking_head::MarkingHead>,
    /// Controller pockets and names reserved for probes or tool setters (#2604).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reserved_tools: Vec<super::reservations::ReservedTool>,
    /// #760: whether the controller supports work-plane / coordinate
    /// rotation (`G68 X0 Y0 R` / `ROT RPL`) via `controller.coordinate_rotation`.
    /// Absent or false (the unstated-limit law) keeps `Control` mode refused
    /// by name; `Bake` works on every machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinate_rotation: Option<bool>,
    /// Installed controller and NC software release, exactly as recorded at the machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller_identity: Option<super::ControllerIdentity>,
    /// Optional control generation for the Haas post.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub haas_control: Option<super::HaasControl>,
    /// #5556: true when the machine has a pallet changer (LinuxCNC M60).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pallet_changer: bool,
    /// `controller.g_code_system` (#6321): Fanuc lathe G code system A, B
    /// or C. `None` means unstated. The Fanuc lathe post reads unstated
    /// as system A and refuses B and C by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub g_code_system: Option<super::GCodeSystem>,
    /// `controller.grbl_control` (#7321): the sender that runs a Grbl 1.1
    /// program. `None` means unstated. The Grbl 1.1 post refuses its M0
    /// stops by name on `carbide-motion`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grbl_control: Option<super::GrblControl>,
    /// `controller.sinumerik_language` (#7076): NC language mode (`siemens` or
    /// `iso_dialect_m`) for `sinumerik.cps`. `None` keeps ISO dialect M.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sinumerik_language: Option<super::SinumerikLanguage>,
    /// `controller.sinumerik_cycle832` (#7076): optional switch for `CYCLE832`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sinumerik_cycle832: Option<bool>,
    /// Tool-changing procedure supported by this particular installation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_change: Option<super::ToolChangeMode>,
    /// `tooling.manual_change_verified` (#5258): the installation facts that
    /// a manual-retract-top sequence depends on. `None` when unstated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual_change_verified: Option<super::ManualChangeVerified>,
    /// `tooling.max_tool_number` (#4087): the highest tool number the
    /// control's tool table holds. `None` when the file states none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tool_number: Option<u32>,
    /// `controller.work_offset_max` (#4088): the highest work offset the
    /// control holds. `None` keeps the post's own limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_offset_max: Option<u32>,
    /// `tooling.d_number` (#4143): how the control numbers the tool call's D word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d_number: Option<super::DNumberRule>,
    /// `tooling.change_call` (#7077): the NC word this installation calls to
    /// change a tool, and whether D follows that call. `None` when unstated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_call: Option<super::ChangeCall>,
    /// Explicit `controller.rtcp` capability flag (#1962); `None` infers from tilt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller_rtcp: Option<bool>,
    /// Machine-level rotary sign convention (`tool_rh` vs `table_rh`, #1962).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_convention: Option<RotarySignConvention>,
    /// `controller.post` (#2374): the registry post the file names, which
    /// the Setup page offers; it never changes a setup's post by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post: Option<String>,
}

/// The words a control needs around C-axis live-tool work (issue
/// #33): engage the spindle as a positioned C axis and release it,
/// start the live tool (the post appends `S<rpm>`) and stop it. They
/// are BUILDER-specific - no public standard fixes them - so they are
/// the machine file's statement (`tool_station.live_tool`), never a
/// post's default. All four or none: a partial set reads as unstated.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveToolCodes {
    pub c_axis_on: String,
    pub c_axis_off: String,
    pub spindle_on: String,
    pub spindle_off: String,
}

