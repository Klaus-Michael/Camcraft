//! What the rows of a Face leave above Cut Z because the tool cuts flat on
//! less than its diameter (#8271): the band along each Y edge, and the strip
//! beside a bridged hole.
//!
//! Provenance: our own; plain cutter geometry (`Tool::face_width`) over the
//! rows and the hole pieces that `face` itself lays. No vendor material
//! consulted.

use super::face::FaceParams;
use super::face_holes;
use super::gen_error::GenError;
use super::pocket::MIN_STEP;
use crate::geo2d::Region;

/// The material that the flat of the tool does not reach at Cut Z.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlatRest {
    /// The width of the band along the low and the high Y edge, mm; 0 where
    /// the flat reaches the edge.
    pub edges: [f64; 2],
    /// The area beside the bridged holes, mm^2, that the rows cross with the
    /// flat only where no hole parts them.
    pub holes: Option<f64>,
}

/// Reads the rows of [`super::face_over`] with the flat `width` (what the
/// tool cuts at Cut Z in one row, `Tool::face_width`) in place of the
/// diameter. `solid` is the outline that the face got. The picks and the
/// lead-in do not matter: they move no row. A tool as wide at its tip as its
/// diameter leaves nothing here: `face` states what such a tool leaves.
pub fn face_flat_rest(region: &Region, p: &FaceParams, solid: Option<&Region>, width: f64) -> Result<FlatRest, GenError> {
    p.validate()?;
    let d = p.tool_diameter;
    let Some((lo, hi)) = region.bounds() else {
        return Ok(FlatRest::default()); // the facing law refuses an empty footprint by name
    };
    if width >= d - 1e-9 {
        return Ok(FlatRest::default());
    }
    let (r, half) = (d * 0.5, width.max(0.0) * 0.5); // `max` reads a NaN as 0: no flat
    let ys = super::face_rows::face_rows(lo.y, hi.y, p)?;
    let (Some(first), Some(last)) = (ys.first(), ys.last()) else {
        return Ok(FlatRest::default());
    };
    let edges = [(first - half - lo.y).max(0.0), (hi.y - last - half).max(0.0)];
    // With no flat there is one row (`rows_clear`), and the two bands are
    // the whole face.
    if width.is_nan() || width < MIN_STEP {
        return Ok(FlatRest { edges, holes: None });
    }
    let grown = face_holes::forbidden(region, p.holes, solid, r)?.grown;
    if grown.is_empty() {
        return Ok(FlatRest { edges, holes: None });
    }
    let rows: Vec<(f64, f64, f64)> = ys.iter().map(|&y| (y, lo.x - r, hi.x + r)).collect();
    let pieces: Vec<Vec<(f64, f64)>> = rows.iter().map(|&(y, a, b)| face_holes::pieces(&grown, y, a, b)).collect();
    Ok(FlatRest { edges, holes: face_holes::uncut(region, &rows, &pieces, half)? })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::{Loop, Point2};
    use crate::machining2d::FaceHoles;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
        Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).expect("loop")
    }

    /// A 10 mm tool at a 5 mm stepover.
    fn p(edge_over: [f64; 2]) -> FaceParams {
        FaceParams {
            tool_diameter: 10.0,
            edge_over,
            stepover: 5.0,
            clearance_z: 5.0,
            cut_z: 0.0,
            top_z: None,
            stepdown: None,
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            blend_turns: false,
            blend_radius: None,
            holes: FaceHoles::Lift,
            stock_top: None,
        }
    }

    #[test]
    fn the_bands_are_what_the_flat_does_not_reach_at_each_edge() {
        let strip = |w: f64| Region::new(vec![rect(0.0, 0.0, 40.0, w)]).expect("region");
        for (wide, over, width, want) in [
            (9.0, [0.0, 0.0], 0.0, [4.5, 4.5]),   // no flat: one centred row
            (9.0, [0.0, 0.0], 8.0, [0.5, 0.5]),   // two walls: one centred row
            (9.0, [1.0, 0.0], 8.0, [0.0, 1.0]),   // the row moves its flat to the free edge
            (30.0, [1.0, 0.0], 8.0, [0.0, 1.0]),  // many rows, tangent at the wall
            (30.0, [1.0, 1.0], 8.0, [0.0, 0.0]),  // both edges free
            (30.0, [0.0, 0.0], 10.0, [0.0, 0.0]), // a square mill
        ] {
            let got = face_flat_rest(&strip(wide), &p(over), None, width).expect("rest");
            assert!(got.edges.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-9), "{wide} {over:?} {width}: {got:?}");
            assert_eq!(got.holes, None);
        }
    }

    #[test]
    fn the_strip_beside_a_bridged_hole_is_read_with_the_flat() {
        let region = Region::new(vec![rect(0.0, 0.0, 100.0, 100.0), {
            let mut hole = rect(40.0, 40.0, 60.0, 60.0).points().to_vec();
            hole.reverse();
            Loop::new(hole).expect("hole")
        }])
        .expect("region");
        // The rows stop tangent to the hole, and the flat 1 mm before it.
        let rest = face_flat_rest(&region, &p([1.0; 2]), None, 8.0).expect("rest");
        assert!(rest.holes.is_some_and(|a| a >= 40.0 - 1e-6), "two sides of 20 x 1 mm at least: {rest:?}");
        assert_eq!(face_flat_rest(&region, &p([0.0; 2]), None, 10.0).expect("rest"), FlatRest::default(), "a square mill");
        let through = FaceParams { holes: FaceHoles::Through, ..p([1.0; 2]) };
        assert_eq!(face_flat_rest(&region, &through, None, 8.0).expect("rest").holes, None, "no hole is bridged");
    }
}
