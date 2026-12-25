//! #8035, #8116: what a Hurco `.TCM` row states of a tool's gauge length.
//! A library holder states its own (`HolderRef::gauge_len`); a tool with
//! no body, or with a lathe body, writes its record's holder length as
//! before. A drawn profile, an imported body and a component stack state
//! none: the height of the holder body above the shank is no gauge
//! length, so the Hurco export refuses such a row (#8116), and the tool
//! exports to `.camtools`, which keeps the holder whole.
//!
//! Provenance: our own reading of the document's tool bodies.

use super::RowGauge;
use crate::schema::ToolBody;
use crate::tool_body::BodyFrame;

/// The gauge a tool table row of a tool with the body `body` states.
pub(super) fn row_gauge(body: &ToolBody) -> RowGauge {
    match (&body.library, &body.frame) {
        (Some(r), _) => RowGauge::Known(r.gauge_len),
        (None, BodyFrame::Lathe { .. }) => RowGauge::Stored,
        (None, BodyFrame::Spindle { .. }) => RowGauge::Unknown,
    }
}
