//! Revolved-blade floor evaluation and corner-arc peak scanning for
//! [`super::revolve`] (#5566), split out to keep `revolve.rs` under the
//! 400-line file limit.
//!
//! Provenance: meridian floor heights and interior chord-peak check for a
//! corner-radiused grooving blade over our own revolved verdict; no vendor
//! strategy consulted.

use super::crest::Crest;
use super::revolve::{keep, Alert, BandMove, Floor, HAIR};

/// The floor a move holds at a station: its tip, plus the steel's
/// climb where the move carries a form. A crown reads only inside
/// its own reach - past `R` from the center the arc has no steel,
/// and the door's band law says no scan asks; the clamp is the
/// rounding's, not a license for an over-wide band.
pub(crate) fn floor_at(m: &BandMove, s: f64) -> f64 {
    let d = (s - (m.a + m.b) * 0.5).abs();
    m.tip + match m.floor {
        Floor::Flat => 0.0,
        Floor::Wave(cot) => d * cot,
        Floor::Crown(r) => r - (r * r - (d.min(r) * d.min(r))).max(0.0).sqrt(),
        Floor::BladeCorner { flat_half, corner_r } => {
            let dx = (d - flat_half).max(0.0).min(corner_r);
            corner_r - (corner_r * corner_r - dx * dx).max(0.0).sqrt()
        }
    }
}

/// Push the flat-to-corner transition stations (`center +- flat_half`) of a
/// [`Floor::BladeCorner`] move onto the meridian lattice.
pub(crate) fn push_lattice(m: &BandMove, lat: &mut Vec<f64>) {
    if let Floor::BladeCorner { flat_half, .. } = m.floor {
        let c = (m.a + m.b) * 0.5;
        lat.push(c - flat_half);
        lat.push(c + flat_half);
    }
}

/// Check the interior gouge peak of any active [`Floor::BladeCorner`] move
/// on `(u, v)`: a circular blade corner is convex, so `E(s) - floor(s)` can
/// peak strictly inside `(u, v)` even when both ends pass.
pub(crate) fn scan_peaks(
    moves: &[BandMove],
    heap: &[(f64, usize)],
    (u, v): (f64, f64),
    (e_u, e_v): (f64, f64),
    clip: Option<&Crest>,
    gouge_gate: f64,
    gouge: &mut Option<Alert>,
) {
    let slope = (e_v - e_u) / (v - u);
    if slope.abs() <= HAIR {
        return;
    }
    for &(_, mi) in heap {
        let mv = &moves[mi];
        if let Floor::BladeCorner { flat_half, corner_r } = mv.floor
            && corner_r > HAIR
        {
            let c = (mv.a + mv.b) * 0.5;
            let dx = corner_r * slope.abs() / (1.0 + slope * slope).sqrt();
            let s_star = if slope > 0.0 { c + flat_half + dx } else { c - flat_half - dx };
            if s_star > u && s_star < v {
                let e_star = e_u + slope * (s_star - u);
                let mut f_star = floor_at(mv, s_star);
                if let Some(cap) = clip {
                    f_star = f_star.min(cap.cap(s_star));
                }
                let g_star = e_star - f_star;
                if g_star > gouge_gate {
                    keep(gouge, Alert { mm: g_star, at: (s_star, e_star), move_i: mv.at });
                }
            }
        }
    }
}
