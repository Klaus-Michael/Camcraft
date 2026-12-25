//! The WCS dispatch arms: `CommandKind::SetWcs` (an origin and angles the
//! pane, the anchor grid or a pick chip queued) lands as one undoable
//! `SetWcsOrigin`; `CommandKind::SetWcsCircle` (#739, the "Circle centre"
//! anchor) as one `SetWcsAtCircleCentre` on a picked circular edge. A
//! refusal names itself on the status line and lands nothing.
//! `CommandKind::SetWcsFlip` (#1720) lands one `SetWcsFlip`.
//! Provenance: our own routing over our own commands; no vendor material.

use camcraft_app::commands::{SetWcsAtCircleCentre, SetWcsFlip, SetWcsOrigin, from_euler_degrees};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::GeoSel;
use camcraft_app::schema::Location;
use camcraft_app::units;

use super::{ErrorScope, State};

/// #2497: a display cache, never an input to validation or posting.
/// All document writers (including undo, redo, New and Open) bump the
/// revision; the active setup is also part of the input identity.
#[derive(Clone, Debug, Default)]
pub(crate) struct FlipNote {
    key: Option<(u64, Option<String>)>,
    refusal: Option<String>,
    #[cfg(test)]
    pub(crate) refreshes: usize,
}

impl State {
    /// Read the existing post refusal once per document/setup change.
    /// The state owns the cache; neither a widget nor the post gate does.
    pub(crate) fn wcs_flip_refusal(&mut self) -> Option<&str> {
        let active = camcraft_app::setup::active(&self.world);
        let key = (self.doc_version, active);
        if self.wcs_ui.flip_note.key.as_ref() != Some(&key) {
            let _span = crate::frame_cost::span("display/wcs.flip_refusal");
            let active = key.1.as_deref();
            self.wcs_ui.flip_note.refusal = camcraft_app::setup_wcs_flip::of_setup(&self.world, active)
                .iter().any(|f| *f).then(|| {
                    camcraft_app::setup_wcs_flip::setup_problem(&self.world, active).or_else(|| {
                        let ops = camcraft_app::setup_wcs_flip::setup_post_problems(&self.world, active);
                        (!ops.is_empty()).then(|| ops.join("; "))
                    })
                }).flatten();
            self.wcs_ui.flip_note.key = Some(key);
            #[cfg(test)]
            {
                self.wcs_ui.flip_note.refreshes += 1;
            }
        }
        self.wcs_ui.flip_note.refusal.as_deref()
    }

    fn wcs_placed_status(&mut self) {
        self.doc_version += 1;
        let active = camcraft_app::setup::active(&self.world);
        *self.status = format!("{} origin set", camcraft_app::setup::wcs_label(&self.world, active.as_deref()));
    }

    pub(super) fn dispatch_set_wcs(&mut self, pos: [f64; 3], rpy_deg: [f64; 3]) {
        // #6884: the finite-angle law is the app's, not a copy kept here.
        let rot = match from_euler_degrees(rpy_deg) {
            Ok(rot) => rot,
            Err(err) => return self.refuse(ErrorScope::Setup, format!("WCS not set: {err}")),
        };
        let location = Location { pos: Point3::new(pos[0], pos[1], pos[2]), rot };
        match SetWcsOrigin::new(&self.world, location) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.wcs_pick = None; // #701: a landed frame ends the role draft
                self.wcs_placed_status();
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("WCS not set: {err}")),
        }
    }

    pub(super) fn dispatch_set_wcs_circle(&mut self, pick: &GeoSel, rpy_deg: [f64; 3]) {
        // #6884: the finite-angle law is the app's, not a copy kept here.
        let rot = match from_euler_degrees(rpy_deg) {
            Ok(rot) => rot,
            Err(err) => return self.refuse(ErrorScope::Setup, format!("WCS not set: {err}")),
        };
        match SetWcsAtCircleCentre::new(&self.world, pick, rot) {
            Ok(command) => {
                let c = command.circle().clone();
                self.wcs_ui.circle = Some(Ok(c.clone()));
                self.wcs_ui.pick_circle = false; // done: the viewport picks normally again
                self.history.execute(&self.world, command);
                self.wcs_pick = None; // #701: a landed frame ends the role draft
                self.wcs_placed_status();
                let u = self.units();
                *self.status = format!(
                    "{} on the centre of {} {} {}",
                    self.status,
                    if c.closed { "circle Ø" } else { "arc Ø" },
                    units::len(c.diameter(), u, 2),
                    u.suffix()
                );
            }
            Err(err) => {
                let why = match err {
                    camcraft_app::commands::CommandError::Invalid(why) => why,
                    other => other.to_string(),
                };
                self.wcs_ui.circle = Some(Err(why.clone()));
                self.refuse(ErrorScope::Setup, format!("WCS not set: {why}"));
            }
        }
    }

    pub(super) fn dispatch_set_wcs_flip(&mut self, flip: [bool; 3]) {
        match SetWcsFlip::for_setup(&self.world, None, flip) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                let active = camcraft_app::setup::active(&self.world);
                let label = camcraft_app::setup::wcs_label(&self.world, active.as_deref());
                let axes = camcraft_app::setup_wcs_flip::axes_text(flip);
                // Share the existing refusal with the page, not its post gate.
                let refused = self.wcs_flip_refusal();
                *self.status = if axes.is_empty() {
                    format!("{label}: no axis flipped")
                } else if let Some(why) = refused {
                    format!("{label}: {axes} flipped - the post refuses it: {why}")
                } else {
                    format!("{label}: {axes} flipped - the posted program is mirrored")
                };
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("WCS flip not set: {err}")),
        }
    }
}

#[cfg(test)]
#[path = "state_wcs_tests.rs"]
mod tests;
