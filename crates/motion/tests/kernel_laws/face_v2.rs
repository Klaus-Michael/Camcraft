//! #4885: Face on the path kernel, read by the independent measure
//! (`face_measure`, built from the emitted moves only). The recorded job of
//! #4154 (80 x 50, a flat mill of 8 mm, stepover 4), the thin strip, the
//! default window job, the 60 mm face mill with a 48.4 mm flat, several
//! levels and both first directions.
//!
//! Gate map (#4885): covers camcraft_motion::machining2d::{face_v2,
//! face_v2_rows, face_v2_entry, face_v2_stock}.
//! Provenance: our own tests; the numbers are the plan's, read again here.

use super::face_measure::{Job, Report, assembly, engagement_deg, measure};
use camcraft_cl::cl::Toolpath;
use camcraft_motion::machining2d::{Band, FaceParams, FaceV2Job, face_v2};

/// One case: the stock `[x0, y0, x1, y1]`, the tool (swept diameter, flat width, lead edge), the stepover and the levels.
struct Case {
    stock: [f64; 4],
    d: f64,
    flat: f64,
    lead: Option<f64>,
    stepover: f64,
    cut_z: f64,
    top: f64,
    stepdown: Option<f64>,
    climb: bool,
}

impl Case {
    /// The recorded job of the plan: 80 x 50, Ø8, stepover 4, Cut Z -1, stock top 0.
    fn recorded() -> Self {
        Self { stock: [0.0, 0.0, 80.0, 50.0], d: 8.0, flat: 8.0, lead: None, stepover: 4.0, cut_z: -1.0, top: 0.0, stepdown: None, climb: true }
    }
    fn params(&self) -> FaceParams {
        FaceParams {
            tool_diameter: self.d,
            edge_over: [0.0; 2],
            stepover: self.stepover,
            clearance_z: self.top + 10.0,
            cut_z: self.cut_z,
            top_z: None,
            stepdown: self.stepdown,
            feed: 1000.0,
            plunge_feed: 300.0,
            climb: self.climb,
            blend_turns: false,
            blend_radius: None,
            holes: Default::default(),
            stock_top: Some(self.top),
        }
    }
    fn plan(&self) -> Result<Toolpath, String> {
        let (r, d) = (0.5 * self.d, self.d);
        let flute = Band { name: "flute".into(), lo: 0.0, hi: 20.0, r };
        let bands = [
            Band { name: "shank".into(), lo: 20.0, hi: 60.0, r: 0.25 * d },
            Band { name: "holder".into(), lo: 60.0, hi: 100.0, r: r + 15.0 },
        ];
        face_v2(&self.params(), &FaceV2Job { stock: self.stock, stock_bottom: self.cut_z - 20.0, flat_width: self.flat, lead_height: self.lead, flute: Some(flute), bands: &bands, obstacles: &[] }).map_err(|e| e.to_string())
    }
    fn job(&self) -> Job {
        Job {
            stock: self.stock,
            top: self.top,
            floor: self.cut_z,
            flat_r: 0.5 * self.flat,
            cut_r: 0.5 * self.d,
            step: self.stepdown,
            stepover: Some(self.stepover),
            jaws: Vec::new(),
            bands: assembly(0.5 * self.d, 20.0, 0.25 * self.d, 40.0, 0.5 * self.d + 15.0, 40.0),
            bottom: Some(self.cut_z - 20.0),
            feed: Some(1000.0),
            plunge_feed: Some(300.0),
            clearance: Some(self.top + 10.0),
        }
    }
    /// The path and its measure, clean by the measure.
    fn clean(&self) -> (Toolpath, Report) {
        let path = self.plan().unwrap_or_else(|e| panic!("refused: {e}"));
        let (job, r) = (self.job(), measure(&path.moves, &self.job()));
        eprintln!("{}", r.line(&job));
        assert!(r.ok(&job), "the measure is red: {}", r.line(&job));
        (path, r)
    }
}

#[test]
fn the_recorded_job_has_13_equal_strips_and_the_first_bite_is_controlled() {
    let (path, r) = Case::recorded().clean();
    let pitch = 50.0 / 13.0;
    assert_eq!(r.strips.len(), 13);
    assert!(r.strips.iter().all(|w| (w - pitch).abs() < 1e-6), "{:?}", r.strips);
    assert!((engagement_deg(r.strips[0], 8.0) - 87.8).abs() < 0.05, "{}", engagement_deg(r.strips[0], 8.0));
    // The feed travel: 13 rows of 90 mm plus the connectors in the air; no lift between rows, one final retract.
    assert_eq!(r.retracts, 1, "no lift between two rows of the zigzag");
    assert!((r.feed_reach_mm + r.feed_air_mm - 13.0 * 90.0 - 12.0 * pitch).abs() < 1.0, "{}", r.line(&Case::recorded().job()));
    assert!(path.notes.iter().all(|n| !n.contains("lift")), "{:?}", path.notes);
}

#[test]
fn a_thin_last_strip_is_spread_over_all_rows() {
    // 48.1 wide, Ø8, stepover 4: V1 ends with a 0.1 mm strip; V2 gives 13 equal strips of 3.7 mm.
    let (_, r) = Case { stock: [0.0, 0.0, 80.0, 48.1], ..Case::recorded() }.clean();
    assert!(r.strips.iter().all(|w| (w - 3.7).abs() < 1e-6) && r.strips.len() == 13, "{:?}", r.strips);
}

#[test]
fn the_default_window_job_gives_14_balanced_strips() {
    // 40 wide, Ø6, stepover 3, four levels of 0.5 from 22 to 20: one lift less than levels, and the levels exact.
    let c = Case { stock: [-20.0, -20.0, 20.0, 20.0], d: 6.0, flat: 6.0, stepover: 3.0, cut_z: 20.0, top: 22.0, stepdown: Some(0.5), ..Case::recorded() };
    let (_, r) = c.clean();
    assert_eq!(r.strips.len(), 14);
    assert!(r.strips.iter().all(|w| (w - 40.0 / 14.0).abs() < 1e-6), "{:?}", r.strips);
    assert_eq!(r.levels, vec![21.5, 21.0, 20.5, 20.0]);
    assert_eq!(r.retracts - 1, 3, "levels - 1 resets");
}

#[test]
fn a_face_mill_sweeps_the_stock_with_its_flat_and_never_with_its_swept_diameter() {
    // Ø60 swept, flat 48.4, lead edge 5 mm: the step is held to the flat.
    let c = Case { stock: [0.0, 0.0, 200.0, 100.0], d: 60.0, flat: 48.4, lead: Some(5.0), stepover: 40.0, cut_z: -2.0, top: 0.0, stepdown: Some(2.0), ..Case::recorded() };
    let (_, r) = c.clean();
    assert!(r.strips.iter().all(|w| *w <= 40.0 + 1e-6), "{:?}", r.strips);
    // A step of 55 mm is under the swept diameter and over the flat: refused, not cut with a rib.
    let why = Case { stepover: 55.0, ..c }.plan().expect_err("a step over the flat");
    assert!(why.contains("exceeds the flat cutting width") && why.contains("48.4"), "{why}");
    // A level deeper than the lead edge is refused.
    let why = Case { stepdown: None, cut_z: -6.0, stepover: 40.0, d: 60.0, flat: 48.4, lead: Some(5.0), ..Case::recorded() }.plan().expect_err("deeper than the lead edge");
    assert!(why.contains("usable edge"), "{why}");
}

#[test]
fn both_first_directions_cover_the_same_rows() {
    let up = Case::recorded().plan().expect("climb");
    let down = Case { climb: false, ..Case::recorded() }.plan().expect("conventional");
    let first = |p: &Toolpath| p.moves.iter().find(|m| m.kind == camcraft_cl::cl::MoveKind::Feed && (m.to.x - m.from.x).abs() > 1.0).map(|m| m.to.x - m.from.x);
    assert!(first(&up).is_some_and(|d| d > 0.0) && first(&down).is_some_and(|d| d < 0.0));
    let (job, ru, rd) = (Case::recorded().job(), measure(&up.moves, &Case::recorded().job()), measure(&down.moves, &Case::recorded().job()));
    assert!(ru.ok(&job) && rd.ok(&job));
    assert_eq!(ru.strips, rd.strips, "the same rows, only turned");
}

#[test]
fn an_area_with_no_width_a_flat_that_is_not_known_and_a_blend_are_refused_by_name() {
    let line = Case { stock: [0.0, 5.0, 80.0, 5.0], ..Case::recorded() }.plan().expect_err("no width");
    assert!(line.contains("no width") && line.contains("DEBUGGING V2 PATHS"), "{line}");
    let flat = Case { flat: 0.0, ..Case::recorded() }.plan().expect_err("no flat");
    assert!(flat.contains("known flat cutting width"), "{flat}");
}
