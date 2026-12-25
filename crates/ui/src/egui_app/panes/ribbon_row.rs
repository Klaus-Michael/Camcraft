//! The ribbon's buttons through the SolidCraft kit's ribbon row
//! (`solidcraft_ui_kit::ribbon::show`, MIT OR Apache-2.0, #5889): groups in,
//! the kit's row with names under the icons, and its actions mapped to our
//! commands; our own design notes. The button glyphs are the bundled PNGs,
//! painted at the kit's icon place.

use std::borrow::Cow;

use egui::{Rect, Ui, Vec2};
use solidcraft_ui_kit::ribbon as kit;

use crate::state::State;

use crate::egui_app::icons::IconSet;
use crate::egui_app::painted::UV_FULL;
use crate::egui_app::theme::Tokens;

use super::cmd::{Cmd, Group, MORE_DOOR, access_name, text_of, tip_of};
use super::gates::{enabled, follow_gate, icon_of, toggled};
use super::ribbon_ids::id_of;
use super::ribbon_layout::Cell;
use super::ribbon_menus::{MenuKey, act, generate_menu, open_fixed, overflow_item};

/// The kit's icon side, and its centre below a button's top.
pub(in crate::egui_app) const ICON_PX: f32 = 26.0;
const ICON_TOP: f32 = 16.0;
/// The room of the arrow beside the word of More and of Generate.
const ARROW_W: f32 = 14.0;
/// The menu half of the Generate button: its key and its AccessKit name.
const GENERATE_KEY: &str = "generate";
pub(in crate::egui_app) const GENERATE_MENU_NAME: &str = "Generate menu";

/// The commands that announce on or off (AccessKit `selected`): effects
/// the user switches, not doors.
fn checkable(c: Cmd) -> bool {
    matches!(c, Cmd::Simulate)
}

/// One group as the row placed it.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::egui_app) struct GroupDrawn {
    pub title: &'static str,
    pub key: MenuKey,
    /// Every command of the group: the rows of its menu.
    pub cmds: Vec<Cmd>,
    /// The group and its label (its menu button); `None` in the » menu.
    pub rect: Option<Rect>,
    pub label: Option<Rect>,
    /// The group's "More" button, when it is drawn, and the rows of its
    /// list: the commands that have no button in the row.
    pub more: Option<Rect>,
    pub rest: Vec<Cmd>,
    /// Buttons drawn.
    pub shown: usize,
}

/// The row drawn this frame: the buttons (`cells`), the groups, and whether
/// some group is in the » menu.
#[derive(Clone, Debug, Default)]
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::egui_app) struct RowDrawn {
    pub cells: Vec<Cell>,
    pub groups: Vec<GroupDrawn>,
    pub more: bool,
}

impl RowDrawn {
    /// The group of `key`, if its label is drawn.
    pub(in crate::egui_app) fn group_of(&self, key: MenuKey) -> Option<&GroupDrawn> {
        self.groups.iter().find(|g| g.key == key && g.label.is_some())
    }
}

pub(super) fn key_of(g: &Group) -> MenuKey {
    g.section.map_or(MenuKey::Fixed(g.title), MenuKey::Section)
}

pub(in crate::egui_app) const KIT_HANDLES: kit::Handles<'static> = kit::Handles {
    button: &["camcraft:ribbon:"],
    button_rect: "camcraft:ribbon:rect:",
    split: "camcraft:ribbon:split:",
    cell: &["camcraft:ribbon:cell:"],
    collapsed: "camcraft:ribbon:collapsed:",
    section: "camcraft:ribbon:section:",
    section_target: "camcraft:ribbon:section_target:",
    group: "camcraft:ribbon:group:",
    running: "camcraft:ribbon:running:",
    reveal: "camcraft:ribbon:reveal",
    more: "camcraft:ribbon:more",
    more_row: "camcraft:ribbon:more:",
    collapsed_count: "camcraft:ribbon:collapsed_count",
    more_count: "camcraft:ribbon:more_count",
    trimmed_count: "camcraft:ribbon:trimmed_count",
    drag: "camcraft:ribbon:drag",
    drag_remove: "camcraft:ribbon:drag_remove",
};

/// The AccessKit name of a group's label (its menu button; the app bar
/// has the "<name> menu" buttons).
pub(in crate::egui_app) fn group_name(title: &str) -> String {
    format!("{title} group")
}

/// The natural width of a command's button: the kit's, with the room of the
/// arrow where the button opens a menu.
pub(super) fn width_of(painter: &egui::Painter, c: Cmd) -> f32 {
    let w = kit::button_width(painter, &text_of(c));
    if matches!(c, Cmd::More(_) | Cmd::Run) { w + ARROW_W } else { w }
}

/// The caption of `g` and the least width of a group that shows it whole. A
/// long setup name is cut with "…"; its machine kind never is.
fn caption(painter: &egui::Painter, g: &Group) -> (Cow<'static, str>, f32) {
    /// The most of a setup's name that the caption shows.
    const NAME_CHARS: usize = 18;
    let Some((name, tail)) = &g.caption else { return (Cow::Borrowed(g.title), 0.0) };
    let text = if name.chars().count() > NAME_CHARS {
        format!("{}\u{2026}{tail}", name.chars().take(NAME_CHARS).collect::<String>().trim_end())
    } else {
        format!("{name}{tail}")
    };
    let kt = solidcraft_theme::Tokens::get();
    let w = painter.layout_no_wrap(text.clone(), egui::FontId::proportional(kt.font_caption), kt.text_dim).size().x;
    // The label's inset (4) at each side, and its arrow.
    (Cow::Owned(text), w + 8.0 + 2.0 * ARROW_W)
}

/// The button widths of `g`, wide enough together for its caption.
pub(super) fn widths_of(painter: &egui::Painter, g: &Group) -> Vec<f32> {
    let mut widths: Vec<f32> = g.cells.iter().map(|c| width_of(painter, *c)).collect();
    let short = caption(painter, g).1 - kit::panel_width(&widths);
    if short > 0.0 {
        let each = short / widths.len().max(1) as f32;
        widths.iter_mut().for_each(|w| *w += each);
    }
    widths
}

/// Draw `plan` in `rect` with the kit row, run what was chosen, and report
/// where everything went.
pub(in crate::egui_app) fn row(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>, base: egui::Id, rect: Rect, plan: &[Group]) -> RowDrawn {
    let accent = super::mode_button::accent();
    let open_fixed_title = open_fixed(ui, base);
    // Fixed commands borrow the table's strings. Only registry commands
    // need dynamic ids and captions. The accessible name can borrow either.
    let labels_for = |c: &Cmd| -> (Cow<'static, str>, Cow<'static, str>) {
        match super::table::row_of(*c) {
            Some(row) => (Cow::Borrowed(row.id), Cow::Borrowed(row.label)),
            None => (Cow::Owned(id_of(*c)), Cow::Owned(text_of(*c))),
        }
    };
    let name_for = |c: Cmd, text: &str| -> String {
        match c {
            Cmd::More(s) => format!("More {} operations", crate::ribbon_tabs::section_word(s)),
            _ => access_name(c).unwrap_or(text).to_owned(),
        }
    };
    let painter = ui.painter().clone();
    let strings: Vec<Vec<_>> = plan
        .iter()
        .map(|g| {
            let named = |c: &Cmd| {
                let (id, text) = labels_for(c);
                let name = name_for(*c, &text);
                (id, text, name)
            };
            g.cells.iter().map(named).collect()
        })
        .collect();
    let captions: Vec<_> = plan.iter().map(|g| caption(&painter, g).0).collect();
    let groups: Vec<kit::Group<'_>> = plan
        .iter()
        .enumerate()
        .map(|(gi, g)| {
            let widths = widths_of(&painter, g);
            let buttons = g
                .cells
                .iter()
                .zip(&strings[gi])
                .zip(widths)
                .map(|((c, (id, text, name)), width)| kit::Button {
                    id,
                    run: id,
                    label: text,
                    name,
                    // The PNG glyph is painted after the row.
                    icon: "",
                    size: kit::ButtonSize { width, min_width: kit::BUTTON_MIN_WIDTH.min(width) },
                    enabled: enabled(*c, state),
                    planned: false,
                    pressed: !checkable(*c) && toggled(*c, state),
                    exit: false,
                    split: (*c == Cmd::Run).then_some(kit::Split { key: GENERATE_KEY, title: text, name: GENERATE_MENU_NAME }),
                    app_paints: checkable(*c),
                    covers: &[],
                })
                .collect();
            let open = match key_of(g) {
                MenuKey::Section(s) => state.ribbon_more == Some(s),
                MenuKey::Fixed(t) => open_fixed_title == Some(t),
            };
            kit::Group {
                key: g.title,
                name: g.title,
                label: &captions[gi],
                tip: g.title,
                buttons,
                cells: Vec::new(),
                commands: strings[gi].iter().map(|(id, ..)| id.as_ref()).collect(),
                icon: None,
                enabled: true,
                open,
                running: None,
                more: Vec::new(),
            }
        })
        .collect();
    let row = kit::Row {
        groups,
        labels: true,
        small_icons: false,
        accent,
        exit: false,
        reveal: None,
        more_tip: "More groups",
        handles: KIT_HANDLES,
    };
    // The kit asks for a group's rows only when the overflow menu is open.
    let out = kit::show(ui, &row, rect, &mut |gi| Some(plan.get(gi)?.menu.iter().map(|c| overflow_item(*c, state)).collect()));
    drop(row);
    let mut drawn = RowDrawn::default();
    let mut deferred = Vec::new();
    for b in out.buttons {
        let Some(c) = plan.get(b.group).and_then(|g| g.cells.get(b.index)).copied() else {
            diag_warn!("ribbon: the kit drew a button the plan does not hold");
            continue;
        };
        let en = enabled(c, state);
        if matches!(c, Cmd::More(_)) {
            paint_more(ui, pal, b.whole);
        } else {
            paint_glyph(ui, pal, icons, c, b.whole, en);
        }
        // A dark Create button that is clicked answers (gate_note): the
        // kit runs nothing for a disabled button.
        if b.response.clicked() && !en && matches!(c, Cmd::Create(_)) {
            follow_gate(c, state);
        }
        let tip = tip_of(c, state);
        ui.ctx().accesskit_node_builder(b.response.id, |n| n.set_description(tip.as_str()));
        if let Some(d) = b.deferred {
            let look = kit::DeferredLook {
                id: id_of(c),
                selected: toggled(c, state),
                kept: false,
                running: false,
                focus_ring: true,
                label: Some(text_of(c)),
                enabled: en,
                name: name_for(c, &text_of(c)),
                checkable: true,
                accent,
            };
            deferred.push((d, look));
        }
        // The kit gates the action but keeps the response hoverable.
        b.response.on_hover_ui(|ui| { ui.label(tip.as_str()); });
        if let Some(half) = b.split {
            generate_menu(ui, state, &half);
        }
        drawn.cells.push(Cell { cmd: c, rect: b.whole });
    }
    kit::paint_deferred(ui, deferred, "camcraft:ribbon");
    for (gi, g) in plan.iter().enumerate() {
        let placed = out.groups.iter().find(|o| o.group == gi);
        if let Some(o) = placed {
            let name = group_name(g.title);
            o.label_response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        } else {
            drawn.more = true;
        }
        let more = drawn.cells.iter().find(|c| g.section.is_some_and(|s| c.cmd == Cmd::More(s))).map(|c| c.rect);
        drawn.groups.push(GroupDrawn {
            title: g.title,
            key: key_of(g),
            cmds: g.menu.clone(),
            rest: g.menu.iter().copied().filter(|c| !drawn.cells.iter().any(|x| x.cmd == *c)).collect(),
            rect: placed.map(|o| o.rect),
            label: placed.map(|o| o.label),
            more,
            shown: placed.map_or(0, |o| o.buttons),
        });
    }
    act(ui, state, base, plan, &drawn, out.actions);
    drawn
}

/// The bundled PNG glyph at the kit's icon place (#5889): 26 points, its
/// centre 16 below the button's top.
fn paint_glyph(ui: &Ui, pal: &Tokens, icons: Option<&IconSet>, c: Cmd, whole: Rect, en: bool) {
    let Some(tex) = icon_of(c).and_then(|i| icons.and_then(|s| s.texture(i))) else {
        return;
    };
    let r = Rect::from_center_size(egui::Pos2::new(whole.center().x, whole.top() + ICON_TOP), Vec2::splat(ICON_PX));
    let ink = if en { pal.ribbon_ink } else { pal.ribbon_ink.gamma_multiply(0.35) };
    ui.painter().image(tex.id(), r, UV_FULL, ink);
}

/// The "More" button's three dots, and the kit's arrow after its word.
fn paint_more(ui: &Ui, pal: &Tokens, whole: Rect) {
    let p = ui.painter();
    let at = egui::Pos2::new(whole.center().x, whole.top() + ICON_TOP);
    for dx in [-6.0, 0.0, 6.0] {
        p.circle_filled(at + Vec2::new(dx, 0.0), 1.5, pal.ribbon_ink);
    }
    let kt = solidcraft_theme::Tokens::get();
    let word = kit::button_galley(p, MORE_DOOR, whole.width(), kt.text).size();
    let y = kit::label_top(whole, word.y) + word.y / 2.0;
    kit::dropdown_arrow(p, egui::Pos2::new(whole.center().x + word.x / 2.0 + 7.0, y), kt.text_dim);
}
