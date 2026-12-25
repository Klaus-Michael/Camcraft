//! The operation page: the 2D milling kinds' fields: Face, Contour, Pocket and the roughing twins - one module per kind family, split out
//! of `pages.rs` (the 400-line law) when the property grid landed (user
//! review 2026-11-06). Each arm draws its kind's fields for the open tab
//! through the `layout` form helpers; every value edits the page draft,
//! and Apply rides the command history.
//!
//! Provenance: our own UI over the operation parameter model (each
//! kind's own module names its sources); no vendor material or text.

use super::fields::*;

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx) = (cx.u, cx.tab, cx.op_ctx);
    let _ = (u, tab, op_ctx);
    #[allow(unused_variables)]
    let (side_note, auto_note, cycle_note, engrave) = (cx.side_note, cx.auto_note, cx.cycle_note, cx.engrave);
    // The Face geometry tab names the automatic corners before the draft is borrowed.
    let face_auto = if tab == SEC_GEO { face_corners(world, cx, params) } else { None };
    match params {
        OpParams::Face {
            stepover,
            clearance_z,
            cut_z,
            floor_stock,
            top_z,
            stepdown,
            feed,
            plunge_feed,
            climb,
            blend_turns, blend_radius,
            holes,
            tilt, picks,
        } => {
            if tab == SEC_GEO {
                super::face_start_rows::raster_groups(ui, u, picks, face_auto); // #3326 #8123
            }
            if tab == SEC_HEIGHTS {
                orientation_editor(ui, u, tilt);
                height_editor(
                    ui,
                    "Clearance Z",
                    world,
                    op_ctx.as_deref(),
                    clearance_z,
                    "face.clearance",
                );
                hint(ui, "Clearance Z is the rapid height. From names what the number is measured from.");
                height_editor(ui, "Cut Z", world, op_ctx.as_deref(), cut_z, "face.cut");
                hint(ui, "Cut Z is the finished face. From names what the number is measured from.");
                group(ui, LEVELS, None, |ui| {
                    let seed = Height::of(cut_z.reference, cut_z.offset + *floor_stock + 1.0);
                    let mut staged = top_z.is_some() || stepdown.is_some();
                    if check_row(ui, "Stage down to Cut Z", &mut staged).changed() {
                        if staged {
                            *top_z = Some(seed);
                            *stepdown = Some(1.0);
                        } else {
                            *top_z = None;
                            *stepdown = None;
                            picks.equal_steps = false;
                        }
                    }
                    hint(ui, "A stepdown uses Top Z when set, or the stock top when Top Z is empty, then stages to the adjusted cut level.");
                    if staged {
                        let mut explicit_top = top_z.is_some();
                        if check_row(ui, "Set Top Z", &mut explicit_top).changed() {
                            *top_z = explicit_top.then_some(seed);
                        }
                        if let Some(top) = top_z {
                            height_editor(
                                ui,
                                "Top Z (first cut level)",
                                world,
                                op_ctx.as_deref(),
                                top,
                                "face.top",
                            );
                            hint(ui, "Top Z is the first cut level. From names what the number is measured from.");
                        }
                        prop_row(ui, "Stepdown", |ui| num(ui, u, stepdown.get_or_insert(1.0)));
                        hint(ui, "Stepdown is the depth of one staged pass.");
                        lead_page::equal_steps_row(ui, &mut picks.equal_steps);
                    }
                });
            }
            if tab == SEC_PASSES {
                prop_row(ui, "Stepover (Y spacing)", |ui| num(ui, u, stepover));
                hint(ui, "Stepover is the Y distance from one row to the next.");
                // M11.1 A: row ends turn on one arc where it is legal;
                // the status line names every turn left sharp.
                // #3356: Face rows run edge to edge - no ring order.
                super::pass_start_row::no_pass_order_row(ui, "face", super::pass_start_row::FACE_NO_PASS_ORDER);
                super::kind_editors::arc_turn_rows_auto(ui, u, ("Arc turns at row ends", "Arc radius = half the row spacing"), blend_turns, blend_radius);
                // M13.11: how a row meets a hole in the faced region.
                // Lift is safe for a bore and a boss alike; cutting
                // across air is the user's call, islands stay lifted.
                let mut h_idx = match holes {
                    FaceHoles::Lift => 0,
                    FaceHoles::CutAir => 1,
                    FaceHoles::Through => 2,
                };
                let before = h_idx;
                prop_row(ui, "Holes", |ui| {
                    combo(ui, "f_holes", &mut h_idx, &["Lift over", "Cut across air, lift over islands", "Cut straight through"])
                });
                if h_idx != before {
                    *holes = match h_idx {
                        1 => FaceHoles::CutAir,
                        2 => FaceHoles::Through,
                        _ => FaceHoles::Lift,
                    };
                }
                hint(ui, "rows stop a tool radius short of a hole and cross it at clearance; cut-across runs through a bore at feed");
            }
            if tab == SEC_FEEDS {
                prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
                hint(ui, "Feed is the cutting speed along the row.");
                prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
                hint(ui, "Plunge feed is the feed of the plunge into the cut.");
                check_row(ui, "Climb milling", climb);
                hint(ui, "Climb milling cuts in the climb direction.");
            }
        }
        OpParams::Contour {
            stock_to_leave,
            clearance_z,
            retract_z,
            top_z,
            bottom_z,
            stepdown,
            feed,
            plunge_feed,
            climb,
            side,
            lead,
            tolerance,
            tab_count, tab_width, tab_height,
            entry,
            helix_radius,
            blend_turns, blend_radius,
            links,
            tilt,
            chain_overrides,
            picks,
            finish, finish_feed,
            floor_stock: _,
        } => {
            if tab == SEC_GEO {
                let mut s_idx = match side {
                    Side::Auto => 0,
                    Side::Inside => 1,
                    Side::Outside => 2,
                };
                prop_row(ui, "Side", |ui| combo(ui, "c_side", &mut s_idx, side_names()));
                *side = match s_idx {
                    1 => Side::Inside,
                    2 => Side::Outside,
                    _ => Side::Auto,
                };
                if let Some(note) = &side_note {
                    consequence(ui, note);
                }
                // #5502: Climb milling is a Geometry choice on the Contour.
                super::layout::solidcraft_check_row(ui, "Climb milling", climb);
                sketch_chain_overrides_ui(ui, world, cx.op_src, chain_overrides);
            }
            if tab == SEC_HEIGHTS {
                // #5502: one compact row per height, its result under it.
                let ctx = op_ctx.as_deref();
                orientation_editor(ui, u, tilt);
                super::heights_row::height_row(ui, "Clearance", None, (world, &cx.session), ctx, clearance_z, "contour.clearance");
                super::heights_row::height_row(ui, "Retract", Some("between passes"), (world, &cx.session), ctx, retract_z, "contour.retract");
                retract_note(ui, world, ctx, retract_z, clearance_z);
                super::heights_row::height_row(ui, "Top", None, (world, &cx.session), ctx, top_z, "contour.top");
                super::heights_row::height_row(ui, "Bottom", None, (world, &cx.session), ctx, bottom_z, "contour.bottom");
                group(ui, LEVELS, None, |ui| prop_row(ui, "Stepdown", |ui| num(ui, u, stepdown)));
            }
            if tab == SEC_PASSES {
                prop_row(ui, "Stock to leave", |ui| num(ui, u, stock_to_leave));
                // M11.1 B: air-side corners round on one arc where it
                // is legal; the status line names every corner left
                // sharp and the corner rest the rounding leaves.
                super::kind_editors::arc_turn_rows(ui, u, "Arc turns at corners", blend_turns, blend_radius);
                super::contour_finish_rows::passes_rows(ui, u, finish); // #4310
                // #5502: the tabs are a pass choice on the Contour.
                let mut tabs = f64::from(*tab_count);
                prop_row(ui, "Tab count", |ui| num_plain(ui, &mut tabs));
                *tab_count = tabs.clamp(0.0, 99.0).round().max(0.0) as u32;
                prop_row(ui, "Tab width", |ui| num(ui, u, tab_width));
                prop_row(ui, "Tab height", |ui| num(ui, u, tab_height));
            }
            if tab == SEC_LEADS {
                let mut l_idx = match lead {
                    Lead::None => 0,
                    Lead::Linear { .. } => 1,
                    Lead::Arc { .. } => 2,
                    Lead::Tangential { .. } => 3,
                    Lead::Perpendicular { .. } => 4,
                };
                let before = l_idx;
                prop_row(ui, "Lead in/out", |ui| combo(ui, "c_lead", &mut l_idx, &LEADS));
                if l_idx != before {
                    *lead = match l_idx {
                        1 => Lead::Linear { length: 8.0 },
                        2 => Lead::Arc { radius: 5.0 },
                        3 => Lead::Tangential { radius: 5.0 },
                        4 => Lead::Perpendicular { length: 5.0 },
                        _ => Lead::None,
                    };
                }
                match lead {
                    Lead::Linear { length } | Lead::Perpendicular { length } => {
                        prop_row(ui, "Lead length", |ui| num(ui, u, length));
                    }
                    Lead::Arc { radius } | Lead::Tangential { radius } => {
                        // One label for both arc radii: the widgets can
                        // never coexist (the draft holds one lead), and
                        // the number is the same thing - the arc's
                        // radius.
                        prop_row(ui, "Lead arc radius", |ui| num(ui, u, radius));
                    }
                    Lead::None => {}
                }
                lead_page::leads_tab(ui, u, "c", Some((entry, helix_radius)), links);
                hint(ui, "keep down between levels cuts each ring all the way down, descending on the ring itself");
                super::approach_page::contour_leads_editor(ui, u, &mut links.approach, picks);
            }
            if tab == SEC_FEEDS {
                prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
                prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
                super::contour_finish_rows::feed_rows(ui, u, *feed, finish_feed); // #4310
            }
            if tab == SEC_ACCURACY {
                prop_row(ui, "Tolerance", |ui| num(ui, u, tolerance));
                super::approach_page::compensation_group(ui, &mut links.approach);
            }
        }
        OpParams::Pocket { .. } | OpParams::Adaptive2D { .. } | OpParams::Offset2D { .. } => {
            pocket_page::fields(ui, world, params, cx);
        }
        _ => {}
    }
}

/// The automatic Face corners for the geometry tab. The page passes no
/// edge overrun: a square tool's band. A bull nose can change the row
/// count, so its stated point can differ from the generated raster.
fn face_corners(world: &World, cx: &Cx<'_>, params: &OpParams) -> Option<super::face_start_rows::FaceAuto> {
    let OpParams::Face { stepover, climb, .. } = params else { return None };
    let diameter = cx.tool_diameter.filter(|d| d.is_finite() && *d > 0.0)?;
    let draft = camcraft_app::schema::Operation {
        tool: cx.tool_name.to_owned(),
        src: cx.op_src.clone(),
        params: params.clone(),
        stamp: None,
        setup: cx.op_ctx.clone(),
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    let (lo, hi) = camcraft_app::operation::region_of(world, &draft)?.bounds()?;
    let (start, exit) = camcraft_app::machining2d::FaceParams::automatic_corners((lo, hi), diameter, *stepover, [0.0; 2], *climb)?;
    Some(super::face_start_rows::FaceAuto { lo, hi, start, exit })
}

#[path = "mill2d_pocket_page.rs"]
mod pocket_page;
