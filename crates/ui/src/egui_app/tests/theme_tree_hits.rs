//! A tree control must not receive another row's click. Since #5952 the
//! kit Browser draws the rows: a click on one row's eye or setup radio is
//! that row's act, and only that act.

use std::collections::HashMap;

use solidcraft_ui_kit::browser::BrowserState;

use super::*;
use crate::egui_app::browser_kit::{self, Act};
use crate::egui_app::browser_tree::Leaf;

/// Three adjacent rows of `kind`; the acts of one click on the kit handle
/// `<control>:<key of row ix>`.
fn click_tree_control(kind: tree_rows::Kind, control: &str, ix: usize) -> Vec<Act> {
    let rows: Vec<_> = (0..3)
        .map(|ix| tree_rows::Row {
            label: format!("Row {ix}"),
            suffix: String::new(),
            kind,
            icon: None,
            state: None, live: None, mark: None,
            selected: false,
            hidden: false,
            depth: 1,
        })
        .collect();
    let leaves: Vec<Leaf> = (0..3).map(|ix| Leaf::Setup(format!("Row {ix}"))).collect();
    let key = browser_kit::keys(&rows, &leaves).get(ix).cloned().expect("row key");
    let mut h = Harness::builder().with_size(Vec2::new(320.0, 200.0)).build_ui_state(
        move |ui, (browser, acts): &mut (BrowserState, Vec<Act>)| {
            let (_, next) = browser_kit::show(ui, browser, &rows, &leaves, &HashMap::new(), None);
            acts.extend(next);
        },
        (BrowserState::default(), Vec::new()),
    );
    h.run_steps(2);
    let pos = solidcraft_ui_registry::handle_at(&format!("{control}:{key}")).expect("the kit publishes the control");
    h.input_mut().events.push(Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(2);
    }
    std::mem::take(&mut h.state_mut().1)
}

#[test]
fn large_tree_eye_clicks_stay_in_their_rows() {
    for ix in 0..3 {
        let acts = click_tree_control(tree_rows::Kind::Op, "eye", ix);
        assert_eq!(acts, vec![Act::Eye(ix)], "the eye click belongs to row {ix} and does not also click it");
    }
}

#[test]
fn large_tree_setup_radio_clicks_stay_in_their_rows() {
    for ix in 0..3 {
        let acts = click_tree_control(tree_rows::Kind::Setup(false), "radio", ix);
        assert_eq!(acts, vec![Act::Activate(ix)], "the radio click belongs to row {ix}");
    }
}
