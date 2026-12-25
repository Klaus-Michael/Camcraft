//! #5889, flow slice 21: the ribbon's one labelled row in the SolidCraft
//! kit's ribbon row. The reach of every command at every size (#5493's
//! acceptance: directly, through its group's menu or "»"), the fit at the
//! design's window sizes, whole names, one label size, and the PNG bridge's
//! empty kit icon.
//! Gate map: covers ui::egui_app::panes::ribbon_row, ui::egui_app::panes::ribbon_fit, ui::egui_app::panes::ribbon_strip, ui::egui_app::panes::ribbon_menus, ui::egui_app::panes::section_drop.
//! Provenance: our own structural tests over our own egui ribbon; no HSMWorks material.

use camcraft_app::machine::Kind;
use egui::accesskit::Role;
use egui::{Rect, Shape, TextureId};
use egui_kittest::kittest::NodeT;
use solidcraft_ui_kit::ribbon as kit;

use camcraft_app::operation::Section;

use super::panes::Cmd;
use super::*;

#[path = "ribbon_kit_row/menus.rs"]
mod menus;
mod regenerate;

/// The row the last frame drew.
pub(super) fn drawn(h: &Harness<'static, ShellUi>) -> panes::RowDrawn {
    h.ctx
        .data(|d| d.get_temp::<panes::RowDrawn>(egui::Id::unique(panes::DRAWN_KEY)))
        .expect("the ribbon drew its row")
}

/// The rows of the group menu the last frame drew.
pub(super) fn drop_rows(h: &Harness<'static, ShellUi>) -> Vec<(Cmd, Rect)> {
    h.ctx
        .data(|d| d.get_temp::<Vec<(Cmd, Rect)>>(egui::Id::unique(panes::DROP_KEY)))
        .expect("a group menu is open")
}

/// Click `row` in the menu of the Run group.
pub(super) fn pick_run(h: &mut Harness<'static, ShellUi>, row: &str) {
    h.get_by_role_and_label(Role::Button, &panes::group_name("Run")).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::MenuItem, row).click();
    h.run_steps(2);
}

/// A shell `w` x `h` points on a machine of `kind`.
pub(super) fn shell_on(w: f32, h: f32, kind: Kind) -> Harness<'static, ShellUi> {
    let mut hs = Harness::builder().with_size(Vec2::new(w, h)).build_ui_state(frame, ShellUi::seeded());
    hs.run();
    if kind != Kind::Mill {
        crate::machine_modes::set_machine_mode(&mut hs.state_mut().state, kind);
        // #5489: the seed has operations, so the switch asks first.
        crate::machine_modes::resolve_machine_mode(&mut hs.state_mut().state, true);
        hs.run_steps(3);
    }
    hs
}

/// Every text shape of the last frame: text, top-left, font size.
fn texts(h: &Harness<'static, ShellUi>) -> Vec<(String, egui::Pos2, f32)> {
    fn walk(shape: &Shape, out: &mut Vec<(String, egui::Pos2, f32)>) {
        match shape {
            Shape::Text(t) => {
                let size = t.galley.job.sections.first().map_or(0.0, |s| s.format.font_id.size);
                out.push((t.galley.text().to_owned(), t.pos, size));
            }
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &h.output().shapes {
        walk(&s.shape, &mut out);
    }
    out
}

/// The commands of `row` that are reachable: drawn as a button, in the
/// menu of a group whose label is drawn, or in the » menu.
fn unreachable(h: &Harness<'static, ShellUi>, row: &panes::RowDrawn) -> Vec<Cmd> {
    let more = h.query_all_by_role_and_label(Role::Button, "\u{bb}").count() > 0;
    row.groups
        .iter()
        .flat_map(|g| g.cmds.iter().map(move |c| (g, *c)))
        .filter(|(g, c)| {
            let button = row.cells.iter().any(|cell| cell.cmd == *c);
            let menu = g.label.is_some();
            let in_more = g.rect.is_none() && row.more && more;
            !(button || menu || in_more)
        })
        .map(|(_, c)| c)
        .collect()
}

#[test]
fn every_ribbon_command_is_reachable_at_every_size() {
    // #5493's acceptance at 1024 x 640, and the plan's 1920, 1366 and 600.
    for (w, h) in [(1024.0, 640.0), (1920.0, 1080.0), (1366.0, 768.0), (600.0, 640.0)] {
        for kind in [Kind::Mill, Kind::Lathe, Kind::MillTurn, Kind::WireEdm] {
            let hs = shell_on(w, h, kind);
            let row = drawn(&hs);
            let facts = panes::RowFacts::read(&hs.state().state);
            let mut plan = panes::left_groups(&facts, &[]);
            plan.push(panes::run_group());
            let want: Vec<Cmd> = plan.iter().flat_map(|g| g.menu.iter().copied()).collect();
            let have: Vec<Cmd> = row.groups.iter().flat_map(|g| g.cmds.iter().copied()).collect();
            assert_eq!(have, want, "{kind:?} at {w}x{h}: the row holds the plan");
            let lost = unreachable(&hs, &row);
            assert!(lost.is_empty(), "{kind:?} at {w}x{h}: unreachable {lost:?}");
        }
    }
}

/// The kinds in the row, by caption.
fn kinds_in_row(row: &panes::RowDrawn, title: &str) -> Vec<&'static str> {
    let g = row.groups.iter().find(|g| g.title == title).expect("the group");
    row.cells
        .iter()
        .filter(|c| g.rect.is_some_and(|r| r.contains(c.rect.center())))
        .filter_map(|c| if let Cmd::Create(i) = c.cmd { Some(camcraft_app::operation::KindInfo::ALL[i].caption) } else { None })
        .collect()
}

/// Flow v1 2.2: the fit of the row at the two window sizes of the design.
#[test]
fn the_row_shows_the_common_kinds_at_1366_and_all_of_them_at_1920() {
    let h = shell_on(1366.0, 768.0, Kind::Mill);
    let row = drawn(&h);
    assert!(!row.more, "no group in the » menu");
    let two_d = kinds_in_row(&row, "2D");
    assert_eq!(two_d[..6], ["Face", "Contour", "Pocket", "Adaptive", "Slot", "Chamfer"], "{two_d:?}");
    assert_eq!(kinds_in_row(&row, "Drill"), ["Drill", "Bore", "Thread"]);
    assert_eq!(kinds_in_row(&row, "3D")[..2], ["3D Pocket", "3D Finish"]);
    assert_eq!(kinds_in_row(&row, "Probe"), ["Probe"]);
    assert!(row.cells.iter().any(|c| c.cmd == Cmd::More(Section::Mill2D)), "the rest of 2D is under More");
    let wide = drawn(&shell_on(1920.0, 1080.0, Kind::Mill));
    assert_eq!(kinds_in_row(&wide, "2D").len(), 13, "1920 points show every 2D kind");
    assert!(!wide.cells.iter().any(|c| matches!(c.cmd, Cmd::More(_))), "so no family needs More");
    let lathe = drawn(&shell_on(1366.0, 768.0, Kind::Lathe));
    let turning = kinds_in_row(&lathe, "Turning");
    assert_eq!(turning[..7], ["Facing", "Profile Rough", "Profile Finish", "Groove Rough", "Groove Finish", "Threading", "Part"]);
}

/// No room is left that a hidden kind could fill: the free part between the
/// last family and Run is narrower than one more button, or nothing is
/// hidden.
#[test]
fn no_gap_stays_that_a_kind_could_fill() {
    for kind in [Kind::Mill, Kind::Lathe, Kind::MillTurn] {
        for w in [1024.0, 1280.0, 1366.0, 1600.0, 1920.0] {
            let row = drawn(&shell_on(w, 768.0, kind));
            let hidden = row.cells.iter().any(|c| matches!(c.cmd, Cmd::More(_)));
            let run = row.groups.last().and_then(|g| g.rect).expect("Run");
            let end = row.groups.iter().rev().skip(1).filter_map(|g| g.rect).map(|r| r.right()).fold(0.0_f32, f32::max);
            assert!(!hidden || run.left() - end < kit::BUTTON_MAX_WIDTH + 12.0, "{kind:?} at {w}: {} points are free", run.left() - end);
        }
    }
}

/// The names of the buttons are never cut, at each window size of the design.
#[test]
fn every_button_has_its_whole_name_and_a_tip() {
    for (w, h) in [(1366.0, 768.0), (1920.0, 1080.0), (1024.0, 640.0)] {
        for kind in [Kind::Mill, Kind::Lathe, Kind::WireEdm] {
            let hs = shell_on(w, h, kind);
            let row = drawn(&hs);
            let painted = texts(&hs);
            assert!(!row.cells.is_empty(), "{w}x{h}: buttons drawn");
            for cell in &row.cells {
                assert!((cell.rect.height() - kit::BUTTON_HEIGHT).abs() < 0.5, "{:?}: height {}", cell.cmd, cell.rect.height());
                let label = panes::text_of(cell.cmd);
                let shown = painted.iter().any(|(t, p, _)| t.replace('\n', " ") == label && cell.rect.contains(*p));
                assert!(shown, "{kind:?} {w}x{h}: {label:?} stands whole under its icon");
                let node = hs
                    .query_all_by_role(Role::Button)
                    .find(|n| cell.rect.contains(n.rect().center()) && n.accesskit_node().description().is_some_and(|d| !d.is_empty()))
                    .unwrap_or_else(|| panic!("{label}: no AccessKit button with a tip at {:?}", cell.rect));
                assert!(node.accesskit_node().label().is_some_and(|l| !l.is_empty()), "{label}: a name");
            }
        }
    }
}

#[test]
fn every_ribbon_label_has_one_font_size() {
    for w in [1920.0, 1024.0] {
        let hs = shell_on(w, 1080.0, Kind::Mill);
        let row = drawn(&hs);
        let sizes: Vec<f32> = texts(&hs)
            .into_iter()
            .filter(|(_, p, _)| row.cells.iter().any(|c| c.rect.contains(*p)))
            .map(|(_, _, s)| s)
            .collect();
        assert!(!sizes.is_empty(), "{w}: labels painted");
        let first = sizes[0];
        assert!(sizes.iter().all(|s| (s - first).abs() < 0.01), "{w}: label sizes {sizes:?}");
    }
}

/// crates/ui/AGENTS.md "Frame cost": a still frame does not fit the row
/// again; another width and another pin do.
#[test]
fn a_still_frame_does_not_fit_the_row_again() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill);
    let fits = |h: &Harness<'static, ShellUi>| h.ctx.data(|d| d.get_temp::<u64>(egui::Id::unique(panes::FITS_KEY))).unwrap_or(0);
    let start = fits(&h);
    assert!(start > 0, "the row was fitted");
    h.run_steps(5);
    assert_eq!(fits(&h), start, "still frames read the kept fit");
    panes::toggle_pin(&mut h.state_mut().state, camcraft_app::operation::OpType::Engrave.ordinal());
    h.run_steps(3);
    assert_eq!(fits(&h), start + 1, "a pin is a changed input");
    assert_eq!(kinds_in_row(&drawn(&h), "2D")[0], "Engrave", "the pinned kind stands first");
}

/// The textured meshes (not the font atlas) that the frame painted in `inside`.
fn icon_meshes<S>(h: &Harness<'_, S>, inside: Rect) -> usize {
    fn walk(shape: &Shape, inside: Rect, n: &mut usize) {
        match shape {
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, inside, n)),
            Shape::Mesh(m) if m.texture_id != TextureId::default() && inside.intersects(m.calc_bounds()) => *n += 1,
            _ => {}
        }
    }
    let mut n = 0;
    for c in &h.output().shapes {
        walk(&c.shape, inside, &mut n);
    }
    n
}

#[test]
fn an_empty_kit_icon_paints_nothing_and_a_compact_row_no_label() {
    // The P1 bridge passes "" to the kit: CamCraft's kit set has no
    // placeholder master, so the kit paints no icon (the PNG takes its place).
    crate::egui_app::layout::ensure_kit_icons();
    let r = solidcraft_ui_kit::icons::resolve("");
    assert!(r.placeholder, "an empty name is the placeholder");
    assert!(solidcraft_ui_kit::icons::doc_for(r.master, 26).is_none(), "our set has no placeholder master");
    for labels in [false, true] {
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Rect::NOTHING));
        let put = std::sync::Arc::clone(&seen);
        let mut h = Harness::builder().with_size(Vec2::new(400.0, 120.0)).build_ui(move |ui| {
            let button = kit::Button {
                id: "probe",
                run: "probe",
                label: "Probe label",
                name: "Probe",
                icon: "",
                size: if labels { kit::ButtonSize { width: 76.0, min_width: 54.0 } } else { kit::ButtonSize { width: 40.0, min_width: 36.0 } },
                enabled: true,
                planned: false,
                pressed: false,
                exit: false,
                split: None,
                app_paints: false,
                covers: &[],
            };
            let group = kit::Group {
                key: "g",
                name: "G",
                label: "G",
                tip: "G",
                buttons: vec![button],
                cells: Vec::new(),
                commands: vec!["probe"],
                icon: None,
                enabled: true,
                open: false,
                running: None,
                more: Vec::new(),
            };
            let t = solidcraft_theme::Tokens::get();
            let row = kit::Row {
                groups: vec![group],
                labels,
                small_icons: false,
                accent: solidcraft_theme::TabAccent::for_ramp(&t, solidcraft_theme::AccentRamp::Main),
                exit: false,
                reveal: None,
                more_tip: "More",
                handles: panes::KIT_HANDLES,
            };
            let rect = Rect::from_min_size(egui::Pos2::new(8.0, 8.0), Vec2::new(380.0, kit::GROUP_HEIGHT));
            let out = kit::show(ui, &row, rect, &mut |_| None);
            if let (Ok(mut r), Some(b)) = (put.lock(), out.buttons.first()) {
                *r = b.whole;
            }
        });
        h.run_steps(2);
        let button = seen.lock().map(|r| *r).unwrap_or(Rect::NOTHING);
        assert!(button.is_positive(), "labels {labels}: the button was drawn");
        // The group label's chevron is a kit icon too; it stands under the button.
        assert_eq!(icon_meshes(&h, button), 0, "labels {labels}: the empty icon painted a mesh");
        let painted = h.output().shapes.iter().any(|c| matches!(&c.shape, Shape::Text(t) if t.galley.text() == "Probe label"));
        assert_eq!(painted, labels, "the label paints only on the labelled row");
    }
}

/// Flow slice 20: Generate, Simulate and Post stand in the Run group at the
/// same place at the right on every machine, right of every other group.
#[test]
fn the_run_group_stands_at_one_place_at_the_right() {
    for (w, h) in [(1366.0, 768.0), (1920.0, 1080.0)] {
        let mut at = None;
        for kind in [Kind::Mill, Kind::Lathe, Kind::WireEdm] {
            let hs = shell_on(w, h, kind);
            let row = drawn(&hs);
            let run = row.groups.iter().find(|g| g.title == "Run").expect("the Run group");
            for c in [Cmd::Run, Cmd::Simulate, Cmd::Post] {
                assert!(row.cells.iter().any(|x| x.cmd == c), "{c:?} is a button");
            }
            let rect = run.rect.expect("the Run group is drawn, never in the » menu");
            for g in row.groups.iter().filter(|g| g.title != "Run") {
                assert!(g.rect.is_none_or(|r| r.right() <= rect.left() + 0.5), "{kind:?} at {w}: {} stands left of Run", g.title);
            }
            assert!(rect.right() > w - 24.0, "{w}: at the right end: {rect:?}");
            assert_eq!(*at.get_or_insert(rect), rect, "{kind:?} at {w}: the same place on every machine");
        }
    }
}
