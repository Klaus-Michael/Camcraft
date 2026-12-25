//! The stock to leave of a ball 3D Finish (#8072): the pass leaves `s` mm
//! on the model, measured along the surface normal.
//!
//! The ball of radius `r + s` concentric with the real ball is the set of
//! points within `s` of it. So a path planned for that ball keeps the real
//! ball `s` off the model on flat, steep and convex ground alike; in a
//! concave corner tighter than `r + s` it leaves more, as any bigger ball
//! does, never less. Raising the tip by `s` alone would leave only
//! `s cos(slope)`, nothing on a wall.
//!
//! The whole run is made in ONE planning frame ([`Leave::plan`]): the
//! grown ball, whose tip stands `s` under the real tip, with every height
//! of the operation `s` lower. [`Leave::lift`] raises the finished path by
//! `s`. That puts each centre back where it was planned and each plane at
//! its stated height, so every pattern, clip, link, hop and ramp reads the
//! same offset without a change of its own.
//!
//! The cusp is cut by the REAL ball. The spacing laws read
//! `sqrt(r * tol)`, so the planning tolerance is `tol * r / (r + s)`: the
//! same product, the real ball's spacing, and a chord budget that is only
//! finer. The scallop ceiling is asked of the real ball first.
//!
//! `s == 0` is the identity: the caller's params and path, bit for bit.
//!
//! Provenance: the offset-surface / grown-ball equivalence of a ball end
//! mill from public CAM literature (tool-centre offset surfaces, e.g. Choi
//! & Jerard, "Sculptured Surface Machining"), as `multiaxis::rotary_leave`
//! uses it; our own composition. No vendor material consulted.

use crate::cl::{lattice, Toolpath};
use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::params::{scallop_ceiling, Finish3DParams};
use super::raster_seam::{RasterEnds, RasterSeam};

/// The checked stock to leave of one ball finish, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leave(f64);

impl Leave {
    /// `s` as an allowance, or the refusal that names it: it must be a
    /// number, 0 or more.
    pub fn of(s: f64) -> Result<Self, GenError> {
        match leave_refusal(s) {
            Some(why) => Err(GenError::Invalid(why)),
            None => Ok(Self(s)),
        }
    }

    /// The params that plan the real ball of `fp` this far off the model.
    pub fn plan(self, fp: &Finish3DParams) -> Result<Finish3DParams, GenError> {
        let s = self.0;
        if s == 0.0 {
            return Ok(*fp);
        }
        // The bigger ball would let through a spacing that leaves uncut
        // ground between the real ball's passes.
        scallop_ceiling(fp)?;
        let r = fp.tool_diameter * 0.5;
        let grown = r + s;
        Ok(Finish3DParams {
            tool_diameter: 2.0 * grown,
            tolerance: fp.tolerance * (r / grown),
            clearance_z: fp.clearance_z - s,
            retract_z: fp.retract_z.map(|z| z - s),
            top_z: fp.top_z - s,
            bottom_z: fp.bottom_z - s,
            // The reference ball leaves the same allowance.
            pencil_reference: fp.pencil_reference.map(|d| d + 2.0 * s),
            ..*fp
        })
    }

    /// A height of the real frame, read in the planning frame.
    #[must_use]
    pub fn lowered(self, z: f64) -> f64 {
        if self.0 == 0.0 { z } else { z - self.0 }
    }

    /// The picked raster corners, read in the planning frame.
    #[must_use]
    pub fn lowered_seam(self, seam: RasterSeam) -> RasterSeam {
        let low = |p: Option<crate::path_picks::PathPick>| p.map(|mut p| {
            p.z = p.z.map(|z| self.lowered(z));
            p
        });
        RasterSeam { start: low(seam.start), exit: low(seam.exit) }
    }

    /// The planned path as the real ball rides it: every tip, and the
    /// centre height of every arc in a vertical plane, `s` higher. A note
    /// states the allowance.
    #[must_use]
    pub fn lift(self, mut path: Toolpath) -> Toolpath {
        let s = self.0;
        if s == 0.0 {
            return path;
        }
        for m in &mut path.moves {
            m.from.z = lattice(m.from.z + s);
            m.to.z = lattice(m.to.z + s);
            if let Some(arc) = m.arc.as_mut() {
                let up = arc.plane.words(Point3::new(0.0, 0.0, s));
                arc.center.x = lattice(arc.center.x + up.x);
                arc.center.y = lattice(arc.center.y + up.y);
            }
        }
        path.notes.push(format!(
            "3D Finish: {s:.3} mm stock to leave - planned for the ball grown by it, so the tool keeps {s:.3} mm off the model along its normal (a Z named in the notes above is {s:.3} mm under the posted one)"
        ));
        path
    }

    /// The raster ends of the planned path, raised with it.
    #[must_use]
    pub fn lift_ends(self, ends: RasterEnds) -> RasterEnds {
        let up = |p: Point3| if self.0 == 0.0 { p } else { Point3::new(p.x, p.y, lattice(p.z + self.0)) };
        RasterEnds { start: up(ends.start), exit: up(ends.exit) }
    }

    /// A refusal of the grown-ball plan with the allowance named, so a
    /// radius or a height in its words is not read as the operation's own.
    #[must_use]
    pub fn named(self, e: GenError) -> GenError {
        let s = self.0;
        if s == 0.0 {
            return e;
        }
        let tail = format!(" (planned for the ball grown by the {s:.3} mm stock to leave, each height {s:.3} mm lower)");
        match e {
            GenError::Invalid(m) => GenError::Invalid(m + &tail),
            GenError::At { msg, at } => GenError::At { msg: msg + &tail, at: Point3::new(at.x, at.y, at.z + s) },
            GenError::Empty(m) => GenError::Empty(m + &tail),
            other => other,
        }
    }
}

/// Why `s` is no stock to leave for a 3D Finish, or `None`.
#[must_use]
pub fn leave_refusal(s: f64) -> Option<String> {
    if !(s.is_finite() && s >= 0.0) {
        return Some(format!("3D Finish: the stock to leave must be 0 or more mm, not {s} - it is what the pass leaves on the model"));
    }
    // The grown ball's diameter must be a number (the rotary kinds' rule).
    (!(2.0 * s).is_finite()).then(|| format!("3D Finish: the stock to leave {s:e} mm is too large - the ball grown by it has no finite size"))
}

#[cfg(test)]
#[path = "leave_tests.rs"]
mod tests;
