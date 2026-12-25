//! #6367: the forms of the heights key card, widest first, so a view that
//! has no room for the full rows gets a narrower card and not none.
//!
//! The card stands left of the view cube. A window of 1000 px leaves a view
//! of about 430 px, and so about 295 px for the card; the picked-face row in
//! one line needs more. A row's detail is the part of its value in
//! parentheses ("20.00 mm (2.00 mm under the stock top)"). The forms:
//!
//! 1. each value in one line, with its detail;
//! 2. each detail on a line of its own under its row;
//! 3. as 2, without the detail of the picked face: the height, or the cause
//!    of the refusal, stays;
//! 4. the rows without the picked face, each in one line. So a pick never
//!    takes away a card that has room without the pick.
//!
//! Provenance: our own layout (review of #7984); no vendor material.

use super::Row;
use super::heights_key_pick::PICKED_FACE;

/// One painted line: a row with its line sample, or (no colour) the detail
/// of the row above it, in the name column.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line {
    pub rgb: Option<[f32; 3]>,
    pub name: String,
    pub value: String,
}

fn whole(r: &Row) -> Line {
    Line { rgb: Some(r.rgb), name: r.name.clone(), value: r.value.clone() }
}

/// The row with its detail on the next line; `short` rows lose the detail.
fn folded(r: &Row, short: impl Fn(&Row) -> bool) -> Vec<Line> {
    let Some((head, detail)) = r.value.split_once(" (") else { return vec![whole(r)] };
    let mut lines = vec![Line { value: head.to_owned(), ..whole(r) }];
    if !short(r) {
        let name = detail.strip_suffix(')').unwrap_or(detail).to_owned();
        lines.push(Line { rgb: None, name, value: String::new() });
    }
    lines
}

/// The forms of `rows`, in the order the card tries them.
pub(crate) fn forms(rows: &[Row]) -> impl Iterator<Item = Vec<Line>> + '_ {
    let picked = |r: &Row| r.name == PICKED_FACE;
    (0..4).map(move |form| match form {
        0 => rows.iter().map(whole).collect(),
        1 => rows.iter().flat_map(|r| folded(r, |_| false)).collect(),
        2 => rows.iter().flat_map(|r| folded(r, picked)).collect(),
        _ => rows.iter().filter(|r| !picked(r)).map(whole).collect(),
    })
}

#[cfg(test)]
#[path = "heights_key_forms_tests.rs"]
mod tests;
