//! #2976 at the kernel: the cap on how far an edge may lie off its face's
//! surface follows the tolerance that the file states (twice it, from
//! 0.01 mm to 0.02 mm), and a file that states none keeps 0.01 mm. A gap
//! just under the cap reads, with a note; a gap just over it is refused by
//! name with the gap, the cap and where the cap came from. A gap over the
//! cap that a large stated tolerance would give is refused by the machining
//! mesh at the chord. The tracked fixtures keep their verdicts.
//! Fixtures (our own, testdata/models/edge_gap/*.step, generated): a box
//! whose top face is a bilinear B-spline tilted by the gap along x while
//! its top edges stay flat, so its edges at the far side lie the gap off
//! the top surface.
//! #6304 (the proved reading of a raised edge): `rim_0p009_inside_wall.step`
//! and `rim_0p030_far_side.step` are the same made-up cylinder with its top
//! rim, in its 3D curve and its pcurve on the top plane, drawn off the wall:
//! 0.009 mm inside it all round, and, through the seam vertex on the wall,
//! 0.030 mm inside it on the far side (centre (0.015, 0), radius 9.985 mm).
//! Provenance: our own fixtures, written from ISO 10303-21/-42.
//!
//! Gate map (#2976): covers camcraft_kernel::step_edge_gap,
//! camcraft_kernel::solidcore_trims (KernelTrims, the cap) and
//! camcraft_kernel::solidcore_step (read_step, import_step: the edge gap).

mod step_util;

use std::path::PathBuf;

use camcraft_kernel::KernelError;
use camcraft_kernel::machining_mesh::{MeshRefusal, machining_mesh};
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::{StepImport, import_step};
use camcraft_kernel::step_edge_gap::{EDGE_GAP_LIMIT_MM, MAX_EDGE_GAP_MM};
use step_util::{CASE_TIMEOUT, bounded_cancel};

/// The importer's chord cap (mm), as the app passes it.
const CHORD: f64 = 0.005;

fn import(file: &'static str) -> Result<StepImport, KernelError> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/models")
        .join(file);
    let bytes = std::fs::read(&path).unwrap_or_default();
    assert!(!bytes.is_empty(), "fixture {file} is missing");
    bounded_cancel(file, CASE_TIMEOUT, move |stop| {
        let mut k = SolidcoreKernel::default();
        import_step(&mut k, &bytes, stop)
    })
}

fn refusal(file: &'static str) -> String {
    match import(file) {
        Ok(i) => panic!("{file} must be refused, read {} solid(s)", i.solids.len()),
        Err(e) => e.to_string(),
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9
}

#[test]
fn a_gap_just_under_twice_the_stated_tolerance_reads_with_a_note() {
    let i = import("edge_gap/edge_gap_018_stated_010.step").expect("0.018 mm is under the 0.02 mm cap");
    assert_eq!(i.solids.len(), 1);
    let g = i.edge_gap;
    assert_eq!(g.cap.stated_mm, Some(0.01));
    assert!(near(g.cap.cap_mm, EDGE_GAP_LIMIT_MM), "{g:?}");
    assert!((g.widest_mm - 0.018).abs() <= 2e-4, "{g:?}");
    assert!(
        i.notes.iter().any(|n| n
            == "an edge lies 0.0180 mm off its face's surface; the file states a tolerance of 0.0100 mm, so the reader accepts up to 0.0200 mm"),
        "never a silent widening: {:?}",
        i.notes
    );
    // The mesh cannot meet the chord on the tilted face: the importer must
    // mesh it coarser, at twice the stated tolerance.
    assert_eq!(g.loose_chord_mm(CHORD), Some(EDGE_GAP_LIMIT_MM));
    let stop = solidcore::kernel::CancelToken::new();
    let at_chord = machining_mesh(&i.solids[0], CHORD, &stop);
    assert!(matches!(at_chord, Err(MeshRefusal::FaceCapped { .. })), "{at_chord:?}");
    let loose = machining_mesh(&i.solids[0], EDGE_GAP_LIMIT_MM, &stop).expect("meshes at 0.02 mm");
    assert!(loose.report.deviation.largest() <= EDGE_GAP_LIMIT_MM, "{:?}", loose.report.deviation);
}

/// #5175: a CURVED edge that lies off its surface adds its gap to the sag of
/// its own chords. Fixture (our own, made up; no part of any real model): a
/// plain cylinder of radius 10 mm and height 15 mm as a STEP translator
/// writes it, with one number edited twice and the stated tolerance set -
/// the top rim circle, in its 3D curve and in its pcurve on the top plane,
/// is drawn at radius 9.991 mm, 0.009 mm inside the wall, and the file
/// states 0.01 mm. At the loose chord of 0.02 mm the rim's chords sag
/// 0.013 mm more: 0.022 mm off the wall. One finer plan leaves room for the
/// gap, and the mesh is handed out measured inside 0.02 mm.
#[test]
fn a_curved_edge_off_its_surface_meshes_at_the_loose_chord_on_one_finer_plan() {
    let i = import("edge_gap/rim_0p009_inside_wall.step").expect("the gap is under the 0.02 mm cap");
    assert_eq!(i.solids.len(), 1);
    assert_eq!(i.edge_gap.cap.stated_mm, Some(0.01));
    assert_eq!(i.edge_gap.loose_chord_mm(CHORD), Some(EDGE_GAP_LIMIT_MM));
    let stop = solidcore::kernel::CancelToken::new();
    // At the chord the gap alone is over it, however fine the plan.
    let at_chord = machining_mesh(&i.solids[0], CHORD, &stop);
    assert!(matches!(at_chord, Err(MeshRefusal::FaceCapped { .. })), "{at_chord:?}");
    let loose = machining_mesh(&i.solids[0], EDGE_GAP_LIMIT_MM, &stop).expect("meshes at 0.02 mm on one finer plan");
    assert!(loose.report.deviation.largest() <= EDGE_GAP_LIMIT_MM, "{:?}", loose.report.deviation);
    assert!(
        loose.report.notes.iter().any(|n| n == "replanned at 1e-2 mm chord to meet the requested 2e-2 mm measured tolerance"),
        "the finer plan is said: {:?}",
        loose.report.notes
    );
    assert!(
        loose.report.notes.iter().any(|n| n.starts_with("face 0: ") && n.ends_with("within the 2e-2 mm asked")),
        "the face over its finer plan is named: {:?}",
        loose.report.notes
    );
}

#[test]
fn a_gap_just_over_twice_the_stated_tolerance_is_refused_by_name() {
    let s = refusal("edge_gap/edge_gap_021_stated_010.step");
    assert!(s.contains("face #46"), "names the face: {s}");
    assert!(
        s.contains(
            "edge 0 lies 0.0210 mm off the face's surface, over the cap of 0.02 mm; \
             the file states a tolerance of 0.01 mm, and the reader accepts twice that, from 0.01 mm to 0.02 mm"
        ),
        "names the gap, the cap and its source: {s}"
    );
}

#[test]
fn a_huge_stated_tolerance_does_not_raise_the_cap_past_its_limit() {
    // The file states 5 mm: the cap stops at 0.02 mm. Up to solidcore
    // 2016386 the reader fitted this face's pcurves itself and the machining
    // mesh refused the 0.021 mm step at the chord. Since fa67b3f5 (#3767)
    // the face reaches the kernel's pcurves, and the gap check refuses it at
    // the read, with the gap, the cap and the stated 5 mm.
    let s = refusal("edge_gap/edge_gap_021_stated_5mm.step");
    assert!(s.contains("face #46"), "names the face: {s}");
    assert!(
        s.contains(
            "edge 0 lies 0.0210 mm off the face's surface, over the cap of 0.02 mm; \
             the file states a tolerance of 5 mm, and the reader accepts twice that, from 0.01 mm to 0.02 mm"
        ),
        "the cap stops at its limit, not at 10 mm: {s}"
    );
}

#[test]
fn a_file_without_a_stated_tolerance_keeps_the_fixed_cap() {
    let i = import("edge_gap/edge_gap_009_unstated.step").expect("0.009 mm is under 0.01 mm");
    assert_eq!(i.edge_gap.cap.stated_mm, None);
    assert!(near(i.edge_gap.cap.cap_mm, MAX_EDGE_GAP_MM));
    // No stated tolerance, no looser mesh: the importer refuses it at the
    // chord, as before #2976.
    assert_eq!(i.edge_gap.loose_chord_mm(CHORD), None);
    let s = refusal("edge_gap/edge_gap_011_unstated.step");
    assert!(
        s.contains("edge 0 lies 0.0110 mm off the face's surface, over the cap of 0.01 mm; the file states no tolerance"),
        "refusal: {s}"
    );
}

#[test]
fn an_inch_files_tolerance_is_converted_to_millimetres() {
    // 0.0003 inch = 0.00762 mm: the cap is 0.01524 mm.
    let i = import("edge_gap/edge_gap_inch_014.step").expect("0.014 mm is under 0.01524 mm");
    let stated = i.edge_gap.cap.stated_mm.expect("stated");
    assert!((stated - 0.00762).abs() <= 1e-9, "{stated}");
    assert!((i.edge_gap.cap.cap_mm - 0.01524).abs() <= 1e-9, "{:?}", i.edge_gap);
    let loose = i.edge_gap.loose_chord_mm(CHORD).expect("a looser mesh");
    assert!((loose - 0.01524).abs() <= 1e-9, "{loose}");
    let s = refusal("edge_gap/edge_gap_inch_016.step");
    assert!(
        s.contains("edge 0 lies 0.0160 mm off the face's surface, over the cap of 0.01524 mm; the file states a tolerance of 0.00762 mm"),
        "refusal: {s}"
    );
}

#[test]
fn the_tracked_fixtures_keep_a_tight_gap_and_no_looser_mesh() {
    for file in ["fig8.step", "fillet_corner.step", "bar_cross_holes.step", "twisted_flank.step"] {
        let i = import(file).unwrap_or_else(|e| panic!("{file} reads: {e}"));
        assert!(i.edge_gap.widest_mm < 1e-3, "{file}: {:?}", i.edge_gap);
        assert_eq!(i.edge_gap.loose_chord_mm(CHORD), None, "{file}");
        assert!(!i.notes.iter().any(|n| n.contains("an edge lies")), "{file}: {:?}", i.notes);
    }
}

/// #6304: the proved reading of a raised edge is never under the edge's
/// true gap. Each fixture's gap is known by construction: the two rims are
/// drawn 0.009 mm and 0.030 mm inside the wall with the file's own pcurves,
/// and the two boxes tilt their top by 0.018 mm and 0.009 mm with no pcurve
/// in the file, so the kernel makes the trims.
#[test]
fn the_proved_reading_is_never_under_the_true_gap() {
    use camcraft_kernel::step_edge_gap::proved_raised_edge_gap;
    for (file, gap) in [
        ("edge_gap/rim_0p009_inside_wall.step", 0.009),
        ("edge_gap/rim_0p030_far_side.step", 0.030),
        ("edge_gap/edge_gap_018_stated_010.step", 0.018),
        ("edge_gap/edge_gap_009_unstated.step", 0.009),
    ] {
        let i = import(file).unwrap_or_else(|e| panic!("{file} reads: {e}"));
        let stop = solidcore::kernel::CancelToken::new();
        let proved = i
            .solids
            .iter()
            .map(|s| proved_raised_edge_gap(&s.record, 0.0, &stop))
            .fold(0.0, f64::max);
        assert!(proved >= gap - 1e-6, "{file}: proved {proved} mm, under the true gap of {gap} mm");
        assert!(
            i.edge_gap.widest_mm >= gap - 1e-6,
            "{file}: read {} mm, under the true gap of {gap} mm",
            i.edge_gap.widest_mm
        );
    }
}

/// #6304: a rim edge with its own pcurves that lies 0.030 mm inside the
/// wall, over the 0.02 mm cap, reads (its vertex is on the wall), and its
/// reading is over the cap. The machining mesh refuses its face at the
/// chord and again at the looser chord: no reading of the gap lets the
/// model pass.
#[test]
fn a_trimmed_edge_over_the_cap_is_refused_by_the_mesh_at_each_chord() {
    let i = import("edge_gap/rim_0p030_far_side.step").expect("the rim's vertex is on the wall, so the file reads");
    assert_eq!(i.solids.len(), 1);
    assert!(i.edge_gap.widest_mm > EDGE_GAP_LIMIT_MM, "read {} mm", i.edge_gap.widest_mm);
    assert_eq!(i.edge_gap.loose_chord_mm(CHORD), Some(EDGE_GAP_LIMIT_MM));
    let stop = solidcore::kernel::CancelToken::new();
    for chord in [CHORD, EDGE_GAP_LIMIT_MM] {
        match machining_mesh(&i.solids[0], chord, &stop) {
            Err(MeshRefusal::FaceCapped { face: 0, sag, tol }) => {
                assert!(sag > EDGE_GAP_LIMIT_MM, "chord {chord}: sag {sag} mm");
                assert!(near(tol, chord), "chord {chord}: tolerance {tol} mm");
            }
            Err(e) => panic!("chord {chord}: the rim face must be refused as capped, got {e}"),
            Ok(_) => panic!("chord {chord}: the rim must not mesh"),
        }
    }
}

/// #2903 item 4: the bowed seam of the #5175 fixture past the cap is never
/// meshed. The same cylinder with its top rim circle drawn at radius 9.979
/// mm (3D curve and pcurve): 0.021 mm inside the wall, past twice the
/// stated 0.01 mm and past the 0.02 mm cap.
#[test]
fn a_curved_edge_bowed_past_twice_the_stated_tolerance_is_never_meshed() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/edge_gap/rim_0p009_inside_wall.step");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(text.matches(",9.991);").count(), 2, "fixture layout changed");
    let bytes = text.replace(",9.991);", ",9.979);").into_bytes();
    let read = bounded_cancel("rim 0.021 mm inside", CASE_TIMEOUT, move |stop| {
        import_step(&mut SolidcoreKernel::default(), &bytes, stop)
    });
    // Observed (#2903): refused at the read. The rim's vertex stays on the
    // wall (radius 10), so it sits the bow off its own edges, over the
    // vertex limit the file's tolerance gives.
    match read {
        Ok(i) => panic!("a rim bowed 0.021 mm off its wall must be refused, read {} solid(s)", i.solids.len()),
        Err(e) => {
            let s = e.to_string();
            assert!(s.contains("first #15 at check: a vertex sits 2.100e-2 mm off its edges"), "refusal: {s}");
            assert!(s.contains("(limit 0.01 mm; the file states a tolerance of 0.01 mm)"), "refusal: {s}");
        }
    }
}

/// #6594 (owner decision O4): the import measures each edge of a solid, and
/// a measured gap is never under the true gap of the fixture.
#[test]
fn each_edge_gap_the_import_measures_is_never_under_the_true_gap() {
    for (file, gap) in [
        ("edge_gap/rim_0p009_inside_wall.step", 0.009),
        ("edge_gap/rim_0p030_far_side.step", 0.030),
        ("edge_gap/edge_gap_018_stated_010.step", 0.018),
        ("edge_gap/edge_gap_009_unstated.step", 0.009),
    ] {
        let i = import(file).unwrap_or_else(|e| panic!("{file} reads: {e}"));
        let mut widest = 0.0_f64;
        for s in &i.solids {
            assert_eq!(s.edge_gaps.len(), s.record.edges.len(), "{file}: one entry for each edge");
            for g in s.edge_gaps.iter().flatten() {
                assert!(g.is_finite() && *g >= 0.0, "{file}: {g}");
                widest = widest.max(*g);
            }
        }
        assert!(widest >= gap - 1e-6, "{file}: measured {widest} mm, under the true gap of {gap} mm");
    }
}

/// #6594: each arm that marks an edge "not measured", on a clean box whose
/// twelve edges all measure.
#[test]
fn an_edge_that_cannot_be_measured_is_marked_not_guessed() {
    use camcraft_kernel::step_edge_gap::{MEASURED_EDGES_MAX, measured_edge_gaps, measured_edge_gaps_upto};
    let i = import("box.step").unwrap_or_else(|e| panic!("box reads: {e}"));
    let record = &i.solids[0].record;
    let n = record.edges.len();
    assert_eq!(n, 12);
    let stop = solidcore::kernel::CancelToken::new();
    let all = measured_edge_gaps(record, &stop);
    assert!(all.iter().all(|g| g.is_some_and(|g| (0.0..1e-3).contains(&g))), "{all:?}");
    assert_eq!(i.solids[0].edge_gaps, all, "the import keeps the same reading");
    assert!(n <= MEASURED_EDGES_MAX);
    // The edge limit: at it, every edge; one under it, none.
    assert!(measured_edge_gaps_upto(record, &stop, n).iter().all(Option::is_some));
    assert!(measured_edge_gaps_upto(record, &stop, n - 1).iter().all(Option::is_none));
    // An edge whose tolerance is not a finite positive number is not measured.
    for bad in [0.0, -0.01, f64::NAN] {
        let mut r = record.clone();
        r.edges[3].tolerance = bad;
        let gaps = measured_edge_gaps(&r, &stop);
        assert_eq!(gaps.len(), n);
        assert_eq!(gaps[3], None, "tolerance {bad}");
    }
    // A set stop measures nothing.
    let stopped = solidcore::kernel::CancelToken::new();
    stopped.cancel();
    assert!(measured_edge_gaps(record, &stopped).iter().all(Option::is_none));
    // A record with no edges gives an empty list.
    let mut empty = record.clone();
    empty.edges.clear();
    assert!(measured_edge_gaps(&empty, &stop).is_empty());
}

/// The cylinder of `rim_0p009_inside_wall.step` with its top rim drawn at
/// `radius` mm, inside its wall of 10 mm.
fn rim_at(radius: &'static str) -> StepImport {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/edge_gap/rim_0p009_inside_wall.step");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(text.matches(",9.991);").count(), 2, "fixture layout changed");
    let bytes = text.replace(",9.991);", &format!(",{radius});")).into_bytes();
    let read = bounded_cancel("rim", CASE_TIMEOUT, move |stop| import_step(&mut SolidcoreKernel::default(), &bytes, stop));
    read.unwrap_or_else(|e| panic!("the rim at {radius} reads: {e}"))
}

/// #6594: the kernel's bound at the edge's tolerance is near the tolerance,
/// whatever the gap is. The measured gap is close to the true distance of
/// the rim (0, 0.003 and 0.006 mm from its wall), and never under it.
#[test]
fn a_loose_bound_is_asked_again_and_stays_over_the_true_distance() {
    for (radius, truth) in [("10.", 0.0), ("9.997", 0.003), ("9.994", 0.006)] {
        let i = rim_at(radius);
        let s = &i.solids[0];
        let (body, order) = solidcore_ops::Body::from_record(&s.record, true).expect("a body");
        let at = |n: usize| match s.record.edges[n].curve {
            solidcore_record::brep::Curve::Circle { radius: r, .. } => (r - (10.0 - truth)).abs() < 1e-9,
            _ => false,
        };
        let rims: Vec<usize> = (0..s.record.edges.len()).filter(|&n| at(n)).collect();
        assert!(!rims.is_empty(), "{radius}: the rim is a circle edge");
        for n in rims {
            let old = body.edge_trim_gap_bound(&order, n, s.record.edges[n].tolerance).expect("asked").expect("proved");
            let new = s.edge_gaps[n].expect("measured");
            eprintln!("rim {radius}: true {truth}, at the tolerance {old}, measured {new}");
            assert!(new >= truth, "{radius}: measured {new} mm, under the true {truth} mm");
            assert!(new <= truth + 3e-4, "{radius}: measured {new} mm is not close to {truth} mm");
            assert!(old >= new + 1e-3, "{radius}: the first bound {old} mm was not loose");
        }
    }
}

/// #6594: the face table runs a line edge between its vertices, so a vertex
/// off the edge's own line moves the line that a ride follows. The measured
/// gap holds that distance, on the edges of that vertex only.
#[test]
fn a_vertex_off_its_line_is_part_of_the_measured_gap() {
    use camcraft_kernel::step_edge_gap::measured_edge_gaps;
    let i = import("box.step").unwrap_or_else(|e| panic!("box reads: {e}"));
    let stop = solidcore::kernel::CancelToken::new();
    let mut r = i.solids[0].record.clone();
    for v in &mut r.vertices {
        v.tolerance = 0.01;
    }
    for e in &mut r.edges {
        e.tolerance = 0.01;
    }
    r.vertices[0].point[0] += 0.003;
    let gaps = measured_edge_gaps(&r, &stop);
    for (e, g) in r.edges.iter().zip(&gaps) {
        let g = g.expect("measured");
        if e.vertices.contains(&0) {
            assert!((0.003..0.003_1).contains(&g), "{g}");
        } else {
            assert!(g < 1e-6, "{g}");
        }
    }
    // Past what the tolerances allow the table reads no line at all.
    r.vertices[0].point[0] += 0.05;
    let views = camcraft_kernel::brep_view::edges_of(&r);
    assert!(views.contains(&camcraft_kernel::brep_view::EdgeKind::Unread));
}
