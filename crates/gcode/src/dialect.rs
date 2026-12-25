//! Caller dialect presets, machine reference positions, and initial modal state.
//! Provenance: controller dwell/arc presets follow public Fanuc, Haas, LinuxCNC/PathPilot, grblHAL, TinyG, Carvera docs and CamCraft post contracts (`assets/posts/*.cps`).

use camcraft_cl::cl::ArcPlane;
use camcraft_geometry::geometry::Point3;
use camcraft_geometry::geometry::units::Unit;

use crate::comp::CutterRadii;
use crate::types::{
    ArcCenterMode, CoolantState, CycleReturnMode, DistanceMode, FeedMode, MotionMode,
    PathControlMode, SpindleDir, WorkOffset,
};

/// How `P` dwell values are scaled to seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DwellUnit {
    /// `P` is in seconds (RS-274/NGC, LinuxCNC, Tormach, grblHAL, TinyG, Carvera).
    #[default]
    Seconds,
    /// `P` is in milliseconds (Fanuc).
    Milliseconds,
    /// `P` with a decimal point is in seconds, `P` without one is in milliseconds
    /// (Haas: `G04 P10` is 10 ms, `G04 P10.` is 10 s).
    PointSecondsElseMilliseconds,
}

impl DwellUnit {
    /// Scale a `P` value to seconds. `has_point` says whether the word had a decimal point.
    #[must_use]
    pub fn to_seconds(self, value: f64, has_point: bool) -> f64 {
        match self {
            DwellUnit::Seconds => value,
            DwellUnit::Milliseconds => value / 1000.0,
            DwellUnit::PointSecondsElseMilliseconds if has_point => value,
            DwellUnit::PointSecondsElseMilliseconds => value / 1000.0,
        }
    }
}

/// Dialect configuration passed by the caller.
#[derive(Clone, Debug, PartialEq)]
pub struct Dialect {
    pub name: String,
    /// Local O programs and bounded Macro B (see [`crate::parse_with`]).
    /// Only the FANUC preset enables this subset.
    pub local_subprograms: bool,
    pub default_arc_center: ArcCenterMode,
    pub default_unit: Option<Unit>,
    pub cycle_dwell_unit: DwellUnit,
    /// #5072: `G84` states a bottom dwell `P` (the FANUC tapping cycle,
    /// `G84 X_ Y_ Z_ R_ P_ F_ K_`). False (RS-274/NGC): `P` on `G84` is refused.
    pub tap_dwell: bool,
    /// #5365: `G74` is this control's left-hand tapping cycle, with the same words as `G84`
    /// (`G74 X_ Y_ Z_ R_ F_` under the spindle turning counter-clockwise). True (Haas): the
    /// Haas Mill NGC Operator's Manual 2025 gives G74 as the left-hand tap (G74 p. 371,
    /// Tapping Cycles p. 224). False (RS-274/NGC, FANUC, LinuxCNC, Tormach, grblHAL, TinyG,
    /// Carvera): the manual does not give `G74` as a tapping cycle, and on a lathe control
    /// `G74` is a different cycle, so the word is refused by name, never read as `G84`.
    pub g74_left_tap: bool,
    /// #8015: a `G84` tap under a stopped spindle, with a stated speed over zero, turns the
    /// spindle clockwise itself for the cycle's moves. True (Haas): "You do not need to command
    /// a spindle start (M03 / M04) before G84. The canned cycle starts and stops the spindle as
    /// needed." (Haas application note AP-602 X1, "G84 Tapping Canned Cycle", April 2016, p. 2).
    /// The reader keeps the spindle stopped after the cycle. With no `S` word or `S0` the tap
    /// stays a stopped-spindle cut: the cycle has no speed to start. `G74` is not covered: no
    /// public Haas mill text says that the control starts the spindle for it. False (every
    /// other profile): the spindle state of the program holds in the cycle.
    pub tap_starts_spindle: bool,
    pub g4_dwell_unit: DwellUnit,
    pub arc_radius_tolerance_mm: f64,
    pub chip_break_retract_mm: f64,
    pub initial_position: Point3,
    /// `G80` is in the canned-cycle group, not in group 01 (the FANUC G-code table,
    /// group 09). A `G80` block can then have axis words and a group 01 code: it
    /// stops the cycle, and the axis words move in the group 01 mode. False
    /// (RS-274/NGC): `G80` is a group 1 code, and axis words on its block are refused.
    pub g80_in_cycle_group: bool,
    /// #5214: `G92.1` resets the `G92` offsets to zero (RS-274/NGC, LinuxCNC, grblHAL).
    /// The reader has no `G92` offset, so the word changes no state. False (FANUC, Haas):
    /// the word is not that reset on the control, and it is refused by name.
    pub g92_1_resets_offsets: bool,
    /// Axis words on a `G92.1` block are ignored by the Carvera reset.
    pub g92_1_ignores_axes: bool,
    /// `G97` selects spindle speed in RPM on this control.
    pub g97_rpm_mode: bool,
}

impl Default for Dialect {
    fn default() -> Self {
        Self::rs274()
    }
}

impl Dialect {
    /// Default RS-274/NGC dialect: `G91.1`, no fallback unit, dwell `P` in seconds.
    #[must_use]
    pub fn rs274() -> Self {
        Self {
            name: "rs274".to_string(),
            local_subprograms: false,
            default_arc_center: ArcCenterMode::Incremental,
            default_unit: None,
            cycle_dwell_unit: DwellUnit::Seconds,
            tap_dwell: false,
            g74_left_tap: false,
            tap_starts_spindle: false,
            g4_dwell_unit: DwellUnit::Seconds,
            arc_radius_tolerance_mm: 0.02,
            chip_break_retract_mm: 1.0,
            initial_position: Point3::ZERO,
            g80_in_cycle_group: false,
            g92_1_resets_offsets: true,
            g92_1_ignores_axes: false,
            g97_rpm_mode: false,
        }
    }

    /// Fanuc 3-axis milling profile (`G91.1`, `P` in milliseconds, `G80` in the
    /// canned-cycle group).
    #[must_use]
    pub fn fanuc() -> Self {
        Self {
            name: "fanuc".to_string(),
            local_subprograms: true,
            cycle_dwell_unit: DwellUnit::Milliseconds,
            tap_dwell: true,
            g4_dwell_unit: DwellUnit::Milliseconds,
            g80_in_cycle_group: true,
            g97_rpm_mode: true,
            g92_1_resets_offsets: false,
            ..Self::rs274()
        }
    }

    /// Haas 3-axis milling profile (`G91.1`; `P` with a decimal point in seconds,
    /// without one in milliseconds).
    #[must_use]
    pub fn haas() -> Self {
        Self {
            name: "haas".to_string(),
            cycle_dwell_unit: DwellUnit::PointSecondsElseMilliseconds,
            g74_left_tap: true,
            tap_starts_spindle: true,
            g4_dwell_unit: DwellUnit::PointSecondsElseMilliseconds,
            g92_1_resets_offsets: false,
            ..Self::rs274()
        }
    }

    /// Tormach PathPilot 3-axis profile (`G91.1`, `P` in seconds). `G84` takes an
    /// optional bottom dwell `P` in seconds (LinuxCNC G-code reference, `G84`;
    /// Tormach "PathPilot Post Processor Guidelines"), as `tormach.cps` writes it (#5183).
    #[must_use]
    pub fn tormach() -> Self {
        Self {
            name: "tormach".to_string(),
            g97_rpm_mode: true,
            tap_dwell: true,
            ..Self::rs274()
        }
    }

    /// LinuxCNC 3-axis profile (`G91.1`, `P` in seconds). `G84` takes an optional
    /// bottom dwell `P` in seconds (LinuxCNC G-code reference, `G84`), as
    /// `linuxcnc.cps` writes it (#5195). `rs274` stays the strict RS-274/NGC reader.
    #[must_use]
    pub fn linuxcnc() -> Self {
        Self {
            name: "linuxcnc".to_string(),
            g97_rpm_mode: true,
            tap_dwell: true,
            ..Self::rs274()
        }
    }

    /// grblHAL 3-axis profile (`G91.1`, `P` in seconds).
    #[must_use]
    pub fn grblhal() -> Self {
        Self {
            name: "grblhal".to_string(),
            ..Self::rs274()
        }
    }

    /// Synthetos TinyG 3-axis profile (`G91.1`, `P` in seconds).
    #[must_use]
    pub fn tinyg() -> Self {
        Self {
            name: "tinyg".to_string(),
            ..Self::rs274()
        }
    }

    /// Makera Carvera 3-axis profile (`G91.1`, `P` in seconds).
    #[must_use]
    pub fn carvera() -> Self {
        Self {
            name: "carvera".to_string(),
            g92_1_ignores_axes: true,
            ..Self::rs274()
        }
    }
}

/// Optional machine reference points and work-offset origins (in machine mm).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReferencePositions {
    /// Machine-coordinate `G28` home position (mm).
    pub g28: Option<Point3>,
    /// Machine-coordinate `G30` secondary reference position (mm).
    pub g30: Option<Point3>,
    /// Default machine-coordinate origin of the active work offset for `G53` moves (mm).
    ///
    /// It is one default for each offset that `wcs_origins` and no program
    /// `G10 L2` state (#4722): a frame change, `G28`, `G30` and `G53` use it.
    /// It is not a known origin of one offset, so a `G10 L2` does not use it
    /// as the old value, and `ParsedSection::work_origin` does not give it.
    pub g53_origin: Option<Point3>,
    /// Optional per-WCS origins in machine coordinates (`G54`..`G59`), overriding `g53_origin`.
    ///
    /// Precedence with the program (#4722): these are the values at program
    /// start. A program `G10 L2 P<n>` block replaces the value of its offset
    /// from that block on, also when the caller gave one (the program wins:
    /// the control writes the offset when it runs the block, so the machine
    /// uses the program value). An offset that no `G10` sets keeps the value
    /// given here. [`crate::ParsedSection::work_origin`] gives the value that
    /// each section used.
    pub wcs_origins: [Option<Point3>; 6],
}

impl ReferencePositions {
    /// Convenience preset with `(0, 0, 0)` reference points for `G28`, `G30`, and `G53`.
    #[must_use]
    pub fn zero() -> Self {
        Self {
            g28: Some(Point3::ZERO),
            g30: Some(Point3::ZERO),
            g53_origin: Some(Point3::ZERO),
            wcs_origins: [None; 6],
        }
    }

    /// Machine-coordinate origin for `wcs`, falling back to `g53_origin`.
    #[must_use]
    pub fn wcs_origin(&self, wcs: WorkOffset) -> Option<Point3> {
        self.wcs_origins[wcs.index()].or(self.g53_origin)
    }
}

/// An indexed 4th axis (#5091): A about X through the work offset's Y0 Z0. An A word alone
/// on a block turns the part; each later move is stated in the part frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IndexedA {
    /// A positive A turns the part the other way: the machine file states the A axis as
    /// `[-1, 0, 0]` (ISO 841 sense reversed).
    pub reversed: bool,
}

/// Caller configuration for parsing a 3-axis NC program.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParseOptions {
    /// The machine's indexed A axis (#5091). `None`: every A, B or C word is refused by line.
    pub indexed_a: Option<IndexedA>,
    /// Machine M codes that move no axis (a clamp, a door, a conveyor signal).
    /// Each listed code on a block is kept as a [`crate::types::PassiveMEvent`] and moves nothing.
    /// A code that the parser reads itself, or M98/M99, is refused as a value.
    pub passive_m: Vec<u16>,
    pub dialect: Dialect,
    pub references: ReferencePositions,
    /// The `D` register and tool radii that `G41`/`G42` read (#2223).
    pub cutter_radii: CutterRadii,
}

/// Snapshot of modal groups tracked during parsing.
#[derive(Clone, Debug, PartialEq)]
pub struct ModalState {
    pub motion: MotionMode,
    pub plane: ArcPlane,
    pub distance: DistanceMode,
    pub arc_center: ArcCenterMode,
    pub feed_mode: FeedMode,
    pub units: Option<Unit>,
    pub length_offset: Option<u32>,
    pub work_offset: WorkOffset,
    pub cycle_return: CycleReturnMode,
    pub path_control: PathControlMode,
    pub feed_rate_mm_min: Option<f64>,
    pub spindle_rpm: Option<f64>,
    pub spindle_dir: SpindleDir,
    pub coolant: CoolantState,
    pub active_tool: Option<u32>,
    pub pending_tool: Option<u32>,
}

impl ModalState {
    #[must_use]
    pub fn from_dialect(dialect: &Dialect) -> Self {
        Self {
            motion: MotionMode::None,
            plane: ArcPlane::Xy,
            distance: DistanceMode::Absolute,
            arc_center: dialect.default_arc_center,
            feed_mode: FeedMode::PerMinute,
            units: dialect.default_unit,
            length_offset: None,
            work_offset: WorkOffset::G54,
            cycle_return: CycleReturnMode::InitialZ,
            path_control: PathControlMode::default(),
            feed_rate_mm_min: None,
            spindle_rpm: None,
            spindle_dir: SpindleDir::Off,
            coolant: CoolantState::default(),
            active_tool: None,
            pending_tool: None,
        }
    }
}
