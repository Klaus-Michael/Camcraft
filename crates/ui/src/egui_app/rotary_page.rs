//! The operation page: the rotary kinds' fields and the multi-axis rough - one module per kind family, split out
//! of `pages.rs` (the 400-line law) when the property grid landed (user
//! review 2026-11-06). Each arm draws its kind's fields for the open tab
//! through the `layout` form helpers; every value edits the page draft,
//! and Apply rides the command history.
//!
//! Provenance: our own UI over the operation parameter model (each
//! kind's own module names its sources); no vendor material or text.

use super::fields::*;
use camcraft_app::operation::{AutoField, OpType, SeedInputs, auto_seed};
mod axis_readback; // the resolved rotation axis rows (moved out by the 400-line law).
mod rotary_lead_rows; // #7479: the rotary twins' Lead in / Lead out tab.

pub(super) use axis_readback::axis_readback;

/// #7409: the radial stock to leave of the rotary ball kinds (Rotary
/// Parallel, Rotary Flow, Rotary Guided), one row for all three.
pub(super) fn leave_row(ui: &mut Ui, u: Unit, v: &mut f64) {
    prop_row(ui, "Stock to leave", |ui| num(ui, u, v));
    hint(ui, "radial: the ball stays this far off the part along the surface normal, for a later finish pass; 0 cuts to size. A negative value is refused");
}

/// The close of each kind's stepdown hint: what its ladder needs.
pub(super) const FLOW_NEEDS: &str = "Needs the setup's stock. The Lift link style lifts over what has no stock; a spiral style stays in the cut, one spiral a level, and where it dives down a wall the ball's side may meet more than one stepdown (a warning on the operation names the level)";
const PARALLEL_NEEDS: &str = "Needs the setup's stock, a centre-cutting ball and no radial Top or Bottom. Refused with \"Do not touch\" items, and on a part that is no shape of revolution";

/// #7470 (Rotary Flow), #7471 (Rotary Guided), #7472 (Rotary Parallel): the radial stepdown and
/// the cap on its levels; `needs` closes the hint with the kind's own terms.
pub(super) fn stepdown_rows(ui: &mut Ui, u: Unit, kind: OpType, stepdown: &mut Option<f64>, max_passes: &mut Option<u32>, needs: &str) {
    auto_opt(ui, "Stepdown (radial)", "One pass", stepdown, "full depth", auto_seed(kind, AutoField::RotaryRadialStepdown, SeedInputs::new()), |ui, s| num(ui, u, s));
    hint(ui, &format!("rough in levels: each level is the finishing pattern held one stepdown inside the level above, from the stock's outer radius down to the stock to leave, so no level cuts deeper than the stepdown radially at its stations. A level skips moves outside the stock and, with no lead or side tilt, the moves the level above already cut. {needs}"));
    if stepdown.is_none() {
        *max_passes = None; // a cap caps the stepdown's levels only
    } else {
        prop_row(ui, "Max passes", |ui| {
            let mut capped = max_passes.is_some();
            if super::layout::checkbox(ui, &mut capped, "Cap").changed() {
                *max_passes = capped.then_some(10);
            }
            if let Some(m) = max_passes.as_mut() {
                int_range_row(ui, m, 1..=camcraft_app::multiaxis::MAX_LEVELS as u32);
            }
        });
        hint(ui, "the most levels the stepdown may cut; a stock that needs more levels is refused, never cut in fewer");
    }
}

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx) = (cx.u, cx.tab, cx.op_ctx);
    let _ = (u, tab, op_ctx);
    #[allow(unused_variables)]
    let (side_note, auto_note, cycle_note, engrave) = (cx.side_note, cx.auto_note, cx.cycle_note, cx.engrave);
    let kind = params.kind();
    // The open draft's own stated rotation axis (#2772): the radial rows'
    // echo resolves about the same judged axis the generators turn about.
    // Read before the match - the arms borrow the draft's fields mutably.
    let stated = camcraft_app::rotary_stated::op_stated(params);
    // #7479: the twins' pass lead is the whole Lead in / Lead out tab.
    if tab == SEC_LEADS && rotary_lead_rows::rows(ui, u, params) {
        return;
    }
    match params {
        // The rotary twins (M5.1 stage E): the swarf family's panel
        // worded for the TURN - the axis is a reading of the model, so
        // the trio stands in for it where the ruling's name would
        // otherwise be. Two arms, one body: the contour kind has no
        // spacing field for the or-pattern to name, so the arms hand
        // it in as data, the twins' law.
        OpParams::RotaryContour {
            pass_lead: _,
            tolerance,
            chord_tolerance,
            clearance_z,
            retract_z,
            top_z,
            bottom_z,
            clearance_r,
            retract_r,
            top_r,
            bottom_r,
            feed,
            plunge_feed,
            climb,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            stated_axis,
            picks: _,
        } => {
            if tab == SEC_HEIGHTS {
                super::heights_page::rotary_z_rows(ui, world, op_ctx.as_deref(), clearance_r.is_some(), (clearance_z, retract_z, top_z, bottom_z));
            }
            rotary_editor(
                ui,
                kind,
                u,
                tab,
                tolerance,
                chord_tolerance,
                None,
                feed,
                plunge_feed,
                climb,
                lead_deg,
                lag_deg,
                max_tilt_deg,
                stated_axis,
            );
            if tab == SEC_HEIGHTS {
                radial_rows(
                    ui, world, op_ctx.as_deref(), stated,
                    [("Clearance", clearance_r, camcraft_app::operation::RadialSource::StockOd, 5.0),
                     ("Retract", retract_r, camcraft_app::operation::RadialSource::StockOd, 5.0),
                     ("Top", top_r, camcraft_app::operation::RadialSource::ModelMaxRadius, 0.0),
                     ("Bottom", bottom_r, camcraft_app::operation::RadialSource::Absolute, 0.0)],
                );
            }
        }
        OpParams::RotaryParallel {
            pass_lead: _,
            tolerance,
            chord_tolerance,
            stepover,
            clearance_z,
            retract_z,
            top_z,
            bottom_z,
            clearance_r,
            retract_r,
            top_r,
            bottom_r,
            feed,
            plunge_feed,
            climb,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            stated_axis,
            picks: _,
            stock_to_leave,
            stepdown, max_passes,
        } => {
            if tab == SEC_HEIGHTS {
                super::heights_page::rotary_z_rows(ui, world, op_ctx.as_deref(), clearance_r.is_some(), (clearance_z, retract_z, top_z, bottom_z));
            }
            rotary_editor(
                ui,
                kind,
                u,
                tab,
                tolerance,
                chord_tolerance,
                Some(stepover),
                feed,
                plunge_feed,
                climb,
                lead_deg,
                lag_deg,
                max_tilt_deg,
                stated_axis,
            );
            if tab == SEC_PASSES {
                leave_row(ui, u, stock_to_leave);
                stepdown_rows(ui, u, kind, stepdown, max_passes, PARALLEL_NEEDS);
            }
            if tab == SEC_HEIGHTS {
                radial_rows(
                    ui, world, op_ctx.as_deref(), stated,
                    [("Clearance", clearance_r, camcraft_app::operation::RadialSource::StockOd, 5.0),
                     ("Retract", retract_r, camcraft_app::operation::RadialSource::StockOd, 5.0),
                     ("Top", top_r, camcraft_app::operation::RadialSource::ModelMaxRadius, 0.0),
                     ("Bottom", bottom_r, camcraft_app::operation::RadialSource::Absolute, 0.0)],
                );
            }
        }
        // The wrap ladder (M5.1 stage E2): the pocket's panel worded
        // for the TURN - stepdown infeeds radii, stepover spaces
        // arc-length around the bar - and the twins' pose trio. No
        // retract row anywhere: the kernel's rapids ride the skin by
        // law, and the panel says so where the field would stand.
        OpParams::RotaryOffset {
            links,
            tolerance,
            stepover,
            stock_to_leave,
            clearance_z,
            top_z,
            bottom_z,
            clearance_r,
            top_r,
            stepdown,
            feed,
            plunge_feed,
            climb,
            strategy,
            entry,
            helix_radius,
            optimal_load,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            stated_axis,
            picks: _,
        } => {
            if tab == SEC_LEADS {
                lead_page::leads_tab(ui, u, "ro", Some((entry, helix_radius)), links);
            }
            if tab == SEC_PASSES {
                rotary_stated_axis_editor(ui, stated_axis);
            }
            if tab == SEC_HEIGHTS {
                if clearance_r.is_none() || !super::heights_page::height_resolves(ui, world, op_ctx.as_deref(), clearance_z) {
                    height_editor(ui, "Clearance Z", world, op_ctx.as_deref(), clearance_z, "rotary_offset.clearance");
                }
                height_editor(
                    ui,
                    "Top Z",
                    world,
                    op_ctx.as_deref(),
                    top_z,
                    "rotary_offset.top",
                );
                height_editor(
                    ui,
                    "Bottom Z",
                    world,
                    op_ctx.as_deref(),
                    bottom_z,
                    "rotary_offset.bottom",
                );
                hint(ui, "the world planes map onto stations along the fitted axis - the ladder roughs the bar only between them; on a bar lying flat only a Fixed height is a station (from the axis origin, limiting the tool edge) - a model or stock height leaves that side open");
                radial_row(ui, world, op_ctx.as_deref(), stated, "Clearance", clearance_r, camcraft_app::operation::RadialSource::StockOd, 5.0);
                radial_row(ui, world, op_ctx.as_deref(), stated, "Top", top_r, camcraft_app::operation::RadialSource::StockOd, 0.0);
                hint(ui, "no retract radius anywhere: the kernel's rapids ride the skin by law");
                group(ui, LEVELS, None, |ui| prop_row(ui, "Stepdown (radial)", |ui| num(ui, u, stepdown)));
                hint(ui, "the radial infeed: what one wrap level peels off the skin");
            }
            if tab == SEC_PASSES {
                if !strategy.steps_by_load() {
                    prop_row(ui, "Stepover", |ui| num(ui, u, stepover));
                    hint(ui, "spacing around the bar, in developed arc length - the wrap's own ruler");
                }
                prop_row(ui, "Stock to leave", |ui| num(ui, u, stock_to_leave));
                hint(ui, "the shelf the finishing kind is asked to take off");
                let mut st_idx = match strategy {
                    PocketStrategy::Zigzag => 0,
                    PocketStrategy::Waterline => 1,
                    PocketStrategy::Adaptive => 2,
                    PocketStrategy::Auto => 3,
                    PocketStrategy::OffsetRings => 4,
                };
                let names = strategy3d_names();
                let before = st_idx;
                prop_row(ui, "Strategy", |ui| combo(ui, "ro_strat", &mut st_idx, names));
                if st_idx != before {
                    *strategy = match st_idx {
                        1 => PocketStrategy::Waterline,
                        2 => PocketStrategy::Adaptive,
                        3 => PocketStrategy::Auto,
                        4 => PocketStrategy::OffsetRings,
                        _ => PocketStrategy::Zigzag,
                    };
                }
                if strategy.steps_by_load() {
                    super::load_field::optimal_load_field(ui, optimal_load);
                }
                prop_row(ui, "Tolerance", |ui| num(ui, u, tolerance));
                hint(ui, "the verify budget: the swept envelope is judged against the model within it");
                rotary_axis_editor(ui, lead_deg, lag_deg, max_tilt_deg);
            }
            if tab == SEC_FEEDS {
                prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
                prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
                check_row(ui, "Climb milling", climb);
            }
        }
        // The stamped ladder (M5.1 stage E3): the pocket's rows verbatim
        // - no rest-roughing or feed-optimization switches, because the
        // kernel runs neither over a stamp - plus the tolerance (verify
        // budget) and the cone the poses live inside.
        OpParams::MultiAxisRough {
            links,
            tolerance,
            stepover,
            stock_to_leave,
            clearance_z,
            retract_z,
            top_z,
            bottom_z,
            stepdown,
            feed,
            plunge_feed,
            climb,
            strategy,
            entry,
            helix_radius,
            optimal_load,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            shank_avoid, picks: _,
        } => {
            if tab == SEC_LEADS {
                lead_page::leads_tab(ui, u, "ma", Some((entry, helix_radius)), links);
            }
            if tab == SEC_HEIGHTS {
                height_editor(
                    ui,
                    "Clearance Z",
                    world,
                    op_ctx.as_deref(),
                    clearance_z,
                    "multiaxis_rough.clearance",
                );
                height_editor(
                    ui,
                    "Top Z",
                    world,
                    op_ctx.as_deref(),
                    top_z,
                    "multiaxis_rough.top",
                );
                height_editor(
                    ui,
                    "Bottom Z",
                    world,
                    op_ctx.as_deref(),
                    bottom_z,
                    "multiaxis_rough.bottom",
                );
                group(ui, LEVELS, None, |ui| {
                    retract_hop(ui, world, op_ctx.as_deref(), retract_z, top_z, clearance_z, "multiaxis_rough.retract");
                    prop_row(ui, "Stepdown", |ui| num(ui, u, stepdown));
                });
            }
            if tab == SEC_PASSES {
                if !strategy.steps_by_load() {
                    prop_row(ui, "Stepover", |ui| num(ui, u, stepover));
                }
                prop_row(ui, "Stock to leave", |ui| num(ui, u, stock_to_leave));
                let mut st_idx = match strategy {
                    PocketStrategy::Zigzag => 0,
                    PocketStrategy::Waterline => 1,
                    PocketStrategy::Adaptive => 2,
                    PocketStrategy::Auto => 3,
                    PocketStrategy::OffsetRings => 4,
                };
                let names = strategy3d_names();
                let before = st_idx;
                prop_row(ui, "Strategy", |ui| combo(ui, "ma_strat", &mut st_idx, names));
                if st_idx != before {
                    *strategy = match st_idx {
                        1 => PocketStrategy::Waterline,
                        2 => PocketStrategy::Adaptive,
                        3 => PocketStrategy::Auto,
                        4 => PocketStrategy::OffsetRings,
                        _ => PocketStrategy::Zigzag,
                    };
                }
                if strategy.steps_by_load() {
                    super::load_field::optimal_load_field(ui, optimal_load);
                }
                hint(ui, "levels come from the mesh: each shelf cuts around the material standing above it");
                prop_row(ui, "Tolerance", |ui| num(ui, u, tolerance));
                hint(ui, "the verify budget: the swept envelope is judged against the model within it");
                hint(ui, "the ladder is move for move the 3-D pocket's; the spindle adds a pose where a wall or corner needs one, and stands vertical where a floor does not ask");
                axis_editor(ui, lead_deg, lag_deg, max_tilt_deg);
                shank_avoid_editor(ui, shank_avoid);
            }
            if tab == SEC_FEEDS {
                prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
                prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
                check_row(ui, "Climb milling", climb);
            }
        }
        _ => {}
    }
}
