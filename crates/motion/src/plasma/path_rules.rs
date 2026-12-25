//! The plasma cut's path rules and action points (#4583): the shared
//! lay of `crate::sheet::rules_lay`, in the plasma's voice, with the
//! start/exit pick reach and the THC.
//!
//! Provenance: see `crate::sheet::rules` (LinuxCNC Plasma Primer, the
//! SheetCam plasma manual, behaviour only). Our own code.

use crate::machining2d::GenError;
use crate::sheet::rules_apply::Marked;
use crate::sheet::rules_lay::{self, LayHow};
use crate::sheet::Voice;

pub(super) use crate::sheet::rules_lay::Planned;

use super::{PlasmaParams, PICK_REACH_KERFS};

/// Split and mark every planned contour's lit pieces. With no rule the
/// pieces come back as they went in, each at the plain feed.
pub(super) fn lay(plans: &[Planned], p: &PlasmaParams, notes: &mut Vec<String>) -> Result<Vec<Vec<Marked>>, GenError> {
    let how = LayHow { reach: PICK_REACH_KERFS * p.kerf, voice: Voice::PLASMA, thc: true };
    rules_lay::lay(plans, &p.rules, how, notes)
}
