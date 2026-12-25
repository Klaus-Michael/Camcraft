//! The operation page's section tab bar: the specced named sections
//! (ROADMAP M1.4: "tabs and named sections (geometry, heights, passes,
//! leads and links, feeds) instead of long stacks"), which kinds have
//! which, and the strip that switches between them.
//!
//! M9.1 B folded the tabs into one stacked pane; user feedback reversed
//! that ("everything is just a lot to scroll thru - no organization"), so
//! the bar is back in its M1.4 shape: one tab per section the kind has
//! fields for (no dead tabs), each field on its own tab only, in its
//! within-section order. The open tab is `State::op_tab` - transient view
//! state, never a command, never saved: a click queues nothing.
//!
//! The mapping is by section, not by field: `pages::params_fields` guards
//! every field with the section it belongs to, so a field added under an
//! existing guard lands on that tab with no edit here. `has_section` only
//! answers which tabs a kind shows, and the registry-wide drift guard in
//! `tests.rs` renders every kind's every section to prove the answer
//! matches what the guards actually draw (both directions).
//!
//! Provenance: our own code (the M1.4 tab bar, restored from our git
//! history); no HSMWorks material involved.

use egui::Ui;
use solidcraft_ui_kit::{PageSwitch, Segments, segmented};

use camcraft_app::operation::OpType;


/// The section names in tab-bar order. The guard indices in
/// `pages::params_fields` are these same numbers - one placement law,
/// table and guards read each other.
pub(crate) const SECTIONS: [&str; 6] = ["Geometry", "Heights", "Passes", "Lead in / Lead out", "Feeds", "Machine"];
pub(crate) const SEC_GEO: usize = 0;
pub(crate) const SEC_HEIGHTS: usize = 1;
pub(crate) const SEC_PASSES: usize = 2;
pub(crate) const SEC_LEADS: usize = 3;
pub(super) const SEC_FEEDS: usize = 4;
pub(super) const SEC_MACHINE: usize = 5;
/// A plan-B fold group (#5502), not in `SECTIONS`: no tab and no icon.
/// The Contour page's "Accuracy and output" group (Tolerance, Cutter
/// compensation) is guarded by it.
pub(crate) const SEC_ACCURACY: usize = 6;

/// Which sections an operation kind actually has fields (or the pick law)
/// for: Geometry/Heights/Feeds always; Passes except the single-pass rides
/// (Trace and its engrave twin, the chamfer whose floor is derived from
/// width and angle, the deburr's one edge - none has a stepover or a leave
/// to show); Lead in / Lead out (M11.2, the user's "as is common in most
/// CAM packages") on every level-ladder kind - the entry, the descent
/// between levels and the links live there, with the contour's lead moves
/// and tabs; Machine only Part - the bar feeder's signals are the one
/// lifecycle group no cutting tab names (M5.2 G.2). The tab bar shows
/// exactly these: no dead tabs.
pub(crate) fn has_section(kind: OpType, s: usize) -> bool {
    match s {
        SEC_GEO | SEC_HEIGHTS => true,
        // A wire cut states no feed (#532): the control's generator
        // sets the rate, so the kind has no Feeds tab.
        SEC_FEEDS => kind != OpType::WireContour,
        SEC_PASSES => {
            !matches!(
                kind,
                // #4587: a mark has no pass to step.
                OpType::Trace | OpType::Engrave | OpType::Chamfer2D | OpType::Deburr | OpType::CenterPunch
            )
        }
        SEC_LEADS => matches!(
            kind,
            OpType::Contour
                | OpType::Pocket
                | OpType::Adaptive2D
                | OpType::Offset2D
                | OpType::Circular
                | OpType::Slot
                | OpType::TrochoidalSlot
                | OpType::Bore
                | OpType::Pocket3D
                | OpType::RotaryOffset
                // The rotary twins' tangential pass lead (#7479).
                | OpType::RotaryContour
                | OpType::RotaryParallel
                | OpType::MultiAxisRough
                // The tangential lead of Rotary Guided (#6762 part 2).
                | OpType::RotaryGuided
                // ... and of Rotary Flow (#6762 part 1b).
                | OpType::RotaryFlow
                // The torch's arc leads (#670).
                | OpType::PlasmaProfile
                // The jet's leads (#1883).
                | OpType::WaterjetProfile
                // The beam's leads (#4081).
                | OpType::LaserProfile
        ),
        // The probe's result action - set a work offset or stop for
        // the operator - is a machine-side act like the feeder's (#108).
        SEC_MACHINE => matches!(kind, OpType::Part | OpType::Probe),
        SEC_ACCURACY => crate::op_groups::plan_b(kind),
        _ => false,
    }
}

/// The tab that shows for `kind` when `want` was the last one opened: the
/// same section if this kind has it (switching Contour to Pocket keeps
/// Heights open), otherwise the first tab. Reselecting the same operation
/// never reaches the fallback - its kind has the tab it showed.
pub(crate) fn resolve_tab(kind: OpType, want: usize) -> usize {
    if want < SECTIONS.len() && has_section(kind, want) {
        want
    } else {
        SEC_GEO
    }
}

/// Draw the strip for `kind` and return the section to show this frame.
/// `open` is the remembered tab (`State::op_tab`); it is rewritten to the
/// resolved tab, and to the clicked one on a click - navigation only, the
/// caller queues nothing for it.
///
/// The strip is the kit's segmented control (#5962 slice 5), one control
/// for each row. The rows wrap: the properties pane is ~22% wide and the
/// full names overflow it (an off-pane tab would take clicks meant for the
/// viewport, M1.4's pane-width law). A row takes the next section while
/// the kit's own width for the row still fits the pane. The row split is a
/// cache (frame-cost rule): it is rebuilt only when the sections, the pane
/// width, the zoom or a label of the language change.
pub(super) fn tab_bar(ui: &mut Ui, kind: OpType, open: &mut usize) -> usize {
    let mut tab = resolve_tab(kind, *open);
    let rows = crate::frame_cost::time("ui/properties.op.tab_rows", || cached_rows(ui, kind));
    for (row, chunk) in rows.iter().enumerate() {
        let names: [&str; SECTIONS.len()] = std::array::from_fn(|k| chunk.get(k).map_or("", |&i| SECTIONS[i]));
        let states: [bool; SECTIONS.len()] = std::array::from_fn(|k| chunk.get(k).is_some_and(|&i| i == tab));
        let n = chunk.len();
        let mut at = usize::MAX;
        let config = Segments { states: &states[..n], compact: true, intrinsic: true, ..Segments::default() };
        if ui.push_id(("op_tab_row", row), |ui| segmented(ui, &mut at, &names[..n], config)).inner
            && let Some(&i) = chunk.get(at)
        {
            tab = i;
        }
    }
    *open = tab;
    tab
}

/// What the row split of one frame was built from.
#[derive(Clone, PartialEq)]
struct RowsKey {
    shown: u8,
    room: i32,
    zoom: u32,
    labels: u64,
}

type Rows = std::sync::Arc<Vec<Vec<usize>>>;

#[cfg(test)]
thread_local!(pub(super) static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

/// The row split for `kind` in this pane, from the cache of the context
/// while its key is the same.
fn cached_rows(ui: &Ui, kind: OpType) -> Rows {
    use std::hash::{Hash, Hasher};
    let shown: Vec<usize> = (0..SECTIONS.len()).filter(|&i| has_section(kind, i)).collect();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for &i in &shown {
        solidcraft_ui_text::tr_label(SECTIONS[i]).hash(&mut hasher);
    }
    let key = RowsKey {
        shown: shown.iter().fold(0, |m, &i| m | (1u8 << i.min(7))),
        room: ui.available_width().round() as i32,
        zoom: ui.ctx().pixels_per_point().to_bits(),
        labels: hasher.finish(),
    };
    let id = ui.make_persistent_id("camcraft.op_tab_rows");
    if let Some((k, rows)) = ui.ctx().data(|d| d.get_temp::<(RowsKey, Rows)>(id))
        && k == key
    {
        return rows;
    }
    #[cfg(test)]
    BUILDS.with(|b| b.set(b.get() + 1));
    let rows: Rows = std::sync::Arc::new(tab_rows(ui, &shown, ui.available_width()));
    ui.ctx().data_mut(|d| d.insert_temp(id, (key, rows.clone())));
    rows
}

/// The sections of `shown`, in order, split into rows that each fit `room`
/// by the kit's own width of a page switch. Each label is measured once.
/// A section wider than the room still takes a row of its own.
pub(super) fn tab_rows(ui: &Ui, shown: &[usize], room: f32) -> Vec<Vec<usize>> {
    // A page switch is its segments plus a fixed pad: one label alone is
    // `w + pad`, an empty one `pad`, a row of k labels `sum(w) + pad`.
    let pad = PageSwitch::new("op_tab_width", &[]).width(ui);
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = 0.0_f32;
    for &i in shown {
        let w = PageSwitch::new("op_tab_width", &[SECTIONS[i]]).width(ui) - pad;
        if let Some(last) = rows.last_mut()
            && used + w + pad <= room
        {
            last.push(i);
            used += w;
            continue;
        }
        rows.push(vec![i]);
        used = w;
    }
    rows
}

#[cfg(test)]
mod kit_tests;
