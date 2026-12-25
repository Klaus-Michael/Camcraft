//! The Threading page's standard thread library rows (#5564): selects
//! ISO metric coarse/fine (ISO 261 / ISO 724 / ISO 965-1) or Unified
//! UNC/UNF/UNEF (ASME B1.1) threads, populates pitch, major/minor diameters
//! and radial depth (using the mounted insert's included angle), and leaves
//! every value editable by the operator. Unified threads edit pitch in TPI.
//!
//! Provenance: our own UI over `camcraft_tools::thread_library`; no vendor
//! material or text.

use camcraft_app::thread_library::{
    compute_values, threads_in_series, ThreadEntry, ThreadSeries, ThreadSide, ThreadSpec,
};
use camcraft_app::tools::{Tool, ToolKind};

use super::super::fields::*;

const SERIES_LABELS: [&str; 6] = [
    "Manual",
    ThreadSeries::MetricCoarse.label(),
    ThreadSeries::MetricFine.label(),
    ThreadSeries::Unc.label(),
    ThreadSeries::Unf.label(),
    ThreadSeries::Unef.label(),
];

fn series_index(series: Option<ThreadSeries>) -> usize {
    match series {
        None => 0,
        Some(ThreadSeries::MetricCoarse) => 1,
        Some(ThreadSeries::MetricFine) => 2,
        Some(ThreadSeries::Unc) => 3,
        Some(ThreadSeries::Unf) => 4,
        Some(ThreadSeries::Unef) => 5,
    }
}

fn series_from_index(idx: usize) -> Option<ThreadSeries> {
    match idx {
        1 => Some(ThreadSeries::MetricCoarse),
        2 => Some(ThreadSeries::MetricFine),
        3 => Some(ThreadSeries::Unc),
        4 => Some(ThreadSeries::Unf),
        5 => Some(ThreadSeries::Unef),
        _ => None,
    }
}

fn insert_form_angle(tool: Option<&Tool>) -> Option<f64> {
    tool.filter(|t| {
        t.kind == ToolKind::Thread
            && t.tip_angle.is_finite()
            && t.tip_angle > 0.0
            && t.tip_angle < 180.0
    })
    .map(|t| t.tip_angle)
}

fn apply_entry(
    entry: ThreadEntry,
    side: ThreadSide,
    angle: Option<f64>,
    pitch: &mut f64,
    depth: &mut f64,
    thread_spec: &mut Option<ThreadSpec>,
) {
    let vals = compute_values(entry, side, angle);
    *pitch = vals.pitch_mm;
    *depth = vals.depth_mm;
    *thread_spec = Some(ThreadSpec {
        designation: entry.designation.to_owned(),
        side,
        major_diameter: vals.major_diameter_mm,
        minor_diameter: vals.minor_diameter_mm,
    });
}

fn pitch_fit_warning(ui: &mut Ui, tool: Option<&Tool>, pitch: f64, tolerance: f64) {
    // #6383: the state word only; the reason is a row of the Issues card
    // (`issues_card::thread_fit_rows`). No allocation per frame.
    if tool.is_some_and(|t| camcraft_app::operation::thread_insert_too_wide(t, pitch, tolerance)) {
        let ink = super::super::theme::current().warn_ink;
        super::super::layout::row_result(ui, super::THREAD_TOO_WIDE, ink, CTRL_W);
    }
}

/// Draw the Thread library picker, diameter rows, and pitch/depth rows on
/// the Threading operation's Passes tab.
pub(super) fn rows(
    ui: &mut Ui,
    u: Unit,
    pitch: &mut f64,
    depth: &mut f64,
    tolerance: f64,
    thread_spec: &mut Option<ThreadSpec>,
    tool: Option<&Tool>,
) {
    let angle = insert_form_angle(tool);
    let current_entry = thread_spec.as_ref().and_then(ThreadSpec::entry);
    let current_series = current_entry.map(|e| e.series);
    let mut s_idx = series_index(current_series);
    let prev_s_idx = s_idx;

    prop_row(ui, "Thread library", |ui| {
        combo(ui, "threading.library_series", &mut s_idx, &SERIES_LABELS);
    });
    if s_idx != prev_s_idx {
        match series_from_index(s_idx) {
            None => *thread_spec = None,
            Some(series) => {
                let side = thread_spec.as_ref().map_or(ThreadSide::External, |s| s.side);
                if let Some(&first) = threads_in_series(series).first() {
                    apply_entry(first, side, angle, pitch, depth, thread_spec);
                }
            }
        }
    }

    if let Some(current) = thread_spec.as_ref().and_then(ThreadSpec::entry) {
        let entries = threads_in_series(current.series);
        let names: Vec<&str> = entries.iter().map(|e| e.designation).collect();
        // The library's own spelling: a file can hold "m20 x 2.5".
        let mut e_idx = entries.iter().position(|e| e.designation == current.designation).unwrap_or(0);
        let prev_e_idx = e_idx;
        prop_row(ui, "Thread size", |ui| {
            combo(ui, "threading.library_size", &mut e_idx, &names);
        });
        if e_idx != prev_e_idx
            && let Some(&picked) = entries.get(e_idx)
        {
            let side = thread_spec.as_ref().map_or(ThreadSide::External, |s| s.side);
            apply_entry(picked, side, angle, pitch, depth, thread_spec);
        }

        if let Some(spec) = thread_spec.as_mut() {
            let prev_side = spec.side;
            prop_row(ui, "Thread side", |ui| {
                kit_segments(
                    ui,
                    "Thread side",
                    &mut spec.side,
                    &[Seg::new(ThreadSide::Internal, "Internal"), Seg::new(ThreadSide::External, "External")],
                    Look::Fill,
                );
            });
            if spec.side != prev_side
                && let Some(&picked) = entries.get(e_idx)
            {
                let new_side = spec.side;
                apply_entry(picked, new_side, angle, pitch, depth, thread_spec);
            }
        }

        if let Some(spec) = thread_spec.as_mut() {
            if let Some(entry) = spec.entry() {
                let vals = compute_values(entry, spec.side, angle);
                let lim = vals.limits;
                let note = match spec.side {
                    ThreadSide::External => format!(
                        "Class {}: major {}..{}, minor max {} ({})",
                        lim.class,
                        units::len(lim.major_min_mm, u, 3),
                        units::len(lim.major_max_mm, u, 3),
                        units::len(lim.minor_max_mm, u, 3),
                        entry.standard,
                    ),
                    ThreadSide::Internal => format!(
                        "Class {}: major min {}, minor {}..{} ({})",
                        lim.class,
                        units::len(lim.major_min_mm, u, 3),
                        units::len(lim.minor_min_mm, u, 3),
                        units::len(lim.minor_max_mm, u, 3),
                        entry.standard,
                    ),
                };
                hint(ui, &note);
            }
            prop_row(ui, "Major diameter", |ui| num(ui, u, &mut spec.major_diameter));
            prop_row(ui, "Minor diameter", |ui| num(ui, u, &mut spec.minor_diameter));
        }
    } else {
        hint(ui, "manual pitch and depth; choose a metric or unified series to fill from the standard tables");
    }

    if thread_spec.as_ref().is_some_and(ThreadSpec::is_unified) {
        let mut tpi = if *pitch > 0.0 && pitch.is_finite() {
            camcraft_app::thread_library::math::MM_PER_INCH / *pitch
        } else {
            13.0
        };
        let prev_tpi = tpi;
        prop_row(ui, "Pitch (TPI)", |ui| num_unit(ui, &mut tpi, "TPI"));
        if (tpi - prev_tpi).abs() > 1e-9 && tpi.is_finite() && tpi > 0.0 {
            *pitch = camcraft_app::thread_library::math::MM_PER_INCH / tpi;
        }
        pitch_fit_warning(ui, tool, *pitch, tolerance);
        hint(ui, "threads per inch for unified threads - editable after selection");
    } else {
        prop_row(ui, "Pitch", |ui| num(ui, u, pitch));
        pitch_fit_warning(ui, tool, *pitch, tolerance);
        hint(ui, "axis travel per turn - the thread's own number, and the lattice the passes walk along");
    }

    prop_row(ui, "Depth", |ui| num(ui, u, depth));
    hint(ui, "radial depth of the groove, crest to root - the deepest rung stands this far under the turned skin");
}
