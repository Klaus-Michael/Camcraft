//! #7528 slice 1: the folded Geometry summary of the Contour names the
//! source as the Geometry body does - the whole stock contour by default,
//! the whole of a named source, or the pick count - and a default source
//! no longer reads "no picks". Text and accesskit asserts only.
//! Gate map: covers ui::egui_app::op_page (summary).
//! Provenance: our own tests; no HSMWorks material involved.

use egui_kittest::kittest::{NodeT, Queryable};

use super::{contour, fold_all};
use crate::egui_app::op_page;
use crate::egui_app::op_tabs::SEC_GEO;

/// The folded Geometry summary of Contour1 with the draft source set to
/// `kind` / `name` and no picks, read from the state and from the node.
fn folded_geo_summary(kind: usize, name: &str) -> String {
    let mut h = contour();
    {
        let ui = &mut h.state_mut().state.op_ui;
        ui.src_kind = kind;
        ui.src_name = name.into();
        ui.geo.clear();
    }
    fold_all(&mut h);
    let ui = &h.state().state.op_ui;
    assert_eq!((ui.src_kind, ui.src_name.as_str()), (kind, name), "the draft source holds over a frame");
    let want = op_page::group_summary(&h.state().state, SEC_GEO);
    let node = h.get_by_label("Geometry");
    let desc = node.accesskit_node().description().map(|d| d.to_string()).unwrap_or_default();
    assert_eq!(desc, want, "the Geometry node carries the summary");
    want
}

#[test]
fn a_default_stock_source_summary_does_not_read_no_picks() {
    let got = folded_geo_summary(0, "");
    assert!(got.starts_with("whole stock contour (default)"), "{got}");
    assert!(!got.contains("no picks"), "{got}");
}

#[test]
fn a_whole_profile_source_summary_names_the_profile() {
    let got = folded_geo_summary(1, "Outline 370x150 R5");
    assert!(got.starts_with("whole of 'Outline 370x150 R5'"), "{got}");
    assert!(!got.contains("no picks"), "{got}");
}

#[test]
fn an_empty_pick_source_still_reads_no_picks() {
    let got = folded_geo_summary(2, "");
    assert!(got.starts_with("no picks"), "{got}");
}
