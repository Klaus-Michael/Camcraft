//! The path sweep of the shape mask, with its two engagement meters (#1768, #3581).
//! A feed of kind Feed that keeps its Z is a planar cut: its width is the first number
//! (`max_cut_width`). Each other cutting move (a ramp, a helix, a plunge, a feed that
//! climbs) is a non-planar cut: its lateral width in the stock that still stands at
//! its own depth, with its angle, is the second number ([`InclinedCut`]). The stock
//! depth map is updated in path order, each chord before the next is measured.
//! Within a chord it is lowered step by step as the tool descends; the rim meter
//! looks forward, so that inner order changes no reading.
//! Provenance: our own measure; no vendor material consulted.

use camcraft_motion::cl::{ArcMove, Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::Point2;

use super::mask_grid::{CHORD_TOL, Grid};
use super::shape_mask::CutDepth;

/// The widest contact of one chord of a non-planar cutting move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InclinedCut {
    /// Index of the move in `Toolpath::moves`.
    pub move_index: usize,
    /// Lateral width in standing stock (mm), 0 to the tool diameter.
    pub width: f64,
    /// Angle to the XY plane (deg): 90 is a plunge. A helix reads its true lead
    /// angle (the arc length, not the chord). 0 is a level chord that is not on the
    /// planar number: a level move of kind Plunge, the flat end of a vertical arc.
    pub angle_deg: f64,
    /// Where the widest contact of the chord is, and the tool Z there.
    pub at: Point2,
    pub z: f64,
}

pub(super) struct Swept {
    pub swept: Vec<bool>,
    pub out_of_grid_moves: usize,
    pub first_out_point: Option<Point2>,
    pub max_cut_width: f64,
    pub worst_cut_point: Option<Point2>,
    pub inclined: Vec<InclinedCut>,
}

/// Sweep `path` over the grid in order. `swept_z` is the stock depth map at the
/// start (infinite where nothing is cut yet).
pub(super) fn sweep_path(
    grid: &Grid,
    expected: &[bool],
    mut swept_z: Vec<f64>,
    path: &Toolpath,
    r: f64,
    depth: CutDepth,
) -> Swept {
    let mut out = Swept {
        swept: vec![false; grid.len()],
        out_of_grid_moves: 0,
        first_out_point: None,
        max_cut_width: 0.0,
        worst_cut_point: None,
        inclined: Vec::new(),
    };
    for (move_index, mv) in path.moves.iter().enumerate() {
        if mv.kind == MoveKind::Rapid {
            continue;
        }
        let planar = mv.kind == MoveKind::Feed && (mv.from.z - mv.to.z).abs() <= f64::EPSILON;
        for (pa, pb) in mv.segments3(CHORD_TOL) {
            let p2a = Point2::new(pa.x, pa.y);
            let p2b = Point2::new(pb.x, pb.y);
            if !grid.segment_in_bounds(p2a, p2b, r) {
                out.out_of_grid_moves += 1;
                if out.first_out_point.is_none() {
                    out.first_out_point = Some(if grid.cell_of(p2a).is_none() { p2a } else { p2b });
                }
            }
            let clipped = depth.clip(pa, pb);
            let len = (p2b.x - p2a.x).hypot(p2b.y - p2a.y);
            let mut widest = (0.0f64, p2b, pb.z);
            if len > 1e-9 {
                let steps = (len / grid.cell).ceil().max(1.0) as usize;
                let dir = (p2b.x - p2a.x, p2b.y - p2a.y);
                let level = 0.5 * (pa.z + pb.z);
                let mut prev = (p2a, if planar { level } else { pa.z });
                for s in 1..=steps {
                    let t = s as f64 / steps as f64;
                    let cur = Point2::new(p2a.x + dir.0 * t, p2a.y + dir.1 * t);
                    let z = if planar { level } else { pa.z + t * (pb.z - pa.z) };
                    let tan = move_tangent(mv.arc, cur, dir);
                    let w = grid.contact_width(cur, tan, z, r, expected, &swept_z);
                    if planar && w > out.max_cut_width {
                        out.max_cut_width = w;
                        out.worst_cut_point = Some(cur);
                    }
                    if w > widest.0 {
                        widest = (w, cur, z);
                    }
                    // Record the lowest actual cutter depth at each covered cell, not
                    // the segment endpoint depth across its entire XY footprint.
                    let in_depth = planar && clipped.is_some();
                    grid.sweep_capsule((prev.0, cur), r, (prev.1, z), in_depth, &mut out.swept, &mut swept_z);
                    prev = (cur, z);
                }
            } else {
                if pb.z < pa.z {
                    widest.0 = grid.plunge_width(p2b, pb.z, r, expected, &swept_z);
                }
                grid.sweep_capsule((p2a, p2b), r, (pa.z, pb.z), false, &mut out.swept, &mut swept_z);
            }
            // A stepped planar chord marked its cut cells above; every other chord
            // (a zero-length planar one too, as before #3581) marks its clipped part.
            if !(planar && len > 1e-9)
                && let Some((a, b)) = clipped
            {
                let seg = (Point2::new(a.x, a.y), Point2::new(b.x, b.y));
                grid.sweep_capsule(seg, r, (a.z, b.z), true, &mut out.swept, &mut swept_z);
            }
            if planar {
                continue;
            }
            out.inclined.push(InclinedCut {
                move_index,
                width: widest.0,
                angle_deg: (pb.z - pa.z).abs().atan2(run_length(mv, p2a, len)).to_degrees(),
                at: widest.1,
                z: widest.2,
            });
        }
    }
    out
}

/// The XY travel of one chord: for an arc in the XY plane, the arc it stands for.
fn run_length(mv: &Move, from: Point2, chord: f64) -> f64 {
    if let Some(a) = mv.arc
        && a.plane.is_xy()
    {
        let radius = (from.x - a.center.x).hypot(from.y - a.center.y);
        if radius > 0.5 * chord && chord > 0.0 {
            return 2.0 * radius * (0.5 * chord / radius).asin();
        }
    }
    chord
}

fn move_tangent(arc: Option<ArcMove>, cur: Point2, chord: (f64, f64)) -> (f64, f64) {
    if let Some(a) = arc
        && a.plane.is_xy()
    {
        let rx = cur.x - a.center.x;
        let ry = cur.y - a.center.y;
        if rx * rx + ry * ry > 1e-12 {
            return if a.ccw { (-ry, rx) } else { (ry, -rx) };
        }
    }
    chord
}
