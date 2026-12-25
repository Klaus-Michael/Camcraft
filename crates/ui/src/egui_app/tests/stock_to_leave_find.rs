//! The Contour pane's Stock to leave field finders, moved verbatim out of
//! `tests.rs` (the 400-line law).
//!
//! Provenance: our own test helpers; no vendor material.

use super::*;

/// The Contour pane's "Stock to leave" DragValue (on the Passes tab, which
/// the caller opens). The field-label row pins it - robust to whatever
/// other numbers the tab grows: the number is the DragValue that
/// sits directly below its `field()` label (tree nodes are submission order
/// and the page flows top-down; the role query is DragValues only - the
/// painted strips carry no a11y marks).
pub(super) fn stock_to_leave_rect(h: &Harness<'static, ShellUi>) -> egui::Rect {
    let lab = h.get_by_label("Stock to leave").rect();
    h.get_all_by_role(egui::accesskit::Role::SpinButton)
        .map(|n| n.rect())
        .filter(|r| (r.center().y - lab.center().y).abs() < 12.0)
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the Stock to leave field draws its DragValue on its label's row")
}

pub(super) fn stock_to_leave_center(h: &Harness<'static, ShellUi>) -> egui::Pos2 {
    stock_to_leave_rect(h).center()
}
