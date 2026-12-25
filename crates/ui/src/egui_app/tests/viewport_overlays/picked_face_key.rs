//! #6367: the heights key card of a Face over a picked face, in the live
//! shell: the full rows in a normal window, and a narrower form of them
//! where the view has no room (the review of #7984: a 1000 px window lost
//! the whole card, with its Clearance and Cut values).
//! Provenance: our own tests over our own overlays; no vendor material.
//! Gate map: covers ui::egui_app::heights_key, ui::egui_app::viewport_layout.

use super::*;
use crate::egui_app::heights_key::heights_key_pick::PICKED_FACE;
use crate::egui_app::heights_key::heights_key_pick::tests::{face_of, open_block, shown, shown_on};
use crate::state::State;

/// The shell at a window width, with the open Face of `state`.
fn shell(state: State, theme: &str, size: [f32; 2]) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    sh.state = state;
    let mut h = Harness::builder().with_size(Vec2::from(size)).build_ui_state(frame, sh);
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
    crate::actions::target(&mut h.state_mut().state, crate::state::UiTarget::Operation("F1".into()));
    h.run_steps(6);
    h
}

fn picked() -> State {
    shown(|s| Some(face_of(s, 2)))
}

fn open_body() -> State {
    shown_on(open_block(), |s| Some(face_of(s, 2)))
}

/// The key card's rect, clear of the cube, the pill and the hint line.
fn card(h: &Harness<'static, ShellUi>) -> Option<egui::Rect> {
    let key = h.query_by_label(heights_key::KEY_LABEL).map(|n| n.rect())?;
    let pane = super::super::layout::leaf_rect(&h.state().dock, &Tab::Viewport).expect("viewport leaf");
    assert!(pane.contains_rect(key), "the key card {key:?} is in the viewport {pane:?}");
    let cube = hud(h.state()).compass;
    let pill = h.get_by_role_and_label(Role::Toolbar, viewport_bar::PILL_LABEL).rect();
    assert!(!key.intersects(cube) && !key.intersects(pill), "the key card {key:?} clears {cube:?} and {pill:?}");
    let hint = h.get_by_role_and_label(Role::Label, viewport_hint::HINT_LABEL).rect();
    assert!(!key.intersects(hint), "the key card {key:?} meets the hint line {hint:?}");
    Some(key)
}

/// The texts painted inside the key card.
fn on_card(h: &Harness<'static, ShellUi>) -> Vec<String> {
    let key = card(h).expect("the key card");
    painted(h).into_iter().filter(|(_, at)| key.contains(*at)).map(|(t, _)| t).collect()
}

fn has(texts: &[String], want: &str) -> bool {
    texts.iter().any(|t| t == want)
}

/// The key card of a Face over a picked face paints the picked face beside
/// the Cut row, with the stock over it, each row in one line.
#[test]
fn the_key_card_paints_the_picked_face_beside_the_cut() {
    let texts = on_card(&shell(picked(), "dark", [1366.0, 768.0]));
    assert!(has(&texts, PICKED_FACE), "{texts:?}");
    assert!(texts.iter().any(|t| t.ends_with("(2.00 mm under the stock top)")), "{texts:?}");
}

/// In a 1000 px window the card keeps each height, and the detail of the
/// picked face stands on a line of its own.
#[test]
fn a_narrow_view_keeps_the_heights_and_folds_the_detail() {
    let texts = on_card(&shell(picked(), "dark", [1000.0, 768.0]));
    for want in ["Clearance", "Cut", "22.00 mm", PICKED_FACE, "20.00 mm", "2.00 mm under the stock top"] {
        assert!(has(&texts, want), "{want:?} in {texts:?}");
    }
    let texts = on_card(&shell(open_body(), "dark", [1000.0, 768.0]));
    for want in ["Cut", PICKED_FACE, "open body", "no plane - pick a face of a closed body"] {
        assert!(has(&texts, want), "{want:?} in {texts:?}");
    }
}

/// A pick never takes the card away: at each window width where the card
/// stands without a pick, it stands with one, whatever the pick says.
#[test]
fn a_pick_never_takes_the_card_away() {
    let mut narrow = 0;
    for width in [1366.0, 1100.0, 1000.0, 950.0, 900.0, 860.0] {
        let size = [width, 768.0];
        let Some(bare) = card(&shell(shown(|_| None), "dark", size)) else { continue };
        for (what, state) in [("a top face", picked()), ("an open body", open_body())] {
            let key = card(&shell(state, "dark", size)).unwrap_or_else(|| panic!("{what}: no card at {width} px, {bare:?} without a pick"));
            narrow += usize::from(key.width() < 300.0);
        }
    }
    assert!(narrow > 0, "a narrow window is in the list");
}

/// #6367 evidence for the PR body: the shell with the Face over a picked
/// face and over an open body, in a 1000 px and a 1366 px window, dark and
/// light, as `<tag>_<theme>_<width>_<pick>.png`. Run with the sources of
/// main for "before". Opt-in: writes PNGs only when
/// `CAMCRAFT_6367_SHOTS_OUT` names a folder.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_6367_SHOTS_OUT"]
fn render_picked_face_key_evidence_6367() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_6367_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_6367_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        for width in [1000.0, 1366.0] {
            for (pick, state) in [("top", picked()), ("open", open_body())] {
                let mut h = shell(state, theme, [width, 768.0]);
                let name = format!("{tag}_{theme}_{width}_{pick}.png");
                h.render().expect("render").save(out.join(name)).expect("save image");
            }
        }
    }
}
