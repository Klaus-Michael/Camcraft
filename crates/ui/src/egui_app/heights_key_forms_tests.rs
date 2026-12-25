//! #6367: what each form of the heights key card holds.
//! Provenance: our own tests over our own layout; no vendor material.
//! Gate map: covers ui::egui_app::heights_key.

use super::*;

fn row(name: &str, value: &str) -> Row {
    Row { rgb: [0.5; 3], name: name.into(), value: value.into() }
}

/// The lines of a form as (has a line sample, name, value).
fn read(lines: &[Line]) -> Vec<(bool, &str, &str)> {
    lines.iter().map(|l| (l.rgb.is_some(), l.name.as_str(), l.value.as_str())).collect()
}

#[test]
fn the_forms_go_from_one_line_rows_to_the_rows_without_the_pick() {
    let rows = [
        row("Clearance", "37.00 mm"),
        row("Cut", "22.20 mm (Floor stock +0.20)"),
        row(PICKED_FACE, "20.00 mm (2.00 mm under the stock top)"),
    ];
    let forms: Vec<Vec<Line>> = forms(&rows).collect();
    let forms: Vec<_> = forms.iter().map(|f| read(f)).collect();
    let clearance = (true, "Clearance", "37.00 mm");
    let cut = (true, "Cut", "22.20 mm (Floor stock +0.20)");
    assert_eq!(forms.len(), 4);
    assert_eq!(forms[0], [clearance, cut, (true, PICKED_FACE, "20.00 mm (2.00 mm under the stock top)")]);
    let cut_folded = [(true, "Cut", "22.20 mm"), (false, "Floor stock +0.20", "")];
    let picked = (true, PICKED_FACE, "20.00 mm");
    assert_eq!(forms[1], [clearance, cut_folded[0], cut_folded[1], picked, (false, "2.00 mm under the stock top", "")]);
    assert_eq!(forms[2], [clearance, cut_folded[0], cut_folded[1], picked], "only the pick loses its detail");
    assert_eq!(forms[3], [clearance, cut], "the card as it is without the pick");
}
