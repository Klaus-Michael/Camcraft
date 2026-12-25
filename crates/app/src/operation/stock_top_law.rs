//! Issue #1091: generate's wiring of `verify::acquit_by_stock_top` - a vertical dive the column law convicted against the stock's highest point is re-read against the stock and part solids under the tool; our own reading of the shop rule "never rapid into uncut stock", no vendor material consulted.

use std::borrow::Cow;

use crate::cl::Toolpath;
use crate::operation::SrcRef;
use crate::geometry::Triangle;
use crate::tools::ToolGeom;
use crate::verify::{self, Mode, VerifyContext, Warning};

use super::material::{Material, Z_TOL};

/// Re-read `warns`' dive convictions against the solids that bound what
/// the op can meet, in the path's own frame: `stock`, the stock the
/// column law judged (`material_source::judged_stock`), and `part`, the
/// op's own material. With no judged stock the column law read the op's
/// region in its place - no solid bounds that reading, so every
/// conviction stands. The caller passes no stock either when the stock's
/// chord is unknown (#1091 review, #1056: a from-model copy whose source
/// is gone - `model_fidelity::stock_fidelity_known`). `excess` is the op's model excess (#864/#904):
/// the material may stand that much outside its facets. Only removes
/// convictions (see the sim's module). #2658: the feed plunges of law (d3)
/// too (`verify::acquit_plunge_by_stock_top`).
pub(super) fn acquit(
    path: &Toolpath,
    mode: Mode,
    stock: Option<&[Triangle]>,
    part: &[Triangle],
    tool: &ToolGeom,
    excess: f64,
    warns: &mut Vec<Warning>,
) {
    let Some(stock) = stock else { return };
    if warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. })) {
        verify::acquit_by_stock_top(path, mode, &[stock, part], tool, Z_TOL, excess, warns);
    }
    // #2658: a feed plunge (#3679) the depth law read against the stock's
    // highest point, re-read against the same solids under the tool.
    if warns.iter().any(|w| matches!(w, Warning::PlungeTooDeep { .. })) {
        verify::acquit_plunge_by_stock_top(path, mode, &[stock, part], tool.radius, Z_TOL, excess, warns);
    }
}

/// #5448: law (c4) reads a column no move has cut at the stock's highest
/// point too, so its convictions are re-read the same way
/// (`verify::acquit_kerf_by_stock_top`): against `stock` and `part`
/// under the band, in the frame `cx` was judged in, `bodies` as the
/// verdict read them. With no stock, as for a dive, every conviction
/// stands; the caller passes [`kerf_stock`]. Only removes convictions.
pub(super) fn acquit_kerf(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    stock: Option<&[Triangle]>,
    part: &[Triangle],
    warns: &mut Vec<Warning>,
) {
    let Some(stock) = stock else { return };
    if !warns.iter().any(|w| matches!(w, Warning::ShankHit { part: false, .. })) {
        return;
    }
    verify::acquit_kerf_by_stock_top(path, cx, bodies, &[stock, part], Z_TOL, warns);
}

/// #1091 and #5448: both re-reads of one verdict, in the frame `cx` was
/// judged in - [`acquit`] for a dive against `stock`, then [`acquit_kerf`]
/// for law (c4)'s band against `kerf` ([`kerf_stock`] in that frame),
/// each with `m`, the op's material as the verdict read it. The caller
/// passes no solid for a stock whose chord is unknown. Only removes
/// convictions.
pub(super) fn acquit_both(
    path: &Toolpath,
    cx: &VerifyContext,
    m: &Material,
    stock: Option<&[Triangle]>,
    kerf: Option<&[Triangle]>,
    warns: &mut Vec<Warning>,
) {
    acquit(path, cx.mode, stock, &m.facets, cx.tool, m.excess, warns);
    acquit_kerf(path, cx, &m.bodies, kerf, &m.facets, warns);
}

/// #5448: the stock [`acquit_kerf`] reads, in the world frame: the judged
/// stock, else - for a Stock source, whose source IS the stock and has no
/// separate judged one - the source's own facets (`material`), as the tap
/// entry and the band around the parts read it. Under a compound index
/// the verdict caps an uncut column at the corner max of the stock's world
/// box in the plane's frame, far over a turned stock's own top; with no
/// stock to re-read, every pass of a Stock pocket there was a shank hit.
/// A model source with no judged stock keeps none: its region stands in.
pub(super) fn kerf_stock<'a>(judged: Option<&'a [Triangle]>, src: &SrcRef, material: &'a [Triangle]) -> Option<&'a [Triangle]> {
    judged.or_else(|| matches!(src, SrcRef::Stock).then_some(material))
}

/// #5645 review: every solid a tilted plane's corner cap was raised over
/// (`first_traverse::tilted_stock_top`: the stock and the op's own
/// material), for `VerifyContext::cap_solids`, in the plane's frame.
/// `stock` is [`tilted_solid`]'s answer and `part` the material's facets,
/// the pair [`acquit`] reads. A part taller than its stock is material
/// over the slab, so the slab alone proves no shank clear. No stock solid
/// gives no list: the part alone bounds nothing, and the cap stands.
pub(super) fn cap_solids<'a>(stock: Option<&'a [Triangle]>, part: &'a [Triangle]) -> Vec<&'a [Triangle]> {
    let Some(stock) = stock else { return Vec::new() };
    if part.is_empty() { vec![stock] } else { vec![stock, part] }
}

/// #4816: the stock solid a tilted plane's shank law may read under its
/// corner cap (the first of `VerifyContext::cap_solids`), in the plane's frame.
/// `judged` is the judged stock's facets in that frame, and `stock_box`
/// builds the stock box there for a stock that has no facets (a box or a
/// cylinder: the box is the solid, or holds it). An unknown stock chord
/// (#1056, `model_fidelity::stock_fidelity_known`) gives no solid, and
/// never the box in its place: the corner cap stands and the hit stays.
/// The sim gates what is passed here once more (closed shell, excess).
pub(super) fn tilted_solid<'a>(
    judged: Option<&'a [Triangle]>,
    fidelity_known: bool,
    stock_box: impl FnOnce() -> Option<Vec<Triangle>>,
) -> Option<Cow<'a, [Triangle]>> {
    if !fidelity_known {
        return None;
    }
    match judged {
        Some(s) if !s.is_empty() => Some(Cow::Borrowed(s)),
        _ => stock_box().filter(|s| !s.is_empty()).map(Cow::Owned),
    }
}

#[cfg(test)]
mod tests {
    use super::{cap_solids, tilted_solid};
    use crate::geometry::{Point3, cube};

    /// #5645 review: a stock whose chord is unknown is no solid to acquit
    /// against, and the box does not stand in for it.
    #[test]
    fn an_unknown_stock_chord_passes_no_solid_and_no_box() {
        let mesh = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0));
        let facets = mesh.facets.to_vec();
        let boxed = || Some(facets.clone());
        assert!(tilted_solid(Some(&facets), false, boxed).is_none());
        assert!(tilted_solid(Some(&[]), false, boxed).is_none());
        assert!(tilted_solid(None, false, boxed).is_none());
        // Known: the judged stock, or the box for a stock with no facets.
        assert_eq!(tilted_solid(Some(&facets[..2]), true, boxed).map(|s| s.len()), Some(2));
        assert_eq!(tilted_solid(None, true, boxed).map(|s| s.len()), Some(facets.len()));
        assert!(tilted_solid(None, true, || Some(Vec::new())).is_none());
        assert!(tilted_solid(None, true, || None).is_none());
    }

    /// #5645 review: the part is under the cap with the stock, and never
    /// without it.
    #[test]
    fn the_cap_solids_are_the_stock_and_the_part_or_nothing() {
        let stock = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0)).facets.to_vec();
        let part = cube(Point3::new(2.0, 2.0, 0.0), Point3::new(8.0, 8.0, 30.0)).facets.to_vec();
        let both = cap_solids(Some(&stock), &part);
        assert_eq!(both.len(), 2);
        assert!(std::ptr::eq(both[0], &stock[..]) && std::ptr::eq(both[1], &part[..]));
        assert_eq!(cap_solids(Some(&stock), &[]).len(), 1, "no part: the stock alone");
        assert!(cap_solids(None, &part).is_empty(), "no stock solid: no acquittal");
    }
}
