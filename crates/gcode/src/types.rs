//! Public modal state, program output, and line-map types for `camcraft-gcode`.
//! Provenance: modal groups and word meanings from RS-274/NGC (NISTIR 6556) and ISO 6983; output types bind to camcraft-cl (`cl::Toolpath`).

use camcraft_cl::cl::Toolpath;
use camcraft_geometry::geometry::Point3;

pub use crate::dialect::{Dialect, DwellUnit, IndexedA, ModalState, ParseOptions, ReferencePositions};
pub use crate::error::GcodeError;

/// How `I`/`J`/`K` arc center words are interpreted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArcCenterMode {
    /// `G91.1`: `I`/`J`/`K` are incremental offsets from the arc start point.
    #[default]
    Incremental,
    /// `G90.1`: `I`/`J`/`K` are absolute coordinates in the active work offset.
    Absolute,
}

/// Modal Group 3 distance mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DistanceMode {
    /// `G90`: axis words are absolute positions in the active work offset.
    #[default]
    Absolute,
    /// `G91`: axis words are increments from the current position.
    Incremental,
}

/// Modal Group 5 feed rate mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FeedMode {
    /// `G94`: feed rate in units per minute.
    #[default]
    PerMinute,
}

/// Modal Group 10 canned cycle return level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CycleReturnMode {
    /// `G98`: return to the initial Z level held before the cycle started.
    #[default]
    InitialZ,
    /// `G99`: return to the `R` retract plane.
    RPlane,
}

/// Modal Group 13 path control mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathControlMode {
    /// `G61`: exact stop / exact path mode.
    ExactStop,
    /// `G64`: continuous path blending, with optional `P` tolerance in mm.
    Continuous { tolerance_mm: Option<f64> },
}

/// One path-control statement of the program (`G61`, `G64`), on its 1-based line (#5763).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathToleranceEvent {
    pub line: usize,
    pub mode: PathControlMode,
}

impl Default for PathControlMode {
    fn default() -> Self {
        PathControlMode::Continuous { tolerance_mm: None }
    }
}

/// Spindle rotation state (`M3`/`M4`/`M5`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpindleDir {
    #[default]
    Off,
    Cw,
    Ccw,
}

/// Active coolant channels (`M7`, `M8`, `M9`, `M88`, `M89`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CoolantState {
    pub flood: bool,
    pub mist: bool,
    pub through_spindle: bool,
}

/// Modal Group 12 work coordinate system (`G54`..`G59`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WorkOffset {
    #[default]
    G54 = 1,
    G55 = 2,
    G56 = 3,
    G57 = 4,
    G58 = 5,
    G59 = 6,
}

impl WorkOffset {
    /// The six offsets in table order (`G54` .. `G59`).
    pub const ALL: [WorkOffset; 6] = [
        WorkOffset::G54,
        WorkOffset::G55,
        WorkOffset::G56,
        WorkOffset::G57,
        WorkOffset::G58,
        WorkOffset::G59,
    ];

    /// 1-based offset number (1 for `G54` .. 6 for `G59`).
    #[must_use]
    pub const fn number(self) -> u8 {
        self as u8
    }

    /// 0-based array index (0..6).
    #[must_use]
    pub const fn index(self) -> usize {
        (self as usize) - 1
    }

    /// RS-274 G-code integer (`54`..`59`).
    #[must_use]
    pub const fn g_code(self) -> u8 {
        53 + (self as u8)
    }
}

/// Active canned cycle variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CycleType {
    /// `G73`: high-speed chip-breaking peck drilling.
    ChipBreakPeck,
    /// `G81`: plain drilling.
    Drill,
    /// `G82`: drilling with bottom dwell.
    DwellDrill,
    /// `G83`: deep-hole full-retract peck drilling.
    DeepPeck,
    /// `G84`: right-hand tapping.
    Tap,
    /// `G74`: left-hand tapping, the same words as `G84` under the spindle turning
    /// counter-clockwise (#5365; Haas Mill NGC Operator's Manual 2025, G74 p. 371).
    /// Only a dialect that gives `G74` as a tapping cycle maps it
    /// ([`crate::Dialect::g74_left_tap`]); the hand is the program's own `M4`, and
    /// [`crate::cycle`] refuses a left-hand tap under `M3`.
    TapLeft,
    /// `G85`: reaming / boring feed-in, feed-out.
    Ream,
    /// `G86`: boring feed-in, spindle stop, rapid retract.
    Bore,
    /// `G89`: boring feed-in, bottom dwell, feed-out.
    BackBore,
}

/// Active modal Group 1 motion state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionMode {
    /// Cancelled (`G80`) or unset before the first Group 1 code.
    #[default]
    None,
    /// `G0`: rapid positioning.
    Rapid,
    /// `G1`: linear interpolation at active feed rate.
    Linear,
    /// `G2`: clockwise circular/helical arc.
    ArcCw,
    /// `G3`: counterclockwise circular/helical arc.
    ArcCcw,
    /// `G73`/`G81`..`G89`: modal canned drilling/boring/tapping cycle.
    Cycle(CycleType),
}

/// One `G4` dwell recorded in the program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DwellEvent {
    pub line: usize,
    pub seconds: f64,
    pub section: usize,
    pub after_move: Option<usize>,
}

/// `M0` program stop or `M1` optional stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopKind {
    ProgramStop,
    OptionalStop,
}

/// One `M0`/`M1` stop recorded in the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopEvent {
    pub line: usize,
    pub kind: StopKind,
    pub section: usize,
    pub after_move: Option<usize>,
}

/// One listed passive M code (`ParseOptions::passive_m`) recorded in the program.
/// It moves nothing. `after_move` is the last move emitted before it, its own block included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassiveMEvent {
    pub line: usize,
    pub code: u16,
    pub section: usize,
    pub after_move: Option<usize>,
}

/// `M2` or `M30` program end marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramEnd {
    M2,
    M30,
}

/// One move-to-source-line mapping entry (1-based line number).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveLine {
    pub section: usize,
    pub move_index: usize,
    pub line: usize,
}

/// Mapping between emitted `cl::Move` indices and 1-based NC source line numbers.
/// Entries follow execution order. With subprograms the lines can repeat or go backwards.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineMap {
    pub entries: Vec<MoveLine>,
}

impl LineMap {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 1-based line number for `(section, move_index)`.
    #[must_use]
    pub fn line_for(&self, section: usize, move_index: usize) -> Option<usize> {
        self.entries
            .iter()
            .find(|e| e.section == section && e.move_index == move_index)
            .map(|e| e.line)
    }

    /// All `(section, move_index)` pairs emitted by 1-based `line`.
    pub fn moves_on_line(&self, line: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.entries
            .iter()
            .filter(move |e| e.line == line)
            .map(|e| (e.section, e.move_index))
    }
}

/// One section of a parsed NC program: a run of moves with one tool, work offset,
/// length offset, spindle and coolant state. A change of any of these after a move
/// starts a new section, so consecutive sections can have the same tool.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedSection {
    pub index: usize,
    pub tool_number: Option<u32>,
    /// Tool name of a Klartext `TOOL CALL "NAME"`; `None` for a numbered tool and for RS-274.
    pub tool_name: Option<String>,
    pub work_offset: WorkOffset,
    /// Machine origin of `work_offset` (mm) while the section's moves ran: the
    /// caller's value, or the value of a program `G10 L2` before the section.
    /// The machine position of a move end is this origin plus the move point.
    /// `None` when neither states it. The shared default
    /// (`ReferencePositions::g53_origin`) is not given here: it is not a known
    /// origin of one offset.
    ///
    /// In a section with an [`Self::index_a`] the move points are in the part frame
    /// (#5091): the origin plus a move point is then not the machine position of the move end.
    pub work_origin: Option<Point3>,
    pub length_offset: Option<u32>,
    pub spindle_rpm: Option<f64>,
    pub spindle_dir: SpindleDir,
    pub coolant: CoolantState,
    pub toolpath: Toolpath,
    /// 1-based NC line number aligned 1-to-1 with `toolpath.moves`.
    pub move_lines: Vec<usize>,
    /// The A index (degrees) of an indexed 4th axis (#5091) while the section ran, when it is
    /// not 0. Its moves are then stated in the part frame, with `Move::axis` set.
    pub index_a: Option<f64>,
}

/// Complete parsed result for a 3-axis RS-274/ISO 6983 program.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedProgram {
    pub program_number: Option<u32>,
    pub sections: Vec<ParsedSection>,
    pub line_map: LineMap,
    pub dwells: Vec<DwellEvent>,
    pub stops: Vec<StopEvent>,
    /// Listed passive M codes in program order (several on one block keep written order).
    pub passive_m: Vec<PassiveMEvent>,
    pub ended: Option<ProgramEnd>,
    pub tools: Vec<u32>,
    pub final_modal: ModalState,
    /// Each turn of an indexed A axis (#5091), in program order: the block's line and the
    /// index before and after it. A turn moves no tool point, so no section move carries it.
    pub index_turns: Vec<IndexTurn>,
    /// Each `G61` and `G64` statement in program order (#5763). Empty for a Klartext program.
    pub path_tolerances: Vec<PathToleranceEvent>,
}

/// One turn of an indexed A axis (#5091): an A block that changed the index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IndexTurn {
    /// 1-based NC line of the A block.
    pub line: usize,
    /// The index before the block (degrees).
    pub from_deg: f64,
    /// The index after it (degrees).
    pub to_deg: f64,
}

impl ParsedProgram {
    /// Iterator over each section's `cl::Toolpath`.
    pub fn toolpaths(&self) -> impl Iterator<Item = &Toolpath> + '_ {
        self.sections.iter().map(|s| &s.toolpath)
    }

    /// 1-based NC line number for `(section, move_index)`.
    #[must_use]
    pub fn line_for_move(&self, section: usize, move_index: usize) -> Option<usize> {
        self.sections
            .get(section)
            .and_then(|s| s.move_lines.get(move_index).copied())
    }
}
