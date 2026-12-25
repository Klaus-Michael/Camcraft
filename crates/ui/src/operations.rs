//! The 2D operation parameter law: the type-change rule (`retype`), the
//! quick-add seed (`quick_params`), the wording of a height row
//! (`offset_label`, `height_echo`, `unresolved_note`) and the display-side
//! warning fold (`fold_warnings`). The panels that consume these live in
//! `egui_app::pages` and `egui_app::panes`; the imgui originals retired at
//! M1.4.2 M-g, so this module is where each string and default exists
//! exactly once, for whichever surface paints it.
//!
//! Provenance: our own law, specced from public CAM context-property
//! pages; parameter names follow the published machining vocabulary
//! (stepover, stock to leave, climb/conventional, lead in/out, tabs).
//!
//! Like every part of the UI layer this never touches the world ad hoc:
//! surfaces edit the `State` drafts and queue `CommandKind`s, and the
//! `sync_*_ui` methods refetch the truth from the components. Status and
//! warnings are computed on read, so a page cannot display a stale claim
//! about a stale path.

use flecs_ecs::prelude::World;
use camcraft_app::operation::{self, Height, HeightReference, OpParams, SrcRef};
use camcraft_app::units;
use camcraft_app::verify::Warning;

/// The Strategy combo's labels, in index order - one source for the
/// labels, the combo, and any test checking what the pane offers (#1517:
/// Adaptive clearing lives in the 2D Adaptive operation only). Auto
/// sits beside the explicit choices; picking it stores the choice, and
/// [`camcraft_app::machining2d::PocketStrategy::resolve`] answers which
/// path it cuts at generate.
pub fn strategy_names() -> &'static [&'static str] {
    // M11.4 C: "Offset rings" is the pre-C Adaptive ring tiling, kept
    // as a choice; Adaptive left 2D Pocket for 2D Adaptive (#1517).
    &["Zigzag", "Waterline", "Auto", "Offset rings"]
}
/// The 3-D pocket's Strategy combo, in index order. Adaptive joins the
/// family (M2.1c); Auto stays last, the same shape as
/// [`strategy_names`], because it is the same kind of choice - stored,
/// resolved at generate.
pub fn strategy3d_names() -> &'static [&'static str] {
    &["Zigzag", "Waterline", "Adaptive", "Auto", "Offset rings"]
}
/// The Side combo's labels, in index order (M1.5.4 issue 2). Auto sits
/// beside the explicit choices like the pocket's Strategy: picking it
/// stores the choice, and [`camcraft_app::operation::contour_auto_side`]
/// (the very walk generation runs) answers which side a contour takes
/// at generate.
pub fn side_names() -> &'static [&'static str] {
    &["Auto", "Inside", "Outside"]
}

// The Cycle combo's labels and its index law (#3482: in a sibling file).
#[path = "operations_cycle.rs"]
mod cycle_combo;
pub use cycle_combo::cycle_names;
pub(crate) use cycle_combo::{cycle_from_index, cycle_index};

/// The row-2 caption: under `Fixed` the number *is* the world z, so do
/// not call it an offset from something (and under the other references
/// never pretend the box holds an absolute plane). Pure so a test can pin
/// which reference reads as which caption.
pub(crate) fn offset_label(reference: HeightReference) -> &'static str {
    if matches!(reference, HeightReference::Fixed) {
        "Value"
    } else {
        "Offset"
    }
}

/// What a height row echoes after its offset box: the plane it resolves
/// to, or - never a stale or guessed number - what is missing. Pure so
/// the tests can pin the exact wording; the draw code only labels it.
/// `src` is the edited operation's own source - what a From: Selection
/// height reads (M11.3 A), through the app's one resolver.
pub(crate) fn height_echo(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    tilt: Option<operation::Tilt>,
    h: &Height,
) -> String {
    let frame = match operation::OpFrame::new(setup.map(str::to_owned), tilt).checked_frame() {
        Ok(frame) => frame,
        Err(reason) => {
            let reason = match reason {
                camcraft_app::machining2d::GenError::Invalid(message) => message,
                other => other.to_string(),
            };
            return format!("(unresolved: {reason})");
        }
    };
    match crate::height_memo::height(world, setup, src, tilt, *h) {
        Ok(z) => match frame.filter(|f| !f.is_upright()) {
            Some(f) => format!("(= {} along tool axis)", units::len(z - f.origin.z, units::of(world), 3)),
            None => format!("(= Z {})", units::len(z, units::of(world), 3)),
        },
        Err(reason) => format!("(unresolved: {reason})"),
    }
}

/// What a radial row echoes after its offset box: the radius it resolves
/// to about the judged axis, or - never a stale or guessed number - what
/// is missing. The twin of [`height_echo`] for the rotary kinds' radial
/// heights (#2774); the same axis the generators pose about (a stated axis
/// first, the free fit otherwise, #2772 - `stated` is the open draft's own
/// statement). `name` is the slot's name: a field that permits a zero
/// radius (the band's Bottom floor, the checkbox default) displays the
/// resolved zero - a valid radius, not an unresolved one.
pub(crate) fn radial_echo(
    world: &World,
    setup: Option<&str>,
    src: Option<&camcraft_app::operation::SrcRef>,
    stated: Option<[f64; 3]>,
    name: &str,
    h: &camcraft_app::operation::RadialHeight,
) -> String {
    let Some(src) = src else {
        return "(unresolved: the operation has no source to read its radii about)".to_string();
    };
    let permits_zero = name.eq_ignore_ascii_case("Bottom");
    match crate::height_memo::radial_axis(world, setup, src, stated) {
        Some(v) => match operation::resolve_one(name, *h, v.part_rho, v.stock_rho) {
            Ok(r) if r.is_finite() && (r > 0.0 || (permits_zero && r == 0.0)) => {
                format!("(= R {})", units::len(r, units::of(world), 3))
            }
            Ok(r) => format!("(unresolved: the radius {r:.3} is not one the {name} slot permits)"),
            Err(reason) => format!("(unresolved: {reason})"),
        },
        None => "(unresolved: the model gives no rotation axis to read about)".to_string(),
    }
}

/// The first unresolved reason of a set of heights, phrased for a note:
/// `Err(reason)` when any fails, else every Z in order.
fn resolve_all<const N: usize>(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    tilt: Option<operation::Tilt>,
    hs: [&Height; N],
) -> Result<[f64; N], &'static str> {
    let frame = operation::OpFrame::new(setup.map(str::to_owned), tilt)
        .checked_frame()
        .map_err(|_| "the 3+2 index commands no direction - its angles are not finite")?;
    let origin_z = frame.filter(|f| !f.is_upright()).map_or(0.0, |f| f.origin.z);
    let mut out = [0.0; N];
    for (slot, h) in out.iter_mut().zip(hs) {
        *slot = crate::height_memo::height(world, setup, src, tilt, *h)? - origin_z;
    }
    Ok(out)
}

/// The retract-above-clearance note (M11.3 A owed item): both heights
/// resolve through the op's own source, as the row echo does, so a
/// Selection-referenced height speaks too. `None` when the relation is
/// healthy; an unresolved height says why - never a wrong number.
pub(crate) fn retract_note(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    tilt: Option<operation::Tilt>,
    retract: &Height,
    clearance: &Height,
) -> Option<String> {
    match resolve_all(world, setup, src, tilt, [retract, clearance]) {
        Ok([rz, cz]) => (rz > cz).then(|| {
            format!(
                "above clearance - the hop travels at {} (min of the two)",
                units::len(cz, units::of(world), 3)
            )
        }),
        Err(why) => Some(format!("retract vs clearance unresolved: {why}")),
    }
}

/// The chamfer's virtual tip Z, resolved through the op's source like
/// [`retract_note`].
pub(crate) fn corner_note(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    tilt: Option<operation::Tilt>,
    top: &Height,
    drop: f64,
) -> String {
    match resolve_all(world, setup, src, tilt, [top]) {
        Ok([tz]) if (tz - drop).is_finite() => format!(
            "the virtual cone tip stands at {} - derived: (tip offset + width) x tan(angle) below the top plane",
            units::len(tz - drop, units::of(world), 3)
        ),
        Ok(_) => "the cone tip is unresolved: (tip offset + width) x tan(angle) is not finite".to_owned(),
        Err(why) => format!("the cone tip is unresolved: {why}"),
    }
}

/// The pane-wide counterpart of the row echo: while any height fails to
/// resolve, one line tells the whole panel that the viewport dropped a
/// plane and Generate will refuse, naming the field and the reason (the
/// app's `resolve_params` error). `None` when everything resolves, so a
/// healthy panel shows no alarm.
pub(crate) fn unresolved_note(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    params: &OpParams,
) -> Option<String> {
    crate::height_memo::unresolved_note(world, setup, src, params)
}

/// Swap the draft's parameter variant, carrying over every shared number
/// so re-typing an operation does not throw away feeds and heights.
///
/// Heights are references, not baked world numbers: a fresh op's Top is
/// the part's own top surface and its Bottom the first work offset (G54),
/// the planes the user actually points at - the complaint this replaces
/// was an "arbitrary bottom" computed from the stock. Carried-over
/// heights keep the reference they were saved with. Nothing resolves to
/// a `top - 5.0` anymore; Face steps from the stock top down to the part
/// top (#7910).
///
/// Test-only pointer (#6882) to the retype law (M9.1), `retype_params`:
/// the quick-add reaches it through `seed_params` and the retype menu
/// through `ChangeOperationKind`, so no surface can disagree about what a
/// retype keeps; the test fixtures go through this pointer to that law.
#[cfg(test)]
pub(crate) fn retype(cur: &OpParams, kind: usize) -> OpParams {
    camcraft_app::operation::retype_params(cur, kind)
}

/// Parameter set a ribbon quick-add starts an operation of `kind` with:
/// the app's shared seed (#511), so a click and MCP `add_operation` start
/// from one draft (#6882). No world argument: the seeds are references,
/// and generation resolves them against whatever the document holds.
pub(crate) fn quick_params(kind: usize) -> OpParams {
    camcraft_app::operation::seed_params(kind)
}

/// One line per warning kind, not one per colliding move. verify records
/// a ShankHit for every feed move the holder grazes stock on, so a deep
/// finishing pass used to flood the pane with a wall of near-identical
/// lines. The `Vec<Warning>` itself is the persisted cache format
/// (project `OperationDto.cache`) - the fold lives here, in the display
/// layer, and the full list still round-trips through the project file.
/// Groups keep first-appearance order; `ShankHit`'s two flavors (stock
/// vs part/island) group apart because they read differently and mean
/// different fixes.
pub fn fold_warnings(warnings: &[Warning]) -> Vec<String> {
    fold_warnings_located(warnings).into_iter().map(|(line, _)| line).collect()
}

pub use crate::warning_fold::fold_warnings_located;

#[cfg(test)]
mod height_row_tests {
    //! M1.5.3 step 3: the wording of a height row and its pane-wide note.
    //! An unresolved reference must say which source is missing and where
    //! to fix it - never show a stale or guessed z.

    use super::*;
    use camcraft_app::machining2d::{Lead, Side};
    use camcraft_app::world::new_world;

    #[test]
    fn a_resolved_height_echoes_the_plane_it_lands_on() {
        let world = new_world();
        assert_eq!(height_echo(&world, None, None, None, &Height::fixed(-7.0)), "(= Z -7.000)");
        assert_eq!(height_echo(&world, None, None, None, &Height::fixed(25.0)), "(= Z 25.000)");
    }

    #[test]
    fn only_the_fixed_reference_calls_its_number_a_value() {
        // M1.5.4 row 2: every other reference is From + Offset; Fixed
        // holds the world z itself and must not be captioned "Offset".
        assert_eq!(offset_label(HeightReference::Fixed), "Value");
        for r in [
            HeightReference::TopOfStock,
            HeightReference::BottomOfStock,
            HeightReference::TopOfModel,
            HeightReference::BottomOfModel,
            HeightReference::WorkOffset,
        ] {
            assert_eq!(offset_label(r), "Offset", "{r:?} is a source");
        }
    }

    #[test]
    fn a_missing_source_names_itself_and_where_to_fix_it() {
        let world = new_world();
        assert_eq!(
            height_echo(&world, None, None, None, &Height::of(HeightReference::TopOfStock, 25.0)),
            "(unresolved: no stock yet - set it up in Setup > Stock)"
        );
        assert_eq!(
            height_echo(&world, None, None, None, &Height::of(HeightReference::BottomOfModel, 0.0)),
            "(unresolved: no model loaded)"
        );
        assert_eq!(
            height_echo(&world, None, None, None, &Height::of(HeightReference::WorkOffset, 0.0)),
            "(unresolved: the setup's WCS has no origin yet - place it in Setup)"
        );
        // From: Selection with an empty pick list names the fix (M11.3 A).
        let empty = SrcRef::Selection(Vec::new());
        assert_eq!(
            height_echo(&world, None, Some(&empty), None, &Height::of(HeightReference::TopOfSelection, 0.0)),
            format!("(unresolved: {})", operation::SELECTION_EMPTY)
        );
    }

    #[test]
    fn the_pane_note_appears_only_while_something_is_unresolved() {
        let world = new_world();
        let ok = OpParams::Face { floor_stock: 0.0, holes: Default::default(), tilt: None, blend_turns: false, blend_radius: None,
            stepover: 3.0,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::fixed(19.5),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        };
        assert_eq!(unresolved_note(&world, None, None, &ok), None, "all fixed - no alarm");
        let broken = OpParams::Face { floor_stock: 0.0, holes: Default::default(), tilt: None, blend_turns: false, blend_radius: None,
            stepover: 3.0,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::of(HeightReference::BottomOfStock, 0.0),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        };
        let note = unresolved_note(&world, None, None, &broken).expect("the stock is gone");
        assert!(note.contains("Cut Z"), "{note}");
        assert!(note.contains("no stock yet"), "{note}");
        assert!(note.ends_with("switch the reference"), "{note}");
    }

    #[test]
    fn fresh_depth_operations_default_to_the_part_top_and_bottom() {
        // The contract behind issue 2: a new operation's numbers are where
        // the material actually is, never an arbitrary 5 under the stock
        // top - its Top is the part's top and its Bottom the part's floor.
        // #214: the Bottom used to ride G54's plane, which is zero depth
        // (refused at creation) wherever G54 Z is zeroed on the part top.
        for kind in [1usize, 2, 3, 4] {
            let p = quick_params(kind);
            assert_eq!(
                operation::top_of(&p).map(|h| h.reference),
                Some(HeightReference::TopOfModel),
                "kind {kind} tops out at the model",
            );
            assert_eq!(
                operation::bottom_of(&p).map(|h| (h.reference, h.offset)),
                Some((HeightReference::BottomOfModel, 0.0)),
                "kind {kind} bottoms out at the part's floor",
            );
            assert_eq!(
                p.clearance().reference,
                HeightReference::TopOfStock,
                "rapids stage above the stock",
            );
        }
        // #7910: a Face ends where they start, and stages from the stock top.
        let OpParams::Face { cut_z, top_z, stepdown, .. } = quick_params(0) else {
            panic!("kind 0 is a Face");
        };
        assert_eq!(
            cut_z,
            Height::of(HeightReference::TopOfModel, 0.0),
            "a fresh face ends on the part top - a Bottom default would cut through everything",
        );
        assert!(top_z.is_none(), "no Top Z: the first level stands one stepdown under the stock top");
        assert_eq!(stepdown, Some(0.5), "a thick layer never comes off in one pass");
    }

    #[test]
    fn a_fresh_drill_starts_empty_auto_and_floorless() {
        // The drill's own contract (M1.6, #5613): R plane sits a clear
        // approach gap (2 mm) above the model top, rapids above the stock,
        // and its bottom is deliberately None: a drilled hole's floor is the
        // hole's own, recorded by recognition, not a work-offset plane.
        // Creation with no holes is legal (the generator refuses to run one,
        // by name), and the cycle rides Auto.
        let OpParams::Drill { top_z, bottom_z, clearance_z, cycle, holes, peck, dwell, retract_z, .. } =
            quick_params(camcraft_app::operation::OpType::Drill.ordinal())
        else {
            panic!("the Drill row is a Drill");
        };
        assert_eq!(top_z, Height::of(HeightReference::TopOfModel, camcraft_app::drilling::DEFAULT_R_CLEARANCE));
        assert!(bottom_z.is_none(), "hole floors ride the holes, not G54");
        assert_eq!(clearance_z.reference, HeightReference::TopOfStock);
        assert!(retract_z.is_none(), "None hops to clearance, like the pocket family");
        assert_eq!(cycle, camcraft_app::drilling::CycleChoice::Auto);
        assert!(holes.is_empty());
        assert_eq!((peck, dwell), (0.0, 0.0), "0 peck lets the Auto law size it; no dwell");
    }

    /// A fixed-height contour with the numbers the retype law carries.
    fn cont_seed() -> OpParams {
        OpParams::Contour { floor_stock: 0.0, tilt: None,
            side: Side::Auto,
            stock_to_leave: 0.0,
            clearance_z: Height::fixed(20.0),
            retract_z: Height::fixed(8.0),
            top_z: Height::fixed(-1.0),
            bottom_z: Height::fixed(-9.0),
            stepdown: 2.0,
            feed: 700.0,
            plunge_feed: 90.0,
            climb: false,
            lead: Lead::None,
            tolerance: 0.01,
            tab_count: 0,
            tab_width: 5.0,
            tab_height: 1.0,
            entry: camcraft_app::machining3d::Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false, blend_radius: None,
            links: camcraft_app::links::Links::PLANAR,
            chain_overrides: Vec::new(),
            finish: None,
            finish_feed: None,
            picks: Default::default(),
        }
    }

    #[test]
    fn retype_to_and_from_drill_carries_the_shared_numbers() {
        // The retype law's drill legs: feeds and the R plane survive
        // contour -> drill -> pocket; the drill's hole list can only
        // arrive through a command, never through a type change; and a
        // drill's climb-less nature retypes to the milling default.
        let drill = camcraft_app::operation::OpType::Drill.ordinal();
        let OpParams::Drill { top_z, feed, plunge_feed, holes, cycle, retract_z, .. } =
            retype(&cont_seed(), drill)
        else {
            panic!("the Drill row is a Drill");
        };
        assert_eq!(top_z, Height::fixed(-1.0), "the contour's top becomes the R plane");
        assert_eq!((feed, plunge_feed), (700.0, 90.0));
        assert!(holes.is_empty(), "a type change never invents a hole list");
        assert_eq!(cycle, camcraft_app::drilling::CycleChoice::Auto);
        assert!(retract_z.is_none(), "like the pocket family, a fresh hop plane is None");
        let OpParams::Pocket { top_z, feed, climb, stepdown, .. } =
            retype(&retype(&cont_seed(), drill), 2)
        else {
            panic!("kind 2 is a Pocket");
        };
        assert_eq!(feed, 700.0);
        assert!(climb, "a drill has no climb - the milling default wins");
        assert_eq!(top_z, Height::fixed(-1.0), "and its R plane rides on as the pocket top");
        assert_eq!(stepdown, 5.0, "a drill has no stepdown - the fresh default");
    }
}

#[cfg(test)]
mod warning_fold_tests {
    //! M1.5.4 step 1: the display-side fold. The wall of identical
    //! "shank/holder at move N" lines was the hand-test complaint; the
    //! cache still stores every warning (file-format contract), the pane
    //! must not print every one.

    use super::fold_warnings;
    use camcraft_app::verify::Warning;

    fn shank_run(from: usize, to: usize, part: bool) -> Vec<Warning> {
        (from..=to)
            .map(|at| Warning::ShankHit { at, part, point: None, short_mm: 0.0 })
            .collect()
    }

    #[test]
    fn empty_and_singles_need_no_count() {
        assert!(fold_warnings(&[]).is_empty());
        assert_eq!(
            fold_warnings(&[Warning::Gouge { at: 7 }]),
            ["warning: move 7 cuts past the finish surface"]
        );
    }

    #[test]
    fn an_unjudged_hidden_rest_reads_as_unjudged_never_zero() {
        // M13.1: the pane says "not judged" in words, apart from the
        // measured envelope line, and never as a 0.0000 mm rest.
        let w = [
            Warning::Envelope { at: 4, gouge_mm: 0.0, rest_mm: 0.0, over: None },
            Warning::RestUnjudged { at: 2, cells: 1_300_000, claims: 0 },
        ];
        let folded = fold_warnings(&w);
        assert_eq!(folded.len(), 2, "{folded:?}");
        assert!(folded[1].contains("NOT JUDGED") && !folded[1].contains("0.0000"), "{folded:?}");
    }

    #[test]
    fn a_run_folds_to_its_first_line_plus_count() {
        let folded = fold_warnings(&shank_run(1131, 1146, false));
        assert_eq!(folded.len(), 1, "sixteen hits read as one line");
        assert_eq!(
            folded[0],
            "warning: shank/holder at move 1131 collides with the uncut stock \
             - repeated on 15 more moves (to 1146)"
        );
    }

    #[test]
    fn each_folded_line_carries_its_groups_first_move() {
        // #261: the line a click frames is the group's first hit, and
        // the unjudged note locates nothing.
        let mut w = shank_run(84, 90, false);
        w.push(Warning::Crossing { moves: [12, 40] });
        w.push(Warning::RestUnjudged { at: 0, cells: 1, claims: 1 });
        let at: Vec<Option<usize>> = super::fold_warnings_located(&w).into_iter().map(|(_, a)| a).collect();
        assert_eq!(at, [Some(84), Some(12), None]);
    }

    #[test]
    fn one_extra_repeat_reads_singular() {
        let folded = fold_warnings(&shank_run(4, 5, false));
        assert_eq!(
            folded[0],
            "warning: shank/holder at move 4 collides with the uncut stock \
             - repeated on 1 more move (to 5)"
        );
    }

    /// #3040: `DrillUndersize` had the key of the shank `AvoidHit`
    /// (216), so the advisory line hid a blocking "Do not touch" hit.
    /// Each avoid part keeps its own line beside the undersize hole.
    #[test]
    fn a_drill_undersize_never_hides_an_avoid_hit() {
        use camcraft_app::verify::FixturePart;
        let parts = [FixturePart::Shank, FixturePart::Holder, FixturePart::Spindle, FixturePart::Rapid, FixturePart::Flute];
        let mut w = vec![Warning::DrillUndersize { at: 3, hole_mm: 6.0, drill_mm: 5.0 }];
        w.extend(parts.iter().enumerate().map(|(i, &part)| Warning::AvoidHit { at: 10 + i, item: 1, part, short_mm: 0.5 }));
        let folded = fold_warnings(&w);
        assert_eq!(folded.len(), 1 + parts.len(), "{folded:?}");
        assert!(folded[0].contains("move 3"), "{folded:?}");
        for (i, line) in folded[1..].iter().enumerate() {
            assert!(line.contains(&format!("move {}", 10 + i)) && !line.contains("repeated"), "{folded:?}");
        }
    }

    /// Refresh against main (#3108): `UndercutLift` (222) and
    /// `StrategyFallback` (225) keep separate display groups from each
    /// other, from `DrillUndersize` (223), and from every `AvoidHit` part.
    #[test]
    fn undercut_lift_and_strategy_fallback_keep_separate_display_groups() {
        use camcraft_app::verify::FixturePart;
        let parts = [FixturePart::Shank, FixturePart::Holder, FixturePart::Spindle, FixturePart::Rapid, FixturePart::Flute];
        let mut w = vec![
            Warning::UndercutLift { at: 2 },
            Warning::DrillUndersize { at: 3, hole_mm: 6.0, drill_mm: 5.0 },
            Warning::StrategyFallback { at: 4, areas: 1, cause: camcraft_app::verify::FallbackCause::PassStart },
        ];
        w.extend(parts.iter().enumerate().map(|(i, &part)| Warning::AvoidHit { at: 10 + i, item: 1, part, short_mm: 0.5 }));
        assert!(w[0].blocks_post(), "an undercut lift must still block posting");
        assert!(!w[2].blocks_post(), "a fallback must remain advisory");
        let folded = fold_warnings(&w);
        assert_eq!(folded.len(), 3 + parts.len(), "{folded:?}");
        assert!(folded[0].contains("move 2") && !folded[0].contains("repeated"), "{folded:?}");
        assert!(folded[1].contains("move 3") && !folded[1].contains("repeated"), "{folded:?}");
        assert!(folded[2].contains("move 4") && !folded[2].contains("repeated"), "{folded:?}");
        for (i, line) in folded[3..].iter().enumerate() {
            assert!(line.contains(&format!("move {}", 10 + i)) && !line.contains("repeated"), "{folded:?}");
        }
    }

    /// #3040: `UndercutLift` (#1444) came with the key 217, the key of an
    /// `AvoidHit` on part 1. It now has 222, so an undercut lift never
    /// hides a blocking "Do not touch" hit either.
    #[test]
    fn an_undercut_lift_never_hides_an_avoid_hit() {
        use camcraft_app::verify::FixturePart;
        let parts = [FixturePart::Shank, FixturePart::Holder, FixturePart::Spindle, FixturePart::Rapid, FixturePart::Flute];
        let mut w = vec![Warning::UndercutLift { at: 3 }, Warning::DrillUndersize { at: 4, hole_mm: 6.0, drill_mm: 5.0 }];
        w.extend(parts.iter().enumerate().map(|(i, &part)| Warning::AvoidHit { at: 10 + i, item: 1, part, short_mm: 0.5 }));
        let folded = fold_warnings(&w);
        assert_eq!(folded.len(), 2 + parts.len(), "{folded:?}");
        assert!(folded[0].contains("move 3") && folded[1].contains("move 4"), "{folded:?}");
        for (i, line) in folded[2..].iter().enumerate() {
            assert!(line.contains(&format!("move {}", 10 + i)) && !line.contains("repeated"), "{folded:?}");
        }
    }

    #[test]
    fn flavors_group_apart_and_order_is_first_appearance() {
        let mut w = shank_run(10, 12, false);
        w.push(Warning::ShankHit { at: 500, part: true, point: None, short_mm: 0.0 });
        w.push(Warning::RapidInStock { at: 3 });
        w.push(Warning::RapidInPart { at: 4 });
        w.push(Warning::ShankHit { at: 540, part: true, point: None, short_mm: 0.0 });
        w.push(Warning::RapidInPart { at: 6 });
        let folded = fold_warnings(&w);
        assert_eq!(folded.len(), 4);
        assert!(
            folded[0].starts_with("warning: shank/holder at move 10 collides with the uncut stock"),
            "{folded:?}"
        );
        // The island flavor leads with its own first hit, its run's end rides
        // the suffix, and the interleave does not reorder the kinds.
        assert_eq!(
            folded[1],
            "warning: shank/holder at move 500 collides with the part or an island \
             - repeated on 1 more move (to 540)"
        );
        assert_eq!(
            folded[2],
            "warning: rapid move 3 travels through stock (below the clearance plane, or at it below the stock top)"
        );
        assert_eq!(folded[3], "warning: tool meets the part on rapid move 4 - repeated on 1 more move (to 6)");
        let at: Vec<_> = super::fold_warnings_located(&w).into_iter().map(|(_, at)| at).collect();
        assert_eq!(at, [Some(10), Some(500), Some(3), Some(4)]);
        assert!(w[5].blocks_post(), "a part rapid remains a blocking warning");
    }

    /// #5681: a face mill's plunge into stock (law d4) folds into its own
    /// group (key 231), located at its first move, and holds the post.
    #[test]
    fn center_cut_plunges_fold_into_their_own_blocking_group() {
        let w = [
            Warning::CenterCutPlunge { at: 5 },
            Warning::RapidInStock { at: 6 },
            Warning::CenterCutPlunge { at: 8 },
        ];
        assert!(w[0].blocks_post());
        let located = super::fold_warnings_located(&w);
        assert_eq!(located.len(), 2, "{located:?}");
        assert_eq!(located[0].1, Some(5));
        assert!(located[0].0.contains("not centre-cutting") && located[0].0.contains("repeated on 1 more move (to 8)"), "{:?}", located[0]);
        assert_eq!(located[1].1, Some(6));
    }

    #[test]
    fn engagement_exceeded_surfaces_as_advisory_status_line_and_keeps_own_group() {
        let w = [
            Warning::PlungeIntoStock { at: 2 },
            Warning::EngagementExceeded { at: 9, measured_deg: 102.5, limit_deg: 90.0 },
        ];
        assert!(!w[1].blocks_post());
        let located = super::fold_warnings_located(&w);
        assert_eq!(located.len(), 2, "{located:?}");
        assert_eq!(located[1].1, Some(9));
        assert!(located[1].0.contains("102.5 deg") && located[1].0.contains("90.0 deg"), "{:?}", located[1]);
    }
}
