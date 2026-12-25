//! Unit tests of the held value (#6137): the pure arms of `apply`, the state line and
//! the base row. Provenance: our own tests; no HSMWorks material.

use super::*;

const NO: Limits = Limits { max_rpm: None, max_feed: None, max_chip_load: None };

fn done(o: Outcome) -> (f64, Option<f64>) {
    match o {
        Outcome::Done { feed, chip_load } => (feed, chip_load),
        Outcome::Refused(w) => panic!("refused: {w}"),
    }
}

#[test]
fn chip_load_held_gives_120_then_60_mm_per_min() {
    // 1000 rpm, 4 teeth, 0.03 mm/tooth is 120 mm/min.
    let (f, fz) = done(apply(Held::ChipLoad, (1000.0, 120.0, Some(4)), 1000.0, Some(4), NO));
    assert!((f - 120.0).abs() < 1e-9 && (fz.unwrap_or(0.0) - 0.03).abs() < 1e-12, "{f}");
    // 2 teeth at the same chip load: 60 mm/min.
    let (f, fz) = done(apply(Held::ChipLoad, (1000.0, 120.0, Some(4)), 1000.0, Some(2), NO));
    assert!((f - 60.0).abs() < 1e-9 && (fz.unwrap_or(0.0) - 0.03).abs() < 1e-12, "{f}");
}

#[test]
fn feed_held_at_2000_rpm_gives_a_chip_load_of_0_015() {
    let (f, fz) = done(apply(Held::Feed, (1000.0, 120.0, Some(4)), 2000.0, Some(4), NO));
    assert_eq!(f, 120.0, "the held feed is not touched");
    assert!((fz.unwrap_or(0.0) - 0.015).abs() < 1e-12, "{fz:?}");
}

#[test]
fn a_value_outside_a_limit_is_refused_by_name_not_clamped() {
    let lim = Limits { max_rpm: Some(12_000.0), max_feed: Some(500.0), max_chip_load: None };
    let o = apply(Held::Feed, (1000.0, 120.0, Some(4)), 20_000.0, Some(4), lim);
    assert!(matches!(&o, Outcome::Refused(w) if w.contains("Spindle rpm") && w.contains("limit")), "{o:?}");
    let o = apply(Held::ChipLoad, (1000.0, 120.0, Some(4)), 8000.0, Some(4), lim);
    assert!(matches!(&o, Outcome::Refused(w) if w.contains("Feed") && w.contains("limit")), "{o:?}");
    let lim = Limits { max_chip_load: Some(0.02), ..NO };
    let o = apply(Held::Feed, (1000.0, 120.0, Some(4)), 1000.0, Some(2), lim);
    assert!(matches!(&o, Outcome::Refused(w) if w.contains("Chip load")), "{o:?}");
}

#[test]
fn a_hold_that_cannot_derive_is_refused_never_swapped() {
    let b = (1000.0, 120.0, Some(4));
    assert!(matches!(apply(Held::ChipLoad, b, 1000.0, None, NO), Outcome::Refused(w) if w.contains("flute count")));
    assert!(matches!(apply(Held::ChipLoad, b, 0.0, Some(4), NO), Outcome::Refused(w) if w.contains("rpm")));
    assert!(matches!(apply(Held::ChipLoad, (0.0, 120.0, Some(4)), 500.0, Some(4), NO), Outcome::Refused(w) if w.contains("before the edit")));
    assert!(matches!(apply(Held::Feed, b, f64::NAN, Some(4), NO), Outcome::Refused(_)));
    assert!(matches!(apply(Held::Feed, b, -5.0, Some(4), NO), Outcome::Refused(_)));
}

#[test]
fn a_flute_edit_of_a_row_with_no_chip_load_states_the_count_and_keeps_the_feed() {
    // Flutes were not stated: Hold chip load has nothing to hold, the count is set.
    let o = apply(Held::ChipLoad, (1000.0, 120.0, None), 1000.0, Some(4), NO);
    assert_eq!(done(o), (120.0, Some(0.03)));
    // A row at rpm 0 keeps its feed through a flute edit.
    let o = apply(Held::ChipLoad, (0.0, 120.0, Some(4)), 0.0, Some(2), NO);
    assert_eq!(done(o), (120.0, None));
    // An rpm edit of such a row stays refused, by name.
    let o = apply(Held::ChipLoad, (1000.0, 120.0, None), 500.0, Some(4), NO);
    assert!(matches!(o, Outcome::Refused(w) if w.contains("before the edit")));
}

#[test]
fn the_plain_rule_is_static_text_for_each_choice() {
    for h in [Held::Feed, Held::ChipLoad] {
        assert!(std::ptr::eq(rule(h), rule(h)), "one static text, no copy");
    }
    assert_ne!(rule(Held::Feed), rule(Held::ChipLoad));
}

#[test]
fn the_line_names_the_held_and_the_derived_value() {
    let l = line(Held::Feed, 120.0, Some(0.015), Unit::Millimeters);
    assert!(l.starts_with("Feed 120") && l.contains("held") && l.contains("0.0150"), "{l}");
    let l = line(Held::ChipLoad, 60.0, Some(0.03), Unit::Millimeters);
    assert!(l.starts_with("Chip load held") && l.contains("feed derived: 60"), "{l}");
}

/// The draft with a base rpm that was edited to `after`, run through `held_base` for `choice`.
fn base_edit(choice: Held, after: f64) -> (ToolUi, Option<String>) {
    let ctx = egui::Context::default();
    let mut t = ToolUi { name: "T".to_owned(), rpm: 8000.0, feed: 1200.0, flutes: Some(3), ..ToolUi::default() };
    let mut said = None;
    let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
        set_held(ui, choice);
        let before = (t.rpm, t.feed);
        t.rpm = after;
        held_base(ui, before, &mut t, Unit::Millimeters, NO);
        said = ui.data(|d| d.get_temp::<Notice>(notice_id())).map(|n| n.text.to_string());
    });
    full.textures_delta.clear();
    (t, said)
}

/// A drag cannot make a base rpm that is not a number, so this calls `held_base` itself.
#[test]
fn a_base_rpm_that_is_nan_or_infinite_is_refused_by_name_and_put_back() {
    for choice in [Held::Feed, Held::ChipLoad] {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let (t, said) = base_edit(choice, bad);
            assert_eq!((t.rpm, t.feed), (8000.0, 1200.0), "{choice:?} {bad}: the edit is put back, nothing is written");
            let said = said.unwrap_or_default();
            assert!(said.starts_with("Refused:") && said.to_lowercase().contains("rpm"), "{choice:?} {bad}: {said}");
        }
    }
    let (t, said) = base_edit(Held::ChipLoad, 4000.0);
    assert!(t.rpm == 4000.0 && (t.feed - 600.0).abs() < 1e-9, "a finite edit keeps the chip load: {} {}", t.rpm, t.feed);
    assert!(said.unwrap_or_default().starts_with("Chip load held"));
}

fn builds_over(frames: usize, t: &ToolUi, ctx: &egui::Context) -> Vec<Arc<ToolKey>> {
    let mut seen = Vec::new();
    for _ in 0..frames {
        let mut full = ctx.run_ui(egui::RawInput::default(), |ui| seen.push(owner(ui, t)));
        full.textures_delta.clear();
    }
    seen
}

#[test]
fn the_tool_identity_is_built_when_the_tool_changes_and_not_while_idle() {
    OWNER_BUILDS.with(|c| c.set(0));
    let ctx = egui::Context::default();
    let mut t = ToolUi { name: "A".to_owned(), number: 3, ..ToolUi::default() };
    let seen = builds_over(30, &t, &ctx);
    assert_eq!(OWNER_BUILDS.with(std::cell::Cell::get), 1, "30 idle frames build the identity once");
    assert!(seen.iter().all(|o| Arc::ptr_eq(o, &seen[0])), "every frame shares that one value");
    t.name = "B".to_owned();
    builds_over(5, &t, &ctx);
    t.number = 4;
    builds_over(5, &t, &ctx);
    t.exists = !t.exists;
    builds_over(5, &t, &ctx);
    assert_eq!(OWNER_BUILDS.with(std::cell::Cell::get), 4, "a new name, number or existence builds it once each");
}

/// #6137 slice 1: the draft tool's stated maximum chip load reaches `apply`
/// through `limits_of`, the one reading the tab draws with.
#[test]
fn the_tools_stated_chip_load_reaches_the_held_edit() {
    let world = flecs_ecs::prelude::World::new();
    let t = ToolUi { max_chip_load: Some(0.05), ..ToolUi::default() };
    assert_eq!(limits_of(&world, &t).max_chip_load, Some(0.05));
    let none = ToolUi { max_chip_load: None, ..ToolUi::default() };
    assert_eq!(limits_of(&world, &none).max_chip_load, None, "an absent limit checks nothing");
}

/// #6137 slice 1, hostile: at a stated 0.05 mm/tooth a held feed that gives
/// 0.0500001 is refused by name and never clamped; 0.05 itself stands; no
/// limit lets both through.
#[test]
fn a_chip_load_over_the_tools_limit_is_refused_and_the_limit_itself_stands() {
    let lim = NO.with_tool_chip_load(Some(0.05));
    // 1000 rpm, 4 teeth: fz = F / 4000.
    let over = 0.050_000_1 * 4000.0;
    let o = apply(Held::Feed, (1000.0, over, Some(4)), 1000.0, Some(4), lim);
    assert!(matches!(&o, Outcome::Refused(w) if w.contains("Chip load") && w.contains("limit")), "{o:?}");
    let (f, fz) = done(apply(Held::Feed, (1000.0, 200.0, Some(4)), 1000.0, Some(4), lim));
    assert_eq!((f, fz), (200.0, Some(0.05)), "the limit itself is allowed");
    let (f, _) = done(apply(Held::Feed, (1000.0, over, Some(4)), 1000.0, Some(4), NO));
    assert_eq!(f, over, "no limit checks nothing");
}

/// #6137 slice 1: the row's reading - 0 states none, an inch value is
/// converted without the micron snap (0.0003 in is 0.00762 mm).
#[test]
fn the_rows_value_states_the_limit_in_mm_and_zero_states_none() {
    use super::super::recipes_speeds::fz_metric;
    use super::super::recipes_tab::max_chip_load_of;
    assert_eq!(max_chip_load_of(fz_metric(0.0, Unit::Inches)), None);
    let mm = max_chip_load_of(fz_metric(0.0003, Unit::Inches)).unwrap_or(0.0);
    assert!((mm - 0.007_62).abs() < 1e-12, "{mm}");
    assert_eq!(max_chip_load_of(fz_metric(0.05, Unit::Millimeters)), Some(0.05));
}
