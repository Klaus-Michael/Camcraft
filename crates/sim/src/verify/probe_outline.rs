//! A meridian cutter as the solid law reads it (#3370): the drawn outline
//! of a form mill (#3369) or of a flat- or ball-tip taper (#3368), split
//! into convex atoms (#3367) with the OUTER bound on each concave arc, and
//! the pilot band at the tip kept apart as steel that does not cut.
//! Provenance: plane geometry of the spun side view; our own design.

use camcraft_tools::meridian::{AtomShape, Bound, Meridian, MIN_LEN};
use camcraft_tools::spun::{SpunPoint, MAX_POINTS};

use super::{Atom, Prof};
use crate::tools::{Tool, ToolKind};

/// Sag of the chord split of a concave arc, mm: the most the judged
/// cutter stands outside the real one. It can only over-report.
pub const SAG: f64 = 1e-3;

/// How far the outline's widest radius and top may differ from the
/// geometry the other laws read before [`super::Cutter::judged`] drops it.
const FITS: f64 = 1e-6;

/// The outline of a meridian cutter: its points tip-up and the cutting
/// flag of each segment. A fixed array keeps [`super::Cutter`] `Copy`;
/// [`MAX_POINTS`] is the most points a drawn outline may carry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pts: [SpunPoint; MAX_POINTS],
    cutting: [bool; MAX_POINTS],
    n: usize,
}

impl Outline {
    /// The outline of a form mill or of a flat- or ball-tip taper whose
    /// meridian is sound. `None` for every other tool, which keeps its
    /// kind's atoms, and for a refused meridian: the flat cylinder of
    /// the tool's diameter and flute length then stands in, which holds
    /// the outline inside it and can only over-report.
    pub(super) fn of(t: &Tool) -> Option<Self> {
        let shaped = t.kind == ToolKind::FormMill || (t.kind == ToolKind::Taper && !t.tip_form.is_sharp());
        if !shaped {
            return None;
        }
        let m = t.meridian().ok()?;
        let (p, c) = (m.points(), m.cutting());
        if p.len() < 2 || p.len() > MAX_POINTS || c.len() + 1 != p.len() {
            return None;
        }
        let mut o = Self { pts: [SpunPoint::line(0.0, 0.0); MAX_POINTS], cutting: [false; MAX_POINTS], n: p.len() };
        o.pts.get_mut(..p.len())?.copy_from_slice(p);
        o.cutting.get_mut(..c.len())?.copy_from_slice(c);
        Some(o)
    }

    fn points(&self) -> &[SpunPoint] {
        self.pts.get(..self.n).unwrap_or(&[])
    }

    /// The top of the non-cutting band at the tip (a pilot bearing), 0
    /// for none: the top of the leading segments that do not cut.
    pub(super) fn pilot_top(&self) -> f64 {
        let flags = self.cutting.get(..self.n.saturating_sub(1)).unwrap_or(&[]);
        flags.iter().zip(self.points().windows(2)).take_while(|(c, _)| !**c).map(|(_, w)| w[1].z).fold(0.0, f64::max)
    }

    /// True when the outline's widest radius and top are `radius` and
    /// `flute_len`: the outline is the cutter those numbers describe.
    pub(super) fn fits(&self, radius: f64, flute_len: f64) -> bool {
        let (r, z) = self.points().iter().fold((0.0_f64, 0.0_f64), |(r, z), p| (r.max(p.r), z.max(p.z)));
        (r - radius).abs() <= FITS && (z - flute_len).abs() <= FITS
    }

    /// The outline's convex atoms bottom-up, the outer bound on each
    /// concave arc. A flat step has no height and adds no atom: the atom
    /// above it starts at its outer radius, and when both cut, that
    /// atom's bottom is a cutting face that may stand on the part
    /// ([`Atom::seat`]). A flat step at the very top has no atom above
    /// it: a thin band of its outer radius under the top stands in, which
    /// can only over-report. `None` when the split fails.
    pub(super) fn atoms(&self) -> Option<Vec<Atom>> {
        let pts = self.points();
        let cutting = self.cutting.get(..pts.len().saturating_sub(1))?.to_vec();
        let split = Meridian::new(pts.to_vec(), cutting).ok()?.atoms(Bound::Outer, SAG).ok()?;
        let mut v: Vec<Atom> = Vec::with_capacity(split.len() + 1);
        let mut prev_cuts = false;
        for a in split {
            let h = a.z1 - a.z0;
            if !(h.is_finite() && h > 0.0) {
                continue;
            }
            let prof = match a.shape {
                AtomShape::Frustum { r0, r1 } => Prof::Frus { r0, k: (r1 - r0) / h },
                AtomShape::Zone { zc, rc, rad } => Prof::Zone { rc, sc: zc - a.z0, rad },
            };
            let mut atom = Atom { z0: a.z0, z1: a.z1, prof, cap: false, seat: false };
            // #3370 review: a real step out between two cutting atoms,
            // not the seam of a split arc nor the top of the pilot band.
            atom.seat = a.cutting && prev_cuts && v.last().is_some_and(|p| atom.rho(atom.z0) > p.rho(p.z1) + MIN_LEN);
            prev_cuts = a.cutting;
            v.push(atom);
        }
        let top = v.last().copied()?;
        if let [.., a, b] = pts
            && b.z - a.z <= MIN_LEN
            && b.r > top.rho(top.z1) + MIN_LEN
        {
            // #3370 review: the shoulder at the top of a short flute.
            let z0 = (b.z - SAG).max(top.z0);
            v.push(Atom { z0, z1: b.z, prof: Prof::Frus { r0: b.r, k: 0.0 }, cap: false, seat: false });
        }
        Some(v)
    }
}

/// The lowest height at which `atoms` stand at radius `rho` from the
/// axis. A meridian's outline does not narrow upward, so each atom's
/// radius rises over its span and a bisection finds the height. `None`
/// when no atom reaches `rho`.
pub(super) fn rise_to(atoms: &[Atom], rho: f64) -> Option<f64> {
    const EPS: f64 = 1e-9;
    let a = atoms.iter().find(|a| a.rho_peak(a.z0, a.z1) + EPS >= rho)?;
    if a.rho(a.z0) + EPS >= rho {
        return Some(a.z0);
    }
    let (mut lo, mut hi) = (a.z0, a.z1);
    // A zone past its equator narrows again: search below the equator.
    if let Prof::Zone { sc, .. } = a.prof {
        hi = hi.min(a.z0 + sc).max(lo);
    }
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        if a.rho(mid) + EPS >= rho { hi = mid } else { lo = mid }
    }
    Some(hi)
}
