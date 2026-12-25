//! How far an edge of a STEP file may lie off its face's surface (#2976):
//! twice the distance uncertainty that the file states, never under
//! [`MAX_EDGE_GAP_MM`] and never over [`EDGE_GAP_LIMIT_MM`]; and the looser
//! mesh tolerance that such a model may be meshed at, which the importer
//! reports as reduced fidelity (#864) with a note in plain words.
//! Provenance: ISO 10303-41/-43 (a representation context's
//! `GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT`, read and converted to millimetres
//! by solidcore-step's units module); the rule is our own (decision 2976).
//! No HSMWorks material was consulted.

pub use crate::step_edge_measure::{MEASURED_EDGES_MAX, measured_edge_gaps, measured_edge_gaps_upto};
use solidcore_step::p21::Exchange;
use solidcore_step::units;

/// The farthest an edge may lie off its face's surface (mm) in a file that
/// states no uncertainty, and the least cap of any file. The reader's
/// 1 mm reach keeps edges a visible step off their faces (0.25 mm on a 1 mm
/// part reads as a solid of the wrong shape, #917). Set from data: the
/// largest gap on the fixtures that read is 1.2e-6 mm (decision 917).
pub const MAX_EDGE_GAP_MM: f64 = 0.01;

/// The cap no file can raise (mm), whatever uncertainty it states: twice
/// the stock simulation's verdict tolerance at most, and 12 times under the
/// 0.25 mm step that must stay refused (decision 2976).
pub const EDGE_GAP_LIMIT_MM: f64 = 0.02;

/// The cap is this many times the uncertainty the file states: the gap is
/// measured at a few samples and the writer rounds its numbers, so a file
/// inside its own tolerance can measure a little over it (decision 2976).
pub const STATED_FACTOR: f64 = 2.0;

/// The edge-gap cap of one file and where it came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeGapCap {
    /// The distance uncertainty the file states (mm): the least of its
    /// representation contexts'. `None` when it states none, or only a
    /// value that is not a finite positive number.
    pub stated_mm: Option<f64>,
    /// The farthest an edge may lie off its surface (mm).
    pub cap_mm: f64,
}

impl Default for EdgeGapCap {
    fn default() -> Self {
        Self::from_stated(None)
    }
}

impl EdgeGapCap {
    /// The cap for a file that states `stated` (mm).
    #[must_use]
    pub fn from_stated(stated: Option<f64>) -> Self {
        let stated_mm = stated.filter(|s| s.is_finite() && *s > 0.0);
        let cap_mm = stated_mm.map_or(MAX_EDGE_GAP_MM, |s| {
            // `s` is finite and positive, so the product is not NaN (an
            // overflow to infinity clamps to the limit).
            (STATED_FACTOR * s).clamp(MAX_EDGE_GAP_MM, EDGE_GAP_LIMIT_MM)
        });
        Self { stated_mm, cap_mm }
    }

    /// The cap for the file `ex`.
    #[must_use]
    pub fn read(ex: &Exchange) -> Self {
        Self::from_stated(stated_uncertainty(ex))
    }

    /// The refusal of an edge `gap` mm off its surface, over the cap: the
    /// gap, the cap and where the cap came from.
    #[must_use]
    pub fn refusal(&self, edge: usize, gap: f64) -> String {
        let source = match self.stated_mm {
            Some(s) => format!(
                "the file states a tolerance of {} mm, and the reader accepts twice that, from {} mm to {} mm",
                mm(s),
                mm(MAX_EDGE_GAP_MM),
                mm(EDGE_GAP_LIMIT_MM)
            ),
            None => "the file states no tolerance".to_string(),
        };
        format!(
            "edge {edge} lies {gap:.4} mm off the face's surface, over the cap of {} mm; {source}",
            mm(self.cap_mm)
        )
    }
}

/// What the reader measured of a file's edge gaps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EdgeGap {
    /// The file's cap.
    pub cap: EdgeGapCap,
    /// The largest gap of an edge to its face's surface (mm) that the
    /// reader kept, at most: the edges the kernel measured for their
    /// pcurves, and the edges whose tolerance the reader raised over their
    /// gap ([`raised_edge_gap`]).
    pub widest_mm: f64,
    /// The largest gap of a vertex to the ends of its edges that a built
    /// solid kept (#3252). Apart from `widest_mm`: each is a different
    /// measurement, and a note names the one it gives.
    pub vertex_mm: f64,
}

impl EdgeGap {
    /// The coarser mesh tolerance (mm) a model of this file may be meshed
    /// at when it cannot be meshed at `chord_mm`: twice the stated
    /// uncertainty, never over [`EDGE_GAP_LIMIT_MM`]. `None` when the file
    /// states no uncertainty, when no edge lies farther off its surface and
    /// no vertex farther off its edges than `chord_mm` (the gaps do not
    /// explain the failure), or when the looser tolerance is not coarser
    /// than `chord_mm`.
    #[must_use]
    pub fn loose_chord_mm(&self, chord_mm: f64) -> Option<f64> {
        // #4632: a chord that is not a finite positive length gets no looser
        // chord: the mesher refuses it by name.
        if !(chord_mm.is_finite() && chord_mm > 0.0) {
            return None;
        }
        let s = self.cap.stated_mm?;
        let loose = (STATED_FACTOR * s).min(EDGE_GAP_LIMIT_MM);
        let over = |g: f64| g.is_finite() && g > chord_mm;
        let explains = over(self.widest_mm) || over(self.vertex_mm);
        (explains && loose.is_finite() && loose > chord_mm).then_some(loose)
    }

    /// The note for a model meshed at `chord_mm`, not at `asked_mm`,
    /// because of its gaps, in plain words: the facts only. It names each
    /// gap over `asked_mm` by its own measurement (an edge off its surface,
    /// a vertex off its edges), and the edge gap when neither is. What the
    /// checks then do is the app's fidelity law; the app adds that sentence.
    #[must_use]
    pub fn loose_note(&self, asked_mm: f64, chord_mm: f64) -> String {
        let stated = self
            .cap
            .stated_mm
            .map_or_else(|| "no tolerance".to_string(), |s| format!("a tolerance of {s:.3} mm"));
        let edges = format!("This file's edges sit up to {:.3} mm off their surfaces.", self.widest_mm);
        let vertex = format!("A vertex of this file sits up to {:.3} mm off the ends of its edges.", self.vertex_mm);
        let over = |g: f64| g.is_finite() && g > asked_mm;
        let cause = match (over(self.widest_mm), over(self.vertex_mm)) {
            (true, true) => format!("{edges} {vertex}"),
            (false, true) => vertex,
            _ => edges,
        };
        format!("{cause} The file states {stated}. The model is used at reduced accuracy ({chord_mm:.3} mm).")
    }
}

/// The least distance uncertainty (mm) that a representation context of
/// the file states, if any. The least: a face's own context is not known
/// where the cap is used, and the tighter one keeps the stricter cap.
#[must_use]
pub fn stated_uncertainty(ex: &Exchange) -> Option<f64> {
    ex.entities
        .iter()
        .filter(|(_, e)| e.record("GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT").is_some())
        .filter_map(|(id, _)| units::context(ex, *id).uncertainty)
        .filter(|u| u.is_finite() && *u > 0.0)
        .reduce(f64::min)
}

/// The least margin the reader raises an edge's tolerance by over the gap
/// it measured (solidcore-step's assembly, at the commit pinned in
/// Cargo.toml: 1.5 on the seams, 3 (`SURFACE_GAP_MARGIN`) where it raises
/// an edge to cover a gap past half its tolerance).
const READER_EDGE_MARGIN: f64 = 1.5;

/// The largest gap (mm) of an edge of `record` to its surfaces, at most,
/// or 0: the reader raises the tolerance of an edge that lies off its
/// surfaces to a margin times its gap, so an edge tolerance over the
/// record's own is over its gap by [`READER_EDGE_MARGIN`] or more.
#[must_use]
pub fn raised_edge_gap(record: &solidcore_record::brep::Brep) -> f64 {
    record
        .edges
        .iter()
        .map(|e| e.tolerance)
        .filter(|t| t.is_finite() && *t > record.tolerance)
        .fold(0.0, f64::max)
        / READER_EDGE_MARGIN
}

/// The largest gap (mm) of an edge of `record` to its faces' surfaces,
/// over the edges whose tolerance the reader raised, or `floor` when no
/// such edge is wider (#6304). The gap of each such edge is the kernel's
/// proved bound on how far its trims stand from its curve, over its whole
/// interval (`solidcore_ops::Body::edge_trim_gap_bound`). That bound is an
/// upper bound. On the fixtures of `tests/step_edge_gap.rs` it is the gap
/// itself where the kernel makes the trims (0.018 mm on
/// `edge_gap_018_stated_010.step`), and over the gap on a file's own
/// pcurves (0.026 mm on the 0.009 mm rim of `rim_0p009_inside_wall.step`).
/// Where it is not proved, the edge counts at its tolerance over
/// [`READER_EDGE_MARGIN`], as in [`raised_edge_gap`]. The kernel gives 0
/// for an edge none of whose uses has a trim. Such a bare use does not
/// hide its gap: the trims pass (`solidcore_trims::cover_gaps`) measures
/// the edge of each bare use against the face's surface, refuses it over
/// the cap, and its gap is in `floor`. The reading only decides if a model
/// that the fine pass refuses gets one try at the
/// looser chord ([`EdgeGap::loose_chord_mm`]), and the mesher measures that
/// mesh again: a reading under the gap keeps the fine pass's refusal, and a
/// reading over it allows the looser try. `tests/step_edge_gap.rs` pins
/// that the reading is never under the gap.
/// The edges are taken widest tolerance first. The walk ends where no edge
/// left can pass the widest gap found, or when `stop` is set: each edge not
/// measured then counts at its estimate.
#[must_use]
pub fn proved_raised_edge_gap(
    record: &solidcore_record::brep::Brep,
    floor: f64,
    stop: &solidcore::kernel::CancelToken,
) -> f64 {
    let estimate = |t: f64| t / READER_EDGE_MARGIN;
    let mut raised: Vec<(usize, f64)> = record
        .edges
        .iter()
        .enumerate()
        .filter(|(_, e)| e.tolerance.is_finite() && e.tolerance > record.tolerance)
        .map(|(i, e)| (i, e.tolerance))
        .collect();
    raised.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut widest = floor;
    let Some(&(_, most)) = raised.first() else {
        return widest;
    };
    if most <= widest {
        return widest;
    }
    let Ok((body, order)) = solidcore_ops::Body::from_record(record, true) else {
        return widest.max(estimate(most));
    };
    for (edge, tolerance) in raised {
        if tolerance <= widest {
            break;
        }
        if stop.is_cancelled() {
            return widest.max(estimate(tolerance));
        }
        let gap = match body.edge_trim_gap_bound(&order, edge, tolerance) {
            Ok(Some(bound)) if bound.is_finite() && bound >= 0.0 => bound,
            _ => estimate(tolerance),
        };
        widest = widest.max(gap);
    }
    widest
}

/// A length in millimetres for a message: plain decimals, the trailing
/// zeros dropped; scientific under a ten-thousandth.
fn mm(x: f64) -> String {
    if x != 0.0 && x.abs() < 1e-4 {
        return format!("{x:e}");
    }
    let s = format!("{x:.6}");
    let s = s.trim_end_matches('0');
    s.trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cap_follows_the_stated_tolerance_inside_its_limits() {
        assert_eq!(EdgeGapCap::from_stated(None).cap_mm, MAX_EDGE_GAP_MM);
        assert_eq!(EdgeGapCap::from_stated(Some(1e-6)).cap_mm, MAX_EDGE_GAP_MM);
        assert!((EdgeGapCap::from_stated(Some(0.0075)).cap_mm - 0.015).abs() < 1e-12);
        assert_eq!(EdgeGapCap::from_stated(Some(0.01)).cap_mm, EDGE_GAP_LIMIT_MM);
        assert_eq!(EdgeGapCap::from_stated(Some(5.0)).cap_mm, EDGE_GAP_LIMIT_MM);
        assert_eq!(EdgeGapCap::from_stated(Some(f64::MAX)).cap_mm, EDGE_GAP_LIMIT_MM);
        for bad in [0.0, -0.01, f64::NAN, f64::INFINITY] {
            let c = EdgeGapCap::from_stated(Some(bad));
            assert_eq!((c.stated_mm, c.cap_mm), (None, MAX_EDGE_GAP_MM), "{bad}");
        }
    }

    #[test]
    fn the_refusal_names_the_gap_the_cap_and_its_source() {
        let s = EdgeGapCap::from_stated(Some(0.01)).refusal(2, 0.03);
        assert_eq!(
            s,
            "edge 2 lies 0.0300 mm off the face's surface, over the cap of 0.02 mm; \
             the file states a tolerance of 0.01 mm, and the reader accepts twice that, from 0.01 mm to 0.02 mm"
        );
        let s = EdgeGapCap::from_stated(None).refusal(0, 0.25);
        assert_eq!(
            s,
            "edge 0 lies 0.2500 mm off the face's surface, over the cap of 0.01 mm; the file states no tolerance"
        );
        assert!(EdgeGapCap::from_stated(Some(1e-6)).refusal(0, 0.25).contains("a tolerance of 1e-6 mm"));
    }

    #[test]
    fn a_looser_mesh_needs_a_stated_tolerance_and_a_gap_over_the_chord() {
        let gap = |stated, widest_mm| EdgeGap { cap: EdgeGapCap::from_stated(stated), widest_mm, vertex_mm: 0.0 };
        assert_eq!(gap(Some(0.01), 0.015).loose_chord_mm(0.005), Some(0.02));
        assert_eq!(gap(Some(1.0), 0.015).loose_chord_mm(0.005), Some(EDGE_GAP_LIMIT_MM));
        assert_eq!(gap(None, 0.009).loose_chord_mm(0.005), None);
        assert_eq!(gap(Some(0.01), 0.004).loose_chord_mm(0.005), None);
        assert_eq!(gap(Some(1e-6), 0.009).loose_chord_mm(0.005), None);
        assert_eq!(gap(Some(0.01), 0.015).loose_chord_mm(0.02), None);
        assert_eq!(gap(Some(0.01), f64::NAN).loose_chord_mm(0.005), None);
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(gap(Some(0.01), 0.015).loose_chord_mm(bad), None, "{bad}");
        }
        assert_eq!(
            gap(Some(0.01), 0.01507).loose_note(0.005, 0.02),
            "This file's edges sit up to 0.015 mm off their surfaces. The file states a tolerance of 0.010 mm. \
             The model is used at reduced accuracy (0.020 mm)."
        );
    }

    #[test]
    fn a_vertex_gap_loosens_the_mesh_and_its_note_names_the_vertex() {
        let gap = |widest_mm, vertex_mm| EdgeGap { cap: EdgeGapCap::from_stated(Some(0.01)), widest_mm, vertex_mm };
        assert_eq!(gap(0.0001, 0.0057).loose_chord_mm(0.005), Some(0.02));
        assert_eq!(gap(0.0001, 0.004).loose_chord_mm(0.005), None);
        assert_eq!(gap(0.0001, f64::NAN).loose_chord_mm(0.005), None);
        assert_eq!(
            gap(0.0001, 0.00566).loose_note(0.005, 0.02),
            "A vertex of this file sits up to 0.006 mm off the ends of its edges. \
             The file states a tolerance of 0.010 mm. The model is used at reduced accuracy (0.020 mm)."
        );
        assert_eq!(
            gap(0.0151, 0.00566).loose_note(0.005, 0.02),
            "This file's edges sit up to 0.015 mm off their surfaces. \
             A vertex of this file sits up to 0.006 mm off the ends of its edges. \
             The file states a tolerance of 0.010 mm. The model is used at reduced accuracy (0.020 mm)."
        );
        // The edge gap is the cause, and a small vertex gap is not named.
        assert!(!gap(0.0151, 0.0009).loose_note(0.005, 0.02).contains("vertex"));
    }
}
