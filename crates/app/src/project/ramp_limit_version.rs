//! The conditional project file step of the ramp-limit finding (#5447).
//! Own design note: the conditional-step pattern of `file.rs`.

use super::file::{COARSE_CAUSE_PROJECT_VERSION, PROJECT_VERSION, WCS_FROM_PIVOT_PROJECT_VERSION};

/// v112 (#5447), conditional: an operation's cached path holds a
/// `ramp_too_steep` finding of the ramp law. An older reader has no such
/// warning tag and refuses the whole file as unreadable JSON. With this step
/// it refuses the file by its version instead, with a plain "newer version"
/// error. The tool's `max_ramp_deg` key alone does not step the file: a tool
/// catalog key is additive (#898), and an older reader skips it. A v112 file
/// has the current PROJECT_VERSION shape plus the tag, and may also hold the
/// keys of each earlier conditional step (`apply.rs`). The step stands above
/// #7127's v102 and every earlier conditional step so that each reader of an
/// earlier step refuses it. The step was v96, then v98, then v102, on the
/// unmerged heads of its PR; main's #5985 (v96), #5455 (v97), #4718 (v98),
/// #6132 (v99), #6509 (v100), #5172 (v101) and #7127 (v102) took or passed
/// those numbers, so the step moved to v103. On main, #6137 (v103), #7882
/// (v104), #7907 (v105), #8037 (v106) and #4095 (v108) took the numbers above
/// it, then #6374 (v109) and #6645 (v110). Open #7478 takes v111, so the step
/// is v112.
pub const RAMP_LIMIT_PROJECT_VERSION: u32 = 112;
const _: () = assert!(
    RAMP_LIMIT_PROJECT_VERSION > WCS_FROM_PIVOT_PROJECT_VERSION
        && RAMP_LIMIT_PROJECT_VERSION > super::shared_geometry_dto::SHARED_GEOMETRY_PROJECT_VERSION
        && RAMP_LIMIT_PROJECT_VERSION > COARSE_CAUSE_PROJECT_VERSION
        && RAMP_LIMIT_PROJECT_VERSION > super::op_spindle_version::OP_SPINDLE_RPM_PROJECT_VERSION
        && RAMP_LIMIT_PROJECT_VERSION > super::manual_load_version::MANUAL_LOAD_PROJECT_VERSION
        && RAMP_LIMIT_PROJECT_VERSION > super::max_chip_load_version::MAX_CHIP_LOAD_PROJECT_VERSION
        && RAMP_LIMIT_PROJECT_VERSION > super::contour_tab_version::CONTOUR_TAB_PROJECT_VERSION
        && RAMP_LIMIT_PROJECT_VERSION > super::deep_peck_version::DEEP_PECK_PROJECT_VERSION
        && RAMP_LIMIT_PROJECT_VERSION > super::thread_callouts_dto::THREAD_CALLOUT_PROJECT_VERSION
        && RAMP_LIMIT_PROJECT_VERSION > super::setup_probe_wire::SETUP_PROBE_PROJECT_VERSION,
    "the ramp-limit step of #5447 must stand above every other conditional step"
);

/// The newer of `prev` and the v112 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if RAMP_LIMIT_PROJECT_VERSION > prev { RAMP_LIMIT_PROJECT_VERSION } else { prev }
}

// v112 reads as the v88 shape. If PROJECT_VERSION moves, map v112 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v112 (#5447) reads as the v88 shape: map the ramp-limit step again when PROJECT_VERSION moves"
);