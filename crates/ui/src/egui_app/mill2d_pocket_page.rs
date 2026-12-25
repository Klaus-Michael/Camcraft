//! The 2D Pocket, 2D Adaptive and 2D Offset operation pages: split out of
//! `mill2d_page.rs` along the pocket and roughing seam to stay under the
//! 400-line limit (#3564, #3586). Each arm draws its fields for the open
//! tab through the `layout` form helpers; every value edits the page
//! draft, and Apply rides the command history.
//!
//! Provenance: our own UI over the operation parameter model; no vendor
//! material or text.

use super::super::fields::*;

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx, auto_note) = (cx.u, cx.tab, cx.op_ctx, cx.auto_note);
    match params {
        OpParams::Pocket {
            links,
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
            blend_turns, blend_radius,
            rest,
            corner_relief,
            tilt,
            pass_start, picks: _,
            floor_stock,
        } => {
            if tab == SEC_LEADS {
                lead_page::leads_tab(ui, u, "p", Some((&mut *entry, helix_radius)), links);
                super::super::approach_page::pocket_arc_group(ui, u, *entry, &mut links.approach);
                super::super::approach_page::approach_distance_group(ui, u, *pass_start, &mut links.approach);
                super::super::predrilled_page::predrilled_group(ui, &mut links.approach, rest.is_some());
            }
            if tab == SEC_HEIGHTS {
                orientation_editor(ui, u, tilt);
                // #6369: the cut span in one line, whichever row is edited.
                super::super::heights_row::levels_readout(
                    ui,
                    world,
                    op_ctx.as_deref(),
                    &super::super::heights_row::Levels { top: top_z, floor: bottom_z, floor_stock: *floor_stock, stepdown: *stepdown },
                );
                height_editor(
                    ui,
                    "Clearance Z",
                    world,
                    op_ctx.as_deref(),
                    clearance_z,
                    "pocket.clearance",
                );
                height_editor(ui, "Top Z", world, op_ctx.as_deref(), top_z, "pocket.top");
                height_editor(
                    ui,
                    "Bottom Z",
                    world,
                    op_ctx.as_deref(),
                    bottom_z,
                    "pocket.bottom",
                );
                group(ui, LEVELS, None, |ui| {
                    retract_hop(ui, world, op_ctx.as_deref(), retract_z, top_z, clearance_z, "pocket.retract");
                    prop_row(ui, "Stepdown", |ui| num(ui, u, stepdown));
                });
            }
            if tab == SEC_PASSES {
                // #1512: one radial-step field - Stepover, or the
                // Optimal load below for the strategies it spaces.
                if !strategy.steps_by_load() {
                    prop_row(ui, "Stepover", |ui| num(ui, u, stepover));
                }
                prop_row(ui, "Stock to leave", |ui| num(ui, u, stock_to_leave));
                // M11.1 C: pass corners and row-to-row links round on
                // one arc inside the cleared area where it is legal.
                super::super::kind_editors::arc_turn_rows(ui, u, "Arc turns at corners and links", blend_turns, blend_radius);
                super::super::kind_editors::corner_relief_rows(ui, world, op_ctx.as_deref(), "pocket", corner_relief);
                // #1517: Adaptive left 2D Pocket for 2D Adaptive.
                let mut st_idx = match strategy {
                    PocketStrategy::Zigzag => 0,
                    PocketStrategy::Waterline => 1,
                    PocketStrategy::Auto | PocketStrategy::Adaptive => 2,
                    PocketStrategy::OffsetRings => 3,
                };
                let names = strategy_names();
                let before = st_idx;
                prop_row(ui, "Strategy", |ui| combo(ui, "p_strat", &mut st_idx, names));
                if st_idx != before {
                    *strategy = match st_idx {
                        1 => PocketStrategy::Waterline,
                        2 => PocketStrategy::Auto,
                        3 => PocketStrategy::OffsetRings,
                        _ => PocketStrategy::Zigzag,
                    };
                }
                if strategy.steps_by_load() {
                    super::super::load_field::optimal_load_field(ui, optimal_load);
                }
                // #3354: the shared pass-order row; the ring strategies
                // read it, Zigzag rows say by name that they do not.
                super::super::pass_start_row::pass_start_row(ui, "pocket", pass_start);
                if let Some(note) = &auto_note {
                    consequence(ui, note);
                }
                super::super::rest_pocket_page::rest_group(ui, u, cx.tool_diameter, *strategy, &links.approach, rest, cx.rest_sources.as_deref());
            }
            if tab == SEC_FEEDS {
                prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
                prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
                super::super::layout::solidcraft_check_row(ui, "Climb milling", climb);
            }
        }
        // The roughing twins (M2.4 A): the pocket's pane with the
        // Strategy combo retired - the kind IS the strategy, so the
        // choice that would undo the name is not offered. Adaptive
        // shows the engagement door; Offset has none to show.
        OpParams::Adaptive2D {
            links,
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
            entry,
            helix_radius,
            optimal_load, method, troch, blend_turns, blend_radius,
            rest,
            corner_relief,
            tilt,
            pass_start, picks: _,
        } => {
            // #2884: the values the rest group reads, copied before the
            // pane reborrows the fields into its call.
            let (method_v, blend_v, relief_v, tilted_v) =
                (*method, *blend_turns, !corner_relief.is_off(), tilt.is_some());
            roughing2d_pane(
                ui,
                world,
                op_ctx.as_deref(),
                u,
                tab,
                "adaptive",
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
                entry,
                helix_radius,
                Some(optimal_load), Some((method, troch)),
                links, (blend_turns, blend_radius),
                corner_relief,
                tilt,
                Some(pass_start),
            );
            if tab == SEC_PASSES {
                // #2884: the rest group rides the Passes tab, under the
                // pane rows, as the Pocket's does.
                super::super::rest_adaptive_page::rest_group(
                    ui, u, method_v, blend_v, relief_v, tilted_v, rest,
                );
            }
        }
        OpParams::Offset2D {
            links,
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
            entry,
            helix_radius, blend_turns, blend_radius,
            corner_relief,
            tilt,
            pass_start, picks: _,
        } => roughing2d_pane(
            ui,
            world,
            op_ctx.as_deref(),
            u,
            tab,
            "offset",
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
            entry,
            helix_radius,
            None, None,
            links, (blend_turns, blend_radius),
            corner_relief,
            tilt,
            Some(pass_start),
        ),
        _ => {}
    }
}
