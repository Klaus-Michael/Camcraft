//! The Heights tab's height editor (M1.5.4's From / Offset law, regrouped
//! for the user's 2026-11-06 review: "a flat stack ... no grouping and
//! ragged alignment"): each height is its own titled group - "Clearance
//! Z", "Top Z", ... - holding the From reference, the setup's work
//! offset (read-only, #329: program zero is the setup's, picked on the
//! Setups page) when the reference is one, and the Offset with the resolved Z as a
//! dimmed suffix, all on the shared property grid. Plus the two height
//! relationship notes (retract vs clearance, the corner), which stay
//! visible: they are consequences, not help.
//!
//! Provenance: our own port of the M-c height rows (the wording is
//! `crate::operations`' law); no vendor material consulted.

use egui::{RichText, Ui};
use flecs_ecs::prelude::World;

use camcraft_app::operation::{Height, HeightReference, RadialHeight, RadialSource, SrcRef};
use camcraft_app::units;

use crate::operations::{height_echo, offset_label, radial_echo};

use super::fields::{combo, num};
use super::layout::{check_row, consequence, group, hint, prop_row, readout, readout_before_field};

/// Draft tilt for every height row in the current panel pass.
pub(super) const HEIGHT_TILT_ID: &str = "camcraft.height_tilt";

/// The edited source for From: Selection echoes (M11.3 A).
pub(super) const HEIGHT_SRC_ID: &str = "camcraft.height_src";

pub(super) fn op_src(ui: &Ui) -> Option<SrcRef> {
    ui.data(|d| d.get_temp(egui::Id::unique(HEIGHT_SRC_ID)))
}

pub(super) fn op_tilt(ui: &Ui) -> Option<camcraft_app::operation::Tilt> {
    ui.data(|d| d.get_temp::<Option<camcraft_app::operation::Tilt>>(egui::Id::unique(HEIGHT_TILT_ID)))
        .flatten()
}

/// One height as a titled group. `tag` scopes the widgets' egui ids: the
/// combos salt through `make_persistent_id`, which ignores position, so
/// five height editors in one panel would otherwise share one id per
/// combo (the duplicate-id badges the first S2 dump caught). Each call
/// site passes its section name.
pub(super) fn height_editor(
    ui: &mut Ui,
    title: &str,
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    h: &mut Height,
    tag: &str,
) {
    height_editor_as(ui, title, world, setup, h, tag, false);
}

/// [`height_editor`] for a height that is a ball-center RADIUS about the
/// rotation axis (Rotary Flow, Rotary Guided; #8034): the echo says R.
pub(super) fn radius_editor(
    ui: &mut Ui,
    title: &str,
    world: &World,
    setup: Option<&str>,
    h: &mut Height,
    tag: &str,
) {
    height_editor_as(ui, title, world, setup, h, tag, true);
}

fn height_editor_as(
    ui: &mut Ui,
    title: &str,
    world: &World,
    setup: Option<&str>,
    h: &mut Height,
    tag: &str,
    radius: bool,
) {
    ui.push_id(tag, |ui| {
        group(ui, title, None, |ui| height_rows(ui, world, setup, h, height_tag_is_bottom(tag), radius));
    });
}

/// The retract-vs-clearance note under the Heights rows, resolved through
/// the edited op's own source (the same frame-temp the echo reads), so a
/// Selection-referenced height speaks too (M11.3 A owed item).
pub(super) fn retract_note(
    ui: &mut Ui,
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    retract: &Height,
    clearance: &Height,
) {
    let src = op_src(ui);
    if let Some(note) = crate::operations::retract_note(world, setup, src.as_ref(), op_tilt(ui), retract, clearance) {
        consequence(ui, &note);
    }
}

pub(super) fn corner_note(ui: &mut Ui, world: &flecs_ecs::prelude::World, setup: Option<&str>, top: &Height, drop: f64) {
    let src = op_src(ui);
    consequence(ui, &crate::operations::corner_note(world, setup, src.as_ref(), op_tilt(ui), top, drop));
}

/// The Heights tab's group for the cut's levels - the retract plane's
/// hop, the depth staging, the stepdown (user review 2026-11-06: the
/// loose rows under the heights get a titled home).
pub(super) const LEVELS: &str = "Levels";

/// The optional retract plane, inside the Levels group: off, every link
/// climbs to Clearance Z; on, links hop at a Retract Z (seeded 1 above
/// Top Z) with the retract-vs-clearance note under it.
pub(super) fn retract_hop(
    ui: &mut Ui,
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    retract_z: &mut Option<Height>,
    top_z: &Height,
    clearance_z: &Height,
    tag: &str,
) {
    retract_hop_with(ui, world, setup, retract_z, top_z, clearance_z, tag, false);
}

/// [`retract_hop`] with the kind's Clearance radius state (#8034): with the
/// radius on, the links ride the radii, so the note that compares the hop
/// with Clearance Z (and the hint that names it) would describe a plane the
/// links do not use; both give way.
#[allow(clippy::too_many_arguments)] // one row's flat read
pub(super) fn retract_hop_with(
    ui: &mut Ui,
    world: &World,
    setup: Option<&str>,
    retract_z: &mut Option<Height>,
    top_z: &Height,
    clearance_z: &Height,
    tag: &str,
    clearance_radius: bool,
) {
    let mut hop = retract_z.is_some();
    if check_row(ui, "Hop below clearance", &mut hop).changed() {
        *retract_z = if hop { Some(Height::of(top_z.reference, top_z.offset + 1.0)) } else { None };
    }
    if clearance_radius {
        hint(ui, "the retract plane: on, links hop at Retract Z. A Clearance radius is on: the links ride its cylinder (see the radius rows below)");
    } else {
        hint(ui, "the retract plane: on, links hop at Retract Z; off, every link climbs to Clearance Z");
    }
    if let Some(r) = retract_z {
        height_editor(ui, "Retract Z", world, setup, r, tag);
        if !clearance_radius {
            retract_note(ui, world, setup, r, clearance_z);
        }
    }
}

/// The rotary kinds' radial hop (#2827 review of #4005): a cylinder, not
/// a plane. Off, every link opens to the clearance radius; on, links hop
/// at a Retract radius about the rotation axis, seeded 1 mm INSIDE the
/// clearance radius - a hop must sit at or below clearance, never above
/// it (the plane control's top-plus-one seed would read as a larger
/// radius, an above-clearance cylinder).
pub(super) fn retract_radius_hop(
    ui: &mut Ui,
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    retract_z: &mut Option<Height>,
    clearance_z: &Height,
    tag: &str,
) {
    let mut hop = retract_z.is_some();
    if check_row(ui, "Hop below clearance", &mut hop).changed() {
        *retract_z = if hop {
            Some(Height::of(clearance_z.reference, clearance_z.offset - 1.0))
        } else {
            None
        };
    }
    hint(ui, "the retract cylinder: on, the links hop at the Retract radius about the rotation axis; off, every link opens to the clearance radius");
    if let Some(r) = retract_z {
        radius_editor(ui, "Retract radius", world, setup, r, tag);
    }
}

/// Whether a height editor's tag names a floor - the last level, the cut
/// plane, the facing or parting plane - so "Selection" there measures from
/// the selection's LOWEST Z; every other height from its highest.
pub(super) fn height_tag_is_bottom(tag: &str) -> bool {
    [".bottom", ".cut", ".face", ".plane"].iter().any(|s| tag.ends_with(s))
}

/// Set `h`'s reference from the From combo's index `idx` (both height row
/// forms call it). The selection IS the plane (user hand test
/// 2026-11-06): a floor switched to Selection sits on the picked face.
/// Carrying the old reference's offset over (Bottom of stock +18.7 ->
/// selection bottom +18.7) put the floor 18.7 above a face at Z -5.
pub(super) fn set_reference(h: &mut Height, idx: usize, bottom: bool) {
    h.reference = match idx {
        0 => HeightReference::Fixed,
        1 => HeightReference::TopOfStock,
        2 => HeightReference::BottomOfStock,
        3 => HeightReference::TopOfModel,
        4 => HeightReference::BottomOfModel,
        5 => HeightReference::WorkOffset,
        _ => HeightReference::selection_for(bottom),
    };
    if h.reference.is_selection() {
        h.offset = 0.0;
    }
}

/// Where the read-only work-offset row points the user (#329).
pub(crate) const SETUP_OFFSET_HINT: &str =
    "program zero is the setup's WCS: its work offset (named by the setup's post) is set on the WCS page or the Setups page";

/// The read-only work-offset row's text: the setup's resolved word, and
/// where it is set.
pub(crate) fn setup_offset_text(world: &flecs_ecs::prelude::World, setup: Option<&str>) -> String {
    let word = camcraft_app::setup::wcs_name(world, setup);
    match camcraft_app::setup::effective(world, setup) {
        Some(s) => format!("WCS ({word})  (from setup {s})"),
        None => format!("WCS ({word})"),
    }
}

fn height_rows(ui: &mut Ui, world: &flecs_ecs::prelude::World, setup: Option<&str>, h: &mut Height, bottom: bool, radius: bool) {
    let u = units::of(world);
    let src = op_src(ui);
    let mut idx = h.reference.kind_index().min(HeightReference::KIND_LABELS.len() - 1);
    let before = idx;
    prop_row(ui, "From", |ui| combo(ui, "h_kind", &mut idx, &HeightReference::KIND_LABELS));
    if idx != before {
        set_reference(h, idx, bottom);
    }
    if matches!(h.reference, HeightReference::WorkOffset) {
        // #329: no slot choice here - the setup's offset, read-only.
        prop_row(ui, "Work offset", |ui| {
            readout(ui, setup_offset_text(world, setup))
                .on_hover_text(SETUP_OFFSET_HINT);
        });
    }
    // Both strings are operations.rs's law (the retired imgui height row
    // said the same words); the page only lays them out - the resolved Z
    // in the row (left to right since #5962: the echo, then the box that
    // fills the rest of the column).
    let tilt = op_tilt(ui);
    let echo = radius_letter(height_echo(world, setup, src.as_ref(), tilt, h), radius);
    prop_row(ui, offset_label(h.reference), |ui| {
        readout_before_field(ui, RichText::new(echo).weak());
        num(ui, u, &mut h.offset);
    });
}

/// #8034: the echo of a height that is a radius says `R`, where the plane's
/// echo says `Z` (the number is the same; only the letter changes).
pub(super) fn radius_letter(echo: String, radius: bool) -> String {
    match echo.strip_prefix("(= Z ") {
        Some(rest) if radius => format!("(= R {rest}"),
        _ => echo,
    }
}

/// The Z rows and the Levels group of Rotary Contour's and Rotary Parallel's
/// Heights tab (#8034). Beside a Clearance radius, Clearance Z keeps its row
/// with a note: the radius sets the rapids and links, but a Clearance Z that
/// does not clear the work still moves the planner's stations (measured in
/// `rotary_height_rows_8034`), so the row is never hidden here. Rotary Offset
/// reads Clearance Z in no case and hides the row (`rotary_page`).
pub(super) fn rotary_z_rows(
    ui: &mut Ui,
    world: &World,
    setup: Option<&str>,
    clearance_radius: bool,
    (clearance_z, retract_z, top_z, bottom_z): (&mut Height, &mut Option<Height>, &mut Height, &mut Height),
) {
    height_editor(ui, "Clearance Z", world, setup, clearance_z, "rotary.clearance");
    if clearance_radius {
        consequence(ui, "a Clearance radius is on and sets the rapids and links. Keep this height above the work: a value below it can change the program");
    }
    height_editor(ui, "Top Z", world, setup, top_z, "rotary.top");
    height_editor(ui, "Bottom Z", world, setup, bottom_z, "rotary.bottom");
    hint(ui, "the world planes map onto stations along the fitted axis - Top where the run starts, Bottom where it ends");
    group(ui, LEVELS, None, |ui| {
        retract_hop_with(ui, world, setup, retract_z, top_z, clearance_z, "rotary.retract", clearance_radius);
    });
}

/// Whether `h` resolves for the open operation (its setup and source), the
/// way generation resolves it. Rotary Offset hides Clearance Z beside a
/// Clearance radius only while this holds: generation still resolves the
/// height and refuses by its name when it does not, so the row it names
/// stays on the page (#8034).
pub(super) fn height_resolves(ui: &Ui, world: &World, setup: Option<&str>, h: &Height) -> bool {
    camcraft_app::operation::resolve_height(world, setup, op_src(ui).as_ref(), *h).is_some()
}

/// One rotary radial height's rows (#2774): the check turns the slot from
/// the kind's Z plane into a RADIUS about the fitted axis; on, the From
/// combo picks what the radius reads (stock OD, model max radius, or a
/// stated radius), and the offset box carries the resolved radius as its
/// dimmed echo - the same resolve the gate and the generators use, about
/// the same judged axis (`stated` is the open draft's own statement,
/// #2772).
#[allow(clippy::too_many_arguments)] // one row's flat read
pub(super) fn radial_row(
    ui: &mut Ui,
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    stated: Option<[f64; 3]>,
    title: &str,
    h: &mut Option<RadialHeight>,
    dsrc: RadialSource,
    doff: f64,
) {
    let u = units::of(world);
    let src = op_src(ui);
    let mut on = h.is_some();
    if check_row(ui, &format!("{title} radius"), &mut on).changed() {
        *h = on.then(|| RadialHeight::of(dsrc, doff));
    }
    let Some(h) = h.as_mut() else { return };
    // Scope the row's fields by title, the way `height_editor` scopes by
    // its tag: the four radial slots share the same helper ids, and two
    // enabled slots would otherwise collide into one egui id (one combo
    // node, the last row's state - found by `radial_rows_tests`).
    ui.push_id(title, |ui| {
        let mut idx = h.source.kind_index().min(RadialSource::KIND_LABELS.len() - 1);
        let before = idx;
        prop_row(ui, "From radius", |ui| combo(ui, "r_kind", &mut idx, &RadialSource::KIND_LABELS));
        if idx != before {
            h.source = RadialSource::from_index(idx);
        }
        // The echo first, then the box: operations.rs's law, as the Z rows lay
        // it out. The box holds the offset; under `Absolute` the number IS the
        // radius, and the row says so - never call it an offset.
        let echo = radial_echo(world, setup, src.as_ref(), stated, title, h);
        let label = if h.source == RadialSource::Absolute { "Radius" } else { "Offset" };
        prop_row(ui, label, |ui| {
            readout_before_field(ui, RichText::new(echo).weak());
            num(ui, u, &mut h.offset);
        });
    });
}

/// The four radial slots of a rotary twin, in the panel's order.
pub(super) fn radial_rows(
    ui: &mut Ui,
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    stated: Option<[f64; 3]>,
    rows: [(&str, &mut Option<RadialHeight>, RadialSource, f64); 4],
) {
    for (title, h, dsrc, doff) in rows {
        radial_row(ui, world, setup, stated, title, h, dsrc, doff);
    }
}

#[cfg(test)]
mod offset_hint_tests {    use super::SETUP_OFFSET_HINT;

    /// #876: the hint names the two pages that really draw the work-offset
    /// dropdown (the WCS page, #343, and the Setups page), and uses plain
    /// words - no RS-274 "word" or "G-word" jargon.
    #[test]
    fn offset_hint_names_the_real_pages_in_plain_words() {
        assert!(SETUP_OFFSET_HINT.contains("WCS page"), "{SETUP_OFFSET_HINT}");
        assert!(SETUP_OFFSET_HINT.contains("Setups page"), "{SETUP_OFFSET_HINT}");
        assert!(SETUP_OFFSET_HINT.contains("work offset (named by the setup's post)"), "{SETUP_OFFSET_HINT}");
        // #931: the post names the offsets - no fixed G54-G59 range.
        assert!(!SETUP_OFFSET_HINT.contains("G54"), "{SETUP_OFFSET_HINT}");
        assert!(!SETUP_OFFSET_HINT.contains("word"), "{SETUP_OFFSET_HINT}");
    }
}
