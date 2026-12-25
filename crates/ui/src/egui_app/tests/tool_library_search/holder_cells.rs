//! #7024: a Document row tells a drawn holder profile, a library holder
//! and no holder apart, before and after a tool library export and import.
//! An unknown gauge length is explained in its hover and never read off
//! the outline; the hover of a tool without a holder names the holder
//! cylinder that the collision checks use. The search finds a drawn holder
//! by its text and the row drawing has its holder block.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests; no HSMWorks material involved.

use camcraft_app::commands::{AddTool, SetToolBody};
use camcraft_app::tool_body;
use camcraft_app::spun::SpunPoint;

use super::*;

const LINKED: &str = "A linked";
const DRAWN: &str = "B outline";
const BARE: &str = "C bare";
/// The library holder of [`LINKED`]; its gauge column is this entry's.
const HOLDER: &str = "BT40 ER32";

/// The Document list with one 6 mm end mill in each of the three states.
/// The drawn profile is the issue's own.
fn three_tools() -> H {
    let mut h = open_on(ToolSource::Document);
    let Some((_, mill)) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL") else {
        panic!("the catalog has a 6 mm end mill");
    };
    let st = &mut h.state_mut().state;
    for name in [LINKED, DRAWN, BARE] {
        let cmd = AddTool::new(&st.world, name, mill.clone()).unwrap_or_else(|e| panic!("add {name}: {e}"));
        st.history.execute(&st.world, cmd);
    }
    let points = [(40.0, 0.0), (40.0, 15.0), (75.0, 22.0), (75.0, 0.0)].map(|(z, r)| SpunPoint::line(z, r)).to_vec();
    let drawn = SetToolBody::spun(&st.world, DRAWN, Some(points)).unwrap_or_else(|e| panic!("drawn: {e}"));
    st.history.execute(&st.world, drawn);
    let linked = SetToolBody::library(&st.world, LINKED, HOLDER, None, None).unwrap_or_else(|e| panic!("linked: {e}"));
    st.history.execute(&st.world, linked);
    st.doc_version += 1;
    h.run_steps(3);
    h
}

/// The texts on the row of `name`, left to right.
fn row_texts(h: &H, name: &str) -> Vec<String> {
    let y = name_cell(h, name).rect().center().y;
    let mut out: Vec<(f32, String)> = library_window(h)
        .query_all_by_role(Role::Label)
        .filter(|n| (n.rect().center().y - y).abs() < 6.0)
        .filter_map(|n| Some((n.rect().left(), n.accesskit_node().label().or_else(|| n.accesskit_node().value())?)))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, t)| t).collect()
}

fn row_has(h: &H, name: &str, text: &str) -> bool {
    row_texts(h, name).iter().any(|t| t == text)
}

/// The library reference's gauge length plus its stick-out, as shown.
fn gauge_of(h: &H, name: &str) -> String {
    let st = &h.state().state;
    let r = model::find_by_name(&st.world, name).and_then(|e| tool_body::body_of(&st.world, &e)).and_then(|b| b.library);
    let r = r.unwrap_or_else(|| panic!("{name} is in a library holder"));
    list::compact(r.gauge_len + r.projection, st.units())
}

fn the_three_rows_differ(h: &H, when: &str) {
    let g = gauge_of(h, LINKED);
    let rows = [LINKED, DRAWN, BARE].map(|n| row_texts(h, n));
    assert!(row_has(h, LINKED, &format!("{HOLDER} x {g}")) && row_has(h, LINKED, &g), "{when}: the library holder and its gauge {g}: {rows:?}");
    assert!(row_has(h, DRAWN, "Drawn") && row_has(h, DRAWN, "Unknown"), "{when}: the drawn profile, its gauge unknown: {rows:?}");
    assert!(row_has(h, BARE, "No holder") && !row_has(h, BARE, "Unknown"), "{when}: no holder: {rows:?}");
}

/// The tooltip after the pointer rests on `text` in the row of `name`.
fn hover_shows(h: &mut H, name: &str, text: &str, want: &str) -> bool {
    h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    let y = name_cell(h, name).rect().center().y;
    library_window(h)
        .query_all_by_label(text)
        .find(|n| (n.rect().center().y - y).abs() < 6.0)
        .unwrap_or_else(|| panic!("{name} shows {text}"))
        .hover();
    h.run_steps(30);
    h.query_all_by_label_contains(want).next().is_some()
}

#[test]
fn a_drawn_a_linked_and_no_holder_read_apart_before_and_after_export_and_import() {
    let mut h = three_tools();
    the_three_rows_differ(&h, "before the export");

    let dir = std::env::temp_dir().join(format!("camcraft-7024-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("test folder: {e}"));
    let path = dir.join("shop.camtools");
    h.state_mut().state.export_tool_library_to(&path);
    let mut back = open_on(ToolSource::Document);
    assert!(!has(&back, DRAWN), "a new document");
    back.state_mut().state.import_tool_library_from(&path);
    back.run_steps(3);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(has(&back, DRAWN), "the import landed: {}", back.state().state.status);
    the_three_rows_differ(&back, "after the import");
}

#[test]
fn the_hovers_say_what_the_checks_use_and_why_a_gauge_is_unknown() {
    let mut h = three_tools();
    assert!(hover_shows(&mut h, DRAWN, "Unknown", "states no gauge length"), "the unknown gauge says why");
    assert!(hover_shows(&mut h, DRAWN, "Drawn", "the collision checks use its shape"), "the drawn profile is checked");
    let tool = super::super::tool_library_editor::tool(&h, BARE);
    let (judged, body) = {
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, BARE).unwrap_or_else(|| panic!("{BARE}"));
        tool_body::judged(&st.world, &e, tool).unwrap_or_else(|e| panic!("{e}"))
    };
    assert!(body.is_none() && judged.holder_d > 0.0 && judged.holder_len > 0.0, "the checks read a cylinder");
    let cylinder = format!("holder cylinder from the tool's dimensions, Ø{} x {} mm", judged.holder_d, judged.holder_len);
    assert!(hover_shows(&mut h, BARE, "No holder", &cylinder), "no holder names {cylinder}");
}

/// At the window's first width the texts are whole, not cut to "No ...":
/// the column without the kit's gap is as wide as each text.
#[test]
fn the_holder_texts_are_whole_at_the_first_width() {
    let h = three_tools();
    let t = solidcraft_theme::Tokens::get();
    let left = |name: &str, text: &str| {
        let y = name_cell(&h, name).rect().center().y;
        let win = library_window(&h);
        let node = win.query_all_by_label(text).find(|n| (n.rect().center().y - y).abs() < 6.0);
        node.unwrap_or_else(|| panic!("{name} shows {text}")).rect().left()
    };
    let room = left(DRAWN, "Unknown") - left(DRAWN, "Drawn") - t.space_8;
    for text in ["Drawn", "No holder", "Assembly"] {
        let font = egui::FontId::proportional(t.font_label);
        let want = h.ctx.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, t.form_ink).size().x);
        assert!(room >= want, "the holder column has {room} for {text:?}, which needs {want}");
    }
}

/// The holder blocks painted in this frame (the row drawings).
fn holder_blocks(shape: &egui::Shape, ink: egui::Color32) -> usize {
    match shape {
        egui::Shape::Vec(v) => v.iter().map(|s| holder_blocks(s, ink)).sum(),
        egui::Shape::Path(p) => usize::from(p.fill == ink),
        _ => 0,
    }
}

#[test]
fn the_row_drawing_of_a_drawn_holder_has_its_block() {
    let h = three_tools();
    let ink = crate::egui_app::theme::current().tool_model_holder;
    let n: usize = h.output().shapes.iter().map(|c| holder_blocks(&c.shape, ink)).sum();
    assert_eq!(n, 2, "a block for the linked and for the drawn holder, none for the bare tools");
}

#[test]
fn the_search_finds_a_drawn_holder_by_its_text() {
    let mut h = three_tools();
    search(&mut h, "drawn");
    assert!(has(&h, DRAWN) && !has(&h, LINKED) && !has(&h, BARE), "the drawn one only");
    search(&mut h, HOLDER);
    assert!(has(&h, LINKED) && !has(&h, DRAWN) && !has(&h, BARE), "the linked one only");
    search(&mut h, "holder");
    assert!(!has(&h, BARE), "a tool without a holder is not found by \"holder\"");
}

/// Before/after evidence for the pull request: the three rows and the two
/// hovers, dark and light. Writes only when `CAMCRAFT_7024_SHOTS_OUT`
/// names a folder.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7024_SHOTS_OUT"]
fn render_holder_cells_evidence_7024() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7024_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        let mut h = three_tools();
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        h.run_steps(4);
        let save = |h: &mut H, name: &str| {
            let img = h.render().expect("render");
            img.save(out.join(format!("{name}-{theme}.png"))).expect("save image");
        };
        save(&mut h, "list");
        for (name, text, shot) in [(DRAWN, "Unknown", "hover-gauge"), (DRAWN, "Drawn", "hover-drawn"), (BARE, "No holder", "hover-none")] {
            if row_has(&h, name, text) {
                hover_shows(&mut h, name, text, "");
                save(&mut h, shot);
            }
        }
    }
}
