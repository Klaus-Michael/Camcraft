//! Ball-center polyline discretization and 3-D segment distance, split from
//! `scan.rs` by the 400-line law (#7588).
//! Provenance: sagitta arc-chord discretization and closed-form 3-D
//! point-to-segment distance.

use super::super::arc_true::arc_chords3;
use super::super::ridge::closed_ring_ids;
use super::super::scan_arc::{ScanArc, xy_arc_pieces};
use super::CenterPath;
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

/// The ball-center polyline the path sweeps: rapids excluded, arcs
/// reduced to their sagitta chords with Z interpolated - an XY arc's
/// chords each carrying the true arc piece every distance is read
/// off (#413, `scan_arc`) - everything
/// lifted by `center_lift` - `r` for a tip-stored ball-mill path (the
/// exact discretization `subtract_ball` cuts with), 0.0 for a turning
/// path whose positions are already nose centers (M5.2 E).
///
/// A POSED move lifts along its pose, not along Z (M13 rotary): the
/// stream locates the tool tip, and a leaning ball's center stands
/// `r` up the tool axis from it - the probe frame's own reading. The
/// move's start rides the pose the previous move held (the post keeps
/// the tilt modal), its end the pose it states. A prismatic move - no
/// axis, or the exact Z column - lifts by `+center_lift` in Z, bit for
/// bit the law every 3-axis verdict and golden was measured with.
/// Each segment comes with the closed iso-Z ring its move rides
/// (`ridge::closed_ring_ids`; 0 for none) - the flank law's "two
/// distinct passes" (M13.9).
pub(in crate::stock_sim) fn center_segments_tagged(
    moves: &[Move],
    center_lift: f64,
    chord_tol: f64,
) -> CenterPath {
    let ring_of = closed_ring_ids(moves);
    let mut rings: Vec<u32> = Vec::new();
    let lift = |p: Point3, axis: Option<[f64; 3]>| -> Point3 {
        match axis {
            Some(a) if !crate::cl::is_vertical(&a) && center_lift != 0.0 => Point3::new(
                p.x + a[0] * center_lift,
                p.y + a[1] * center_lift,
                p.z + a[2] * center_lift,
            ),
            _ => Point3::new(p.x, p.y, p.z + center_lift),
        }
    };
    let mut segs = Vec::new();
    let mut arcs: Vec<Option<ScanArc>> = Vec::new();
    let mut held: Option<[f64; 3]> = None;
    let mut last_ring = 0u32;
    for (i, m) in moves.iter().enumerate() {
        // The segments the previous move added carry ITS ring; this
        // move's are tagged by the next iteration (or the tail below).
        rings.resize(segs.len(), last_ring);
        last_ring = ring_of.get(i).copied().unwrap_or(0);
        let was = held;
        if m.axis.is_some() {
            held = m.axis;
        }
        if m.kind == MoveKind::Rapid || !m.is_finite() {
            continue;
        }
        let tilted = |a: Option<[f64; 3]>| a.is_some_and(|a| !crate::cl::is_vertical(&a));
        if tilted(held) || tilted(was) {
            // Posed: its own 3-D pieces, each end lifted along the pose
            // it stands in - the move's start on the one held coming
            // in, everything after on the one it holds (a move stating
            // nothing keeps the modal tilt, as the post does).
            for (j, (a, b)) in arc_chords3(m, chord_tol).into_iter().enumerate() {
                let pa = if j == 0 { was } else { held };
                segs.push((lift(a, pa), lift(b, held)));
            }
            continue;
        }
        match m.arc {
            None => segs.push((
                Point3::new(m.from.x, m.from.y, m.from.z + center_lift),
                Point3::new(m.to.x, m.to.y, m.to.z + center_lift),
            )),
            // XZ / YZ arcs (M11.2 A): their own 3-D chords, lifted.
            Some(arc) if !arc.plane.is_xy() => {
                for (a, b) in arc_chords3(m, chord_tol) {
                    segs.push((
                        Point3::new(a.x, a.y, a.z + center_lift),
                        Point3::new(b.x, b.y, b.z + center_lift),
                    ));
                }
            }
            // XY arcs measure on the true circle (#413, `scan_arc`);
            // each piece keeps `arc_chords`' chord for indexing.
            Some(arc) => {
                for (seg, piece) in xy_arc_pieces(m, arc, center_lift, chord_tol) {
                    arcs.resize(segs.len(), None);
                    segs.push(seg);
                    arcs.push(piece);
                }
            }
        }
    }
    rings.resize(segs.len(), last_ring);
    arcs.resize(segs.len(), None);
    (segs, arcs, rings)
}

/// 3D point-to-segment distance - the honest "did any ball of the
/// sweep reach this surface point" test a per-column floor cannot
/// answer on tilted walls.
pub(in crate::stock_sim) fn dist_pt_seg3(px: f64, py: f64, pz: f64, a: Point3, b: Point3) -> f64 {
    let (ex, ey, ez) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let len2 = ex * ex + ey * ey + ez * ez;
    let t = if len2 > 0.0 {
        ((px - a.x) * ex + (py - a.y) * ey + (pz - a.z) * ez) / len2
    } else {
        0.0
    }
    .clamp(0.0, 1.0);
    let (dx, dy, dz) = (px - a.x - ex * t, py - a.y - ey * t, pz - a.z - ez * t);
    dx.hypot(dy).hypot(dz)
}
