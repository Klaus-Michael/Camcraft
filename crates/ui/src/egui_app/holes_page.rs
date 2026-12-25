//! The operation page: the hole kinds' fields: Drill, Bore, Thread - one module per kind family, split out
//! of `pages.rs` (the 400-line law) when the property grid landed (user
//! review 2026-11-06). Each arm draws its kind's fields for the open tab
//! through the `layout` form helpers; every value edits the page draft,
//! and Apply rides the command history.
//!
//! Provenance: our own UI over the operation parameter model (each
//! kind's own module names its sources); no vendor material or text.

use super::fields::*;
use super::layout::prop_row_hint;
use camcraft_app::machine::Kind;
use camcraft_app::machining2d::BoreStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::setup_mount;
mod axial;
pub(crate) mod deep_peck; // #4095
mod bore_strategy;
mod spot_to; // #897
pub(super) mod summary;
use axial::axial_hole_rows;
pub(crate) use bore_strategy::HELICAL_ENTRY_REFUSED;
use bore_strategy::{bore_strategy_rows, HELICAL_ENTRY_HINT};

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx) = (cx.u, cx.tab, cx.op_ctx);
    let _ = (u, tab, op_ctx);
    #[allow(unused_variables)]
    let (side_note, auto_note, cycle_note, engrave) = (cx.side_note, cx.auto_note, cx.cycle_note, cx.engrave);
    let kind = params.kind();
    match params {
        OpParams::Drill {
            clearance_z,
            retract_z,
            top_z,
            bottom_z,
            cycle,
            peck,
            dwell,
            feed,
            plunge_feed,
            holes,
            cross,
            break_through,
            break_through_from, picks: _, deep_peck,
        } => {
            if tab == SEC_GEO {
                summary::head(ui, holes.len() + cross.len(), &mut cx.detect_holes);
                summary::rows(ui, cx.drill_tip.as_deref());
                if holes.is_empty() && cross.is_empty() {
                    hint(ui, "none yet - Detect holes reads them from the model");
                }
                axial_hole_rows(ui, u, holes, &mut cx.remove_hole);
                // The radial half of the list (M5.2 F2): a cross hole
                // states its mouth in world XYZ, its plunge by the
                // station's axis, and its floor as a travel INWARD
                // from the mouth - the mouth is the surface it opens
                // on, not a Z plane.
                for (i, h) in cross.iter().enumerate() {
                    let station = if h.dir.x != 0.0 { "X" } else { "Y" };
                    let floor = if h.through {
                        "through".to_owned()
                    } else {
                        format!("depth {}", units::len(-h.floor_d, u, 3))
                    };
                    list_row(
                        ui,
                        format!(
                            "R{}  ({}, {}, {})  Ø{}  plunge {station}  {floor}",
                            holes.len() + i + 1,
                            units::len(h.origin.x, u, 3),
                            units::len(h.origin.y, u, 3),
                            units::len(h.origin.z, u, 3),
                            units::len(2.0 * h.radius, u, 3),
                        ),
                    );
                }
                // Detect holes sits in the head (one recognize pass per
                // click, never per paint frame): the list it finds replaces
                // the draft's, and the command lands so undo restores it.
            }
            if tab == SEC_HEIGHTS {
                height_editor(
                    ui,
                    "Clearance Z",
                    world,
                    op_ctx.as_deref(),
                    clearance_z,
                    "drill.clearance",
                );
                height_editor(ui, "R plane (feed starts here)", world, op_ctx.as_deref(), top_z, "drill.top");
                group(ui, LEVELS, None, |ui| {
                    retract_hop(ui, world, op_ctx.as_deref(), retract_z, top_z, clearance_z, "drill.retract");
                    hole_floor(ui, world, op_ctx.as_deref(), bottom_z, top_z, "drill.bottom");
                    break_through_row(ui, u, kind, break_through, &drill_default(u));
                    let lathe = setup_mount::kind_of_setup(world, op_ctx.as_deref()) == Kind::Lathe && cross.is_empty();
                    let idle = break_through_from_idle(lathe, bottom_z.is_some(), holes, cross, cycle, cx.tool);
                    break_through_from_row(ui, break_through_from, idle);
                });
            }
            if tab == SEC_PASSES {
                let mut c_idx = cycle_index(cycle);
                let before = c_idx;
                prop_row(ui, "Cycle", |ui| combo(ui, "d_cycle", &mut c_idx, cycle_names()));
                if c_idx != before {
                    *cycle = cycle_from_index(c_idx);
                }
                fine_bore_shift_rows(ui, u, cycle); spot_to::row(ui, u, cycle);
                if let Some(note) = &cycle_note {
                    consequence(ui, note);
                }
                // #897: a spot cycle never pecks, so it shows no peck row.
                if !matches!(cycle, camcraft_app::drilling::CycleChoice::Spot | camcraft_app::drilling::CycleChoice::SpotTo { .. }) { auto_value(ui, "Peck depth", "Auto", peck, "by the cycle", PECK_SEED, |ui, v| num(ui, u, v)); hint(ui, peck_hint(cycle)); }
                prop_row(ui, "Dwell at bottom", |ui| num_unit(ui, dwell, "s"));
                hint(ui, "seconds held at the bottom; honored on the cycles that dwell");
                deep_peck::rows(ui, u, kind, cycle, deep_peck);
            }
            if tab == SEC_FEEDS {
                prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
                prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
            }
        }
        // The standalone boring ride (M2.4 C): the drill's hole-list
        // shape - the same Geometry list, the same R-plane/Depth
        // promise - but its Passes are the pocket family's (a leave,
        // a tolerance for the ring's chords) and its ladder is the
        // stepdown's, spoken on one circle per hole.
        OpParams::Bore {
            links,
            clearance_z,
            retract_z,
            top_z,
            bottom_z,
            stock_to_leave,
            stepdown,
            feed,
            plunge_feed,
            climb,
            tolerance,
            holes,
            break_through,
            strategy,
            pass_start,
            entry,
            picks: _,
        } => {
            let helical = *strategy != BoreStrategy::Rings;
            if tab == SEC_LEADS {
                // Each hole opens with the entry the user chose (plunge by
                // default); the descents between levels and the links are
                // the user's. Ramp and helix angles cap the descent.
                lead_page::bore_entry_group(ui, u, entry, links);
                // #2830 x #3828: a helical bore has one level, and its helix
                // is the entry. The group stays, so a Ramp or Helix entry can
                // be set back to Plunge; it is refused by name, never ignored.
                if helical {
                    hint(ui, HELICAL_ENTRY_HINT);
                    if *entry != Entry3D::Plunge {
                        consequence(ui, HELICAL_ENTRY_REFUSED);
                    }
                }
                lead_page::leads_tab(ui, u, "bore", None, links);
            }
            if tab == SEC_GEO {
                field(ui, "Holes");
                if holes.is_empty() {
                    hint(ui, "none yet - Detect holes reads them from the model");
                }
                axial_hole_rows(ui, u, holes, &mut cx.remove_hole);
                if button(ui, "Detect holes").clicked() {
                    cx.detect_holes = true;
                }
                hint(ui, "a stepped hole is declined by name at generate - this ride wants one finished wall per hole");
            }
            if tab == SEC_HEIGHTS {
                height_editor(
                    ui,
                    "Clearance Z",
                    world,
                    op_ctx.as_deref(),
                    clearance_z,
                    "bore.clearance",
                );
                height_editor(ui, "R plane (feed starts here)", world, op_ctx.as_deref(), top_z, "bore.top");
                group(ui, LEVELS, None, |ui| {
                    retract_hop(ui, world, op_ctx.as_deref(), retract_z, top_z, clearance_z, "bore.retract");
                    hole_floor(ui, world, op_ctx.as_deref(), bottom_z, top_z, "bore.bottom");
                    break_through_row(ui, u, kind, break_through, &drill_default(u));
                    if helical {
                        prop_row_hint(ui, "Helix pitch", "Z per turn of the helix", |ui| num(ui, u, stepdown));
                    } else {
                        prop_row(ui, "Stepdown", |ui| num(ui, u, stepdown));
                    }
                });
            }
            if tab == SEC_PASSES {
                bore_strategy_rows(ui, strategy);
                // #3360: the shared pass-order row; the rings of a level.
                super::pass_start_row::pass_start_row(ui, "bore", pass_start);
                hint(ui, super::pass_start_row::BORE_PASS_START_HINT);
                if helical && *pass_start != camcraft_app::machining2d::PassStart::Auto {
                    consequence(ui, super::pass_start_row::HELICAL_PASS_START_REFUSED);
                }
                prop_row(ui, "Stock to leave", |ui| num(ui, u, stock_to_leave));
                prop_row(ui, "Tolerance", |ui| num(ui, u, tolerance));
                hint(ui, "the ring is chords to this tolerance - the same fit law the pocket walls keep");
            }
            if tab == SEC_FEEDS {
                prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
                prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
                check_row(ui, "Climb milling", climb);
            }
        }
        // The helical thread mill (M2.4 C): the hole list again - the
        // ride is one helix per hole - and its Passes says the only
        // thing the drill's cycle had no word for: how deep each
        // ring's infeed goes. The pitch lives on the TOOL; the pane
        // says so in one line, because a silent number the tool owns
        // is how staleness hides (the stamp's law).
        OpParams::Thread {
            clearance_z,
            retract_z,
            top_z,
            bottom_z,
            infeed,
            feed,
            plunge_feed,
            climb,
            holes,
            pitch,
            hand,
            external,
            passes,
            break_through, insert: _, picks: _,
        } => {
            if tab == SEC_GEO {
                // #985: holes, or bosses for an external thread.
                cx.detect_holes |= super::thread_page::geometry_rows(ui, u, holes, external, &mut cx.remove_hole);
            }
            if tab == SEC_HEIGHTS {
                height_editor(
                    ui,
                    "Clearance Z",
                    world,
                    op_ctx.as_deref(),
                    clearance_z,
                    "thread.clearance",
                );
                height_editor(ui, "R plane (feed starts here)", world, op_ctx.as_deref(), top_z, "thread.top");
                group(ui, LEVELS, None, |ui| {
                    retract_hop(ui, world, op_ctx.as_deref(), retract_z, top_z, clearance_z, "thread.retract");
                    hole_floor(ui, world, op_ctx.as_deref(), bottom_z, top_z, "thread.bottom");
                    if !*external {
                        break_through_row(ui, u, kind, break_through, "one pitch");
                    }
                });
            }
            if tab == SEC_PASSES {
                super::thread_page::thread_rows(ui, u, pitch, hand);
                prop_row(ui, "Radial infeed per pass", |ui| num(ui, u, infeed));
                hint(ui, super::thread_page::infeed_hint(*external));
                super::thread_page::pass_rows(ui, u, passes);
            }
            if tab == SEC_FEEDS {
                prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
                prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
                check_row(ui, "Climb milling", climb);
                super::thread_page::spindle_rows(ui, passes);
            }
        }
        _ => {}
    }
}

/// The peck depth an un-Auto'd field starts from, mm: a modest bite the
/// user then sizes to the drill (Auto's own law is 3 x / 1 x diameter).
const PECK_SEED: f64 = 2.0;

/// The drill's default break-through, in the document's unit.
fn drill_default(u: Unit) -> String {
    format!("{} {}", units::len(camcraft_app::drilling::THROUGH_CLEAR, u, 3), u.suffix())
}

/// #1557: how far past a through hole's floor the cut runs - the kind's
/// default until stated; generation says it and refuses it below an
/// unmodelled stock bottom.
fn break_through_row(ui: &mut Ui, u: Unit, kind: OpType, v: &mut Option<f64>, default: &str) {
    auto_opt(ui, "Break-through", "Default", v, default, auto_seed(kind, AutoField::BreakThrough, SeedInputs::new()), |ui, x| num(ui, u, x));
    hint(ui, "how far a through hole runs past the part bottom; checked against the stock bottom");
}

/// #1445: the two shift fields of a fine-bore cycle, shown only for that
/// cycle. The shift has no default: a new pick shows zero, and Apply
/// refuses the cycle by name until a shift is stated. The fields write
/// whole micrometres, the form the cycle choice stores.
fn fine_bore_shift_rows(ui: &mut Ui, u: Unit, cycle: &mut camcraft_app::drilling::CycleChoice) {
    let camcraft_app::drilling::CycleChoice::FineBore { shift_x_um, shift_y_um } = cycle else {
        return;
    };
    for (label, um) in [("Shift X", shift_x_um), ("Shift Y", shift_y_um)] {
        let mut mm = f64::from(*um) / 1000.0;
        prop_row(ui, label, |ui| num(ui, u, &mut mm));
        // A float cast saturates; the command refuses a shift out of range.
        *um = (mm * 1000.0).round() as i32;
    }
    hint(ui, "how far the stopped tool moves off the wall before the rapid out, along the X and Y of the holes");
    hint(ui, "give the direction that takes the tip away from the wall at the spindle's oriented stop; there is no default");
}

/// #2528: why the Break-through from choice changes nothing for this
/// draft, or `None` when it does. The order follows the generator: a
/// lathe's axial drill always measures to the tip; a stated Bottom sets
/// every depth; only a through hole breaks through; and the point is the
/// generator's own answer for this tool and cycle
/// (`drilling::through_tip_run` from the full diameter, with no
/// allowance). A zero point - a spot, tap or ream cycle, or a tool with
/// no point cone (a tap, a boring bar, a flat-bottom drill, also on
/// Auto) - leaves the choice idle. An unknown tool or a refused tip
/// angle keeps it live: there the choice can still change the result.
pub(super) fn break_through_from_idle(
    lathe: bool,
    bottom_set: bool,
    holes: &[camcraft_app::drilling::Hole],
    cross: &[camcraft_app::drilling::CrossHole],
    cycle: &camcraft_app::drilling::CycleChoice,
    tool: Option<&camcraft_app::tools::Tool>,
) -> Option<&'static str> {
    use camcraft_app::drilling::{self as d, CycleChoice as C};
    let no_point = tool.is_some_and(|t| {
        d::through_tip_run(t, *cycle, 0.0, d::BreakThroughFrom::FullDiameter).is_ok_and(|p| p <= 0.0)
    });
    if lathe {
        Some("no effect on a lathe: the axial drill always measures to the tip")
    } else if bottom_set {
        Some("no effect: the stated Bottom sets the depth of every hole")
    } else if !holes.iter().any(|h| h.through) && !cross.iter().any(|h| h.through) {
        Some("no effect: no hole in the list is through")
    } else if matches!(cycle, C::Spot | C::SpotTo { .. } | C::Tap | C::FloatingTap | C::ChipBreakTap | C::Ream) {
        Some("no effect: a spot, tap or ream cycle measures to the tip")
    } else if no_point {
        Some("no effect: this tool has no point cone, so its tip run is the same")
    } else {
        None
    }
}

/// The hint under Peck depth. #3482: a chip-break tap has no Auto peck
/// (generation refuses it), so its hint asks for the depth instead.
pub(super) fn peck_hint(cycle: &camcraft_app::drilling::CycleChoice) -> &'static str {
    match cycle {
        camcraft_app::drilling::CycleChoice::ChipBreakTap => "a chip-break tap has no Auto peck: state the depth of each peck",
        _ => "Auto lets the cycle size itself: 3 x dia chip-break, 1 x dia full-retract",
    }
}

/// #2441: whether Drill's break-through is measured from the full cutting
/// diameter (adds the point cone) or from the tip. #2528: disabled, with
/// the reason, where it changes nothing (`break_through_from_idle`).
fn break_through_from_row(ui: &mut Ui, from: &mut camcraft_app::drilling::BreakThroughFrom, idle: Option<&str>) {
    use camcraft_app::drilling::BreakThroughFrom;
    let mut idx = match from {
        BreakThroughFrom::FullDiameter => 0,
        BreakThroughFrom::Tip => 1,
    };
    let before = idx;
    let row = ui.add_enabled_ui(idle.is_none(), |ui| {
        prop_row(ui, "Break-through from", |ui| combo(ui, "d_bt_from", &mut idx, &["Full diameter", "Tip"]));
    });
    if idx != before {
        *from = if idx == 1 { BreakThroughFrom::Tip } else { BreakThroughFrom::FullDiameter };
    }
    match idle {
        // A disabled row shows no plain hover text: the reason rides the
        // disabled hover of the whole row.
        Some(why) => {
            row.response.on_disabled_hover_text(why);
        }
        None => hint(ui, "Axial and radial through holes: Full diameter adds the drill point cone; Tip measures to the point tip"),
    }
}

/// The hole kinds' depth override, inside the Levels group: off, every
/// hole stops at its own floor from the model; on, one Bottom Z for all.
fn hole_floor(ui: &mut Ui, world: &World, setup: Option<&str>, bottom_z: &mut Option<Height>, top_z: &Height, tag: &str) {
    let mut over = bottom_z.is_some();
    if check_row(ui, "Override the hole floors", &mut over).changed() {
        *bottom_z = if over { Some(Height::of(top_z.reference, top_z.offset - 1.0)) } else { None };
    }
    match bottom_z {
        Some(b) => height_editor(ui, "Bottom Z", world, setup, b, tag),
        None => hint(ui, "every hole stops at its own floor from the model"),
    }
}
