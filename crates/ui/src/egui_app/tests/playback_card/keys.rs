//! The keyboard seek of the playback card's timeline (#5506).
//! Provenance: our own regression tests; nothing from vendor material.

use egui::accesskit::Role;

use super::*;

#[test]
fn the_arrow_keys_seek_the_focused_bar() {
    let mut h = line(10.0);
    h.run();
    h.get_by_role_and_label(Role::Slider, SCRUB_NAME).focus();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!((h.state().sim.t - 11.0).abs() < 1e-9, "Right moves one second, got {}", h.state().sim.t);
    h.key_press(egui::Key::ArrowLeft);
    h.key_press(egui::Key::ArrowLeft);
    h.run();
    assert!((h.state().sim.t - 9.0).abs() < 1e-9, "Left moves back, got {}", h.state().sim.t);
}

#[test]
fn a_keyboard_seek_stays_inside_the_program_and_is_held_with_the_stock_removal() {
    assert_eq!(timeline::seek_by(0.0, -5.0, 100.0), 0.0);
    assert_eq!(timeline::seek_by(99.5, 10.0, 100.0), 100.0);
    assert_eq!(timeline::seek_by(f64::NAN, 1.0, 100.0), 1.0);
    assert_eq!(timeline::seek_by(5.0, 1.0, -3.0), 0.0);
    assert_eq!(timeline::key_seek(|m, k| m == egui::Modifiers::SHIFT && k == egui::Key::ArrowRight), 10.0);
    assert_eq!(timeline::key_seek(|_, _| false), 0.0);
    // Held: the stock removal is calculated; the playhead stays.
    let sc = three();
    let starts = OpStarts::of(&sc);
    let mut h = Harness::builder().with_size(Vec2::new(600.0, 60.0)).build_ui_state(
        |ui, l: &mut Line| {
            let pal = crate::egui_app::theme::current();
            let bar = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::new(560.0, 6.0));
            let names = egui::Rect::from_min_size(egui::pos2(20.0, 32.0), Vec2::new(560.0, 16.0));
            timeline::draw(ui, Rows { bar, names, show_names: true, tools: &crate::egui_app::playback_card::tools::NO_TOOLS }, &mut l.sim, &l.sc, &l.starts, true, &pal);
        },
        Line { sim: Sim { t: 10.0, playing: false, speed: 1.0 }, sc, starts },
    );
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(h.state().sim.t, 10.0, "a held playhead does not seek");
}

#[test]
fn an_assistive_set_value_seeks_the_bar_and_the_bounds_are_published() {
    let mut h = line(10.0);
    h.run();
    let total = three().total;
    assert!(total > 12.0, "the program is longer than 12 s");
    let bar = h.get_by_role_and_label(Role::Slider, SCRUB_NAME);
    bar.set_value_accesskit(12.0);
    h.run();
    assert!((h.state().sim.t - 12.0).abs() < 1e-9, "SetValue moves the playhead, got {}", h.state().sim.t);
    let bar = h.get_by_role_and_label(Role::Slider, SCRUB_NAME);
    assert_eq!(bar.accesskit_node().min_numeric_value(), Some(0.0));
    assert!((bar.accesskit_node().max_numeric_value().unwrap_or(0.0) - total).abs() < 1e-9);
    bar.increment_accesskit();
    h.run();
    assert!((h.state().sim.t - 13.0).abs() < 1e-9, "Increment moves one second");
    h.get_by_role_and_label(Role::Slider, SCRUB_NAME).set_value_accesskit(1.0e9);
    h.run();
    assert!((h.state().sim.t - total).abs() < 1e-9, "a value past the end clamps");
}

#[test]
fn an_assistive_request_is_pure_and_ignored_while_held() {
    use egui::accesskit::Action::{Decrement, Increment, SetValue};
    assert_eq!(timeline::assist_seek(5.0, 20.0, &[]), None);
    assert_eq!(timeline::assist_seek(5.0, 20.0, &[(SetValue, Some(f64::NAN))]), None);
    assert_eq!(timeline::assist_seek(5.0, 20.0, &[(SetValue, Some(3.0)), (SetValue, Some(8.0))]), Some(8.0));
    assert_eq!(timeline::assist_seek(5.0, 20.0, &[(Increment, None), (Increment, None), (Decrement, None)]), Some(6.0));
    assert_eq!(timeline::assist_seek(0.0, 20.0, &[(Decrement, None)]), Some(0.0));
    let sc = three();
    let starts = OpStarts::of(&sc);
    let mut h = Harness::builder().with_size(Vec2::new(600.0, 60.0)).build_ui_state(
        |ui, l: &mut Line| {
            let pal = crate::egui_app::theme::current();
            let bar = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::new(560.0, 6.0));
            let names = egui::Rect::from_min_size(egui::pos2(20.0, 32.0), Vec2::new(560.0, 16.0));
            timeline::draw(ui, Rows { bar, names, show_names: true, tools: &crate::egui_app::playback_card::tools::NO_TOOLS }, &mut l.sim, &l.sc, &l.starts, true, &pal);
        },
        Line { sim: Sim { t: 10.0, playing: false, speed: 1.0 }, sc, starts },
    );
    h.run();
    h.get_by_role_and_label(Role::Slider, SCRUB_NAME).set_value_accesskit(12.0);
    h.run();
    assert_eq!(h.state().sim.t, 10.0, "a held playhead does not take an assistive seek");
}
