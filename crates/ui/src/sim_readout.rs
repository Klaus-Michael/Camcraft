//! The playback readout of #6372: the tip's Z, the work offset the
//! operation posts in, the deepest cutting Z of that operation and the
//! fixture check's verdict, shown beside the playback place.
//!
//! One source. The Z numbers are the Z the POSTED program reads: the
//! script's world Z through `camcraft_app::posting_program_z::program_z`
//! (the post's own origin law; pinned against real G-code in the app crate),
//! in the frame of the operation's own setup. The deepest cut is a fold over
//! the fed segments of that operation in the same `Script` the playhead
//! walks, so the tip and the deepest cut cannot disagree. A setup frame
//! that law does not carry (flipped Z, tilted WCS) shows "not posted",
//! never a guessed number. The fixture verdict is the Checks tab's own row
//! (`State::fixture_verdict`), never a second walk.
//!
//! Frame cost (crates/ui/AGENTS.md): the per-operation world depths are
//! keyed on the `Script` itself (an `Arc` that a change replaces). The
//! work offset is read live for the one current operation each frame (a few
//! lookups, no `doc_version` key), so a work offset moved by any writer is
//! seen at once. The static part of the line is rebuilt only when one of
//! its inputs changes. Display only: no verify check, collision check or
//! post reads this.
//! Provenance: our own display code; behaviour from Autodesk's public
//! simulation help (what a playback shows), no vendor material copied.

use std::sync::{Arc, Weak};

use camcraft_app::cl::{ArcMove, ArcPlane};
use camcraft_app::geometry::Point3;
use camcraft_app::sim::{Readout, Script};
use camcraft_app::units::Unit;
use flecs_ecs::prelude::World;

use crate::egui_app::issues_card::checks::Verdict;
use crate::egui_app::issues_card::fixture_cover::Cover;

/// What the readout keeps between frames.
#[derive(Default)]
pub(crate) struct ReadoutCache {
    /// The script the depths belong to (its identity is the key).
    script: Weak<Script>,
    /// The lowest world Z of the fed moves of each operation, by
    /// `Script::ops` index.
    deepest: Vec<Option<f64>>,
    /// The static part of the line and the inputs it was built from.
    tail: Option<(Tail, String)>,
    /// #7968: the tool of each operation, keyed on the same script.
    pub(crate) tools: crate::egui_app::playback_card::tools::ToolsCache,
    /// How many times the depths and the tail were built (counter tests).
    #[cfg(test)]
    pub(crate) built: (usize, usize),
}

/// How the deepest cut reads in the program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Deepest {
    Z(f64),
    NoCut,
    NotPosted,
}

/// The inputs of the static part of the line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tail {
    pub wcs: Option<String>,
    pub deepest: Option<Deepest>,
    pub fixture: Option<(Verdict, Cover)>,
    pub unit: Unit,
}

/// Samples along a vertical arc before the extremum is refined.
const ARC_SAMPLES: usize = 720;

/// The lowest Z an arc move reaches inside its sweep, `None` when it has no
/// interior low to add. An XY arc is a helix, linear in Z, so its endpoints
/// are its range. A vertical (XZ or YZ) arc can dip below both ends, so its
/// points come from the very geometry the simulation draws
/// (`ArcMove::point_at`): sampled, then the lowest sample's neighbourhood
/// is refined. A degenerate vertical arc whose ends meet is a full circle:
/// the lowest point is the circle's, a conservative reading (the sweep law
/// has no sweep for it, so the simulation draws a point).
fn arc_low(arc: &ArcMove, from: Point3, to: Point3) -> Option<f64> {
    if arc.plane.is_xy() {
        return None;
    }
    let at = |f: f64| arc.point_at(from, to, f).map(|p| p.z).filter(|z| z.is_finite());
    let samples: Vec<Option<f64>> = (0..=ARC_SAMPLES).map(|i| at(i as f64 / ARC_SAMPLES as f64)).collect();
    if samples.iter().all(Option::is_none) {
        let meet = (from.x - to.x).abs().max((from.y - to.y).abs()).max((from.z - to.z).abs()) < 1e-9;
        let (cu, cv) = arc.plane.center_uv(arc.center);
        let (u, v, _) = arc.plane.uvw(from);
        let r = (u - cu).hypot(v - cv);
        // Z is `u` in the XZ plane and `v` in the YZ plane (`ArcPlane::uvw`).
        let centre_z = if matches!(arc.plane, ArcPlane::Xz) { cu } else { cv };
        return (meet && r.is_finite()).then_some(centre_z - r).filter(|z| z.is_finite());
    }
    let (k, mut low) = samples.iter().enumerate().filter_map(|(i, z)| z.map(|z| (i, z))).fold((0, f64::INFINITY), |m, (i, z)| if z < m.1 { (i, z) } else { m });
    let step = 1.0 / ARC_SAMPLES as f64;
    let (mut lo, mut hi) = ((k as f64 * step - step).max(0.0), (k as f64 * step + step).min(1.0));
    for _ in 0..60 {
        let (m1, m2) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        match (at(m1), at(m2)) {
            (Some(z1), Some(z2)) => {
                low = low.min(z1).min(z2);
                if z1 < z2 { hi = m2 } else { lo = m1 }
            }
            _ => break,
        }
    }
    Some(low)
}

/// The lowest world Z of the fed moves of each operation of `sc`, by
/// operation index; a rapid never counts and a non-finite point is skipped.
/// A move's range is its endpoints' and, for a vertical arc, its interior
/// low (`arc_low`).
#[must_use]
pub(crate) fn deepest_by_op(sc: &Script) -> Vec<Option<f64>> {
    let mut low: Vec<Option<f64>> = vec![None; sc.ops.len()];
    for s in sc.segs.iter().filter(|s| s.feed.is_some()) {
        let Some(slot) = low.get_mut(s.op) else { continue };
        let inner = s.arc.as_ref().and_then(|a| arc_low(a, s.from, s.to));
        for z in [Some(s.from.z), Some(s.to.z), inner].into_iter().flatten().filter(|z| z.is_finite()) {
            *slot = Some(slot.map_or(z, |l| l.min(z)));
        }
    }
    low
}

fn suffix(unit: Unit) -> &'static str {
    match unit {
        Unit::Millimeters => "mm",
        Unit::Inches => "in",
    }
}

fn z_text(z: f64, unit: Unit) -> String {
    format!("{} {}", camcraft_app::units::len(z, unit, 3), suffix(unit))
}

/// The tip field: the program Z, "(rapid)" on a rapid, or "not posted".
#[must_use]
pub(crate) fn tip_text(z: Option<f64>, rapid: bool, unit: Unit) -> String {
    match z {
        Some(z) => format!("Tip Z {}{}", z_text(z, unit), if rapid { " (rapid)" } else { "" }),
        None => "Tip Z not posted (flipped Z or tilted WCS)".to_owned(),
    }
}

/// The static part of the line, after the tip field.
#[must_use]
pub(crate) fn tail_text(t: &Tail) -> String {
    let mut parts = Vec::new();
    if let Some(w) = &t.wcs {
        parts.push(format!("WCS {w}"));
    }
    match t.deepest {
        Some(Deepest::Z(z)) => parts.push(format!("Deepest cut Z {}", z_text(z, t.unit))),
        Some(Deepest::NoCut) => parts.push("Deepest cut Z none".to_owned()),
        Some(Deepest::NotPosted) => parts.push("Deepest cut Z not posted".to_owned()),
        None => {}
    }
    if let Some((v, cover)) = t.fixture {
        parts.push(format!("Fixture {} ({})", v.word(), cover.short()));
    }
    parts.iter().fold(String::new(), |acc, p| if acc.is_empty() { p.clone() } else { format!("{acc} \u{b7} {p}") })
}

/// The setup an operation of the script belongs to, `None` for an
/// operation the document no longer has.
fn setup_of(world: &World, name: &str) -> Option<Option<String>> {
    let e = camcraft_app::model::find_by_name(world, name)?;
    camcraft_app::model::operation_of(world, &e).map(|op| op.setup)
}

/// The readout line at time `t`: `Tip Z .. [(rapid)] · WCS .. · Deepest cut
/// Z .. · Fixture ..`. `fixture` is the Checks row's verdict and the bodies it covered.
pub(crate) fn line(cache: &mut ReadoutCache, world: &World, sc: &Arc<Script>, t: f64, unit: Unit, fixture: Option<(Verdict, Cover)>) -> String {
    use camcraft_app::posting_program_z::program_z;
    if cache.script.as_ptr() != Arc::as_ptr(sc) {
        let _s = crate::frame_cost::span("ui/sim_readout.depths");
        cache.script = Arc::downgrade(sc);
        cache.deepest = deepest_by_op(sc);
        cache.tail = None;
        #[cfg(test)]
        {
            cache.built.0 += 1;
        }
    }
    let f = sc.at(t);
    let idx = f.op.filter(|i| *i < sc.ops.len());
    // The operation's own setup; the active one before the first move.
    let setup = match idx {
        Some(i) => setup_of(world, &sc.ops[i]),
        None => Some(None),
    };
    let to_program = |z: f64| setup.as_ref().and_then(|s| program_z(world, s.as_deref(), z));
    let rapid = matches!(f.readout, Readout::Rapid);
    let tip = tip_text(to_program(f.pos.z), rapid, unit);
    let wcs = setup.as_ref().filter(|_| idx.is_some()).map(|s| camcraft_app::setup::wcs_name(world, s.as_deref()));
    let deepest = idx.map(|i| match cache.deepest.get(i).copied().flatten() {
        None => Deepest::NoCut,
        Some(z) => to_program(z).map_or(Deepest::NotPosted, Deepest::Z),
    });
    let key = Tail { wcs, deepest, fixture, unit };
    if cache.tail.as_ref().map(|(k, _)| k) != Some(&key) {
        let _s = crate::frame_cost::span("ui/sim_readout.tail");
        let text = tail_text(&key);
        cache.tail = Some((key, text));
        #[cfg(test)]
        {
            cache.built.1 += 1;
        }
    }
    match cache.tail.as_ref().map(|(_, s)| s.as_str()).filter(|s| !s.is_empty()) {
        Some(rest) => format!("{tip} \u{b7} {rest}"),
        None => tip,
    }
}
