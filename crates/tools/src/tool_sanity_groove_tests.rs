//! #8424: a grooving/parting blade's corner radius fits its blade. The
//! rack refused a corner over half the DIAMETER only, so a 3 mm blade on
//! a 20 mm body took a 2 mm corner, and the blade outline the lathe stock
//! field builds (`LatheProfile::Blade`: corner within half of the width
//! and of the height) refused it later, deep in generation. Now the rack
//! refuses it by name. A full-radius blade (corner exactly half the
//! width) is still a blade.
//! Provenance: our own tests over our own law.

use super::*;
use crate::tools::catalog;

/// A 20 mm-bodied blade, `width` wide, with corner `corner_r`, built on
/// the shipped 3 mm blade.
fn blade(width: f64, corner_r: f64) -> Tool {
    let (_, base) = catalog().into_iter().find(|(n, _)| *n == "GT-0300").expect("the shipped 3 mm blade");
    Tool { diameter: 20.0, width, corner_r, ..base }
}

#[test]
fn a_blade_corner_over_half_its_width_is_refused_by_name() {
    let t = blade(3.0, 2.0);
    assert_eq!(t.why_not_sane().as_deref(), Some("a grooving blade's corner radius 2 mm is more than half its 3 mm width"));
    assert!(!t.is_sane());
    // The same rule at project load and at a table import: no door holds it.
    assert_eq!(t.why_not_sane_for_project_load(), t.why_not_sane());
    assert_eq!(t.why_not_sane_with_the_pitch_unknown(), t.why_not_sane());
    // Just over the half is over.
    let t = blade(3.0, 1.5 + 1e-9);
    assert!(t.why_not_sane().is_some_and(|w| w.contains("is more than half its 3 mm width")), "{:?}", t.why_not_sane());
}

#[test]
fn a_full_radius_blade_is_accepted() {
    // The corner exactly half the width: a full-radius blade.
    assert_eq!(blade(3.0, 1.5).why_not_sane(), None);
    assert_eq!(blade(3.0, 0.0).why_not_sane(), None);
    assert_eq!(blade(2.0, 1.0).why_not_sane(), None);
}

#[test]
fn a_blade_corner_over_half_its_height_is_refused_by_name() {
    // The blade's height is its flute length (the lathe stock field
    // builds the blade `flute_len` tall).
    let t = Tool { flute_len: 1.0, ..blade(3.0, 0.75) };
    assert_eq!(
        t.why_not_sane().as_deref(),
        Some("a grooving blade's corner radius 0.75 mm is more than half its 1 mm height (flute length)")
    );
    assert_eq!(t.why_not_sane_for_project_load(), t.why_not_sane());
    // Exactly half the height is accepted.
    assert_eq!(Tool { flute_len: 1.5, ..blade(3.0, 0.75) }.why_not_sane(), None);
    // The width rule speaks first when both are broken.
    let t = Tool { flute_len: 1.0, ..blade(3.0, 2.0) };
    assert_eq!(t.why_not_sane().as_deref(), Some("a grooving blade's corner radius 2 mm is more than half its 3 mm width"));
}

#[test]
fn the_corner_rules_are_the_blades_own() {
    // Another kind keeps its own corner law: an end mill with the same
    // numbers is no blade, and its width is inert.
    let mill = Tool { kind: ToolKind::EndMill, ..blade(3.0, 2.0) };
    assert_eq!(mill.why_not_sane(), None);
    let mill = Tool { kind: ToolKind::EndMill, flute_len: 1.0, ..blade(3.0, 0.75) };
    assert_eq!(mill.why_not_sane(), None);
}

#[test]
fn every_shipped_blade_passes() {
    let blades: Vec<_> = catalog().into_iter().filter(|(_, t)| t.kind == ToolKind::Groove).collect();
    assert!(blades.len() >= 2, "the catalog ships its blades: {blades:?}");
    for (name, t) in blades {
        assert_eq!(t.why_not_sane(), None, "{name}");
        assert!(t.corner_r <= 0.5 * t.width && t.corner_r <= 0.5 * t.flute_len, "{name}: {t:?}");
    }
}
