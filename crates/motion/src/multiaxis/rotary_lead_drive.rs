//! The lead driver of the rotary pass kinds (#6762): where a lead
//! applies, and what happens when one is not proven. A kernel calls it
//! in place of the emitter's own opening, Lift link, retract, exit and
//! pass calls; with the lead off every call is exactly the emitter call
//! it replaces, so the program is the same, bit for bit.
//!
//! A lead applies where a Lift hop joins a pass: the opening onto the
//! first pass, every index-and-plunge onto a pass, every retract and
//! exit off one. A link that stays in the cut (a spiral seam or ramp)
//! never calls the driver, so it takes no lead. A lead the emitter
//! cannot prove (`Emitter::plan_in` / `plan_out`) is not written: the
//! pass keeps today's plunge or lift, and a note names the pass and the
//! reason.
//!
//! Provenance: our own code (#6762).

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::rotary_flow_emit::{Emitter, LeadRead, Rise};
use super::rotary_lead::{Body, RotaryLead};

/// One program's lead state: the read every lead plans against, the
/// pass the tool is on, and the notes of the leads not written.
pub(super) struct Leads<'m> {
    read: Option<LeadRead<'m>>,
    kind: &'static str,
    band: Option<usize>,
    pass: usize,
    /// The last two centres of the pass just cut: its end and travel.
    tail: Option<(Point3, Point3)>,
    written: (usize, usize),
    notes: Vec<String>,
}

impl<'m> Leads<'m> {
    /// The driver for `lead` on `model`, its leads fitting under `hop`
    /// and chorded within `tol`; `kind` names the notes.
    pub(super) fn new(
        lead: RotaryLead,
        model: (&'m [Triangle], &'m [[f64; 6]]),
        hop: f64,
        tol: f64,
        kind: &'static str,
    ) -> Self {
        let read = lead.radius().map(|radius| LeadRead { radius, hop, model, tol, column: None });
        Leads { read, kind, band: None, pass: 0, tail: None, written: (0, 0), notes: Vec::new() }
    }

    /// Band `k` (1-based) begins: the notes count its passes from 1.
    pub(super) fn band(&mut self, k: usize) {
        (self.band, self.pass) = (Some(k), 0);
    }

    /// The same driver, reading the whole tool `body` over each lead
    /// too, as the tool sweeps it (Rotary Guided and Rotary Flow,
    /// `rotary_lead_column`, #7985).
    pub(super) fn with_column(mut self, body: Body) -> Self {
        if let Some(read) = self.read.as_mut() {
            read.column = Some(body);
        }
        self
    }

    /// Pass `k` (1-based) of the family is cut next: the notes name its
    /// every stretch (an air split, a band re-entry) "pass k", however
    /// many stretches came before (Rotary Guided).
    pub(super) fn at_pass(&mut self, k: usize) {
        self.pass = k.saturating_sub(1);
    }

    fn name(&self, pass: usize) -> String {
        match self.band {
            Some(b) => format!("pass {pass} of band {b}"),
            None => format!("pass {pass}"),
        }
    }

    /// The program's opening onto the pass `centres`.
    pub(super) fn open(&mut self, emit: &mut Emitter<'_>, centres: &[Point3]) -> Result<(), GenError> {
        let first = first_of(centres, self.kind)?;
        emit.aim(centres)?; // #7342: the plunge arrives under the first cut pose
        let Some(read) = self.read else {
            return emit.open(first);
        };
        match emit.plan_in(read, centres, emit.clearance()) {
            Ok(plan) => {
                emit.open_above(first)?;
                self.written.0 += 1;
                emit.lead(&plan)
            }
            Err(why) => {
                self.refused(self.pass + 1, "in", "plunge", &why);
                emit.open(first)
            }
        }
    }

    /// The Lift link from `last` onto the pass `centres` over the `cyl`
    /// cylinder.
    pub(super) fn link(&mut self, emit: &mut Emitter<'_>, last: Point3, centres: &[Point3], cyl: f64) -> Result<(), GenError> {
        let first = first_of(centres, self.kind)?;
        emit.aim(centres)?; // #7342: the plunge arrives under the first cut pose
        let Some(read) = self.read else {
            return emit.link(last, first, cyl);
        };
        match emit.plan_in(read, centres, cyl) {
            Ok(plan) => {
                emit.index(last, first, cyl)?;
                self.written.0 += 1;
                emit.lead(&plan)
            }
            Err(why) => {
                self.refused(self.pass + 1, "in", "plunge", &why);
                emit.link(last, first, cyl)
            }
        }
    }

    /// The retract off the pass just cut (ending at `last`) onto `cyl`.
    pub(super) fn retract(&mut self, emit: &mut Emitter<'_>, last: Point3, cyl: f64) -> Result<(), GenError> {
        self.leave(emit, Rise::Hop(cyl))?;
        emit.retract(last, cyl)
    }

    /// The exit off the pass just cut (ending at `last`).
    pub(super) fn exit(&mut self, emit: &mut Emitter<'_>, last: Point3) -> Result<(), GenError> {
        self.leave(emit, Rise::Exit)?;
        emit.exit(last)
    }

    fn leave(&mut self, emit: &mut Emitter<'_>, rise: Rise) -> Result<(), GenError> {
        let (Some(read), Some((prev, last))) = (self.read, self.tail) else {
            return Ok(());
        };
        match emit.plan_out(read, prev, last, rise) {
            Ok(plan) => {
                self.written.1 += 1;
                emit.lead(&plan)
            }
            Err(why) => {
                self.refused(self.pass, "out", "lift", &why);
                Ok(())
            }
        }
    }

    /// One pass's cut moves, as the emitter's `pass`.
    pub(super) fn pass(&mut self, emit: &mut Emitter<'_>, centres: &[Point3]) -> Result<(), GenError> {
        emit.pass(centres)?;
        self.track(centres);
        Ok(())
    }

    /// The continuous spiral's cut moves, as the emitter's `pass_helix`.
    pub(super) fn helix(&mut self, emit: &mut Emitter<'_>, centres: &[Point3], tol: f64) -> Result<(), GenError> {
        emit.pass_helix(centres, tol)?;
        self.track(centres);
        Ok(())
    }

    fn track(&mut self, centres: &[Point3]) {
        self.pass += 1;
        self.tail = match centres {
            [.., a, b] => Some((*a, *b)),
            _ => None,
        };
    }

    fn refused(&mut self, pass: usize, end: &str, keeps: &str, why: &str) {
        let name = self.name(pass);
        self.notes.push(format!(
            "{}: {name} keeps its {keeps} - the tangential lead-{end} is not written: {why}",
            self.kind
        ));
    }

    /// The notes of the leads: each one not written, then the count of
    /// those written. Nothing with the lead off.
    pub(super) fn notes(self) -> Vec<String> {
        let mut notes = self.notes;
        if let Some(read) = self.read {
            notes.push(format!(
                "{}: tangential leads of {:.3} mm radius - {} lead-ins and {} lead-outs written",
                self.kind, read.radius, self.written.0, self.written.1
            ));
        }
        notes
    }
}

fn first_of(centres: &[Point3], kind: &str) -> Result<Point3, GenError> {
    centres
        .first()
        .copied()
        .ok_or_else(|| GenError::Invalid(format!("{kind}: a pass holds no station")))
}
