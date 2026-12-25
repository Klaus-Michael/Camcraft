//! The armed viewport picks of the operation page (#6098, #5319): Pick
//! holes on a hole kind's Geometry tab and Pick tabs on a sheet
//! profile's Passes tab. They ride the page draft together, so a landed
//! pick's re-mirror keeps both armed.
//! Provenance: our own UI state; no vendor material consulted.

use crate::state::State;

/// Which op-page picks are armed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpPicks {
    /// #6098: the Geometry tab's hole pick.
    pub holes: bool,
    /// #5319: the Passes tab's tab pick.
    pub sheet_tabs: bool,
}

/// Does an op-page pick take viewport clicks now?
#[must_use]
pub fn collecting(state: &State) -> bool {
    crate::hole_pick::collecting(state) || crate::sheet_tab_pick::collecting(state)
}
