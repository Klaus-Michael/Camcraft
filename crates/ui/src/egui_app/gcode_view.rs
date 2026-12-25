//! The G-code viewer window (M1.7d, #256, #1089): the posted program as
//! a listing with a highlighted cursor row, selectable text, click a
//! row to move the cursor there, and the optional trace pane. #5960: the
//! listing is the SolidCraft kit's table (one row per line, the cursor
//! row its selected row). Display and ephemeral view state only; specced
//! from our own design notes and the SolidCraft kit's table, no HSMWorks
//! material involved.

use egui::{Id, Label, ScrollArea, Sense, Ui, Vec2};
use solidcraft_ui_kit::{Column, Text, table_custom};

use crate::state::{PostView, State};

/// Width of the trace pane's block list.
const TRACE_LIST_W: f32 = 300.0;

/// M1.7d: the G-code viewer. The program one successful post wrote,
/// line-numbered and monospaced, with the scroll cursor (the line at
/// the window's middle) published through `PostView::line` for the
/// viewport's amber segment (`shell::gcode_segment`). It shows the
/// retained text, not a re-read of the file: text and positions came
/// from the same engine run, so a highlighted line always highlights
/// the move that line posts, even if something edits the file after.
pub(crate) fn gcode_window(ctx: &egui::Context, state: &mut State) {
    let warning_current = state.post_warning_current();
    let Some(view) = state.post_view.as_mut() else {
        return;
    };
    if !view.open {
        // Closed by ✖ or a document switch: allocate nothing, and drop
        // any click pin or queued click so a reopen starts clean.
        ctx.data_mut(|d| {
            d.remove_temp::<(u64, usize, usize)>(Id::unique(PIN_ID));
            d.remove_temp::<usize>(Id::unique(PENDING_ID));
            d.remove_temp::<f32>(Id::unique(MAX_OFFSET_ID));
            d.remove_temp::<f32>(Id::unique(LEAD_ID));
        });
        return;
    }
    let stem = view
        .path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("program")
        .to_owned();
    let mut open = view.open;
    let warn_ink = super::colorvision::palette_of(&state.session_prefs)
        .text_on(super::theme::current().ink)
        .warn;
    // Disjoint field borrows: the closure writes `line` and reads
    // `program` at once, and `open` is a copy resolved after the pass.
    let PostView {
        program,
        line,
        blocks,
        trace,
        not_judged,
        ..
    } = view;
    // The trace pane's selection is DERIVED (the block owning the
    // scroll cursor), never stored - the one cursor law the viewer
    // already obeys, applied to a second view of the same evidence.
    let owning = |ln: usize| -> Option<usize> {
        blocks
            .iter()
            .position(|b| ln >= b.first && ln < b.last.max(b.first + 1))
    };
    let jump = std::cell::Cell::new(None::<usize>);
    super::window_chrome::window(ctx, format!("G-code - {stem}"))
        .id(Id::unique("gcode-viewer"))
        .open(&mut open)
        .default_size([560.0, 400.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                // Stage D: the debugging trace, beside the program it
                // explains. Off by default - the plain viewer draws
                // exactly as it always did.
                ui.checkbox(trace, "trace");
                // The header's not-judged line: same row as the
                // checkbox, so a judged program's viewer geometry is
                // untouched. The word only (#6300): the reason is the
                // "Post warning" row of the Issues card.
                if let Some(reason) = not_judged {
                    let label = if warning_current { "WARNING - see Issues" } else { "WARNING - posted file" };
                    ui.add(Label::new(egui::RichText::new(label).color(warn_ink)).truncate()).on_hover_text(reason.as_str());
                }
            });
            let trace_on = *trace;
            let sel = owning(*line);
            // Trace off: the listing is the window's direct child -
            // byte-for-byte the geometry every cursor-law test was
            // written against. Trace on: two panes laid into FIXED
            // rectangles carved from the window's own free rect
            // (#1089). egui 0.36's `Sides` was used here first, and
            // with an auto-sized window it fed the right pane an
            // unbounded width: ticking the box made the window grow to
            // thousands of pixels and cover the part. A rect we cut
            // ourselves never asks the window for more than it has, so
            // the window keeps the size the user gave it.
            if trace_on {
                let full = ui.available_rect_before_wrap();
                let gap = ui.spacing().item_spacing.x;
                let left_w = TRACE_LIST_W.min((full.width() * 0.5).max(0.0));
                let left = egui::Rect::from_min_size(full.min, Vec2::new(left_w, full.height()));
                let right = egui::Rect::from_min_max(
                    egui::pos2((left.right() + gap).min(full.right()), full.top()),
                    full.right_bottom(),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
                    ScrollArea::vertical()
                        .id_salt("gcode-trace-list")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (i, b) in blocks.iter().enumerate() {
                                let txt = format!("{:>4}  {}", b.first + 1, b.label);
                                let rt = egui::RichText::new(txt).monospace().size(11.0);
                                // #4655: the selected block wears the
                                // selection fill and the strong weight,
                                // not an ink alone; a frame without
                                // margin moves no row.
                                let picked = sel == Some(i);
                                let fill = if picked {
                                    ui.visuals().selection.bg_fill
                                } else {
                                    egui::Color32::TRANSPARENT
                                };
                                let rt = if picked { rt.strong() } else { rt };
                                let r = egui::Frame::new()
                                    .fill(fill)
                                    .show(ui, |ui| {
                                        ui.add(Label::new(rt).selectable(false).sense(Sense::click()))
                                    })
                                    .inner;
                                if r.clicked() {
                                    jump.set(Some(b.first));
                                }
                            }
                        });
                });
                ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
                    gcode_listing(ui, program.as_str(), line, blocks.as_slice(), true, &jump);
                });
                ui.allocate_rect(full, Sense::hover());
            } else {
                gcode_listing(ui, program.as_str(), line, blocks.as_slice(), false, &jump);
            }
        });
    // A click (listing row or trace block) is queued for the next
    // frame's listing, which scrolls and pins the cursor (#1089).
    if let Some(row) = jump.take() {
        ctx.data_mut(|d| d.insert_temp(Id::unique(PENDING_ID), row));
        ctx.request_repaint();
    }
    view.open = open;
}

const PENDING_ID: &str = "gcode-click-pending";
/// A pin whose middle row is not recorded yet.
const UNSETTLED: usize = usize::MAX;
const PIN_ID: &str = "gcode-cursor-pin";
/// The listing's largest valid scroll offset, as the last frame laid it
/// out (content height less viewport height).
const MAX_OFFSET_ID: &str = "gcode-max-offset";
/// The kit card's margin above the listing's first row, as last laid out.
const LEAD_ID: &str = "gcode-row-lead";
/// The listing's kit table and its two columns (automation names; no
/// heading is drawn).
const TABLE: &str = "gcode_listing";
const GUTTER: &str = "Line";
const CODE: &str = "Code";

/// The program listing: every line, uniformly `row_h` tall, with the
/// scroll cursor law the viewer is tested against (the middle row of
/// the clip rect IS the published line). Drawn as the window's direct
/// child or to the right of the trace panel - one geometry, two
/// hosts. While the trace is open, lines outside the block under
/// study rest weak; a row of the clicked block centers itself, so the
/// cursor law reads the selection back next frame - the pane stores
/// no second truth about the scroll.
fn gcode_listing(
    ui: &mut Ui,
    program: &str,
    line: &mut usize,
    blocks: &[camcraft_app::post::TraceBlock],
    trace_on: bool,
    jump: &std::cell::Cell<Option<usize>>,
) {
    // A queued click: scroll so the row sits at the middle (instantly -
    // no animation, so the middle row read back below is settled this
    // frame) and pin the cursor to the clicked row (#1089).
    let pend_id = Id::unique(PENDING_ID);
    let pin_id = Id::unique(PIN_ID);
    let max_id = Id::unique(MAX_OFFSET_ID);
    let lead_id = Id::unique(LEAD_ID);
    let n_rows = program.lines().count();
    // #5960: every line is one row of the SolidCraft kit's table, all of
    // the kit's row height; the first row starts `lead` below the
    // content's top (the kit card's margin), as the last frame laid it out.
    // Until a frame has measured it, the cursor and a queued click wait:
    // a guessed lead could publish a wrong row for one frame.
    let measured = ui.ctx().data(|d| d.get_temp::<f32>(lead_id));
    let pending = match measured {
        Some(_) => ui.ctx().data_mut(|d| d.remove_temp::<usize>(pend_id)),
        None => None,
    };
    let row_h = solidcraft_ui_kit::table_row_height();
    let lead = measured.unwrap_or(solidcraft_theme::Tokens::get().space_12);
    let mut area = ScrollArea::vertical()
        .id_salt("gcode-scroll")
        .auto_shrink([false, false]);
    if let Some(r) = pending {
        let y = lead + r.min(n_rows.saturating_sub(1)) as f32 * row_h + row_h * 0.5
            - ui.available_height() * 0.5;
        // Clamp to the valid range ourselves. A row in the last half
        // page asks for an offset past the end; egui 0.36 clamped that
        // at the end of the frame, but egui 0.37 takes it as overscroll
        // and springs it back over many frames (rubber band), so the
        // middle row the pin records on the next frame is not the one
        // the scroll settles on, and the pin was released. A clamped
        // offset is the settled one on either version.
        let max = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(max_id))
            .unwrap_or(f32::INFINITY);
        area = area.vertical_scroll_offset(y.min(max).max(0.0));
    }
    let out = area.show(ui, |ui| {
        // The scroll offset is read, not stored: egui lays the
        // inner ui out at `-offset`, so the clip rect's center
        // against the content top names the middle row - that row
        // is the sync cursor. Uniform rows (one kit table row per
        // line, all of the kit's row height, no spacing) are what
        // make the division exact.
        let n = n_rows;
        ui.spacing_mut().item_spacing.y = 0.0;
        let top = ui.min_rect().min.y;
        let vis = ui.clip_rect();
        let mid = (((vis.center().y - top - lead) / row_h).max(0.0) as usize).min(n.saturating_sub(1));
        // The cursor is the middle row, except while a click's pin
        // holds: the pin is (clicked row, the middle row the scroll
        // settled on), so the first and last half page - where the
        // clicked row cannot reach the middle - still show the
        // clicked row. Any scroll that changes the middle row
        // releases the pin and the middle row rules again.
        // The pin belongs to the listing it was made on: a new post,
        // another program or a reopened viewer drops it, and its row
        // is clamped on every read so it can never index past the end.
        let key = super::gcode_highlight::program_key(program);
        let last = n.saturating_sub(1);
        let pin = match pending {
            Some(r) => Some((r.min(last), UNSETTLED)),
            None => ui
                .ctx()
                .data(|d| d.get_temp::<(u64, usize, usize)>(pin_id))
                .filter(|(k, _, _)| *k == key)
                .map(|(_, r, m)| (r.min(last), m)),
        };
        // The click's own frame may still lay out against the old
        // content height (the offset is clamped a frame late), so
        // the middle row is recorded on the frame AFTER it.
        let pin = match pin {
            Some((r, UNSETTLED)) if pending.is_none() => Some((r, mid)),
            p => p,
        };
        // An empty listing has no row to measure; its cursor is row 0.
        if measured.is_some() || n == 0 {
            *line = match pin {
                Some((r, UNSETTLED)) => r,
                Some((r, m)) if m == mid => r,
                _ => mid,
            };
            ui.ctx().data_mut(|d| match pin {
                Some((r, m)) if m == mid || m == UNSETTLED => {
                    d.insert_temp(pin_id, (key, r, m));
                }
                _ => {
                    d.remove_temp::<(u64, usize, usize)>(pin_id);
                }
            });
        }
        let want = trace_on
            .then(|| {
                blocks
                    .iter()
                    .position(|b| *line >= b.first && *line < b.last.max(b.first + 1))
                    .map(|bi| (blocks[bi].first, blocks[bi].last))
            })
            .flatten();
        if n == 0 {
            return;
        }
        let spans = super::gcode_highlight::spans_for(ui.ctx(), program);
        let gutter_w = super::kit_table::cell_width(ui, [super::gcode_highlight::gutter_text(n).as_str()], super::kit_table::Face::Mono);
        let columns = [Column::new(GUTTER, 0.0).min_content_width(gutter_w), Column::new(CODE, 1.0).flex().min_content_width(60.0)];
        let mut first_top = None;
        table_custom(ui, TABLE, &columns, "", |ui, table| {
            for (i, ln) in program.lines().enumerate() {
                let dim = want.is_some_and(|(a, b)| !(i >= a && i < b.max(a + 1)));
                let empty = Vec::new();
                let rt = super::gcode_highlight::row_job(ui, ln, spans.get(i).unwrap_or(&empty), dim);
                // #1089: the gutter is the kit's monospaced cell (not
                // selectable) and the code a selectable label (drag,
                // Ctrl+C), so a copy is the program without its numbers.
                // `truncate` keeps a line wider than the cell on its one
                // row (egui shows the whole line on hover). The cursor
                // row is the kit's selected row; a click anywhere on the
                // row, or Enter on it, moves the cursor there.
                let (mut clicked, mut reveal) = (false, false);
                let row = table.row(ui, &(i + 1).to_string(), i == *line, |row| {
                    let gutter = row.cell(|ui| solidcraft_ui_kit::text(ui, &super::gcode_highlight::gutter_text(i + 1), Text::MonoCell));
                    clicked = gutter.clicked();
                    row.cell(|ui| {
                        let code = super::kit_table::revealed(ui, &mut reveal, |ui| {
                            ui.add(Label::new(rt).selectable(true).sense(Sense::click()).truncate())
                        });
                        clicked |= code.clicked();
                    });
                });
                // The kit row says "selected" as a button state; the
                // cursor line is also the AccessKit selected item.
                ui.ctx().accesskit_node_builder(row.id, |b| b.set_selected(i == *line));
                first_top.get_or_insert(row.rect.top());
                if clicked || row.clicked() {
                    jump.set(Some(i));
                }
                if reveal || row.gained_focus() {
                    table.reveal_row(row.rect);
                }
            }
        });
        // The kit card's margin above the first row, for the next
        // frame's cursor arithmetic; a change lays out once more.
        if let Some(y) = first_top {
            let now = y - top;
            if measured.is_none() || (now - lead).abs() > 0.01 {
                ui.ctx().data_mut(|d| d.insert_temp(lead_id, now));
                ui.ctx().request_repaint();
            }
        }
    });
    let max_offset = (out.content_size.y - out.inner_rect.height()).max(0.0);
    ui.ctx().data_mut(|d| d.insert_temp(max_id, max_offset));
}
