//! The form seam's SolidCraft adapter (#655, decisions
//! 659-solidcraft-look and 4603): the seam's checkbox, buttons,
//! dropdowns and number fields draw with SolidCraft's kit components. The
//! theme is installed once for the whole shell (`theme::apply_to` publishes
//! it to the kit), so the controls draw with the kit's own tokens as they
//! are. Names stay CamCraft's: a kit control outside a kit row reports an
//! empty label,
//! which is cleared here so the row's `labelled_by` name holds.
//! Provenance: our own adapter over SolidCraft's public kit and theme APIs
//! (MIT OR Apache-2.0 at the pinned rev; decision 655).

use egui::{Response, Ui, Vec2, WidgetText};
use solidcraft_ui_kit::Button;

use super::form::check_row_with;

pub(crate) fn solidcraft_check_row(ui: &mut Ui, label: &str, value: &mut bool) -> Response {
    check_row_with(ui, label, value, |ui, value| solidcraft_ui_kit::checkbox(ui, "", value))
}

/// A checkbox with its own caption.
pub(crate) fn kit_checkbox(ui: &mut Ui, value: &mut bool, label: impl Into<WidgetText>) -> Response {
    let label: WidgetText = label.into();
    solidcraft_ui_kit::checkbox(ui, label.text(), value)
}

/// A button: normal or small, greyed out while `enabled` is false.
pub(crate) fn kit_button(ui: &mut Ui, enabled: bool, small: bool, label: impl Into<WidgetText>) -> Response {
    let kind = if small { Button::Small } else { Button::Normal };
    ui.add_enabled_ui(enabled, |ui| solidcraft_ui_kit::button(ui, label, kind)).inner
}

/// The kit's primary button (the accent fill), greyed out while `enabled`
/// is false.
pub(crate) fn kit_primary(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    ui.add_enabled_ui(enabled, |ui| solidcraft_ui_kit::button(ui, label, Button::Primary)).inner
}

/// The kit's outlined danger button (a destructive verb), greyed out
/// while `enabled` is false.
pub(crate) fn kit_danger(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    ui.add_enabled_ui(enabled, |ui| solidcraft_ui_kit::button(ui, label, Button::DangerOutlined)).inner
}

/// The kit's dropdown at `width` over `names`.
pub(crate) fn kit_dropdown(ui: &mut Ui, id: &str, selected: &mut usize, names: &[&str], width: f32) -> Response {
    // The kit draws its arrow from the host's icon set.
    crate::egui_app::icons::ensure_kit_icons();
    let h = ui.spacing().interact_size.y;
    let r = ui
        .allocate_ui(Vec2::new(width, h), |ui| {
            // A long shown name is cut to the column; in a row's left to
            // right layout it would widen the button past the pane (#5962).
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            solidcraft_ui_kit::dropdown(ui, id, selected, names)
        })
        .inner;
    clear_empty_name(&r);
    // A name that the column cuts shows in full on hover.
    match names.get(*selected) {
        Some(name) if text_want(ui, &[name]) > r.rect.width() + 0.5 => r.on_hover_text(*name),
        _ => r,
    }
}

/// The width a dropdown needs for `texts`: `min` at least, grown to the
/// widest text plus the arrow and padding, never past the room left (#6302:
/// a long shown value is not cut).
fn fit_width(ui: &Ui, min: f32, texts: &[&str]) -> f32 {
    text_want(ui, texts).max(min).min(ui.available_width().max(min))
}

/// The width that a button shows `texts` in full: the widest text plus the
/// arrow and the padding.
fn text_want(ui: &Ui, texts: &[&str]) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let ink = ui.visuals().text_color();
    let widest = texts
        .iter()
        .map(|t| ui.painter().layout_no_wrap((*t).to_owned(), font.clone(), ink).size().x)
        .fold(0.0_f32, f32::max);
    widest + 2.0 * ui.spacing().button_padding.x + ui.spacing().icon_width + 16.0
}

/// The kit's dropdown menu (#6302) with caller-drawn rows (built only
/// while the popup is open), for a control that shows words which are not
/// one of its rows, or whose rows queue a command. It is `min_width` wide
/// and grows to fit `shown`. Keyboard and accessible names are the kit's.
pub(crate) fn kit_menu(ui: &mut Ui, id: impl egui::AsIdSalt, shown: &str, min_width: f32, rows: impl FnOnce(&mut Ui)) -> Response {
    crate::egui_app::icons::ensure_kit_icons();
    let h = ui.spacing().interact_size.y;
    let width = fit_width(ui, min_width, &[shown]);
    let r = ui.allocate_ui(Vec2::new(width, h), |ui| solidcraft_ui_kit::dropdown_menu(ui, id, shown, rows)).inner;
    clear_empty_name(&r);
    r
}

/// The kit's compact dropdown menu (#6302): as wide as `shown` needs, for a
/// toolbar row where the width is tight. Rows are drawn by the caller.
pub(crate) fn kit_menu_compact(ui: &mut Ui, id: impl egui::AsIdSalt, shown: &str, rows: impl FnOnce(&mut Ui)) -> Response {
    crate::egui_app::icons::ensure_kit_icons();
    let r = solidcraft_ui_kit::compact_dropdown_menu(ui, id, shown, rows);
    clear_empty_name(&r);
    super::shelf_popup::watch(&r);
    r
}

/// The kit's dropdown over `(value, words, hint)` rows: a pick writes
/// `value` and marks the response changed. It is `width` wide at least and
/// grows to fit its longest row. Same rows and order as the
/// `ComboBox::selectable_value` list it replaces; the hint is the row's
/// hover text.
pub(crate) fn kit_choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: impl egui::AsIdSalt,
    value: &mut T,
    rows: &[(T, String, Option<&str>)],
    width: f32,
) -> Response {
    let before = *value;
    let shown = rows.iter().find(|r| r.0 == before).map(|r| r.1.as_str()).unwrap_or("");
    let words: Vec<&str> = rows.iter().map(|r| r.1.as_str()).collect();
    let width = fit_width(ui, width, &words);
    let mut r = kit_menu(ui, id, shown, width, |ui| {
        for (v, words, hint) in rows {
            let row = ui.selectable_label(*value == *v, words);
            let row = match hint {
                Some(h) => row.on_hover_text(*h),
                None => row,
            };
            if row.clicked() {
                *value = *v;
            }
        }
    });
    if *value != before {
        r.mark_changed();
    }
    r
}

/// The kit's number field (#4603), in its form that keeps a stored value
/// outside `range` until the user edits it (`number_field_preserving`): a
/// draw never writes a value. The kit draws its own bevel and keeps an
/// untouched value exact (SolidCraft #24233); the seam's commit policy is
/// `fields::numeric`. The kit's empty row label is cleared so the seam's
/// name holds.
pub(crate) fn kit_number_field_preserving<T: egui::emath::Numeric>(
    ui: &mut Ui,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    speed: f64,
    suffix: &str,
) -> Response {
    let r = solidcraft_ui_kit::number_field_preserving(ui, value, range, speed, suffix);
    clear_empty_name(&r);
    r
}

/// Start a frame for the kit (#5268): the kit's controls publish their
/// rects and handles to `solidcraft_ui_registry` each time they draw, and
/// only `clear_handles` empties that per-thread list. The shell calls this
/// once as each frame starts, as SolidCraft's own frame loop does, so the
/// list holds one frame of entries and does not grow.
pub(crate) fn kit_frame_start() {
    solidcraft_ui_registry::clear_handles();
}

fn clear_empty_name(r: &Response) {
    r.ctx.accesskit_node_builder(r.id, |b| {
        if b.label().is_some_and(str::is_empty) {
            b.clear_label();
        }
    });
}

#[cfg(test)]
mod tests {
    use egui::{Key, Role};
    use crate::egui_app::test_harness::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::solidcraft_check_row;

    #[derive(Default)]
    struct Row {
        enabled: bool,
        value: bool,
        changes: usize,
    }

    #[test]
    fn solidcraft_checkbox_reports_changes_only_for_enabled_activations() {
        let mut h = Harness::builder().build_ui_state(
            |ui, row: &mut Row| {
                let response = ui
                    .add_enabled_ui(row.enabled, |ui| {
                        solidcraft_check_row(ui, "Climb milling", &mut row.value)
                    })
                    .inner;
                row.changes += usize::from(response.changed());
            },
            Row {
                enabled: true,
                ..Row::default()
            },
        );
        h.run();
        assert_eq!(h.state().changes, 0);

        h.get_by_role_and_label(Role::Label, "Climb milling")
            .click();
        h.run();
        assert!(h.state().value);
        assert_eq!(h.state().changes, 1);

        h.get_by_role_and_label(Role::CheckBox, "Climb milling")
            .click();
        h.run();
        assert!(!h.state().value);
        assert_eq!(h.state().changes, 2);

        h.get_by_role_and_label(Role::CheckBox, "Climb milling")
            .focus();
        h.run();
        h.key_press(Key::Space);
        h.run();
        assert!(h.state().value);
        assert_eq!(h.state().changes, 3);

        h.state_mut().enabled = false;
        h.run();
        let checkbox = h.get_by_role_and_label(Role::CheckBox, "Climb milling");
        assert!(checkbox.accesskit_node().is_disabled());
        checkbox.click();
        h.run();
        h.get_by_role_and_label(Role::Label, "Climb milling")
            .click();
        h.run();
        h.key_press(Key::Space);
        h.run();
        assert!(h.state().value);
        assert_eq!(h.state().changes, 3);
    }

    #[derive(Default)]
    struct Pick {
        enabled: bool,
        value: u8,
        changes: usize,
    }

    /// #6302: the kit dropdown over `(value, words, hint)` rows keeps the
    /// list's choices and order, a pick writes the value and marks the
    /// response changed, and a disabled dropdown writes nothing.
    #[test]
    fn kit_choice_pick_writes_the_value_and_a_disabled_one_writes_nothing() {
        let mut h = Harness::builder().build_ui_state(
            |ui, p: &mut Pick| {
                let rows = [(1_u8, "First".to_owned(), None), (2, "Second".to_owned(), Some("Hint")), (3, "Third".to_owned(), None)];
                let r = ui.add_enabled_ui(p.enabled, |ui| super::kit_choice(ui, "pick6302", &mut p.value, &rows, 120.0)).inner;
                p.changes += usize::from(r.changed());
            },
            Pick { enabled: true, value: 1, changes: 0 },
        );
        h.run();
        assert_eq!(h.state().changes, 0, "drawing writes nothing");
        h.get_by_role_and_label(Role::ComboBox, "First").click();
        h.run();
        h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some("Third")).click();
        h.run();
        assert_eq!(h.state().value, 3);
        assert_eq!(h.state().changes, 1);
        h.get_by_role_and_label(Role::ComboBox, "Third").click();
        h.run();
        h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some("Third")).click();
        h.run();
        assert_eq!(h.state().changes, 1, "picking the shown row changes nothing");
        h.state_mut().enabled = false;
        h.run();
        let combo = h.get_by_role_and_label(Role::ComboBox, "Third");
        assert!(combo.accesskit_node().is_disabled());
        combo.click();
        h.run();
        assert!(h.query_by_label("First").is_none(), "a disabled dropdown opens no list");
        assert_eq!(h.state().value, 3);
    }

    /// #6302: a dropdown is its minimum width for a short value and grows
    /// to hold a long one, so a long label ("... - not on this post") is
    /// not cut.
    #[test]
    fn kit_menu_grows_to_hold_a_long_shown_value() {
        let long = "Work offset 12 (G59.3) - not on this post, which stops at offset 6";
        let mut h = Harness::builder().with_size(egui::Vec2::new(900.0, 200.0)).build_ui_state(
            |ui, shown: &mut String| {
                super::kit_menu(ui, "menu6302", shown.as_str(), 100.0, |_| {});
            },
            "Short".to_owned(),
        );
        h.run();
        let short_w = h.get_by(|n| n.role() == Role::ComboBox).rect().width();
        assert!((100.0..160.0).contains(&short_w), "a short value keeps the minimum: {short_w}");
        *h.state_mut() = long.to_owned();
        h.run();
        let long_w = h.get_by(|n| n.role() == Role::ComboBox).rect().width();
        assert!(long_w > 350.0, "a long value is not cut: {long_w}");
    }

    /// mkinney's review of PR #5342: a theme file's colours reach the kit
    /// controls as they draw. The tokens that SolidCraft's checkbox,
    /// number field and drop-down read during the frame carry the file's
    /// field fill, ink and stroke, not SolidCraft's built-in ones.
    #[test]
    fn a_theme_file_s_colours_reach_the_kit_controls_as_they_draw() {
        use crate::egui_app::theme::{self, Tokens};

        // A theme file's colours: the classic table's, which SolidCraft's
        // own dark palette does not have.
        let classic = Tokens::CLASSIC_DARK;
        let sc = solidcraft_theme::Tokens::dark();
        assert_ne!(classic.field_bg, sc.control_fill);
        assert_ne!(classic.text, sc.text);
        assert_ne!(classic.border, sc.border);
        let mut file = Tokens::DARK;
        file.field_bg = classic.field_bg;
        file.text = classic.text;
        file.border = classic.border;
        let mut h = Harness::builder().build_ui_state(
            move |ui, seen: &mut Vec<solidcraft_theme::Tokens>| {
                seen.clear();
                theme::publish(&file);
                let (mut on, mut v, mut sel) = (false, 1.0_f64, 0_usize);
                super::kit_checkbox(ui, &mut on, "Coolant");
                seen.push(solidcraft_theme::Tokens::get());
                super::kit_number_field_preserving(ui, &mut v, 0.0..=10.0, 0.1, "mm");
                seen.push(solidcraft_theme::Tokens::get());
                super::kit_dropdown(ui, "kit-colours", &mut sel, &["Flood", "Mist"], 120.0);
                seen.push(solidcraft_theme::Tokens::get());
            },
            Vec::new(),
        );
        h.run();
        let stroke = file.visuals().widgets.inactive.bg_stroke;
        assert_eq!(h.state().len(), 3);
        for k in h.state() {
            assert_eq!(k.control_fill, file.field_bg, "checkbox fill");
            assert_eq!(k.input_fill(), file.field_bg, "number field fill");
            assert_eq!(k.control_border, stroke.color, "control stroke");
            assert_eq!(k.form_ink, file.text, "drop-down ink");
            assert_eq!(k.text, file.text);
            assert_eq!(k.border, file.border);
        }
        theme::publish(&Tokens::DARK);
    }
}
