//! The operation page: the 3D milling kinds' fields: 3D Pocket and the finish patterns - one module per kind family, split out
//! of `pages.rs` (the 400-line law) when the property grid landed (user
//! review 2026-11-06). Each arm draws its kind's fields for the open tab
//! through the `layout` form helpers; every value edits the page draft,
//! and Apply rides the command history.
//!
//! Provenance: our own UI over the operation parameter model (each
//! kind's own module names its sources); no vendor material or text.

use super::fields::*;

/// What the Trochoidal method does on a 3D Adaptive: the Passes hint.
const TROCHOIDAL_HINT: &str = "trochoidal loops on every level, kept inside the level's own area; the optimal load is the most the loops advance a turn. A level the loops cannot cut is cut by the Spiral plan and says so; the offset shells and the rest pass keep Offset rings";

/// 3D Adaptive's Method row (#1591): Spiral (the path it always cut)
/// or Trochoidal - the 2D Adaptive's own names, in its order.
fn method_row(ui: &mut Ui, method: &mut camcraft_app::machining2d::AdaptiveMethod) {
    use camcraft_app::machining2d::AdaptiveMethod;
    let names = super::kind_editors::adaptive_method_names();
    let before = AdaptiveMethod::ALL.iter().position(|m| m == method).unwrap_or(0);
    let mut idx = before;
    prop_row(ui, "Method", |ui| combo(ui, "p3_method", &mut idx, &names));
    if idx != before
        && let Some(m) = AdaptiveMethod::ALL.get(idx)
    {
        *method = *m;
    }
}

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx) = (cx.u, cx.tab, cx.op_ctx);
    let _ = (u, tab, op_ctx);
    #[allow(unused_variables)]
    let (side_note, auto_note, cycle_note, engrave) = (cx.side_note, cx.auto_note, cx.cycle_note, cx.engrave);
    let kind = params.kind();
    match params {
        OpParams::Pocket3D {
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
            rest_rough,
            optimal_load,
            feed_opt,
            shell,
            method,
            pass_start, picks: _,
        } => {
            if tab == SEC_LEADS {
                lead_page::leads_tab(ui, u, "p3", Some((entry, helix_radius)), links);
            }
            if tab == SEC_HEIGHTS {
                height_editor(
                    ui,
                    "Clearance Z",
                    world,
                    op_ctx.as_deref(),
                    clearance_z,
                    "pocket3d.clearance",
                );
                height_editor(ui, "Top Z", world, op_ctx.as_deref(), top_z, "pocket3d.top");
                height_editor(
                    ui,
                    "Bottom Z",
                    world,
                    op_ctx.as_deref(),
                    bottom_z,
                    "pocket3d.bottom",
                );
                group(ui, LEVELS, None, |ui| {
                    retract_hop(ui, world, op_ctx.as_deref(), retract_z, top_z, clearance_z, "pocket3d.retract");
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
                    // M11.4: the HSM plan per level, or the rings at
                    // the load step every earlier Adaptive posted.
                    PocketStrategy::OffsetRings => 4,
                };
                let names = strategy3d_names();
                let before = st_idx;
                prop_row(ui, "Strategy", |ui| combo(ui, "p3_strat", &mut st_idx, names));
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
                if matches!(strategy, PocketStrategy::Adaptive) {
                    // #1591: how an Adaptive level is cleared.
                    method_row(ui, method);
                }
                // #3361: the shared row; only the ring strategies read it.
                super::pass_start_row::pass_start_row(ui, "pocket3d", pass_start);
                if !matches!(strategy, PocketStrategy::Waterline | PocketStrategy::OffsetRings) {
                    consequence(ui, super::pass_start_row::POCKET3D_NO_RING_ORDER);
                }
                if matches!(strategy, PocketStrategy::Adaptive) && *method == camcraft_app::machining2d::AdaptiveMethod::Trochoidal {
                    hint(ui, TROCHOIDAL_HINT);
                } else if matches!(strategy, PocketStrategy::Adaptive) {
                    hint(ui, "HSM adaptive clearing on every level: a spiral at the optimal load, lifted returns, arcs; a level the planner refuses (an island or channel past its budget) cuts Offset rings and says so");
                }
                hint(ui, "levels come from the mesh: each shelf cuts around the material standing above it");
                check_row(ui, "Offset shells", shell);
                hint(ui, "rings ride the model's own normals between levels - the staircase becomes a waterline wherever the wall turns steep");
                check_row(ui, "Rest roughing", rest_rough);
                hint(ui, "a closing ladder, half the step, cuts what the levels leave standing");
                check_row(ui, "Feed optimization", feed_opt);
                hint(ui, "heavier bites slow toward the programmed feed (never faster); the sim measures each move");
            }
            if tab == SEC_FEEDS {
                prop_row(ui, "Feed", |ui| num_feed(ui, u, feed));
                prop_row(ui, "Plunge feed", |ui| num_feed(ui, u, plunge_feed));
                check_row(ui, "Climb milling", climb);
            }
        }
        OpParams::Finish3D {
            pattern,
            direction_angle,
            stepover,
            tolerance,
            clearance_z,
            retract_z,
            top_z,
            bottom_z,
            feed,
            plunge_feed,
            climb,
            ramp,
            min_step,
            ramp_angle,
            entry_ramp,
            steep_stepover,
            pencil_reference,
            fill_openings,
            gap_link,
            waterlines,
            chord_tolerance, stock_to_leave: _, stepdown, pass_start, picks: _, boundary_pass, boundary_feed, holder_tilt,
        } => {
            if tab == SEC_HEIGHTS {
                height_editor(
                    ui,
                    "Clearance Z",
                    world,
                    op_ctx.as_deref(),
                    clearance_z,
                    "finish3d.clearance",
                );
                height_editor(ui, "Top Z", world, op_ctx.as_deref(), top_z, "finish3d.top");
                height_editor(
                    ui,
                    "Bottom Z",
                    world,
                    op_ctx.as_deref(),
                    bottom_z,
                    "finish3d.bottom",
                );
                hint(ui, "Top is the first ring's plane, Bottom the last level's");
                group(ui, LEVELS, None, |ui| {
                    retract_hop(ui, world, op_ctx.as_deref(), retract_z, top_z, clearance_z, "finish3d.retract");
                });
            }
            if tab == SEC_PASSES {
                let mut pat_idx = match pattern {
                    camcraft_app::finishing3d::FinishPattern::Waterline => 0,
                    camcraft_app::finishing3d::FinishPattern::Parallel => 1,
                    camcraft_app::finishing3d::FinishPattern::ParallelMulti => 2,
                    camcraft_app::finishing3d::FinishPattern::Scallop => 3,
                    camcraft_app::finishing3d::FinishPattern::Radial => 4,
                    camcraft_app::finishing3d::FinishPattern::Spiral => 5,
                    camcraft_app::finishing3d::FinishPattern::Contour => 6,
                    camcraft_app::finishing3d::FinishPattern::Project => 7,
                    camcraft_app::finishing3d::FinishPattern::SteepShallow => 8,
                    camcraft_app::finishing3d::FinishPattern::Flat => 9,
                    camcraft_app::finishing3d::FinishPattern::Pencil => 10,
                    camcraft_app::finishing3d::FinishPattern::Corner => 11,
                    camcraft_app::finishing3d::FinishPattern::Ramp => 12,
                    camcraft_app::finishing3d::FinishPattern::MorphSpiral => 13,
                    camcraft_app::finishing3d::FinishPattern::Geodesic => 14,
                    camcraft_app::finishing3d::FinishPattern::Blend => 15,
                    camcraft_app::finishing3d::FinishPattern::Morph => 16,
                    camcraft_app::finishing3d::FinishPattern::Flow => 17,
                };
                let before = pat_idx;
                prop_row(ui, "Pattern", |ui| combo(ui, "f3_pattern", &mut pat_idx, &FINISH_PATTERNS));
                if pat_idx != before {
                    *pattern = match pat_idx {
                        1 => camcraft_app::finishing3d::FinishPattern::Parallel,
                        2 => camcraft_app::finishing3d::FinishPattern::ParallelMulti,
                        3 => camcraft_app::finishing3d::FinishPattern::Scallop,
                        4 => camcraft_app::finishing3d::FinishPattern::Radial,
                        5 => camcraft_app::finishing3d::FinishPattern::Spiral,
                        6 => camcraft_app::finishing3d::FinishPattern::Contour,
                        7 => camcraft_app::finishing3d::FinishPattern::Project,
                        8 => camcraft_app::finishing3d::FinishPattern::SteepShallow,
                        9 => camcraft_app::finishing3d::FinishPattern::Flat,
                        10 => camcraft_app::finishing3d::FinishPattern::Pencil,
                        11 => camcraft_app::finishing3d::FinishPattern::Corner,
                        12 => camcraft_app::finishing3d::FinishPattern::Ramp,
                        13 => camcraft_app::finishing3d::FinishPattern::MorphSpiral,
                        14 => camcraft_app::finishing3d::FinishPattern::Geodesic,
                        15 => camcraft_app::finishing3d::FinishPattern::Blend,
                        16 => camcraft_app::finishing3d::FinishPattern::Morph,
                        17 => camcraft_app::finishing3d::FinishPattern::Flow,
                        _ => camcraft_app::finishing3d::FinishPattern::Waterline,
                    };
                    if matches!(
                        *pattern,
                        camcraft_app::finishing3d::FinishPattern::Waterline
                            | camcraft_app::finishing3d::FinishPattern::Blend
                            | camcraft_app::finishing3d::FinishPattern::Morph
                    ) {
                        *waterlines = true;
                    }
                }
                hint(ui, "Waterline: tangent rings only. The others march the flat ground first - Parallel at the direction angle (Multi along both axes, Scallop along the diagonals), Radial as chords through the centre, Spiral as one in-winding curve, Contour as concentric loops of the model's shadow, Project as its lifted silhouette, and every closed edge the part itself carries - a trim's rim, a hole's edge - XY kept and Z grounded, cut exactly where the model's facets end rather than where their shadow falls (a closed solid has no open edge, so its path is what it always was). Then the rings take the flanks. Steep and shallow draws that split as a border: the rings keep their hands off shallow ground, and the flanks answer to their own spacing. Flat rides the floors only, one pass per shrink. Pencil and Corner read the bends instead of the slope: each rides the line of centres tangent to both faces of every concave corner, Corner with the op's own ball and Pencil with a fatter reference ball, cleaning only what that pen leaves standing. Ramp is Parallel with the sloped entries always on. The morphed spiral keeps one in-winding curve but spaces its turns by the ground's own cosine under them. Geodesic rings start at the model's open edge and march outward by distance ALONG the surface, so one loop can run floor, wall and rim together; a closed shell with no open edge is refused by name. Blend rides the slope from both directions: the parallel lines keep the flat ground, and the rings keep every run touching ground past thirty degrees, so the transition band is cut twice and the border's staircase is shaved away. Morph joins the ladder's levels: the rings ride as Waterline places them, and between each two successive rings that pair as one feature a middle guide is laid halfway between the loops and grounded on the surface - half the spacing along the wall, a quarter of the cusp. Flow traces the surface's own grain: each line starts where the ground is widest and runs along the direction that curves least under it, the field the Flow5D operation reads - so on a blade the passes lie WITH it; on ground that claims no direction the lines degrade to the straight raster and still cover, and the rings take the flanks as always.");
                if matches!(pattern, camcraft_app::finishing3d::FinishPattern::Parallel) {
                    prop_row(ui, "Direction angle", |ui| num_unit_row(ui, direction_angle, "°"));
                    hint(ui, "Counterclockwise from work coordinate +X. Enter 0 or more and less than 360 degrees.");
                }
                // #3362: the shared row; only Contour and Flat read it.
                super::pass_start_row::pass_start_row(ui, "finish3d", pass_start);
                if !camcraft_app::finishing3d::reads_pass_start(*pattern) {
                    let name = FINISH_PATTERNS.get(pat_idx).copied().unwrap_or("This pattern");
                    consequence(ui, &super::pass_start_row::finish3d_no_ring_order(name));
                }
                // #1531: under the pass-start note, so that note stays with its row.
                super::finish3d_stepdown_row::stepdown_row(ui, u, kind, *pattern, stepdown);
                if !matches!(pattern, camcraft_app::finishing3d::FinishPattern::Waterline) {
                    // #6888: the scallop law sqrt(8 r tol) on the R3 reference ball, from the app's one seed.
                    let seed = auto_seed(kind, AutoField::Stepover, SeedInputs::new().tolerance(*tolerance));
                    auto_opt(ui, "Stepover", "Auto", stepover, "scallop law", seed, |ui, s| num(ui, u, s));
                    hint(ui, "Auto: from cusp height and tool by the scallop law, times the slope's cosine. Stated: the flat-ground spacing; on a slope it follows the terrain's cosine");
                    if let Some(n) = cx.spacing_note.as_deref() { consequence(ui, n); }
                    // M2.5 C honesty: Geodesic carries no chord march
                    // to floor, and rides neither chain-ramp nor
                    // entry-ramp law - every loop enters by its own
                    // certified plunge. Ramp IS the sloped laws,
                    // always on, so the checkboxes would only lie.
                    let geodesic_pat = matches!(
                        pattern,
                        camcraft_app::finishing3d::FinishPattern::Geodesic
                    );
                    let ramp_pat = matches!(
                        pattern,
                        camcraft_app::finishing3d::FinishPattern::Ramp
                    );
                    if !geodesic_pat {
                        // #6888: a tenth of the march's own coarse step - the scallop
                        // law's 2·√(r·tol) on the R3 reference ball - from the app's one seed.
                        let seed = auto_seed(kind, AutoField::MinStep, SeedInputs::new().tolerance(*tolerance));
                        auto_opt(ui, "Minimum step", "Auto", min_step, "march's own", seed, |ui, s| num(ui, u, s));
                        hint(ui, "Auto: the march's own resolution floor. Stated: no cut segment shorter than this; run edges still land where the material says");
                    }
                    if ramp_pat {
                        hint(ui, "the diagonal chains between lines and the ramped ring entries are this pattern's whole story - always on, whatever the boxes below would say");
                    } else if !geodesic_pat {
                        check_row(ui, "Ramp between lines", ramp);
                        hint(ui, "one diagonal feed chains each line's end to the next where the ground allows; where it doesn't, the hop stands");
                        if *ramp {
                            prop_row(ui, "Ramp angle", |ui| num_plain(ui, ramp_angle));
                            hint(ui, "the steepest descent a chain may carry; past it a link is a plunge in a diagonal coat, and the hop holds the line");
                        }
                        if *waterlines {
                            check_row(ui, "Ramp ring entries", entry_ramp);
                            hint(ui, "on flanks steeper than the split, a ring's first contact slides in along its contact normal instead of dropping; where the normal cannot certify the way in, the plunge stands and the path says why");
                        }
                        let mut link_idx = match gap_link {
                            camcraft_app::finishing3d::GapLink::Jump => 0,
                            camcraft_app::finishing3d::GapLink::Straight => 1,
                        };
                        let before_link = link_idx;
                        prop_row(ui, "Gap link", |ui| {
                            combo(
                                ui,
                                "f3_gaplink",
                                &mut link_idx,
                                &["Jump", "Straight"],
                            )
                        });
                        if link_idx != before_link {
                            *gap_link = match link_idx {
                                1 => camcraft_app::finishing3d::GapLink::Straight,
                                _ => camcraft_app::finishing3d::GapLink::Jump,
                            };
                        }
                        hint(ui, "Jump: a refused chain hops to retract (or clearance), as always. Straight: one direct link from one side of the gap to the other at the cut's own height, no hop at all - where the model certifies the ball crosses clear; otherwise the hop stands");
                    } else {
                        hint(ui, "geodesic rings ride the surface, not the ladder: each run enters by its own certified plunge, and the sloped-entry laws keep their hands off");
                    }
                    if matches!(
                        pattern,
                        camcraft_app::finishing3d::FinishPattern::SteepShallow
                    ) && *waterlines {
                        // #6888: the scallop law's own figure on the
                        // reference R3 ball - 2 x sqrt(r tol) - from the
                        // app's one seed. The envelope verdict, not the
                        // number, is what keeps the promise.
                        let seed = auto_seed(kind, AutoField::SteepStepover, SeedInputs::new().tolerance(*tolerance));
                        auto_opt(ui, "Steep stepover", "Auto", steep_stepover, "scallop law", seed, |ui, s| num(ui, u, s));
                        hint(ui, "Auto: from cusp height and tool by the scallop law, 2 x sqrt(r x cusp height). Stated: the flank's own level spacing - the ladder obeys; the cusp it leaves is still measured, never assumed");
                    }
                    if matches!(
                        pattern,
                        camcraft_app::finishing3d::FinishPattern::Pencil
                    ) {
                        // #6888: the app's reference ball - a pen a band
                        // can hide under is no reference.
                        auto_opt(ui, "Reference ball", "None", pencil_reference, "every corner", auto_seed(kind, AutoField::ReferenceBall, SeedInputs::new()), |ui, d| num(ui, u, d));
                        hint(ui, "None: every concave corner whose locus rests on the solid is cleaned. Stated: the pen whose leftovers this op cleans - it must be fatter than the op's ball, and the path names it if it is not");
                    }
                }
                let has_waterlines = matches!(
                    pattern,
                    camcraft_app::finishing3d::FinishPattern::Parallel
                        | camcraft_app::finishing3d::FinishPattern::ParallelMulti
                        | camcraft_app::finishing3d::FinishPattern::Scallop
                        | camcraft_app::finishing3d::FinishPattern::Radial
                        | camcraft_app::finishing3d::FinishPattern::Spiral
                        | camcraft_app::finishing3d::FinishPattern::Contour
                        | camcraft_app::finishing3d::FinishPattern::Project
                        | camcraft_app::finishing3d::FinishPattern::SteepShallow
                        | camcraft_app::finishing3d::FinishPattern::Ramp
                        | camcraft_app::finishing3d::FinishPattern::MorphSpiral
                        | camcraft_app::finishing3d::FinishPattern::Flow
                );
                if has_waterlines || !*waterlines {
                    prop_row(ui, "Steep flanks", |ui| {
                        let opts = [Seg::new(true, "Waterlines"), Seg::new(false, "Leave uncut")];
                        kit_segments(ui, "Steep flanks", waterlines, &opts, Look::Fill);
                    });
                    hint(ui, "Waterlines: Z-level rings cut flanks steeper than 45 degrees after the shallow pass. Leave uncut: shallow pass only; steep flanks stay for another operation");
                    if !*waterlines {
                        consequence(ui, "Steep flanks (>45 deg) stay uncut - only the shallow pass cuts. Check rest material downstream.");
                    }
                }
                // The land model (#1196): Off is the model itself.
                auto_opt(ui, "Fill openings", "Off", fill_openings, "model surface", auto_seed(kind, AutoField::FillOpenings, SeedInputs::new()), |ui, d| num(ui, u, d));
                hint(ui, "Off: the path follows the model, holes and all. Stated: closed holes and pockets a disk this wide cannot enter are lidded at their rim and flown over - the walls stay uncut; the gouge check still uses the real model");
                // The holder tilt: Off keeps the tool on the setup's axis.
                auto_opt(ui, "Holder tilt", "Off", holder_tilt, "tool upright", auto_seed(kind, AutoField::HolderTilt, SeedInputs::new()), |ui, t| num_unit_row(ui, t, "°"));
                hint(ui, "Off: the tool stays on the setup's axis. Stated: the widest lean - the tool leans about the ball's centre only where its shank or holder would meet the part, no more than it needs, and the operation posts as simultaneous 5-axis");
                prop_row(ui, "Cusp height", |ui| num(ui, u, tolerance));
                hint(ui, "surface finish: the highest ridge left between adjacent passes, by the scallop law. Levels drop by 2 x sqrt(tool radius x cusp height), so the cusp under the ball is about the cusp height (a little more at a coarse cusp height)");
                hint(ui, "stepdown follows from cusp height and tool - it is not a second knob");
                // #4627/#5073: the field feeds `chord_budget`, which the
                // ring fits, the shadow march, the raster, the polar
                // family, morph and flow read. Pencil and Corner walk
                // crease loci and Geodesic marches iso contours of the
                // boundary's distance field - none of them fits lines
                // or arcs against this budget, so the row stays off
                // there: a value the op ignores is not a control.
                if matches!(
                    pattern,
                    camcraft_app::finishing3d::FinishPattern::Waterline
                        | camcraft_app::finishing3d::FinishPattern::Parallel
                        | camcraft_app::finishing3d::FinishPattern::ParallelMulti
                        | camcraft_app::finishing3d::FinishPattern::Scallop
                        | camcraft_app::finishing3d::FinishPattern::SteepShallow
                        | camcraft_app::finishing3d::FinishPattern::Ramp
                        | camcraft_app::finishing3d::FinishPattern::Radial
                        | camcraft_app::finishing3d::FinishPattern::Spiral
                        | camcraft_app::finishing3d::FinishPattern::MorphSpiral
                        | camcraft_app::finishing3d::FinishPattern::Contour
                        | camcraft_app::finishing3d::FinishPattern::Project
                        | camcraft_app::finishing3d::FinishPattern::Flat
                        | camcraft_app::finishing3d::FinishPattern::Blend
                        | camcraft_app::finishing3d::FinishPattern::Morph
                        | camcraft_app::finishing3d::FinishPattern::Flow
                ) {
                    auto_opt(ui, "Chord tolerance", "Auto", chord_tolerance, "a quarter of cusp height", auto_seed(kind, AutoField::ChordTolerance, SeedInputs::new().tolerance(*tolerance)), |ui, c| num(ui, u, c));
                    hint(ui, "chord fit: the allowed chord error when fitted lines and arcs follow the model. Auto: a quarter of the cusp height, what every program posted before this field existed");
                }
            }
            if tab == SEC_FEEDS {
                super::finish3d_boundary_row::feeds_tab(ui, u, kind, *pattern, (feed, plunge_feed, climb), boundary_pass, boundary_feed);
            }
        }
        _ => {}
    }
}
