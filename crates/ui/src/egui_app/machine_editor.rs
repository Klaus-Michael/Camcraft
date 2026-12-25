//! The machine editor window (M3.3 stage C): "edit a machine" from
//! the Setup pane's machine group.
//!
//! Provenance: the workflow is specced from published CAM user
//! documentation behavior (a machine definition is picked or edited,
//! its name shows in the setup); every field, word and widget here is
//! ours, keyed to the grammar in `camcraft_app::machine`.
//!
//! The editor's law is the draft law of the tool editor: every field
//! edits a COPY of the mounted machine, and nothing is a command until
//! Apply pushes one - [`CommandKind::EditMachineApply`], which mounts
//! the edited definition through `LoadMachine` at the SAME path, so
//! undo puts the machine's previous numbers back exactly. Every
//! unstated limit keeps its "unstated" face: a checkbox decides
//! whether a number participates, mirroring the checker's law that
//! `None` checks nothing and a zero is not a ceiling.

use egui::{ComboBox, TextEdit, Ui};
use camcraft_app::machine::{self, AxisDirection, Coolant, Kind, Machine};
use camcraft_app::units::Unit;
use solidcraft_ui_kit::Action;

use super::{fields, pages};
#[path = "machine_stroke_row.rs"]
pub(crate) mod machine_stroke_row;
use crate::state::{CommandKind, State};
use super::layout::{button, checkbox, list_row, text_field};

/// The open window's whole state: the draft and where it was mounted
/// from. Ephemeral like `tool_shape_editor` - never saved, never undoable;
/// the Apply it drives is.
pub struct MachineEditor {
    pub path: String,
    pub machine: Machine,
}

const KIND_WORDS: [&str; 9] = [
    "auto (axis inventory)",
    "mill",
    "lathe",
    "mill-turn",
    "plasma",
    "wire_edm",
    "sinker_edm", "waterjet",
    // #4081
    "laser",
];

/// The rows of the editor, over the draft of one machine.
fn body(ui: &mut Ui, u: Unit, machine: &mut Machine) {
    ui.horizontal_wrapped(|ui| {
        list_row(ui, "Model");
        fields::named(text_field(ui, TextEdit::singleline(&mut machine.model).desired_width(150.0)), "Machine model");
        list_row(ui, "Vendor");
        fields::named(text_field(ui, TextEdit::singleline(&mut machine.vendor).desired_width(110.0)), "Machine vendor");
    });
    draw_kind(ui, machine);
    // #535: a wire EDM has no spindle, tool changer or coolant -
    // its own section (the wire keys, codes and conditions) stands
    // in their place.
    // #548: a sinker EDM likewise (`Machine::edm_sane`: no
    // spindle or coolant) - its keys, orbits, conditions and codes.
    match machine::kind(Some(machine)) {
        Kind::WireEdm => {
            super::machine_edm::section(ui, u, machine);
            draw_axes(ui, u, machine);
        }
        Kind::SinkerEdm => {
            super::machine_edm_editor::draw(ui, u, machine);
            draw_axes(ui, u, machine);
        }
        _ => {
            draw_spindle(ui, u, machine);
            draw_axes(ui, u, machine);
            draw_tooling(ui, u, machine);
            draw_coolants(ui, machine);
        }
    }
    ui.separator();
    super::machine_table::machine_table(ui, "machine_editor_overview", machine, u);
}

pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    // Take the draft out for the frame: the draw wants `&mut` on it
    // while the buttons want `&mut` on the queue, and egui windows
    // span both. Re-attached at the end unless Apply or ✖ retires it.
    let Some(mut ed) = state.machine_editor.take() else { return };
    let u = state.units();
    let title = if ed.machine.model.trim().is_empty() {
        String::from("Machine")
    } else {
        format!("Machine: {}", ed.machine.model)
    };
    // The kit window (#5958): the fields scroll in its bounded body; Apply
    // and Revert stand in its footer. Enter and Escape never touch the
    // draft; the title row's close drops it.
    let (closed, answer) = super::kit_window::editor(
        ctx,
        egui::Id::unique("machine-editor"),
        ("settings", &title),
        940.0,
        ("Apply", Some("Revert to mounted")),
        |ui| {
            // #8935: a number belongs to the machine that it was typed for.
            let id = format!("machine {}", ed.path);
            fields::owner::owned(ui, &id, &title, |ui| body(ui, u, &mut ed.machine));
        },
    );
    let (apply, revert, open) = (answer == Action::Ok, answer == Action::Apply, !closed);
    if apply {
        state.pending.push_back(CommandKind::EditMachineApply {
            path: ed.path.clone(),
            machine: Box::new(ed.machine.clone()),
        });
        // The draft waits for the command's verdict: Apply's arm
        // closes the window on success and keeps it open on refusal
        // (an invalid edit is the user's to fix, not ours to discard).
        state.machine_editor = Some(ed);
    } else {
        if revert {
            ed.machine = machine::of(&state.world).1.unwrap_or_default();
        }
        if open {
            state.machine_editor = Some(ed);
        }
    }
}

fn draw_kind(ui: &mut Ui, m: &mut Machine) {
    pages::field(ui, "Kind");
    // The `None => 0` is load-bearing honesty: an unreadable word was
    // refused at load and cannot exist on a mounted machine, but if a
    // draft somehow carries one, the combo says "auto" and the
    // summary below still reports what the axes say - never a lie
    // about a declaration we cannot read.
    let mut idx = match m.kind.as_deref().and_then(Kind::from_word) {
        Some(Kind::Mill) => 1,
        Some(Kind::Lathe) => 2,
        Some(Kind::MillTurn) => 3,
        Some(Kind::Plasma) => 4,
        Some(Kind::WireEdm) => 5,
        Some(Kind::SinkerEdm) => 6,
        Some(Kind::Waterjet) => 7,
        Some(Kind::Laser) => 8,
        None => 0,
    };
    let before = idx;
    let cb = ComboBox::from_id_salt("machine_kind")
        .selected_text(KIND_WORDS[idx.min(KIND_WORDS.len() - 1)])
        .show_ui(ui, |ui| {
            for (i, w) in KIND_WORDS.iter().enumerate() {
                ui.selectable_value(&mut idx, i, *w);
            }
        });
    fields::named(cb.response, "Machine kind");
    if idx != before {
        m.kind = match idx {
            0 => None,
            i => Kind::from_word(KIND_WORDS[i.min(KIND_WORDS.len() - 1)])
                .map(|k| k.word().to_owned())
                .or_else(|| Some(String::new())),
        };
    }
    if idx == 0 && m.kind.is_some() {
        m.kind = None;
    }
    list_row(ui, "auto follows the axes below: X/Y/Z is a mill, X/Z is a lathe, Y plus a rotary is a mill-turn; a plasma table must say plasma");
}

fn draw_spindle(ui: &mut Ui, u: Unit, m: &mut Machine) {
    pages::field(ui, "Spindle (rpm)");
    ui.horizontal(|ui| {
        list_row(ui, "min");
        opt(ui, "Spindle min rpm", fields::num_plain_named, &mut m.spindle_min);
        list_row(ui, "max");
        opt(ui, "Spindle max rpm", fields::num_plain_named, &mut m.spindle_max);
    });
    ui.horizontal(|ui| {
        list_row(ui, "motor power");
        list_row(ui, "kW");
        opt(ui, "Spindle motor power (kW)", fields::num_plain_named, &mut m.spindle_power);
        list_row(ui, "· body");
        opt(ui, "Spindle body diameter", |ui, v, n| fields::num_named(ui, u, v, n), &mut m.spindle_d);
        list_row(ui, "mm");
        opt(ui, "Spindle body length above holder", |ui, v, n| fields::num_named(ui, u, v, n), &mut m.spindle_len);
        list_row(ui, "mm above holder");
    });
}

fn draw_axes(ui: &mut Ui, u: Unit, m: &mut Machine) {
    pages::field(ui, "Axes");
    let mut remove: Option<usize> = None;
    for i in 0..m.axes.len() {
        let a = &mut m.axes[i];
        ui.horizontal(|ui| {
            fields::named(text_field(ui, TextEdit::singleline(&mut a.name).desired_width(16.0).char_limit(2)), &format!("Axis {} name", i + 1));
            let ax = {
                let t = a.name.trim();
                if t.is_empty() { format!("#{}", i + 1) } else { t.to_owned() }
            };
            if a.rotary {
                list_row(ui, "rotary");
            }
            list_row(ui, "rapid");
            opt(ui, &format!("Axis {ax} rapid"), |ui, v, n| fields::num_feed_named(ui, u, v, n), &mut a.rapid);
            list_row(ui, "feed");
            opt(ui, &format!("Axis {ax} feed"), |ui, v, n| fields::num_feed_named(ui, u, v, n), &mut a.feed);
            list_row(ui, "travel");
            let mut stated = a.travel.is_some();
            if fields::named(checkbox(ui, &mut stated, ""), &format!("Axis {ax} travel stated")).changed() {
                a.travel = if stated { Some((0.0, 1.0)) } else { None };
            }
            if let Some((lo, hi)) = &mut a.travel {
                fields::num_named(ui, u, lo, &format!("Axis {ax} travel min"));
                list_row(ui, "..");
                fields::num_named(ui, u, hi, &format!("Axis {ax} travel max"));
            }
            // #6595: the stroke, not the derived band, is the axis travel.
            machine_stroke_row::stroke_row(ui, a, i, u);
            list_row(ui, "res");
            opt(ui, &format!("Axis {ax} resolution"), |ui, v, n| fields::num_named(ui, u, v, n), &mut a.resolution);
            if !a.rotary {
                draw_direction(ui, i, a);
            }
            if button(ui, "✖").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        m.axes.remove(i);
    }
    if button(ui, "add axis").clicked() {
        m.axes.push(machine::AxisLimits {
            name: "U".to_owned(),
            ..Default::default()
        });
    }
}

/// The per-axis direction (#373) as a plain choice: which way the
/// tool moves against the work for a + command. The words read the
/// ISO 841 program frame (X+ right, Y+ away from the operator, Z+ up);
/// the other word states a machine whose slide moves the other way.
/// A draft edit like every field - Apply's command is the undo step.
fn draw_direction(ui: &mut Ui, i: usize, a: &mut machine::AxisLimits) {
    let (std_word, inv_word) = direction_words(&a.name);
    list_row(ui, format!("{}+ moves", a.name.trim()));
    let shown = if a.direction.is_standard() { std_word } else { inv_word };
    let cb = ComboBox::from_id_salt(("axis-direction", i))
        .selected_text(shown)
        .width(70.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut a.direction, AxisDirection::Standard, std_word);
            ui.selectable_value(&mut a.direction, AxisDirection::Inverted, inv_word);
        });
    fields::named(cb.response, &format!("{}+ direction", a.name.trim()));
    if !a.direction.is_standard() {
        // #374: the post mirrors an inverted X / Y; anything else refuses.
        let note = if matches!(a.name.trim(), "X" | "Y") {
            "(posted mirrored: Fanuc / Haas posts only)"
        } else {
            "(posting refused for this axis)"
        };
        list_row(ui, note);
    }
}

/// The two words of an axis's direction choice: standard first.
fn direction_words(name: &str) -> (&'static str, &'static str) {
    match name.trim().to_ascii_uppercase().as_str() {
        "X" => ("right", "left"),
        "Y" => ("away", "toward you"),
        "Z" => ("up", "down"),
        _ => ("standard", "reversed"),
    }
}

fn draw_tooling(ui: &mut Ui, u: Unit, m: &mut Machine) {
    pages::field(ui, "Tooling");
    ui.horizontal(|ui| {
        list_row(ui, "max tool length");
        opt(ui, "Max tool length", |ui, v, n| fields::num_named(ui, u, v, n), &mut m.max_tool_length);
        list_row(ui, "· max diameter");
        opt(ui, "Max tool diameter", |ui, v, n| fields::num_named(ui, u, v, n), &mut m.max_tool_diameter);
    });
    ui.horizontal(|ui| {
        list_row(ui, "changer");
        let mut stated = m.tool_count.is_some();
        if fields::named(checkbox(ui, &mut stated, ""), "Tool changer slots stated").changed() {
            m.tool_count = if stated { Some(1) } else { None };
        }
        if let Some(n) = &mut m.tool_count {
            // #5038: the seam's commit policy - focus without typing writes nothing.
            let field = fields::numeric::Field { suffix: " slots", ..fields::numeric::Field::new(1.0) };
            fields::named(fields::numeric::add(ui, n, 0..=usize::MAX, field), "Tool changer slots");
        } else {
            list_row(ui, "unstated");
        }
    });
}

fn draw_coolants(ui: &mut Ui, m: &mut Machine) {
    pages::field(ui, "Coolants");
    let mut remove: Option<usize> = None;
    for (i, c) in m.coolants.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            coolant_name(ui, i, &mut c.name);
            list_row(ui, "M-code");
            fields::named(text_field(ui, TextEdit::singleline(&mut c.m_code).desired_width(50.0)), &format!("Coolant {} M-code", i + 1));
            if c.m_code.is_empty() {
                list_row(ui, "(named only - posts nothing)");
            }
            if button(ui, "✖").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        m.coolants.remove(i);
    }
    if button(ui, "add coolant")
        .clicked()
    {
        m.coolants.push(Coolant {
            name: "Flood".to_owned(),
            m_code: String::new(),
        });
    }
}

/// The coolant name (#150): a pick of the kinds the posts read, so a
/// typed "Through spindle" can't miss the post's lookup; "custom" keeps
/// a shop's own name (its first coded entry serves Flood ops) as text.
fn coolant_name(ui: &mut Ui, i: usize, name: &mut String) {
    let known = machine::COOLANT_KINDS.iter().any(|k| k.eq_ignore_ascii_case(name));
    let shown = if known { name.clone() } else { "custom".to_owned() };
    let cb = ComboBox::from_id_salt(("coolant-kind", i))
        .selected_text(shown)
        .width(110.0)
        .show_ui(ui, |ui| {
            for k in machine::COOLANT_KINDS {
                if ui.selectable_label(name.eq_ignore_ascii_case(k), k).clicked() {
                    *name = k.to_owned();
                }
            }
            if ui.selectable_label(!known, "custom").clicked() && known {
                name.clear();
            }
        });
    fields::named(cb.response, &format!("Coolant {} kind", i + 1));
    if !known {
        fields::named(text_field(ui, TextEdit::singleline(name).desired_width(90.0).hint_text("name")), &format!("Coolant {} custom name", i + 1));
    }
}

/// The stated/unstated widget: the law that `None` checks nothing,
/// wearing a checkbox. Toggling on seeds a neutral 1.0 the user then
/// edits - never a 0 that reads back as unstated.
/// `name` names the value field; the checkbox is "`name` stated" (#1119).
fn opt(ui: &mut Ui, name: &str, show: impl FnOnce(&mut Ui, &mut f64, &str), v: &mut Option<f64>) {
    let mut stated = v.is_some();
    if fields::named(checkbox(ui, &mut stated, ""), &format!("{name} stated")).changed() {
        *v = if stated { Some(1.0) } else { None };
    }
    match v {
        Some(x) => show(ui, x, name),
        None => {
            list_row(ui, "unstated");
        }
    }
}

/// A harness frame that draws only this window: it installs the theme
/// (the kit window needs its fonts) on the first frame, then draws.
#[cfg(test)]
pub(crate) fn test_frame() -> impl FnMut(&mut Ui, &mut State) {
    let mut themed = false;
    move |ui, st| {
        if !themed {
            super::theme::apply(ui.ctx());
            themed = true;
        }
        window(ui.ctx(), st);
    }
}
