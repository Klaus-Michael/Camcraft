//! The Setups orientation section (#771): two dropdowns - "Plane
//! orientation" and "Orientation point" - each expanding its method's
//! controls below it, replacing the five scattered alignment rows. The
//! methods are the existing flows drawn verbatim (axes #769, points
//! #555, face #330, the preset/angles picker #326/#606); the
//! completing work is the cylinder angle (two curved walls name an
//! axis; it lands on a chosen world axis, turned by an angle about it)
//! and the origin point (a box reading - the parts' bounds or the
//! setup's stock - or a picked vertex; the WCS's rotation is kept,
//! the frame comes from the plane side).
//!
//! ONE section, mounted everywhere a setup's orientation is edited:
//! the Setups overview (every setup stacked) and each setup's own
//! Settings page - same dropdowns, same options, same look (#771, the
//! user's law). View state only; Apply queues the undoable commands
//! (`CommandKind::AlignPartCylinder`, `CommandKind::PlaceSetupOrigin`).
//!
//! Provenance: our own UI over plain fixture practice (the 3-2-1
//! setup: plane first, then the point); no vendor material consulted.

use egui::{RichText, Ui};

use super::layout::kit_choice;

use camcraft_app::commands::{AlignPartToSetup, BoxPoint, OriginAt};
use camcraft_app::pick::TargetAxis;

use crate::state::{CommandKind, State};

/// The least width of this page's dropdowns; one grows to fit its text (#6302).
const PICK_W: f32 = 190.0;

/// How the part's frame is set.
#[derive(Clone, Copy, PartialEq)]
enum PlaneMethod {
    Axes,
    Points,
    Face,
    Manual,
    Cylinder,
}

impl PlaneMethod {
    const ALL: [PlaneMethod; 5] = [
        PlaneMethod::Axes,
        PlaneMethod::Points,
        PlaneMethod::Face,
        PlaneMethod::Manual,
        PlaneMethod::Cylinder,
    ];

    fn label(self) -> &'static str {
        match self {
            PlaneMethod::Axes => "Axes",
            PlaneMethod::Points => "Points",
            PlaneMethod::Face => "Face",
            PlaneMethod::Manual => "Manual",
            PlaneMethod::Cylinder => "Cylinder angle",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            PlaneMethod::Axes => "Two picks - an edge or two points for +Y and +X - define the frame in full 3D.",
            PlaneMethod::Points => "Three points lay the part on a plane through them.",
            PlaneMethod::Face => "A picked flat face lays on G17 / G18 / G19.",
            PlaneMethod::Manual => "The preset combo and typed angles about the parts' centre or the WCS origin.",
            PlaneMethod::Cylinder => "Two curved walls name a bore's or cylinder's axis; it lands on a chosen axis, turned by an angle about it.",
        }
    }
}

/// Where the setup's WCS origin sits.
#[derive(Clone, Copy, PartialEq)]
enum PointMethod {
    ModelBox,
    StockBox,
    ManualPick,
}

impl PointMethod {
    const ALL: [PointMethod; 3] = [PointMethod::ModelBox, PointMethod::StockBox, PointMethod::ManualPick];

    fn label(self) -> &'static str {
        match self {
            PointMethod::ModelBox => "From model box",
            PointMethod::StockBox => "From stock box",
            PointMethod::ManualPick => "Point selection",
        }
    }
}

/// The orientation section of one setup: two dropdowns, each expanding
/// its method's controls below. Drawn identically wherever a setup's
/// orientation is edited.
pub(super) fn section(ui: &mut Ui, state: &mut State, setup: &str) {
    plane_side(ui, state, setup);
    ui.add_space(4.0);
    point_side(ui, state, setup);
}

fn plane_side(ui: &mut Ui, state: &mut State, setup: &str) {
    // The id must be read once, outside the horizontal: a child Ui (the
    // horizontal's own) would name a different temp slot than the match
    // below reads, and the dropdown would never switch the content.
    let id = ui.scope_id().with(("orient_plane", setup));
    let mut method: PlaneMethod = ui.data_mut(|m| *m.get_temp_mut_or_insert_with(id, || PlaneMethod::Axes));
    ui.horizontal(|ui| {
        let lab = ui.label(RichText::new("Plane orientation").strong());
        let rows: Vec<_> = PlaneMethod::ALL.into_iter().map(|m| (m, m.label().to_string(), Some(m.hint()))).collect();
        let r = kit_choice(ui, id, &mut method, &rows, PICK_W);
        // #1119: the row's label is the combo's accessible name.
        let _ = r.labelled_by(lab.id);
    });
    ui.data_mut(|m| m.insert_temp(id, method));
    match method {
        PlaneMethod::Axes => super::setup_axis_pick::rows(ui, state, setup),
        PlaneMethod::Points => super::setup_points_pick::row(ui, state, setup),
        PlaneMethod::Face => super::setup_plane_pick::row(ui, state, setup),
        PlaneMethod::Manual => super::setup_align_pick::picker(ui, state, setup),
        PlaneMethod::Cylinder => cylinder_panel(ui, state, setup),
    }
}

fn point_side(ui: &mut Ui, state: &mut State, setup: &str) {
    // Same law as plane_side: one id, read outside the horizontal.
    let id = ui.scope_id().with(("orient_point", setup));
    let mut method: PointMethod = ui.data_mut(|m| *m.get_temp_mut_or_insert_with(id, || PointMethod::ModelBox));
    ui.horizontal(|ui| {
        let lab = ui.label(RichText::new("Orientation point").strong());
        let rows: Vec<_> = PointMethod::ALL.into_iter().map(|m| (m, m.label().to_string(), None)).collect();
        let r = kit_choice(ui, id, &mut method, &rows, PICK_W)
            .on_hover_text(
                "Where this setup's WCS origin sits. The frame comes from the plane side; \
                 the point only moves the origin, the rotation is kept.",
            );
        // #1119: the row's label is the combo's accessible name.
        let _ = r.labelled_by(lab.id);
    });
    ui.data_mut(|m| m.insert_temp(id, method));
    match method {
        PointMethod::ModelBox => box_panel(ui, state, setup, false),
        PointMethod::StockBox => box_panel(ui, state, setup, true),
        PointMethod::ManualPick => vertex_panel(ui, state, setup),
    }
}

/// The cylinder-angle method's controls (#771): pick one curved wall,
/// choose the axis it lands on and the angle about it, Apply.
fn cylinder_panel(ui: &mut Ui, state: &mut State, setup: &str) {
    if !state.setup_pick_rows.iter().any(|s| s == setup) {
        state.setup_pick_rows.push(setup.to_owned()); // #664
    }
    #[derive(Clone, Copy)]
    struct CylDraft {
        target: TargetAxis,
        angle: f64,
        flip: bool,
    }
    impl Default for CylDraft {
        fn default() -> Self {
            CylDraft { target: TargetAxis::Z, angle: 0.0, flip: false }
        }
    }
    let id = ui.scope_id().with(("setup_cylinder", setup));
    let mut d: CylDraft = ui.data_mut(|m| *m.get_temp_mut_or_insert_with(id, CylDraft::default));
    ui.label("    Pick the bore's or cylinder's curved wall - its facet normals name the axis");
    let mine = state.cylinder_pick.as_ref().is_some_and(|p| p.setup == setup);
    let armed = mine && crate::cylinder_pick::collecting(state);
    ui.horizontal(|ui| {
        let pick = if armed { "Pick wall (picking...)" } else { "Pick wall" };
        if super::pick_button::pick_button(ui, armed, pick).clicked() {
            if armed {
                crate::cylinder_pick::disarm(state);
            } else {
                crate::cylinder_pick::arm(state, setup);
            }
        }
        if mine && ui.button("Clear wall").clicked() {
            crate::cylinder_pick::disarm(state);
        }
    });
    if let Some(p) = state.cylinder_pick.as_ref().filter(|p| p.setup == setup)
        && let Some(g) = &p.pick
    {
        ui.label(format!("      wall: {}", camcraft_app::pick::geo_label(&state.world, g)));
    }
    ui.horizontal(|ui| {
        let lab = ui.label("      Lands on");
        let rows: Vec<_> = [TargetAxis::X, TargetAxis::Y, TargetAxis::Z].into_iter().map(|t| (t, t.label().to_string(), None)).collect();
        let r = kit_choice(ui, id.with("target"), &mut d.target, &rows, 80.0);
        // #1119: the row's label is the combo's accessible name.
        let _ = r.labelled_by(lab.id);
        // #5038: the seam's commit policy - focus without typing writes nothing.
        let field = super::fields::numeric::Field { suffix: "°", ..super::fields::numeric::Field::new(1.0) };
        let r = super::fields::numeric::add(ui, &mut d.angle, super::fields::numeric::UNBOUNDED, field)
            .on_hover_text("The angle about the axis it landed on, applied after the landing.");
        let _ = super::fields::named(r, "Angle after landing");
        ui.checkbox(&mut d.flip, "Flip axis").on_hover_text("Run the wall's axis the other way.");
        ui.data_mut(|m| m.insert_temp(id, d));
    });
    let pick = state
        .cylinder_pick
        .as_ref()
        .filter(|p| p.setup == setup)
        .and_then(|p| p.pick.clone());
    let check = pick
        .as_ref()
        .map(|g| AlignPartToSetup::check_cylinder(&state.world, setup, g, d.target, d.angle, d.flip))
        .unwrap_or_else(|| Err(camcraft_app::commands::CommandError::Invalid("pick the wall first".into())));
    let words = match &check {
        Ok(()) => format!("applies the wall's axis onto {}", d.target.label()),
        Err(why) => why.to_string(),
    };
    ui.label(RichText::new(format!("      {words}")).weak());
    ui.horizontal(|ui| {
        if ui
            .add_enabled(check.is_ok(), egui::Button::new("Apply cylinder"))
            .clicked()
            && let Some(g) = pick
        {
            state.pending.push_back(CommandKind::AlignPartCylinder {
                setup: setup.to_owned(),
                pick: g,
                target: d.target,
                angle_deg: d.angle,
                flip: d.flip,
            });
        }
    });
}

/// A box reading's controls (#771): corner or centre, Apply.
fn box_panel(ui: &mut Ui, state: &mut State, setup: &str, stock: bool) {
    if !state.setup_pick_rows.iter().any(|s| s == setup) {
        state.setup_pick_rows.push(setup.to_owned()); // #664
    }
    let id = ui.scope_id().with((if stock { "orient_stock" } else { "orient_model" }, setup));
    let mut point: BoxPoint = ui.data_mut(|m| *m.get_temp_mut_or_insert_with(id, || BoxPoint::Corner));
    ui.horizontal(|ui| {
        let rows: Vec<_> = [BoxPoint::Corner, BoxPoint::Centre].into_iter().map(|p| (p, p.label().to_string(), None)).collect();
        let r = kit_choice(ui, id, &mut point, &rows, 110.0)
            .on_hover_text("Which reading of the box the origin takes.");
        // #1119: no row label beside it, so the combo carries a plain name.
        let _ = super::fields::named(r, "Box point");
        ui.data_mut(|m| m.insert_temp(id, point));
        let words = if stock {
            let found = crate::stock_corner_cache::read(state, Some(setup));
            camcraft_app::stock_corner::words_of(&found, Some(setup))
        } else {
            match camcraft_app::setup_align::solid_aabb_in(&state.world, Some(setup)) {
                Some(b) => camcraft_app::stock_corner::format_box(&b),
                None => "there is no model to read a box from - import one first".to_owned(),
            }
        };
        ui.label(RichText::new(words).weak());
    });
    let at = if stock { OriginAt::StockBox(point) } else { OriginAt::ModelBox(point) };
    if ui.button("Place origin").clicked() {
        state.pending.push_back(CommandKind::PlaceSetupOrigin {
            setup: setup.to_owned(),
            at,
        });
    }
}

/// The manual point selection's controls (#771): pick a vertex, Apply.
fn vertex_panel(ui: &mut Ui, state: &mut State, setup: &str) {
    if !state.setup_pick_rows.iter().any(|s| s == setup) {
        state.setup_pick_rows.push(setup.to_owned()); // #664
    }
    ui.label("    Pick a vertex in the viewport for the WCS origin");
    let mine = state.origin_pick.as_ref().is_some_and(|p| p.setup == setup);
    let armed = mine && crate::origin_pick::collecting(state);
    ui.horizontal(|ui| {
        let pick = if armed { "Pick point (picking...)" } else { "Pick point" };
        if super::pick_button::pick_button(ui, armed, pick).clicked() {
            if armed {
                crate::origin_pick::disarm(state);
            } else {
                crate::origin_pick::arm(state, setup);
            }
        }
        if mine && ui.button("Clear point").clicked() {
            crate::origin_pick::disarm(state);
        }
    });
    if let Some(p) = state.origin_pick.as_ref().filter(|p| p.setup == setup)
        && let Some(g) = &p.pick
    {
        ui.label(format!("      point: {}", camcraft_app::pick::geo_label(&state.world, g)));
        if ui.button("Place origin").clicked() {
            state.pending.push_back(CommandKind::PlaceSetupOrigin {
                setup: setup.to_owned(),
                at: OriginAt::Vertex(g.clone()),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::Vec2;
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;

    use crate::egui_app::test_harness::Harness;
    use camcraft_app::commands::ImportModel;
    use camcraft_app::geometry::{Point3, cube, cylinder, feature};
    use camcraft_app::model;
    use camcraft_app::operation::{FeatureSel, GeoSel};

    use crate::state::{CommandKind, State};

    fn with_part() -> State {
        let mut state = State::new();
        let part = ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 10.0)));
        state.history.execute(&state.world, part);
        state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        state.drain_actions();
        state
    }

    fn frame(ui: &mut egui::Ui, st: &mut State) {
        st.drain_actions();
        super::section(ui, st, "Setup1");
    }

    fn pick_row(h: &mut Harness<'static, State>, shown: &str, row: &str) {
        h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(shown)).click();
        h.run();
        h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(row)).click();
        h.run();
    }

    fn origin(state: &State) -> [f64; 3] {
        let e = camcraft_app::setup::wcs_entity(&state.world, Some("Setup1")).expect("the WCS entity");
        let l = model::transform_of(&state.world, &e).expect("its pose");
        [l.pos.x, l.pos.y, l.pos.z]
    }

    /// #6302: the Box point dropdown writes the box reading the origin
    /// takes: "centre" puts the origin half a box away from "corner".
    #[test]
    fn the_box_point_dropdown_places_the_origin_at_the_reading_it_names() {
        let mut origins = Vec::new();
        for row in [None, Some("centre")] {
            let mut h = Harness::builder().with_size(Vec2::new(1100.0, 500.0)).build_ui_state(frame, with_part());
            h.run();
            if let Some(row) = row {
                pick_row(&mut h, "corner", row);
            }
            h.get_by_label("Place origin").click();
            h.run();
            h.run();
            origins.push(origin(h.state()));
        }
        let d: Vec<f64> = (0..3).map(|i| (origins[1][i] - origins[0][i]).abs()).collect();
        assert!((d[0] - 10.0).abs() < 1e-6 && (d[1] - 10.0).abs() < 1e-6 && (d[2] - 5.0).abs() < 1e-6, "{origins:?}");
    }

    /// #6302: the Lands on dropdown writes the axis the wall's axis lands on.
    #[test]
    fn the_lands_on_dropdown_names_the_axis_the_wall_lands_on() {
        let mut state = with_part();
        let boss = ImportModel::from_mesh("boss", cylinder(20.0, 10.0, 16));
        state.history.execute(&state.world, boss);
        let e = model::find_by_name(&state.world, "boss").expect("boss");
        let f = model::features_of(&state.world, &e).expect("boss features");
        let patch = feature::patches(&f).into_iter().next().expect("welded cylinder patch");
        let wall = GeoSel { entity: "boss".into(), feature: FeatureSel::Patch(patch.id) };
        let mut h = Harness::builder().with_size(Vec2::new(1100.0, 500.0)).build_ui_state(frame, state);
        h.run();
        pick_row(&mut h, "Axes", "Cylinder angle");
        h.state_mut().cylinder_pick =
            Some(crate::cylinder_pick::CylinderPick { setup: "Setup1".into(), pick: Some(wall), picking: false });
        h.run();
        pick_row(&mut h, "+Z", "+X");
        assert!(h.query_by_label_contains("applies the wall's axis onto +X").is_some(), "the draft target is +X");
        pick_row(&mut h, "+X", "+Y");
        assert!(h.query_by_label_contains("applies the wall's axis onto +Y").is_some(), "the draft target is +Y");
    }
}
