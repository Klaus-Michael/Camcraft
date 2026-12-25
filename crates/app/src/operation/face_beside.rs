//! What stands in and beside a Face's rows, read from the document's
//! solids: the islands in its holes (M13.11, #2437) and the zones beside
//! its two Y edges, which decide how far a bull-nose or a mill with a lead
//! angle runs past each edge (#7115, #8127). Split from `generate` along the
//! domain seam (400-line law).
//!
//! Provenance: our own; the flat at a cutter's tip is `Tool::face_width`
//! (plain cutter geometry). No vendor material consulted.

use super::boundary_turn::turn_region;
use super::*;

/// A named solid, as `multiaxis_deburr_op::obstacle_facets` lists it.
pub(super) type Named = (String, Vec<Triangle>);

/// M13.11: under the cut-across law the facer needs to know which holes of
/// its region hold material standing above the face (an island, lifted
/// over) and which are air (cut across) - the outline of the material
/// above the cut plane, in the facer's own turned frame.
pub(super) fn islands(
    holes: machining2d::FaceHoles,
    material: &Material,
    cut_z: f64,
    turn: f64,
) -> Result<Option<Region>, GenError> {
    let standing = match holes {
        machining2d::FaceHoles::CutAir => super::material_source::standing_above(material, cut_z),
        // #2437: under the lift law a hole counts only where material
        // stands at the cut plane in or beside it; a hole wholly below the
        // plane is no hole of the face.
        machining2d::FaceHoles::Lift => super::material_source::standing_at(material, cut_z),
        machining2d::FaceHoles::Through => None,
    };
    standing.map(|s| turn_region(&s, turn)).transpose()
}

/// The outline of the facets that rise above the plane `z`
/// (`material_source::standing_above` has the law). `None` when the slice
/// refuses.
pub(super) fn outline_above(facets: &[Triangle], z: f64) -> Option<Region> {
    let above: Vec<Triangle> = facets
        .iter()
        .filter(|t| t.a.z.max(t.b.z).max(t.c.z) > z + 1e-6)
        .copied()
        .collect();
    if above.is_empty() {
        return Some(Region::empty());
    }
    slice::project(&above, FOOTPRINT_SAMPLES).ok()
}

/// How near the outer row's steel may come to a solid before its edge
/// counts as taken, mm: the fixture law reads contact as a strike, and the
/// mesh laws read within the gouge tolerance.
const CLEAR: f64 = 0.02;

/// What can stand beside a Face's edge.
pub(super) struct Beside<'a> {
    /// The source's facets, in the frame the rows run in.
    pub source: &'a [Triangle],
    /// The parts a stock source holds and the setup's other parts, before
    /// `frame`.
    pub parts: [&'a [Triangle]; 2],
    pub frame: Option<&'a crate::cl::TiltedFrame>,
    /// The setup's fixtures, in the frame the rows run in.
    pub fixtures: &'a dyn Fn() -> Vec<Named>,
    /// The tool assembly, `verify::steel_stack`: a shank or a holder wider
    /// than the cutter reaches a tall solid that the cutter clears.
    pub stack: &'a [verify::SteelBand],
    /// The boundary's forbidden zones, before the turn.
    pub band: &'a [(&'static str, Region)],
    /// The protected items' keep-out at a tip height, turned.
    pub keep_at: &'a dyn Fn(f64) -> Result<Region, GenError>,
}

impl Beside<'_> {
    /// Every zone in the turned frame, each with how far past the cutter's
    /// edge the steel that meets it reaches; `None` when an outline cannot
    /// be read.
    fn zones(&self, cut_z: f64, r: f64, turn: f64) -> Result<Option<Vec<(Region, f64)>>, GenError> {
        let mut zones = vec![((self.keep_at)(cut_z)?, 0.0)];
        for (_, zone) in self.band {
            zones.push((turn_region(zone, turn)?, 0.0));
        }
        let parts = self.parts.map(|part| self.frame.map_or_else(|| part.to_vec(), |f| f.local_facets(part)));
        let fixtures = (self.fixtures)();
        let solids: Vec<&[Triangle]> = std::iter::once(self.source)
            .chain(parts.iter().map(Vec::as_slice))
            .chain(fixtures.iter().map(|(_, facets)| facets.as_slice()))
            .collect();
        // The cutter from Cut Z up, then each band that is wider than it.
        let wider = self.stack.iter().filter(|b| b.r > r && b.hi > b.lo).map(|b| (b.lo, b.r - r));
        for (above, reach) in std::iter::once((0.0, 0.0)).chain(wider) {
            for solid in &solids {
                let Some(standing) = outline_above(solid, cut_z + above) else { return Ok(None) };
                zones.push((turn_region(&standing, turn)?, reach));
            }
        }
        Ok(Some(zones))
    }
}

/// #7115: how far the outer rows of a Face run the cutter's edge past the
/// laid region's low and high Y edge. A tool whose flat at the tip
/// (`width`, `Tool::face_width`) is narrower than its diameter runs half the
/// difference past a free edge, so the flat reaches the edge and no material
/// stays: a bull-nose its corner radius, a mill with a lead angle also what
/// its edge leans out (#8127). An edge with something beside it (a
/// boundary's forbidden side, a part or a fixture that the cutter, the shank
/// or the holder would meet, a protected item) keeps the tangent row: 0. So
/// does a square or ball cutter, and every edge when the zones cannot be
/// read.
pub(super) fn edge_over(
    laid: &Region,
    p: &machining2d::FaceParams,
    width: f64,
    turn: f64,
    beside: &Beside<'_>,
) -> Result<[f64; 2], GenError> {
    let Some((lo, hi)) = laid.bounds() else {
        return Ok([0.0; 2]); // the facing law refuses an empty footprint by name
    };
    let d = p.tool_diameter;
    if !(width > 0.0 && width < d) {
        return Ok([0.0; 2]);
    }
    let past = (d - width) * 0.5;
    let Some(zones) = beside.zones(p.cut_z, d * 0.5, turn)? else { return Ok([0.0; 2]) };
    let free = |low: bool| -> Result<bool, GenError> {
        for (zone, reach) in &zones {
            let (mx, my) = (d + p.stepover.max(0.0) * 0.5 + reach, past + reach + CLEAR);
            let (y0, y1) = if low { (lo.y - my, lo.y) } else { (hi.y, hi.y + my) };
            let strip = Region::new(vec![Loop::new(vec![
                Point2::new(lo.x - mx, y0),
                Point2::new(hi.x + mx, y0),
                Point2::new(hi.x + mx, y1),
                Point2::new(lo.x - mx, y1),
            ])?])?;
            if strip.intersect(zone)?.area().abs() > 1e-2 {
                return Ok(false);
            }
        }
        Ok(true)
    };
    let over = |free: bool| if free { past } else { 0.0 };
    Ok([over(free(true)?), over(free(false)?)])
}

/// A ridge or a band this small is not stated, mm: under each tolerance of
/// a face, and over the rounding of a stock edge.
const REST_EPS: f64 = 1e-3;

/// #8127, #8271: says what the flat of the tool leaves above Cut Z: along an
/// edge that it does not reach (a wall, or one row wider than the flat) and
/// beside a bridged hole. A mill with a lead angle leaves a band, a corner
/// radius a ridge of the stated height. The notes are lost coverage: such a
/// Face reads incomplete, never `ok`.
pub(super) fn with_flat_rest(mut path: Toolpath, rest: &machining2d::FlatRest, tool: &crate::tools::Tool) -> Toolpath {
    let (d, width, corner) = (tool.diameter, tool.face_width(), tool.tip_corner_r());
    let leans = (d - width) * 0.5 > corner + 1e-9;
    let (why, instead) = if leans { ("its lead angle", "a 90 degree mill") } else { ("its corner radius", "a flat end mill") };
    let band = rest.edges[0].max(rest.edges[1]);
    // The corner circle stands this high over the face, `band` past the flat.
    let ridge = corner - (corner * corner - band * band).max(0.0).sqrt();
    let mut lost = Vec::new();
    if leans && band > REST_EPS {
        lost.push(format!(
            "a band up to {band:.2} mm wide stays above Cut Z beside an edge of the face that is not free: the {d:.2} mm tool cuts only {width:.2} mm wide at its tip ({why}) - use {instead} there"
        ));
    } else if !leans && ridge > REST_EPS {
        lost.push(format!(
            "a ridge up to {ridge:.3} mm high and {band:.2} mm wide stays above Cut Z along an edge of the face: the {d:.2} mm tool cuts only {width:.2} mm wide at its tip ({why}) - use {instead} there"
        ));
    }
    if let Some(area) = rest.holes {
        lost.push(format!(
            "{area:.2} mm^2 beside the bridged holes stays above Cut Z: the {d:.2} mm tool cuts only {width:.2} mm wide at its tip ({why}) - use {instead} there"
        ));
    }
    path.notes.extend(lost.iter().cloned());
    path.take_lost(lost);
    path
}
