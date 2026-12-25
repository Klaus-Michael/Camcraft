//! Issue #2658: law (d3)'s feed plunges (#3679) re-read against the stock's
//! top under the tool, as [`super::acquit_by_stock_top`] re-reads law (d)'s
//! dives (#1091). The plunge law reads the floor of a column no cut has
//! reached at `VerifyContext::stock_top_z`, the highest point of the whole
//! stock: on a stepped stock (a near-net casting) a plunge into its low part
//! is convicted as if the stock stood to its highest point there. Our own
//! exact upper bound on a closed mesh's column (the topmost surface over a
//! point lies on a facet whose plan covers it), specced from the shop rule
//! that a plunge into uncut stock takes at most one stepdown of material;
//! no vendor material consulted.
//!
//! It only removes a conviction, and only where the solids prove the bite
//! no deeper than the conviction's own limit: the bite is read from the
//! lesser of the move's start and the highest facet whose plan comes within
//! the tool's radius of the plunge, down to the tip (a ball's lifted rim is
//! not credited, so a ball reads deeper, never shallower). A coarse model's
//! excess grows the disc and lifts the top, as for a dive. It fails closed
//! as the dive's re-read does: a solid that is not one closed, outward
//! shell, a radius or excess that is not a finite non-negative number, a
//! disc that meets no facet, a move that is not an upright feed descent,
//! and every mode whose plunges are not judged by the vertical column keep
//! the conviction.

use super::stock_top::top_within;
use super::stock_top_shell::closed_shell;
use super::types::{Mode, Warning};
use super::upright::is_upright;

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Triangle;

/// `warns` without the [`Warning::PlungeTooDeep`] convictions whose bite
/// into `solids` (the closed meshes that bound the material the op can
/// meet - the stock and the part - in the path's own frame) is at most
/// the conviction's limit under a tool of radius `tool_r`. See the module
/// doc. Every other warning keeps its verdict.
pub fn acquit_plunge_by_stock_top(
    path: &Toolpath,
    mode: Mode,
    solids: &[&[Triangle]],
    tool_r: f64,
    z_tol: f64,
    excess: f64,
    warns: &mut Vec<Warning>,
) {
    if matches!(mode, Mode::Radial | Mode::Revolve | Mode::Rotary)
        || solids.is_empty()
        || !(z_tol.is_finite() && excess.is_finite() && tool_r.is_finite() && tool_r >= 0.0)
        || !solids.iter().all(|s| closed_shell(s))
    {
        return;
    }
    let e = excess.max(0.0);
    warns.retain(|w| {
        let Warning::PlungeTooDeep { at, limit_mm, .. } = *w else { return true };
        let Some(m) = path.moves.get(at) else { return true };
        let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
        if m.kind == MoveKind::Rapid
            || !m.axis.is_none_or(|a| is_upright(&a))
            || !(m.from.is_finite() && m.to.is_finite() && limit_mm.is_finite())
            || dx * dx + dy * dy > z_tol * z_tol
            || m.to.z >= m.from.z
        {
            return true;
        }
        let c = Point2::new(m.to.x, m.to.y);
        let Some(top) = top_within(solids, (c, c), tool_r + e) else { return true };
        let bite = m.from.z.min(top + e) - m.to.z;
        // Kept unless the bite is proven within the limit (a NaN keeps it).
        bite.partial_cmp(&(limit_mm + z_tol)).is_none_or(|o| o.is_gt())
    });
}

#[cfg(test)]
#[path = "plunge_stock_top_tests.rs"]
mod tests;
