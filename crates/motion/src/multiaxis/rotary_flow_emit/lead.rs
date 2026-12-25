//! The lead half of the rotary emitter (#6762): the tangential lead-in
//! and lead-out planned against the emitter's own poses, and posted.
//! The planner reads the moves the emitter will write around the lead -
//! the index or opening rapid that lands over the pass start, the
//! retract or exit that leaves the pass end - so the lead's proof reads
//! the exact chain the whole-program proof will read.
//!
//! Provenance: our own code (#6762); the lead law is `rotary_lead`'s.

use crate::cl::MoveKind;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::super::retip::tip_of;
use super::super::rotary_flow_frame::{cyl_of, station, tool_axis};
use super::super::rotary_lead::{Body, fits, half_circle, prove};
use super::Emitter;

#[cfg(test)]
#[path = "lead_column_tests.rs"]
mod column_tests;

/// Where the tool goes once a lead-out is written: the retract onto a
/// hop cylinder, or the program's exit off a band.
#[derive(Clone, Copy, Debug)]
pub(in crate::multiaxis) enum Rise {
    Hop(f64),
    Exit,
}

/// One planned lead: the ball centres it posts (a lead-in's first one
/// is its plunge), all under one held pose.
pub(in crate::multiaxis) struct LeadPlan {
    pts: Vec<Point3>,
    pose: [f64; 3],
    into: bool,
}

/// What a lead plan reads besides the pass: the tangential radius, the
/// hop cylinder it must fit under, the model and the chord budget; with
/// a `column` body, the whole tool over each step of the lead too
/// (`rotary_lead_column`, #7985).
#[derive(Clone, Copy)]
pub(in crate::multiaxis) struct LeadRead<'m> {
    pub radius: f64,
    pub hop: f64,
    pub model: (&'m [Triangle], &'m [[f64; 6]]),
    pub tol: f64,
    pub column: Option<Body>,
}

impl Emitter<'_> {
    /// The clearance cylinder the program opens from.
    pub(in crate::multiaxis) fn clearance(&self) -> f64 {
        self.clear
    }

    /// The lead-in onto the pass `centres`, entered from the `cyl`
    /// cylinder over its start (the index or the opening lands there),
    /// or the reason no lead is proven.
    pub(in crate::multiaxis) fn plan_in(&self, l: LeadRead<'_>, centres: &[Point3], cyl: f64) -> Result<LeadPlan, String> {
        let (Some(&c0), Some(&c1)) = (centres.first(), centres.get(1)) else {
            return Err("the pass holds fewer than two stations".into());
        };
        let axis = tool_axis(self.ax, self.basis, c0).ok_or("the pass start stands on the axis line")?;
        let pose = self.cut_pose(c0, c1 - c0).map_err(|e| e.to_string())?;
        let pts = half_circle(c0, c1 - c0, axis, l.radius, l.tol, true)?;
        fits(self.ax, self.basis, &pts, l.radius, l.hop)?;
        let (v, th, _) = cyl_of(self.ax, self.basis, c0);
        let top = station(self.ax, self.basis, th, v, cyl);
        let air = tool_axis(self.ax, self.basis, top).or(self.held).unwrap_or(pose);
        let next = self.cut_pose(c1, c1 - c0).map_err(|e| e.to_string())?;
        let mut chain = Vec::with_capacity(pts.len() + 3);
        chain.push((top, air));
        // #7342: leaning, the tool turns at `top`, in the air (`lead`).
        chain.extend((self.tilted() && air != pose).then_some((top, pose)));
        chain.extend(pts.iter().map(|&q| (q, pose)));
        chain.push((c1, next));
        prove(l.model, self.r, &chain)?;
        if let Some(body) = &l.column {
            // #7985: the plunge, the turn in the air and the circle, as the
            // tool sweeps them; the pass's own first chord is not the lead's.
            let lead = &chain[..chain.len() - 1];
            body.read((self.ax, self.basis), l.model, (self.r, l.tol), lead, l.hop)?;
        }
        if self.keep.is_some() {
            let mut held = Vec::with_capacity(pts.len() + 1);
            held.push(top);
            held.extend_from_slice(&pts);
            self.kept_posed(&held, pose).map_err(|e| e.to_string())?;
        }
        Ok(LeadPlan { pts, pose, into: true })
    }

    /// The lead-out off a pass that ended `prev -> last`, before the
    /// `rise` off it, or the reason no lead is proven.
    pub(in crate::multiaxis) fn plan_out(&self, l: LeadRead<'_>, prev: Point3, last: Point3, rise: Rise) -> Result<LeadPlan, String> {
        let pose = self.held.ok_or("the tool holds no pose at the pass end")?;
        let axis = tool_axis(self.ax, self.basis, last).ok_or("the pass end stands on the axis line")?;
        let pts = half_circle(last, last - prev, axis, l.radius, l.tol, false)?;
        fits(self.ax, self.basis, &pts, l.radius, l.hop)?;
        let (v, th, at) = cyl_of(self.ax, self.basis, last);
        // The move the retract or the exit makes off the lead's top:
        // a feed to the cylinder over the pass end under the retract's
        // own pose, or the exit's rapid to clearance under the air pose.
        let cyl = match rise {
            Rise::Hop(c) => Some(c),
            Rise::Exit => {
                let out = self.exit_out();
                at.is_none_or(|rho| rho < out).then_some(out)
            }
        };
        let (top, top_pose) = match cyl {
            Some(c) => {
                let top = station(self.ax, self.basis, th, v, c);
                (top, self.exit_pose(top, last).map_err(|e| e.to_string())?) // #7342: as `retract`
            }
            None => {
                let top = station(self.ax, self.basis, th, v, self.clear);
                (top, tool_axis(self.ax, self.basis, top).unwrap_or(pose))
            }
        };
        let mut chain = Vec::with_capacity(pts.len() + 2);
        chain.push((last, pose));
        chain.extend(pts.iter().map(|&q| (q, pose)));
        chain.push((top, top_pose));
        prove(l.model, self.r, &chain)?;
        if let Some(body) = &l.column {
            body.read((self.ax, self.basis), l.model, (self.r, l.tol), &chain, l.hop)?; // #7985
        }
        if self.keep.is_some() {
            let mut held = Vec::with_capacity(pts.len() + 1);
            held.push(last);
            held.extend_from_slice(&pts);
            self.kept_posed(&held, pose).map_err(|e| e.to_string())?;
            let end = pts.last().copied().unwrap_or(last);
            self.kept_posed(&[end, top], top_pose).map_err(|e| e.to_string())?;
        }
        Ok(LeadPlan { pts, pose, into: false })
    }

    /// Post a planned lead: a lead-in's plunge at plunge feed, then the
    /// circle's chords at feed, every move under the one held pose. A
    /// leaned lead-in first turns to that pose in the air, about the
    /// ball centre over the pass start (#7342).
    pub(in crate::multiaxis) fn lead(&mut self, plan: &LeadPlan) -> Result<(), GenError> {
        let (feed, plunge) = (self.feed, self.plunge_feed);
        let r = self.r;
        let (held, tilted) = (self.held, self.tilted());
        let b = self.b()?;
        b.set_axis(Some(plan.pose));
        if plan.into && tilted && held != Some(plan.pose) {
            let top = super::super::retip::along(b.at(), held.unwrap_or(super::super::retip::UP), r);
            b.push(MoveKind::Rapid, tip_of(top, Some(plan.pose), r), None);
        }
        for (i, q) in plan.pts.iter().enumerate() {
            let tip = tip_of(*q, Some(plan.pose), r);
            if plan.into && i == 0 {
                b.push(MoveKind::Plunge, tip, Some(plunge));
            } else {
                b.push(MoveKind::Feed, tip, Some(feed));
            }
        }
        self.held = Some(plan.pose);
        Ok(())
    }
}
