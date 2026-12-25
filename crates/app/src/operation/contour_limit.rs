//! The Limit boundary of a 2D Contour, at the generator's arms: which
//! arms a Limit can trim (the picked rings and runs of a selection), the
//! refusal by name of the others, and the trim itself, after the area
//! law, through `machining2d::confine_to_limit`.
//!
//! Provenance: machining-region containment of published CAM practice
//! (a toolpath kept to a bounding region); the laws are ours. No vendor
//! material consulted.

use super::*;
use crate::machining2d::{Confined, confine_to_limit};

/// Why the Contour arm about to run cannot honor a Limit boundary, or
/// `None` (no Limit set, or the picked-selection arm, which trims).
pub(super) fn arm_refusal(
    area: Option<&AreaCtx>,
    params: &OpParams,
    src: &SrcRef,
    sketch: bool,
    open: bool,
) -> Option<GenError> {
    if !matches!(params, OpParams::Contour { .. }) || !area.is_some_and(|c| c.controls.has_limit()) {
        return None;
    }
    let why = if open {
        "a Limit boundary trims the rings a 2D Contour rides, and an open boundary makes it ride the open chain instead - remove one of them"
    } else if sketch {
        "a Limit boundary trims picked model rings - a sketch Contour rides its drawn chains; draw them to the extent to cut instead"
    } else if !matches!(src, SrcRef::Selection(_)) {
        "a Limit boundary trims the picked rings of a 2D Contour - pick the outline's edges or faces as the selection instead of the whole model"
    } else {
        return None;
    };
    Some(GenError::Invalid(why.into()))
}

/// A selection of open runs only, with a Limit set: the Limit trims the
/// rings of a closed outline, and the runs are cut as picked.
pub(super) const RUNS_ONLY: &str = "a Limit boundary trims the closed rings a 2D Contour rides, and these picks are open runs only - pick the closed outline, or pick the runs to the extent to cut and remove the Limit";

/// The Limit of `ctx`, read before the area law takes the context.
pub(super) fn limit_of(ctx: Option<&AreaCtx>) -> Result<Option<Region>, GenError> {
    ctx.map_or(Ok(None), AreaCtx::limit)
}

/// The selection arm's rings and runs inside `limit` (unchanged with
/// none): the rings it crosses become open runs that the arm's run pass
/// cuts on their air side.
pub(super) fn confine(region: Region, runs: Vec<Vec<Point2>>, limit: Option<&Region>) -> Result<Confined, GenError> {
    match limit {
        None => Ok(Confined { rings: region, runs, opened: 0, note: None }),
        Some(l) => confine_to_limit(&region, &runs, l),
    }
}

/// The rings, the runs and the note the selection arm cuts after the
/// Limit trim. A named triple: the tuple trips `clippy::type_complexity`.
pub(super) struct SelectionCut {
    pub(super) region: Region,
    pub(super) runs: Vec<Vec<Point2>>,
    pub(super) note: Option<String>,
}

/// The selection arm's Limit seam. The area law runs on the closed rings
/// first. Then the Limit trims them.
pub(super) fn selection(
    loops: Vec<Loop>,
    runs: Vec<Vec<Point2>>,
    area: &mut Option<AreaCtx>,
    inside: bool,
) -> Result<SelectionCut, GenError> {
    let mut limit = None;
    let region = if loops.is_empty() {
        Region::empty()
    } else {
        let mut ctx = area.take();
        if let Some(c) = &mut ctx {
            c.contour_side(inside);
        }
        limit = limit_of(ctx.as_ref())?;
        super::area::apply_area_controls(Region::new(loops)?, ctx.as_ref())?
    };
    let confined = confine(region, runs, limit.as_ref())?;
    Ok(SelectionCut { region: confined.rings, runs: confined.runs, note: confined.note })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
        Loop::new(vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ])
        .expect("ring")
    }

    fn limit_ctx(limit: Region) -> AreaCtx {
        AreaCtx {
            controls: crate::operation::types::AreaControls::default(),
            family: super::super::boundary::Family::Contour,
            native: super::super::boundary::Native::ToolOutside,
            tool_r: 5.0,
            leave: 0.0,
            stock: None,
            blocked: None,
            islands: false,
            extra: vec![(crate::operation::types::BoundaryMode::Limit, limit)],
            open: None,
            lane: None,
            unit: crate::units::Unit::Millimeters,
        }
    }

    #[test]
    fn a_selection_with_no_limit_keeps_the_ring_and_the_run() {
        let run = vec![Point2::new(0.0, 0.0), Point2::new(8.0, 0.0)];
        let cut = selection(vec![ring(0.0, 0.0, 40.0, 40.0)], vec![run.clone()], &mut None, false).expect("selection");
        assert!(cut.note.is_none());
        assert_eq!(cut.runs, vec![run]);
        assert!(!cut.region.is_empty());
    }

    #[test]
    fn a_limit_that_crosses_a_ring_opens_it_into_a_run() {
        let limit = Region::new(vec![ring(-10.0, -10.0, 20.0, 50.0)]).expect("limit");
        let mut area = Some(limit_ctx(limit));
        let cut = selection(vec![ring(0.0, 0.0, 40.0, 40.0)], Vec::new(), &mut area, false).expect("selection");
        assert!(cut.region.is_empty(), "a ring the Limit crosses is not left closed");
        assert!(!cut.runs.is_empty(), "the kept stretch is an open run");
        let note = cut.note.expect("the Limit names what it cut");
        assert!(note.contains("Limit boundary"), "{note}");
    }
}
