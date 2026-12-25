//! #6302: the choice control draws the kit's segments (or its dropdown),
//! maps a value to its option and back, and writes nothing it was not
//! asked to: a value that matches no option stays as it is, the option
//! already chosen marks nothing, a disabled option stays visible and
//! writes nothing.
//! Provenance: our own tests over the seam's choice adapter.

use egui::accesskit::Role;
use egui::Vec2;
use egui_kittest::kittest::{NodeT, Queryable};

use super::{Look, Seg, kit_segments};
use crate::egui_app::test_harness::Harness;

const PANE: Vec2 = Vec2::new(600.0, 200.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hand {
    Right,
    Left,
    Other,
}

struct Probe {
    hand: Hand,
    changes: usize,
    look: Look,
    left_off: bool,
}

impl Default for Probe {
    fn default() -> Self {
        Self { hand: Hand::Right, changes: 0, look: Look::Fill, left_off: false }
    }
}

fn harness(p: Probe) -> Harness<'static, Probe> {
    Harness::builder().with_size(PANE).build_ui_state(
        |ui, p: &mut Probe| {
            let why = p.left_off.then_some("Not with this cutter.");
            let opts = [Seg::new(Hand::Right, "Right hand"), Seg::new(Hand::Left, "Left hand").off(why)];
            let look = p.look;
            if crate::egui_app::fields::prop_row(ui, "Hand", |ui| kit_segments(ui, "Hand", &mut p.hand, &opts, look)) {
                p.changes += 1;
            }
        },
        p,
    )
}

fn chosen(h: &Harness<'_, Probe>, label: &str) -> bool {
    h.get_by_role_and_label(Role::Button, label).accesskit_node().toggled().is_some_and(|t| t == egui::accesskit::Toggled::True)
        || h.get_by_role_and_label(Role::Button, label).accesskit_node().is_selected() == Some(true)
}

/// Each option is a named button of the row, in the order given; a click on another option writes its value once.
#[test]
fn a_pick_writes_its_value_and_marks_one_change() {
    let mut h = harness(Probe::default());
    h.run();
    let right = h.get_by_role_and_label(Role::Button, "Right hand").rect();
    let left = h.get_by_role_and_label(Role::Button, "Left hand").rect();
    assert!(right.right() <= left.left() + 0.5, "the options keep the order given: {right:?} {left:?}");
    assert!(chosen(&h, "Right hand") && !chosen(&h, "Left hand"));
    h.get_by_role_and_label(Role::Button, "Left hand").click();
    h.run();
    assert_eq!((h.state().hand, h.state().changes), (Hand::Left, 1));
}

/// A click on the option already chosen changes nothing.
#[test]
fn a_click_on_the_chosen_option_changes_nothing() {
    let mut h = harness(Probe::default());
    h.run();
    h.get_by_role_and_label(Role::Button, "Right hand").click();
    h.run();
    assert_eq!((h.state().hand, h.state().changes), (Hand::Right, 0));
}

/// A value that is none of the options shows none as chosen and is never
/// written by a draw; a pick still writes the option.
#[test]
fn an_unknown_value_shows_none_chosen_and_stays_until_a_pick() {
    let mut h = harness(Probe { hand: Hand::Other, ..Probe::default() });
    h.run();
    assert!(!chosen(&h, "Right hand") && !chosen(&h, "Left hand"), "none chosen");
    assert_eq!((h.state().hand, h.state().changes), (Hand::Other, 0), "a draw writes nothing");
    h.get_by_role_and_label(Role::Button, "Right hand").click();
    h.run();
    assert_eq!((h.state().hand, h.state().changes), (Hand::Right, 1));
}

/// A disabled option stays on screen with its reason and writes nothing.
#[test]
fn a_disabled_option_stays_visible_and_writes_nothing() {
    let mut h = harness(Probe { left_off: true, ..Probe::default() });
    h.run();
    let left = h.get_by_role_and_label(Role::Button, "Left hand");
    assert!(left.accesskit_node().is_disabled(), "the option is disabled");
    left.click();
    h.run();
    assert_eq!((h.state().hand, h.state().changes), (Hand::Right, 0));
}

/// The dropdown look lists the same options, shows none for an unknown
/// value, and a pick writes the value; the disabled row writes nothing.
#[test]
fn the_dropdown_look_maps_values_the_same_way() {
    let mut h = harness(Probe { look: Look::Menu, hand: Hand::Other, ..Probe::default() });
    h.run();
    assert!(h.query_by_role_and_label(Role::Button, "Right hand").is_none(), "closed: no rows yet");
    h.get_by_role_and_label(Role::ComboBox, "Hand").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Left hand").click();
    h.run_steps(3);
    assert_eq!((h.state().hand, h.state().changes), (Hand::Left, 1));
}

/// Where the segments do not fit the room, the choice is a named
/// dropdown, not cut off.
#[test]
fn a_narrow_row_falls_back_to_a_named_dropdown() {
    let mut h = Harness::builder().with_size(Vec2::new(160.0, 120.0)).build_ui_state(
        |ui, p: &mut Probe| {
            let opts = [Seg::new(Hand::Right, "Right hand"), Seg::new(Hand::Left, "Left hand")];
            kit_segments(ui, "Hand", &mut p.hand, &opts, Look::Inline);
        },
        Probe::default(),
    );
    h.run();
    assert!(h.query_by_role_and_label(Role::ComboBox, "Hand").is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Left hand").is_none());
}

/// A line of label and segments (`choice_line`, wrapped or not) centres
/// the label on the segments, not on a shorter default row (the label sat
/// about 4 px above the segments' middle before).
#[test]
fn a_choice_line_centres_its_label_on_its_segments() {
    for wrapped in [false, true] {
        let mut h = Harness::builder().with_size(PANE).build_ui_state(
            move |ui, hand: &mut Hand| {
                super::choice_line(ui, wrapped, |ui| {
                    ui.label("Stock axis");
                    let opts = [Seg::new(Hand::Right, "Right hand"), Seg::new(Hand::Left, "Left hand")];
                    kit_segments(ui, "Stock axis", hand, &opts, Look::Inline);
                });
            },
            Hand::Right,
        );
        h.run();
        let label = h.get_by(|n| n.role() == Role::Label && (n.label().as_deref() == Some("Stock axis") || n.value().as_deref() == Some("Stock axis"))).rect();
        let seg = h.get_by_role_and_label(Role::Button, "Right hand").rect();
        assert!((label.center().y - seg.center().y).abs() <= 1.0, "wrapped={wrapped}: label {label:?} against segment {seg:?}");
    }
}

/// #7695 (review): the chosen segment reads at the body tier on every kit
/// theme. The row sets the kit's `primary` flag only where the pair the
/// widget paints for it (`on_accent` on `form_primary`) reads at the
/// floor; where it does not, the row keeps the kit's pale chosen pair
/// (`selected_ink` on `selected_bg`) until the kit picks a readable ink
/// itself (#6159). This test walks every built-in kit theme and reads the
/// pair the widget would paint for it, so a theme table that drops below
/// the floor fails here and not on a machine.
#[test]
fn the_chosen_segment_reads_at_the_body_tier_on_every_kit_theme() {
    crate::egui_app::theme_files::install();
    let themes = crate::egui_app::theme_files::kit_themes();
    assert!(themes.len() >= 24, "the kit themes are installed: {}", themes.len());
    // The default `dark` and `light` are not in that list.
    let (dark, light) = (solidcraft_theme::Tokens::dark(), solidcraft_theme::Tokens::light());
    assert!(!super::segments::primary_flag(&dark), "the blue reads 3.54:1 in dark: the pale pair stays");
    assert!(super::segments::primary_flag(&light), "light draws the blue");
    let mut blue = 0;
    let mut low = Vec::new();
    for (id, t) in [("dark", &dark), ("light", &light)].into_iter().chain(themes.iter().map(|k| (k.id.as_str(), &k.kit))) {
        let flag = super::segments::primary_flag(t);
        let (ink, fill) = if flag { (t.on_accent, t.form_primary) } else { (t.selected_ink, t.selected_bg) };
        let r = crate::egui_app::contrast::ratio(ink, fill);
        if flag { blue += 1; }
        if r < crate::egui_app::contrast::BODY {
            let pair = if flag { "blue" } else { "pale" };
            low.push(format!("{id}: {pair} {r:.2}:1"));
        }
    }
    assert!(blue > 0, "no kit theme keeps the blue - the flag would be dead");
    assert!(low.is_empty(), "kit themes whose chosen segment reads under the body tier: {low:?}");
}

/// Whether the light theme's blue is painted, at full strength or faded as
/// egui fades a disabled widget, in what `add` draws.
fn paints_blue(add: impl Fn(&mut egui::Ui) + 'static) -> bool {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            solidcraft_theme::set_dark(self.0);
        }
    }
    let _back = Back(solidcraft_theme::is_dark());
    let mut h = Harness::builder().with_size(PANE).build_ui(move |ui| {
        solidcraft_theme::set_dark(false);
        add(ui);
    });
    h.run();
    let blue = solidcraft_theme::Tokens::light().form_primary;
    let faded = h.ctx.global_style().visuals.disable(blue);
    h.output().shapes.iter().any(|c| matches!(&c.shape, egui::Shape::Rect(r) if r.fill == blue || r.fill == faded))
}

fn left_hand(ui: &mut egui::Ui, why: Option<&str>) {
    let opts = [Seg::new(Hand::Right, "Right hand"), Seg::new(Hand::Left, "Left hand").off(why)];
    kit_segments(ui, "Hand", &mut { Hand::Left }, &opts, Look::Fill);
}

/// The kit draws a disabled option in `form_dim`, 1.01:1 to 2.51:1 on the
/// blue. So a chosen option that is not available, or one in a disabled
/// row, keeps the pale pair.
#[test]
fn a_disabled_chosen_segment_is_not_painted_blue() {
    assert!(paints_blue(|ui| left_hand(ui, None)), "an available chosen option is blue in light");
    // The control: the kit's own flag paints the blue under a disabled option.
    assert!(paints_blue(|ui| {
        let config = solidcraft_ui_kit::Segments { enabled: &[true, false], primary: true, ..Default::default() };
        solidcraft_ui_kit::segmented(ui, &mut 1, &["Right hand", "Left hand"], config);
    }), "the faded blue is seen");
    assert!(!paints_blue(|ui| left_hand(ui, Some("Not with this cutter."))), "the chosen option is not available");
    assert!(!paints_blue(|ui| { ui.add_enabled_ui(false, |ui| left_hand(ui, None)); }), "the row is disabled");
}
