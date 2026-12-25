//! Browser eye lists, the selection and toolpath tests, and framing the camera (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

impl State {
    /// Flip one name's visibility in a browser eye list.
    pub(crate) fn toggle_visibility(list: &mut Vec<String>, name: &str) {
        match list.iter().position(|n| n == name) {
            Some(i) => drop(list.remove(i)),
            None => list.push(name.to_string()),
        }
    }

    #[must_use]
    pub(crate) fn hidden_in_view(&self, name: &str) -> bool {
        self.model_hidden_in_view(name)
            || self.hidden_stocks.iter().any(|n| n == name)
            || self.fixture_hidden_by_setup(name)
    }

    #[must_use]
    pub(crate) fn active_stock_hidden(&self) -> bool {
        let name = camcraft_app::setup::stock_entity_name(
            &self.world,
            camcraft_app::setup::active(&self.world).as_deref(),
        );
        self.hidden_stocks.iter().any(|n| n == &name)
    }

    /// Show every cached operation path, including paths hidden by their
    /// browser eyes. This only changes viewport state.
    pub(crate) fn show_all_toolpaths(&mut self) {
        self.hidden_paths.clear();
        self.show_all_paths = true;
    }

    /// Hide every operation path, including the selected operation's path.
    /// Keeping the names in the eye list makes each row reflect the result.
    pub(crate) fn hide_all_toolpaths(&mut self) {
        self.hidden_paths = model::named_entities(&self.world)
            .into_iter()
            .filter(|(_, entity)| model::is_operation(&self.world, entity))
            .map(|(name, _)| name)
            .collect();
        self.show_all_paths = false;
    }

    pub(crate) fn toggle_all_toolpaths(&mut self) {
        if self.show_all_paths {
            self.hide_all_toolpaths();
        } else {
            self.show_all_toolpaths();
        }
    }

    /// Is there anything to simulate: an operation carrying a cached
    /// path. The walk mirrors the post gate's exactly
    /// (`posting::stream_records`: `named_entities` filtered by
    /// `is_operation`) - and display-hidden paths are included, by
    /// the same law that keeps them posted: hidden is display, not
    /// suppression, and the simulation rehearses the machine's
    /// program, not the picture.
    #[must_use]
    pub fn has_toolpaths(&self) -> bool {
        crate::path_overlay::has_paths(self)
    }

    /// Center the orbit camera on the document's bounding sphere.
    pub(super) fn frame_all(&mut self) {
        let mut min = [f64::MAX; 3];
        let mut max = [f64::MIN; 3];
        let mut any = false;
        for (_, entity) in model::named_entities(&self.world) {
            let Some(tris) = model::facets_of(&self.world, &entity) else {
                continue;
            };
            let loc = camcraft_app::setup_align::view_pose(&self.world, &entity).unwrap_or_default(); // #326
            for t in tris.iter() {
                for p in [t.a, t.b, t.c] {
                    let p = transform_point(p, loc.pos, loc.rot);
                    for axis in 0..3 {
                        let v = [p.x, p.y, p.z][axis];
                        if v.is_finite() {
                            min[axis] = min[axis].min(v);
                            max[axis] = max[axis].max(v);
                            any = true;
                        }
                    }
                }
            }
        }
        // A work offset parked far from the parts is still "all": frame
        // their origins even though they carry no geometry.
        for (_, entity) in model::named_entities(&self.world) {
            if !model::is_wcs(&self.world, &entity) {
                continue;
            }
            let Some(loc) = model::transform_of(&self.world, &entity) else {
                continue;
            };
            for axis in 0..3 {
                let v = [loc.pos.x, loc.pos.y, loc.pos.z][axis];
                if v.is_finite() {
                    min[axis] = min[axis].min(v);
                    max[axis] = max[axis].max(v);
                    any = true;
                }
            }
        }
        if !any {
            self.cam = Camera {
                projection: self.cam.projection,
                ..Camera::default().with_frame(self.cam.frame)
            };
            *self.status = String::from("nothing to frame");
            return;
        }
        let center = std::array::from_fn(|i| (min[i] + max[i]) * 0.5);
        let half: [f64; 3] = std::array::from_fn(|i| (max[i] - min[i]) * 0.5);
        let radius = half
            .iter()
            .fold(0.0f64, |acc, r| acc.max(*r))
            .max(f64::EPSILON)
            * 3.0f64.sqrt();
        self.cam = Camera {
            projection: self.cam.projection,
            ..Camera::frame(center, radius).with_frame(self.cam.frame)
        };
    }
}
