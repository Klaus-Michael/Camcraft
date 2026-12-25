//! #7024: what a Document row of the tool list says about the tool's
//! holder. A linked library holder, a drawn profile, any other body and no
//! holder each have their own text, and the hover says what the collision
//! checks read (`camcraft_app::tool_body::judged`): a tool without a
//! holder is still checked with the holder cylinder of its own numbers.
//! A gauge length is stated by a library holder only. It is never read off
//! an outline: the hover of an unknown one says why.
//! Provenance: our own text over our own tool records; no HSMWorks
//! material involved.

use camcraft_app::schema::ToolBody;
use camcraft_app::tool_assembly::ASSEMBLY_SOURCE;
use camcraft_app::tool_body::{BodyFrame, LATHE_HELD};
use camcraft_app::tools::{Tool, ToolKind};
use camcraft_app::units::Unit;

use super::compact;
use crate::state::{HolderKind, RowHolder};

/// A tool that carries no holder body. The cell texts are short: the
/// Holder column is narrow at the window's first width.
pub(crate) const NO_HOLDER: &str = "No holder";
/// A holder drawn as a profile, not linked to the library.
pub(crate) const DRAWN: &str = "Drawn";
/// A holder built from a component stack.
pub(crate) const ASSEMBLY: &str = "Assembly";
/// The gauge length of a holder that states none.
pub(crate) const UNKNOWN: &str = "Unknown";

/// The holder that `body` is, or `None` without a body.
pub(crate) fn read(body: Option<ToolBody>) -> Option<RowHolder> {
    let b = body?;
    let lathe = matches!(b.frame, BodyFrame::Lathe { .. });
    let (kind, name, gauge) = match b.library {
        Some(r) => (HolderKind::Linked, r.entry, Some(r.gauge_len + r.projection).filter(|g| g.is_finite())),
        None if b.source == ASSEMBLY_SOURCE => (HolderKind::Assembly, ASSEMBLY.to_owned(), None),
        None if b.spun.is_some() => (HolderKind::Drawn, DRAWN.to_owned(), None),
        None => (HolderKind::Body, format!("Body {}", b.source), None),
    };
    Some(RowHolder { kind, name, gauge, lathe, assumed: b.machine_default })
}

/// The Holder cell. #4456: "BT40 ER32 x 70", as the mock-up shows a
/// library holder.
pub(super) fn cell(h: Option<&RowHolder>, u: Unit) -> String {
    match h {
        Some(RowHolder { name, gauge: Some(g), .. }) => format!("{name} x {}", compact(*g, u)),
        Some(h) => h.name.clone(),
        None => NO_HOLDER.to_owned(),
    }
}

/// The hover of the Holder cell: what the holder is, and what the
/// collision checks read for it.
pub(super) fn cell_hint(h: Option<&RowHolder>, t: &Tool, u: Unit) -> String {
    let Some(h) = h else {
        return format!("the tool has no holder: {}", bare(t, u));
    };
    let what = match h.kind {
        HolderKind::Linked if h.assumed => "the machine's default holder",
        HolderKind::Linked => "a holder of the library",
        HolderKind::Drawn => "a drawn holder profile, not linked to a library holder",
        HolderKind::Assembly => "the holder of the tool's component stack",
        HolderKind::Body => "an imported holder body, not linked to a library holder",
    };
    let checks = if h.lathe {
        "turning operations check it against the stock"
    } else if h.assumed {
        "the collision checks use its shape, and never less than the holder cylinder from the tool's dimensions"
    } else {
        "the collision checks use its shape"
    };
    // A boring bar serves both machines: each reads its own frame only.
    let other = match (t.kind, h.lathe) {
        (ToolKind::Bore, true) => format!("; on a mill, {}", bare_mill(t, u)),
        (ToolKind::Bore, false) => "; a turning operation does not check it".to_owned(),
        _ => String::new(),
    };
    format!("{what}: {checks}{other}")
}

/// What the collision checks read for a tool without a body.
fn bare(t: &Tool, u: Unit) -> String {
    if LATHE_HELD.contains(&t.kind) {
        return "turning operations check only the cutting edge against the stock".to_owned();
    }
    let mill = bare_mill(t, u);
    if t.kind == ToolKind::Bore { format!("{mill}; a turning operation checks only the cutting edge") } else { mill }
}

/// The stand-in cylinder of the tool's own numbers, or that there is none.
fn bare_mill(t: &Tool, u: Unit) -> String {
    let real = |v: f64| v.is_finite() && v > 0.0;
    if real(t.holder_d) && real(t.holder_len) {
        format!(
            "the collision checks use the holder cylinder from the tool's dimensions, Ø{} x {} {}",
            compact(t.holder_d, u),
            compact(t.holder_len, u),
            u.suffix()
        )
    } else {
        "the collision checks have no holder to check".to_owned()
    }
}

/// The Gauge cell: the length, [`UNKNOWN`] for a spindle holder that
/// states none, and a dash where the list has none to show.
pub(super) fn gauge(h: Option<&RowHolder>, u: Unit) -> String {
    match h {
        Some(RowHolder { gauge: Some(g), .. }) => compact(*g, u),
        Some(h) if !h.lathe && h.kind != HolderKind::Assembly => UNKNOWN.to_owned(),
        _ => "-".to_owned(),
    }
}

/// The hover of the Gauge cell.
pub(super) fn gauge_hint(h: Option<&RowHolder>) -> &'static str {
    match h {
        None => "no holder, no gauge length",
        Some(h) if h.gauge.is_some() => "the holder's gauge length plus the stick-out",
        Some(h) if h.lathe => "a lathe holder has no spindle gauge length",
        Some(h) => match h.kind {
            HolderKind::Linked => "the library holder states no usable gauge length",
            HolderKind::Drawn => "a drawn profile states no gauge length, and it is not guessed from the outline: pick a library holder to have one",
            HolderKind::Assembly => "this list does not read the gauge length of a component stack: open the tool to see its stack",
            HolderKind::Body => "an imported body states no gauge length, and it is not guessed from the shape: pick a library holder to have one",
        },
    }
}

#[cfg(test)]
#[path = "list_holder_tests.rs"]
mod tests;
