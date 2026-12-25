//! #8736: while a large model is prepared for the hover, the hint line says
//! so. The words come after half a second, go by themselves, and a small
//! model never shows them.
//! Gate map: covers ui::egui_app::viewport_hint, ui::egui_app::world.
//! Provenance: our own tests over our own viewport; no vendor material.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};

use super::*;
use crate::egui_app::viewport_hint::{PREPARING, PREPARING_AFTER};

type H = Harness<'static, ShellUi>;

fn says(h: &H) -> bool {
    painted(h).iter().any(|(t, _)| t == PREPARING)
}

/// As if the wait began this long ago.
fn waited(h: &mut H, ago: std::time::Duration) {
    let since = camcraft_app::clock::Instant::now().checked_sub(ago);
    h.state_mut().state.frame_cache.preparing_since = since;
    assert!(since.is_some(), "the clock goes back");
}

#[test]
fn the_words_come_after_half_a_second_and_go_by_themselves() {
    let mut h = shell_harness();
    h.run_steps(3);
    h.state_mut().state.frame_cache.hold_picks = true;
    h.run_steps(2);
    assert!(h.state().state.frame_cache.preparing_since.is_some(), "the wait has begun");
    // A wait that has only begun, on a slow machine too: it starts in an hour.
    h.state_mut().state.frame_cache.preparing_since = camcraft_app::clock::Instant::now().checked_add(std::time::Duration::from_secs(3600));
    h.run_steps(2);
    assert!(!says(&h), "a short wait says nothing");
    waited(&mut h, PREPARING_AFTER);
    h.run_steps(2);
    assert!(says(&h), "a long wait is said");
    assert_overlay_layout(&h);
    let wide = |t: &str| h.ctx.fonts_mut(|f| f.layout_no_wrap(t.to_owned(), egui::FontId::proportional(12.0), egui::Color32::WHITE).size().x);
    assert!(wide(PREPARING) <= wide(viewport_layout::LEGEND), "it fits where the controls stand");
    h.state_mut().state.frame_cache.hold_picks = false;
    h.run_steps(2);
    assert!(!says(&h), "the words go when the model is ready");
}

/// The light of a face that the pointer was on goes when a model is prepared:
/// it can be of the old mesh.
#[test]
fn the_old_light_goes_while_a_model_is_prepared() {
    let mut h = shell_harness();
    h.run_steps(3);
    for hold in [false, true] {
        let ctx = h.ctx.clone();
        let st = &mut h.state_mut().state;
        st.hover = Some(crate::state::HoverHit { entity: "Block".into(), facet: 0, feature: None });
        st.frame_cache.hold_picks = hold;
        assert_eq!(crate::egui_app::world_verts::hover_ready(&ctx, st), !hold);
        assert_eq!(st.hover.is_some(), !hold, "hold {hold}");
    }
}

/// The real worker, for a model of 12,288 triangles: the hover waits for it,
/// then the wait is over. A cube has no wait at all.
#[test]
fn only_a_large_model_waits_and_the_wait_ends() {
    let fine = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(30.0, 30.0, 10.0));
    let mut facets: Vec<Triangle> = fine.facets.to_vec();
    for _ in 0..5 {
        facets = facets.iter().flat_map(split).collect();
    }
    assert_eq!(facets.len(), 12_288);
    for (mesh, waits) in [(fine, false), (Mesh { facets: facets.into(), ..Mesh::new() }, true)] {
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::blank());
        let st = &mut h.state_mut().state;
        st.gen_jobs.background = true;
        st.history.execute(&st.world, ImportModel::from_mesh("part", mesh));
        let mut began = false;
        for _ in 0..3000 {
            // The scene asks for the index; a test window without a GPU draws none.
            drop(crate::egui_app::world::collect(&h.state().state));
            h.run_steps(1);
            let waiting = h.state().state.frame_cache.preparing_since.is_some();
            began |= waiting;
            if !waiting && (began || !waits) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        h.run_steps(3);
        assert_eq!(began, waits, "the wait");
        assert!(h.state().state.frame_cache.preparing_since.is_none(), "the wait is over");
        assert!(!says(&h));
    }
}

/// One triangle as four of the same plane and winding.
fn split(t: &Triangle) -> [Triangle; 4] {
    let mid = |a: Point3, b: Point3| Point3::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5, (a.z + b.z) * 0.5);
    let (ab, bc, ca) = (mid(t.a, t.b), mid(t.b, t.c), mid(t.c, t.a));
    [(t.a, ab, ca), (ab, t.b, bc), (ca, bc, t.c), (ab, bc, ca)].map(|(a, b, c)| Triangle::new(a, b, c))
}
