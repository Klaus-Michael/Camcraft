//! The conditional project file step of the Drill operation's deep-hole
//! pecking group (#4095). Own design note: the conditional-step pattern of
//! `file.rs` and `manual_load_version.rs`.

use super::file::PROJECT_VERSION;
use super::contour_tab_version::CONTOUR_TAB_PROJECT_VERSION;
use super::{EntityDto, ParamsDto};

/// v108 (#4095), conditional: a Drill operation turns the deep-hole pecking
/// group on (`deep_peck`), or a cached cycle carries the numbers that made
/// its chain. An older reader accepts only the versions it knows and ignores
/// the unknown key: it would drop the group and post the plain Deep cycle
/// (a different motion from the one that was verified). It must refuse the
/// file by its version instead. Files without the group keep the version
/// they had. A v108 file has the current PROJECT_VERSION shape plus the key,
/// and may also hold the earlier conditional records. The step stands above
/// v104 (#7882's contour tab step), so each reader of an earlier step
/// refuses it. The number is 108: v105 is taken by #7907, v106 by #8037 and v107 by
/// the UI branch of this issue. Whoever merges later renumbers.
pub const DEEP_PECK_PROJECT_VERSION: u32 = 108;
const _: () = assert!(
    DEEP_PECK_PROJECT_VERSION > CONTOUR_TAB_PROJECT_VERSION,
    "the deep-hole pecking step of #4095 must stand above every other conditional step"
);

/// The newer of `prev` and the v108 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if DEEP_PECK_PROJECT_VERSION > prev { DEEP_PECK_PROJECT_VERSION } else { prev }
}

/// Whether the document holds the group: an operation that states it, or a
/// plain cached path with a cycle that carries it.
pub(super) fn holds(entities: &[EntityDto]) -> bool {
    entities.iter().filter_map(|entity| entity.operation.as_ref()).any(|op| {
        matches!(&op.params, ParamsDto::Drill { deep_peck: Some(_), .. })
            || op.cache.as_ref().is_some_and(|c| c.cycles.iter().any(|cy| cy.deep.is_some()))
    })
}

/// The version a save writes: `below` (the version of every other step),
/// or v108 when the document holds the group.
pub(super) fn written(below: u32, holds_group: bool) -> u32 {
    if holds_group { below.max(DEEP_PECK_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: the v108 step adds `deep_peck` to the
/// current project shape, so it reads natively. Each other version passes
/// through.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == DEEP_PECK_PROJECT_VERSION && DEEP_PECK_PROJECT_VERSION > PROJECT_VERSION {
        PROJECT_VERSION
    } else {
        version
    }
}

// v108 is not the next ladder number either. If PROJECT_VERSION moves, a v108
// file (the v88 shape plus the key) would read as the new version and skip
// its migrations. Stop the build so that a person maps v108 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v108 (#4095) reads as the v88 shape: map the deep-hole pecking step again when PROJECT_VERSION moves"
);
