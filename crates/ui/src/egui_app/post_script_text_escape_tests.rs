//! #8224: the text options of a post script on the Post page (one line, and
//! the many-line start and end lines) commit when the field is left. Escape
//! also takes the focus away; it drops the typed text and keeps the value.
//! Tab and a click elsewhere still commit.
//! Provenance: our own keyboard tests over our own property grid.

use std::collections::BTreeMap;

use camcraft_app::post::options::{DeclaredOption, OptionKind, OptionValue};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, Vec2};
use egui_kittest::kittest::{NodeT, Queryable};

use crate::egui_app::test_harness::Harness;

type Values = (BTreeMap<String, OptionValue>, usize);

fn option(key: &str, title: &str) -> DeclaredOption {
    let default = OptionValue::Str("as declared".into());
    DeclaredOption { key: key.into(), title: title.into(), description: String::new(), group: String::new(), kind: OptionKind::String, default }
}

/// The Post page's grid (draft text, committed when left) over one
/// one-line and one many-line option, and a button to click away to.
fn grid() -> Harness<'static, Values> {
    let schema = vec![option("partName", "Part name"), option("programStartLines", "Start lines")];
    let values: BTreeMap<String, OptionValue> = schema.iter().map(|o| (o.key.clone(), OptionValue::Str("kept".into()))).collect();
    let mut h = Harness::builder().with_size(Vec2::new(600.0, 400.0)).build_ui_state(
        move |ui, p: &mut Values| {
            let mut reset = false;
            if super::post_script_options::render_draft(ui, "post_page", &schema, &mut p.0, false, false, &mut reset) {
                p.1 += 1;
            }
            let _ = ui.button("Elsewhere");
        },
        (values, 0),
    );
    h.run();
    h
}

fn key(h: &mut Harness<'static, Values>, k: Key) {
    h.input_mut().events.push(Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
}

/// The text field of `title`: one line, or many for the start and end lines.
fn role(title: &str) -> Role {
    if title == "Start lines" { Role::MultilineTextInput } else { Role::TextInput }
}

/// Click the field of `title` and type `text` after the shown value.
fn type_in(h: &mut Harness<'static, Values>, title: &str, text: &str) {
    h.get_by_role_and_label(role(title), title).click();
    h.run_steps(2);
    h.get_by_role_and_label(role(title), title).type_text(text);
    h.run_steps(2);
}

fn value(h: &Harness<'static, Values>, key: &str) -> Option<OptionValue> {
    h.state().0.get(key).cloned()
}

#[test]
fn escape_drops_the_typed_text_of_a_text_option() {
    for (key_name, title) in [("partName", "Part name"), ("programStartLines", "Start lines")] {
        let mut h = grid();
        type_in(&mut h, title, " and cancelled");
        key(&mut h, Key::Escape);
        assert_eq!(value(&h, key_name), Some(OptionValue::Str("kept".into())), "{title}: the value stays");
        assert_eq!(h.state().1, 0, "{title}: no change reported");
        let shown = h.get_by_role_and_label(role(title), title).accesskit_node().value();
        assert_eq!(shown.as_deref(), Some("kept"), "{title}: the field shows the kept value again");
    }
}

/// Tab (one line) and a click elsewhere (both) still commit the typed text.
#[test]
fn tab_and_a_click_elsewhere_still_commit() {
    let mut h = grid();
    type_in(&mut h, "Part name", "X");
    key(&mut h, Key::Tab);
    assert_eq!(value(&h, "partName"), Some(OptionValue::Str("keptX".into())), "Tab commits");
    for (key_name, title) in [("partName", "Part name"), ("programStartLines", "Start lines")] {
        let mut h = grid();
        type_in(&mut h, title, "Y");
        h.get_by_label("Elsewhere").click();
        h.run_steps(3);
        assert_eq!(value(&h, key_name), Some(OptionValue::Str("keptY".into())), "{title}: a click elsewhere commits");
        assert_eq!(h.state().1, 1, "{title}: one change reported");
    }
}
