//! The viewport handle drags' dispatch arms (#1198 slice b, #2047): a
//! released move drag queues `CommandKind::MoveModelBy`, a released ring
//! drag `CommandKind::TurnModelBy`; each lands here as the one `MoveModel`
//! the Model page's fields run, so a dragged move or turn and a typed one
//! are the same undo step, the same staleness and the same following
//! stock. A refusal names itself on the status line.
//! Provenance: our own routing over our own command; no vendor material.

use camcraft_app::commands::{
    AlignModelToZPlane, ModelGroupTransformPlan, MoveModel, MoveModelGroup, RotateModelGroup,
};
use camcraft_app::geometry::quat_to_euler;
use camcraft_app::model;
use camcraft_app::operation::GeoSel;
use camcraft_app::pick::{FaceDir, ModelLay};
use camcraft_app::schema::Location;

use super::locate_ui::with_warning;
use super::{ErrorScope, State};

impl State {
    pub(super) fn move_model_group_by(
        &mut self,
        group: &ModelGroupTransformPlan,
        axis: usize,
        distance: f64,
    ) {
        match MoveModelGroup::from_plan(&self.world, group, axis, distance) {
            Ok(command) => {
                let label = command.plan().label().to_owned();
                let warning = camcraft_app::fixture_clash::join(
                    command.warnings().map(str::to_owned).collect(),
                );
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                let mut delta = [0.0; 3];
                if let Some(value) = delta.get_mut(axis) {
                    *value = distance;
                }
                *self.status = with_warning(
                    format!(
                        "moved group {label} {}",
                        crate::move_drag::shown_delta(delta, self.units())
                    ),
                    warning,
                );
            }
            Err(err) => self.refuse(
                ErrorScope::Setup,
                format!("model group not moved: {err}"),
            ),
        }
    }

    pub(super) fn turn_model_group_by(
        &mut self,
        group: &ModelGroupTransformPlan,
        axis: usize,
        angle_rad: f64,
    ) {
        let Some(axis_name) = ["X", "Y", "Z"].get(axis) else {
            self.refuse(
                ErrorScope::Setup,
                format!("model group not turned: axis {axis} is not X, Y or Z"),
            );
            return;
        };
        match RotateModelGroup::from_plan(&self.world, group, axis, angle_rad) {
            Ok(command) => {
                let label = command.plan().label().to_owned();
                let warning = camcraft_app::fixture_clash::join(
                    command.warnings().map(str::to_owned).collect(),
                );
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = with_warning(
                    format!(
                        "turned group {label} {} about {axis_name}",
                        crate::turn_drag::shown_angle(angle_rad)
                    ),
                    warning,
                );
            }
            Err(err) => self.refuse(
                ErrorScope::Setup,
                format!("model group not turned: {err}"),
            ),
        }
    }

    /// #6884: the finite law is the app's. A non-finite drag distance makes
    /// a non-finite target, and `MoveModel` refuses that placement by name -
    /// no page-side copy of the check.
    pub(super) fn move_model_by(&mut self, name: &str, delta: [f64; 3]) {
        let Some(entity) = model::find_by_name(&self.world, name) else {
            self.refuse(ErrorScope::Setup, format!("part not moved: no part named '{name}'"));
            return;
        };
        let location = crate::move_drag::document_target(self, &entity, delta);
        let shown = crate::move_drag::shown_delta(delta, self.units());
        self.place_part(name, location, format!("moved {name} {shown}"));
    }

    /// A ring drag's release (#2047): the part turned about a shown axis
    /// through its bounding-box centre, as one `MoveModel`.
    pub(super) fn turn_model_by(&mut self, name: &str, axis: usize, angle_rad: f64) {
        let Some(axis_name) = ["X", "Y", "Z"].get(axis) else {
            self.refuse(ErrorScope::Setup, format!("part not turned: axis {axis} is not X, Y or Z"));
            return;
        };
        let Some(entity) = model::find_by_name(&self.world, name) else {
            self.refuse(ErrorScope::Setup, format!("part not turned: no part named '{name}'"));
            return;
        };
        // #6884: the finite-angle law is the app's (`commands::about_axis`),
        // and a non-finite target pose is `MoveModel`'s to refuse.
        let location = match crate::turn_drag::document_target(self, &entity, axis, angle_rad) {
            Ok(location) => location,
            Err(err) => return self.refuse(ErrorScope::Setup, format!("part not turned: {err}")),
        };
        let shown = crate::turn_drag::shown_angle(angle_rad);
        self.place_part(name, location, format!("turned {name} {shown} about {axis_name}"));
    }

    /// The Model page's "Apply alignment" (#4565): one
    /// `AlignModelToZPlane` in the active setup's frame. A refusal names
    /// itself and writes nothing; the draft stays for another pick.
    pub(super) fn align_model_to_z(&mut self, name: &str, picks: &[GeoSel], lay: ModelLay) {
        let command = match AlignModelToZPlane::new(&self.world, name, None, picks, lay) {
            Ok(command) => command,
            Err(err) => {
                self.refuse(ErrorScope::Setup, format!("model not aligned: {}", crate::pick_words::plain(&err.to_string())));
                return;
            }
        };
        let location = command.pose();
        let warning = command.warning().map(str::to_owned);
        let stock: Vec<String> = command.following_stock().map(str::to_owned).collect();
        self.history.execute(&self.world, command);
        self.doc_version += 1;
        self.model_align = None;
        self.show_part_pose(name, location);
        let way = match lay.dir {
            FaceDir::Down => "down",
            FaceDir::Up => "up",
        };
        let mut done = format!("aligned {name}: face {way}");
        if lay.place {
            done.push_str(" on Z = 0");
        }
        if !stock.is_empty() {
            done.push_str(&format!("; stock {} moved with it", stock.join(", ")));
        }
        *self.status = with_warning(done, warning);
    }

    /// The Model page's fields show where the part now is.
    fn show_part_pose(&mut self, name: &str, location: Location) {
        if self.model_ui.name == name {
            let (r, p, y) = quat_to_euler(location.rot);
            self.model_ui.x = location.pos.x;
            self.model_ui.y = location.pos.y;
            self.model_ui.z = location.pos.z;
            self.model_ui.roll_deg = r.to_degrees();
            self.model_ui.pitch_deg = p.to_degrees();
            self.model_ui.yaw_deg = y.to_degrees();
        }
    }

    /// Run the one `MoveModel` and show the result on the Model page.
    fn place_part(&mut self, name: &str, location: Location, done: String) {
        match MoveModel::new(&self.world, name, location) {
            Ok(command) => {
                let warning = command.warning().map(str::to_owned);
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                self.show_part_pose(name, location);
                *self.status = with_warning(done, warning);
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("part not moved: {err}")),
        }
    }
}
