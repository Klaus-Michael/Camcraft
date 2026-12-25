//! Rotary Parallel's laid plan and its world exit: the cut the raster
//! and its clips left in the laid frame, and the link, pose and note
//! laws that carry a cut of that frame to the world. One pass links the
//! plan's own cut; the radial stepdown (#7472) links the same cut held
//! once per level.
//!
//! Provenance: moved without a change of behaviour from `rotary.rs`
//! (#7472, the 400-line law); the laws are that module's own.

use crate::cl::{TiltedFrame, Toolpath};
use crate::finishing3d::Finish3DParams;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::verify::AvoidSpec;

use super::super::axis::Axis;
use super::super::tilt::AxisControl;
use super::super::{rotary_avoid, rotary_ends, rotary_links};

#[cfg(test)]
mod unchanged_tests;

/// Rotary Parallel's plan in its laid frame, before the links.
pub(in crate::multiaxis) struct Laid {
    /// The laid frame: local x the axis, local z the first half's up.
    pub f: TiltedFrame,
    pub ax: Axis,
    /// The part's facets in the laid frame.
    pub local: Vec<Triangle>,
    /// The cut, in the vertical-ball tip convention (ball centre `r` up
    /// local z); its links are the raster's, not yet rebuilt.
    pub base: Toolpath,
    /// The stations a held end keeps the cut between (#2343).
    pub window: Option<rotary_ends::Window>,
    /// The clearance and retract cylinders, tip radii about local x.
    pub clear: f64,
    pub hop: f64,
    /// The planned ball's radius.
    pub r: f64,
}

impl Laid {
    /// `base` (a cut of this plan's frame) linked radially on the
    /// `clear` and `hop` cylinders, posed and carried to the world,
    /// with the plan's notes. With `avoid` set, the cut is first trimmed
    /// clear of the protected faces and every link is read against them
    /// ([`rotary_avoid::laid`]).
    pub(in crate::multiaxis) fn linked(
        &self,
        base: &Toolpath,
        clear: f64,
        hop: f64,
        p: &Finish3DParams,
        c: &AxisControl,
        avoid: Option<&AvoidSpec>,
    ) -> Result<Toolpath, GenError> {
        let (f, ax, r) = (&self.f, &self.ax, self.r);
        let span = self.window.as_ref().map_or((f64::NEG_INFINITY, f64::INFINITY), |w| (w.lo, w.hi));
        let rho = rotary_links::local_rho_max(&self.local);
        // #15: under the sloped-entry law (`entry_ramp`, the centre-cutting
        // guard's retry) each infeed ramps along the pass where the ramp is
        // proved clear of the part; off, every infeed stays a radial plunge.
        let ramp = p.entry_ramp.then_some(rotary_links::Ramp { deg: p.ramp_angle, facets: &self.local, tol: p.tolerance, span });
        let relink = |b: &Toolpath| rotary_links::radial_relink(b, r, clear, hop, rho, p.feed, p.plunge_feed, ramp);
        let base = rotary_avoid::laid(avoid, (r, f), base.clone(), relink).map_err(|e| super::to_world(e, f, ax, c, r))?;
        let mut out = super::posed(f, &base, ax, c, r)?;
        // #2970: the raster's and the rings' notes (samples refused, rest
        // reported not cut) reach the path - never only the ramp's.
        base.extend_notes_to(&mut out);
        for e in self.window.iter().flat_map(|w| &w.ends) {
            let at = f.to_world(Point3::new(e.station, 0.0, 0.0));
            out.notes.push(super::end_face_note(e.beyond, at));
        }
        Ok(out)
    }
}
