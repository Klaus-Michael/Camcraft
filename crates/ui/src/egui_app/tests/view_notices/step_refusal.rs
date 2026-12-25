//! #7019: a refused STEP solid leads its notice with the refused count,
//! the gap and the tolerance in mm, and the recovery advice; the kernel's
//! own diagnostic stays one click away and the document is unchanged. A
//! STEP solid refused for any other cause shows its whole reason at once.
//! The STEP file is the #3252 fixture of
//! crates/kernel/tests/step_short_edge.rs
//! (`refuse_an_unhealed_source_with_an_open_gap_between_curves`:
//! split_box(0., SPLIT_X + 0.0008) over testdata/models/box.step), so the
//! reason is the real kernel message, through the real error path.
//! Gate map: covers ui::egui_app::import_failure.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::path::Path;

use super::super::*;

/// The split box of step_short_edge.rs, stating 0.001 mm, with the long
/// spline receded 0.0008 mm from its neighbour (no vertex offset).
fn open_gap_box() -> String {
    const SPLIT_X: f64 = 0.0007;
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/box.step");
    let boxed = std::fs::read_to_string(path).expect("box.step");
    let (vertex_y, spline_start) = (-0.0_f64, SPLIT_X + 0.0008);
    let entities = format!(
        "#166 = CARTESIAN_POINT('', ({SPLIT_X},{vertex_y},0.));
#167 = VERTEX_POINT('', #166);
#168 = CARTESIAN_POINT('', ({spline_start},0.,0.));
#169 = EDGE_CURVE('', #167,#73,#172,.T.);
#170 = ORIENTED_EDGE('',*,*,#169,.T.);
#171 = ORIENTED_EDGE('',*,*,#169,.T.);
#172 = B_SPLINE_CURVE_WITH_KNOTS('',3,(#168,#173,#174,#159),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);
#173 = CARTESIAN_POINT('', (0.34,0.,0.));
#174 = CARTESIAN_POINT('', (0.67,0.,0.));"
    );
    boxed
        .replace("1.0E-6, #12", "0.001, #12")
        .replace("#158 = CARTESIAN_POINT('', (0.0, 0.0, 0.0));", &format!("#158 = CARTESIAN_POINT('', (0.0, {vertex_y}, 0.0));"))
        .replace("#122 = LINE('', #123, #124);", "#122 = B_SPLINE_CURVE_WITH_KNOTS('',1,(#123,#111),.UNSPECIFIED.,.F.,.F.,(2,2),(0.,1.),.UNSPECIFIED.);")
        .replace("#72, #73, #110", "#72, #167, #110")
        .replace("#21, #22", "#21, #170, #22")
        .replace("#28, #29", "#28, #171, #29")
        .replace("#165 = CARTESIAN_POINT", &format!("{entities}\n#165 = CARTESIAN_POINT"))
}

/// The shell after a real import of `step`, written as part.step in a
/// folder of its own (`tag`).
fn after_import(tag: &str, step: String) -> Harness<'static, ShellUi> {
    let dir = std::env::temp_dir().join(format!("camcraft-7019-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("part.step");
    std::fs::write(&path, step).expect("write the fixture");
    let mut h = shell_harness();
    h.run();
    let before = (h.state().state.history.done_len(), h.state().state.doc_version);
    h.state_mut().state.run(CommandKind::ImportFile(path));
    let mut frames = 0;
    while h.state().state.import_in_progress() {
        assert!(frames < 20_000, "import did not finish in 20000 frames");
        h.run_steps(1);
        std::thread::yield_now();
        frames += 1;
    }
    h.run_steps(3);
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!((h.state().state.history.done_len(), h.state().state.doc_version), before, "the document is unchanged");
    h
}

#[test]
fn a_refused_step_solid_leads_with_its_gap_tolerance_and_recovery() {
    let mut h = after_import("gap", open_gap_box());
    let before = (h.state().state.history.done_len(), h.state().state.doc_version);
    let failure = h.state().state.import_failure().clone().expect("the import is refused");
    let reason = failure.reason.clone();
    assert!(reason.contains("1 of 1 solid item(s) refused"), "{reason}");
    assert!(reason.contains("SmTrimmingTools::Test"), "the kernel diagnostic stays whole: {reason}");
    // Captured from this fixture at the base commit: "corrupt STEP: solidcore:
    // import_step produced an invalid result: 1 of 1 solid item(s) refused;
    // first #16 at check: before healing: 13 edges, maximum vertex-to-endpoint
    // gap 8.000e-4 mm; after healing: 12 edges, maximum gap 1.500e-3 mm; source
    // validation failed: SmTrimmingTools::Test #0 Edge/Edge Gap: Gap between
    // edge endPoints exceeds tolerance (offset=0.0008, tolerance=0.000175)
    // [owner SmLoop] - re-export the model, or import an STL".
    let lead = "1 of 1 solids refused: a gap of 0.0008 mm is over the 0.000175 mm tolerance.";
    assert!(h.query_by_label(lead).is_some(), "the notice leads with the readings: {reason}");
    assert!(
        h.query_by_label(
            "Export a fresh STEP file from the CAD system and import it again. \
             An STL file keeps no exact surfaces, so it is not an equal substitute."
        )
        .is_some(),
        "and the recovery advice"
    );
    let rows = crate::egui_app::issues_card::rows::collect(&h.state().state);
    assert!(
        rows.iter().any(|r| r.cause.starts_with("Import of part.step failed: 1 of 1 solids refused")),
        "the Issues card row leads the same way: {rows:?}"
    );
    h.get_by_label("Kernel diagnostic").click();
    h.run_steps(3);
    assert!(h.query_by_label(&reason).is_some(), "the full diagnostic stays available");
    assert_eq!((h.state().state.history.done_len(), h.state().state.doc_version), before, "the document is unchanged");
}

/// The inch cube with its solid moved to a context that states no unit
/// (`solid_in_unitless_context_is_refused` of
/// crates/kernel/tests/step_short_units.rs).
fn unitless_solid() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/short_units_inch.step");
    let text = std::fs::read_to_string(path).expect("short_units_inch.step").replace(
        "#10 = ADVANCED_BREP_SHAPE_REPRESENTATION('', (#16), #11);",
        "#10 = ADVANCED_BREP_SHAPE_REPRESENTATION('', (#16), #902);\n\
         #902 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) REPRESENTATION_CONTEXT('', '') );",
    );
    assert!(text.contains("#902 ="), "the fixture must move the solid to a context with no unit");
    text
}

#[test]
fn a_step_solid_refused_for_no_gap_shows_its_cause_at_once() {
    let h = after_import("unit", unitless_solid());
    let reason = h.state().state.import_failure().clone().expect("the import is refused").reason;
    assert!(reason.contains("1 of 1 solid item(s) refused"), "{reason}");
    assert!(reason.contains("context #902 states no length unit"), "{reason}");
    assert!(h.query_by_label(&reason).is_some(), "the notice shows the whole reason without a click: {reason}");
    assert!(h.query_by_label("Kernel diagnostic").is_none(), "nothing is folded away");
    let rows = crate::egui_app::issues_card::rows::collect(&h.state().state);
    assert!(
        rows.iter().any(|r| r.cause.starts_with("Import of part.step failed: ") && r.cause.contains("context #902 states no length unit")),
        "the Issues card row names the cause: {rows:?}"
    );
}
