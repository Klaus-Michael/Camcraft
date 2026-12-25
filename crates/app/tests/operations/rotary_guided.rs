//! Rotary Guided through the operation layer (#6462, slice 2 of
//! #6460): the kind generates on the twisted hexagonal bar of
//! `common::twisted_bar`, steered by one picked corner crease - a
//! left-hand helix that turns right-hand at the middle. What "right"
//! means here:
//!
//! - the passes run end to end, one way, every pose radial about the
//!   stated A, and verify finds nothing that holds the post;
//! - the guides steer and never bound: the area is the model's axial
//!   extent, clipped only by the op's own axial window;
//! - the gates the Rotary Flow arm runs hold for this kind too: the
//!   ball, the stated axis for a lateral shift, the machine's rotary
//!   letter, the radial pose (lead and lag refused until #6467), and
//!   the C unwind law on a limited travel (`refusals`).
//!
//! Provenance: our own fixtures over our own commands and machine
//! files; nothing of vendor binaries.
//!
//! Gate map: covers app::operation (the RotaryGuided arm,
//! rotary_guided_arm, the guide grouping of side_chains),
//! app::rotary_stated, app::posting, camcraft-motion (rotary_guided).

#[path = "rotary_guided/golden.rs"]
mod golden;
#[path = "rotary_guided/grbl.rs"]
mod grbl;
#[path = "rotary_guided/leads.rs"]
mod leads;
#[path = "rotary_guided/refusals.rs"]
mod refusals;
#[path = "rotary_guided/screw.rs"]
mod screw;

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::model;
use camcraft_app::schema::Operation;
use flecs_ecs::prelude::World;

use crate::common::twisted_bar::{self, HALF_L, guided, hand_change};

pub(crate) const MICROARC: &str = "Tormach 770MX + microARC 4";

/// The op "OP"'s program and verify's warnings, or its refusal's words.
pub(crate) fn generate(world: &World) -> Result<(Toolpath, Vec<camcraft_app::verify::Warning>), String> {
    let e = model::find_by_name(world, "OP").expect("op");
    let op: Operation = model::operation_of(world, &e).expect("operation");
    camcraft_app::operation::generate(world, &op, "OP").map_err(|e| e.to_string())
}

/// The program's cutting runs: the moves between rapids.
fn runs(ms: &[Move]) -> Vec<Vec<&Move>> {
    let mut out: Vec<Vec<&Move>> = Vec::new();
    let mut cur: Vec<&Move> = Vec::new();
    for m in ms {
        if m.kind == MoveKind::Rapid {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(m);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The axial span (x) a run's moves reach on the laid bar.
fn x_span(run: &[&Move]) -> (f64, f64) {
    run.iter().flat_map(|m| [m.from.x, m.to.x]).fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| (l.min(x), h.max(x)))
}

#[test]
fn the_guided_passes_run_end_to_end_one_way_radially_and_verify_clean() {
    let world = twisted_bar::world_on(0, hand_change, guided(0.0, None), MICROARC);
    let (path, warns) = generate(&world).unwrap_or_else(|e| panic!("the guided passes generate: {e}"));
    let held: Vec<_> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(held.is_empty(), "verify holds the post: {held:?}");
    let notes = path.notes.join("\n");
    // The station is read, not matched: the kernel rounds the turn
    // found between two samples, and either sign of zero is the middle.
    let at = notes
        .split("changes hand at axial station ")
        .nth(1)
        .and_then(|t| t.split(' ').next())
        .and_then(|t| t.parse::<f64>().ok());
    assert!(matches!(at, Some(s) if s.abs() < 1e-3), "the hand change is said at the middle: {notes}");
    assert!(notes.contains("join into 1 guide"), "the guide grouping is said: {notes}");
    assert!(notes.contains("one way"), "{notes}");
    let rs = runs(&path.moves);
    assert!(rs.len() >= 10, "a pass family around the bar, got {} runs", rs.len());
    // End to end: every run spans the bar's whole length.
    for (i, r) in rs.iter().enumerate() {
        let (lo, hi) = x_span(r);
        assert!(lo <= -HALF_L + 0.5 && hi >= HALF_L - 0.5, "run {i} spans {lo:.3}..{hi:.3}, not end to end");
    }
    // One way: each run's cut advances the same way along the axis.
    let sense: Vec<f64> = rs
        .iter()
        .filter_map(|r| {
            let cuts: Vec<&&Move> = r.iter().filter(|m| (m.to.x - m.from.x).abs() > 1e-6).collect();
            Some((cuts.last()?.to.x - cuts.first()?.from.x).signum())
        })
        .collect();
    assert!(sense.windows(2).all(|w| w[0] == w[1]), "the passes do not all run one way: {sense:?}");
    // Radial: every pose stands on the radial of its own point about X.
    for (i, m) in path.moves.iter().enumerate() {
        let a = m.axis.unwrap_or_else(|| panic!("move {i} states no pose"));
        let rho = m.to.y.hypot(m.to.z);
        assert!(rho > 1.0, "move {i} rides off the bar: {m:?}");
        let lean = a[1] * m.to.y / rho + a[2] * m.to.z / rho;
        assert!(a[0].abs() < 1e-6 && (lean - 1.0).abs() < 1e-6, "move {i} is not radial: {a:?} at {:?}", m.to);
    }
}

#[test]
fn the_axial_window_clips_the_area_and_the_guides_never_bound_it() {
    // The window reads mm along the axis from the work offset origin.
    let world = twisted_bar::world_on(0, hand_change, guided(0.0, Some([-6.0, 4.0])), MICROARC);
    let (_, wcs) = camcraft_app::posting::wcs_context(&world, None);
    let (path, _) = generate(&world).unwrap_or_else(|e| panic!("the windowed passes generate: {e}"));
    assert!(path.notes.join("\n").contains("axial window clips"), "{:?}", path.notes);
    let (lo, hi) = (wcs[0] - 6.0, wcs[0] + 4.0);
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        assert!(m.to.x >= lo - 1e-6 && m.to.x <= hi + 1e-6, "a cut leaves the window {lo}..{hi}: {:?}", m.to);
    }
    // The guide spans the whole bar and the window cuts all the way
    // around within it: a whole pass family, not a band at the guide.
    assert!(runs(&path.moves).len() >= 10, "the window keeps the pass family around the part");
}
