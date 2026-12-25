//! The reason a masked 3-D pocket gives when it has nothing to cut (#4738),
//! and the ladder's own reason under it (`ladder_empty`, moved from `ladder.rs`).
//! Provenance: our own refusal law for re-machining (M3.1 D); no vendor material consulted.

use camcraft_sim::verify::AvoidSpec;

use crate::machining2d::GenError;

use super::params::Pocket3DParams;
use super::thin_rest::{Thin, THIN_REST};
use super::tool_fit::Skipped;

/// The reason when the program ahead already machined the whole area.
pub const MACHINED_AHEAD: &str =
    "nothing left to cut - the operations ahead in the program already machined this area";

/// The words by which the ladder names a tool that does not fit the open
/// area (`ladder`'s own refusal; `pocket_refusal` pins that the two agree).
const TOO_NARROW: &str = "the open area is too narrow for the";

/// The refusal that a 3-D pocket shows for the ladder's error `e`.
///
/// `masked` says that operations ahead in the program cut before this
/// one. Then an empty result usually means that they already machined
/// the area, and [`MACHINED_AHEAD`] is the truer sentence than "the
/// model fills the pocket". A tool that does not fit is a different
/// cause: the mask did not make the area empty, so the ladder's own
/// reason stays. So does a reason that names thin rest stock (#5624):
/// stock stands, so "already machined" is false. Each other error
/// passes unchanged.
pub fn masked_empty(e: GenError, masked: bool) -> GenError {
    match e {
        GenError::Empty(why) if masked && !why.contains(TOO_NARROW) && !why.contains(THIN_REST) => GenError::Empty(MACHINED_AHEAD.into()),
        e => e,
    }
}

/// The ladder's own refusal when its run laid down no move (moved here
/// from `ladder.rs` unchanged, the 400-line law; #7479): a protected
/// 'Do not touch' body that blocked levels, else the thin rest stock
/// that stays (#5624), else a tool too narrow for the open area at every
/// level ([`TOO_NARROW`]'s words), else a model that fills the pocket.
pub(super) fn ladder_empty(
    avoid: Option<&AvoidSpec>,
    avoid_blocked: usize,
    thin: &Thin,
    narrow: &Skipped,
    masked_empty: bool,
    p: &Pocket3DParams,
) -> GenError {
    if avoid_blocked > 0 && let Some(av) = avoid.filter(|a| !a.is_empty()) {
        return GenError::Invalid(format!(
            "cannot cut clear of protected 'Do not touch' {}: no safe cutting room remains",
            av.names_list()
        ));
    }
    let why = if let Some(t) = thin.text() {
        format!("nothing to cut: {t}") // #5624: the stock that stays is named
    } else if narrow.any() && !masked_empty {
        format!(
            "nothing to cut: the open area is too narrow for the {} mm tool and {} mm stock to leave at every level",
            p.tool_diameter, p.stock_to_leave,
        )
    } else {
        "nothing to cut: the model fills the pocket at every level".into()
    };
    GenError::Empty(why)
}
