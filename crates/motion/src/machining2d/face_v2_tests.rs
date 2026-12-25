//! #4885: the refusals of the V2 Face that read the settings and the tool.
//! The toolpath laws are in `tests/kernel_laws/face_v2.rs` and the app
//! (`view_prefs/planner_compare_face.rs`).

use super::*;

fn params() -> FaceParams {
    FaceParams {
        tool_diameter: 8.0,
        edge_over: [0.0; 2],
        stepover: 4.0,
        clearance_z: 10.0,
        cut_z: -1.0,
        top_z: None,
        stepdown: None,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        holes: FaceHoles::Lift,
        stock_top: Some(0.0),
    }
}

/// A cutter of Ø8: flute 15, shank Ø8 to 55, holder Ø44 to 90 (the facts of a catalog end mill).
fn bands() -> Vec<Band> {
    vec![
        Band { name: "flute".into(), lo: 0.0, hi: 15.0, r: 4.0 },
        Band { name: "shank".into(), lo: 15.0, hi: 55.0, r: 4.0 },
        Band { name: "holder".into(), lo: 55.0, hi: 90.0, r: 22.0 },
    ]
}

fn job<'a>(b: &'a [Band], o: &'a [Obstacle]) -> FaceV2Job<'a> {
    FaceV2Job { stock: [0.0, 0.0, 80.0, 50.0], stock_bottom: -50.0, flat_width: 8.0, lead_height: None, flute: b.first().cloned(), bands: b.get(1..).unwrap_or(&[]), obstacles: o }
}

fn jaw(who: &str, bx: [f64; 6]) -> Obstacle {
    Obstacle { who: who.to_string().into(), bx }
}

fn refusal(p: &FaceParams, j: &FaceV2Job<'_>) -> String {
    let why = face_v2(p, j).expect_err("V2 refuses").to_string();
    assert!(why.starts_with(V2_FACE) || why.contains(V2_FACE), "{why}");
    assert!(why.contains("turn DEBUGGING V2 PATHS off for the old planner") || why.contains("Face:"), "{why}");
    why
}

#[test]
fn the_recorded_job_is_planned_with_a_note_free_zigzag() {
    let b = bands();
    let path = face_v2(&params(), &job(&b, &[])).expect("plans");
    assert!(path.moves.len() > 26 && path.notes.is_empty(), "{:?}", path.notes);
}

#[test]
fn each_setting_that_v2_does_not_plan_is_refused_by_name() {
    let b = bands();
    assert!(refusal(&FaceParams { blend_turns: true, ..params() }, &job(&b, &[])).contains("Arc turns at row ends"));
    assert!(refusal(&FaceParams { holes: FaceHoles::CutAir, ..params() }, &job(&b, &[])).contains("Holes to Lift over"));
    assert!(refusal(&FaceParams { holes: FaceHoles::Through, ..params() }, &job(&b, &[])).contains("Holes to Lift over"));
    assert!(refusal(&FaceParams { stock_top: None, ..params() }, &job(&b, &[])).contains("remaining stock top"));
    assert!(refusal(&FaceParams { edge_over: [1.0, 0.0], ..params() }, &job(&b, &[])).contains("overhang"));
}

#[test]
fn the_step_is_held_to_the_flat_and_a_lead_edge_to_its_height() {
    let b = bands();
    let wide = FaceV2Job { flat_width: 48.4, ..job(&b, &[]) };
    let big = FaceParams { tool_diameter: 60.0, stepover: 55.0, ..params() };
    let why = refusal(&big, &wide);
    assert!(why.contains("55.000") && why.contains("48.400"), "{why}");
    let deep = FaceV2Job { lead_height: Some(0.5), ..job(&b, &[]) };
    assert!(refusal(&params(), &deep).contains("usable edge"));
    assert!(refusal(&params(), &FaceV2Job { stock: [0.0, 5.0, 80.0, 5.0], ..job(&b, &[]) }).contains("no width"));
}

#[test]
fn the_stock_is_an_obstacle_for_each_band_of_the_assembly() {
    let b = bands();
    // A single cut of 20 mm under a flute of 15: the bite is deeper than the usable edge.
    let deep = FaceParams { cut_z: -20.0, clearance_z: 30.0, ..params() };
    assert!(refusal(&deep, &job(&b, &[])).contains("usable edge of this cutter (15.000 mm)"));
    // In steps of 10 each bite is within the flute, and the shank starts 15 above the tip: all above the stock.
    let steps = FaceParams { cut_z: -20.0, clearance_z: 30.0, stepdown: Some(10.0), top_z: Some(0.0), ..params() };
    assert!(face_v2(&steps, &job(&b, &[])).is_ok());
    // A cutter whose shank starts at 5 mm cannot cut a bite of 8: the shank would stand 3 mm in the stock.
    let short = vec![Band { name: "flute".into(), lo: 0.0, hi: 20.0, r: 4.0 }, Band { name: "shank".into(), lo: 5.0, hi: 40.0, r: 6.0 }];
    let why = refusal(&FaceParams { cut_z: -8.0, ..params() }, &job(&short, &[]));
    assert!(why.contains("the shank (Ø12.0) would stand 3.000 mm in the stock"), "{why}");
}

#[test]
fn a_cut_under_the_stock_bottom_is_refused() {
    let b = bands();
    let why = refusal(&params(), &FaceV2Job { stock_bottom: 0.0, ..job(&b, &[]) });
    assert!(why.contains("under the bottom of the stock"), "{why}");
}

#[test]
fn an_obstacle_is_kept_off_by_the_band_that_reaches_it_and_nothing_is_dropped_for_standing_inside_the_stock() {
    let b = bands();
    // A jaw 1 mm from the stock end, the whole height: refused, named, with its place.
    let near = [jaw("fixture 'jaw'", [81.0, -10.0, 0.0, 90.0, 60.0, 40.0])];
    let why = refusal(&params(), &job(&b, &near));
    assert!(why.contains("no safe air entry beside the stock") && why.contains("the fixture 'jaw' at X81.000 to X90.000"), "{why}");
    // A clamp standing inside the stock rectangle, 6 mm over the cut: refused as well.
    let clamp = [jaw("fixture 'clamp'", [36.0, 1.0, -1.0, 44.0, 5.0, 5.0])];
    let why = refusal(&params(), &job(&b, &clamp));
    assert!(why.contains("would cut into the fixture 'clamp'") && !why.contains("safe air entry"), "{why}");
    // A part inside the stock that stops at Cut Z is no obstacle.
    let part = [jaw("part", [20.0, 10.0, -50.0, 60.0, 40.0, -1.0])];
    assert!(face_v2(&params(), &job(&b, &part)).is_ok());
    // A jaw on the low side along the first row that hangs over the edge.
    let low = [jaw("fixture 'low'", [-10.0, -9.0, 0.0, 90.0, -0.5, 40.0])];
    assert!(refusal(&params(), &job(&b, &low)).contains("safe air entry"));
    assert!(refusal(&params(), &job(&b, &near)).contains("no safe air entry beside the stock"));
    // Steel beyond the reach of the disc, and none, plan.
    let far = [jaw("far", [90.0, -10.0, 0.0, 99.0, 60.0, 40.0])];
    assert!(face_v2(&params(), &job(&b, &far)).is_ok());
    // A jaw out of reach of the cutter at the height of the holder only: the holder (Ø44, from 55) reaches it, 12 mm out.
    let high = [jaw("fixture 'high'", [104.0, -10.0, 60.0, 110.0, 60.0, 80.0])];
    assert!(refusal(&params(), &job(&b, &high)).contains("the holder of the tool reaches 22.000 mm"));
    // And the same jaw below the holder's lowest point is out of its reach.
    let low_jaw = [jaw("fixture 'under'", [104.0, -10.0, 0.0, 110.0, 60.0, 40.0])];
    assert!(face_v2(&params(), &job(&b, &low_jaw)).is_ok());
}

#[test]
fn contact_at_exactly_the_reach_counts_and_the_row_end_of_the_guide_is_read_as_emitted() {
    let b = bands();
    // The rows end 5 mm past the stock (4 mm radius and 1 mm air): a jaw at X85.0001 stands 0.0001 beyond the cutter
    // but the guide grows its rows by a quarter of its tolerance, so the read must use the true end.
    let touching = [jaw("fixture 'touch'", [85.0, -10.0, 0.0, 90.0, 60.0, 40.0])];
    assert!(refusal(&params(), &job(&b, &touching)).contains("safe air entry"));
}

#[test]
fn the_box_stock_has_material_inside_its_rectangle_and_nowhere_else() {
    use camcraft_pathkernel::load::StockRead;
    let b = stock::BoxStock::new(V2_FACE, [0.0, 0.0, 80.0, 50.0]).expect("box");
    for (x, y, want) in [(40.0, 25.0, true), (0.0, 0.0, true), (80.0, 50.0, true), (-0.01, 25.0, false), (80.01, 25.0, false), (40.0, -0.01, false), (40.0, 50.01, false)] {
        assert_eq!(b.material_at(Point2::new(x, y)), Some(want), "({x}, {y})");
    }
    assert_eq!(b.boundary().len(), 1, "the outline of the stock is read, so that no sliver is lost");
}

#[test]
fn the_proof_of_cover_names_the_place_that_the_flat_leaves() {
    let rows = [(0.0, -5.0, 85.0), (4.0, 85.0, -5.0), (8.0, -5.0, 85.0)];
    assert_eq!(stock::uncovered(&rows, [0.0, 0.0, 80.0, 8.0], 4.0), None);
    assert!(stock::uncovered(&rows[..2], [0.0, 0.0, 80.0, 12.0], 4.0).is_some_and(|w| w.contains("Y8.000 to Y12.000")));
    assert!(stock::uncovered(&rows, [0.0, 0.0, 80.0, 8.0], 1.5).is_some_and(|w| w.contains("uncut")), "a thinner flat leaves a band");
    assert!(stock::uncovered(&[(4.0, -5.0, 70.0)], [0.0, 0.0, 80.0, 8.0], 4.0).is_some_and(|w| w.contains("stops short")));
}

#[test]
fn a_step_equal_to_the_flat_is_a_full_slot_of_the_flat_and_a_hair_less_is_not() {
    let b = bands();
    // A bull nose of Ø10 with a corner radius 1: flat 8. Stock 15 wide, step 8: the second row takes the whole flat.
    let nose = FaceV2Job { stock: [0.0, 0.0, 80.0, 15.0], flat_width: 8.0, ..job(&b, &[]) };
    let p = FaceParams { tool_diameter: 10.0, stepover: 8.0, ..params() };
    let why = refusal(&p, &nose);
    assert!(why.contains("on the flat") || why.contains("full width"), "{why}");
    let hair = face_v2(&FaceParams { stepover: 7.999, ..p }, &nose);
    assert!(hair.is_ok(), "{:?}", hair.err().map(|e| e.to_string()));
}

#[test]
fn the_work_is_bounded_before_any_planning() {
    let b = bands();
    // 59 rows on 2000 levels: 118 000 cuts, over the bound of 100 000: refused at once, not planned.
    let long = FaceV2Job { stock: [0.0, 0.0, 10.0, 236.0], stock_bottom: -50.0, ..job(&b, &[]) };
    let p = FaceParams { stepover: 4.0, cut_z: 0.0, stepdown: Some(0.5), top_z: Some(1000.0), stock_top: Some(1000.0), clearance_z: 1100.0, ..params() };
    let why = refusal(&p, &long);
    assert!(why.contains("too much work (59 rows on 2000 levels)"), "{why}");
}

#[test]
fn a_connector_is_read_along_its_segments_not_at_its_ends() {
    // Stock corner at (0, 0), radius 4, air margin 1: both ends of the connector stand 4.6 mm from the stock, its
    // middle only 3.25 mm: a read of the ends would call it clear.
    let l = rows::Layout { stock: [0.0, 0.0, 80.0, 50.0], r: 4.0, f: 4.0, g: 1.0, n: 2, pitch: 3.0, step: 4.0 };
    let (a, b) = (Point2::new(-4.6, 0.0), Point2::new(0.0, -4.6));
    assert!(entry::outside(&l, &[a]) && entry::outside(&l, &[b]), "each end alone is clear");
    assert!(!entry::outside(&l, &[a, b]), "the segment between them is not");
    assert!(entry::outside(&l, &[Point2::new(-5.0, 0.0), Point2::new(-5.0, 30.0)]), "a straight connector along the air corridor is clear");
}

#[test]
fn a_stack_with_no_flute_is_refused_and_the_shank_is_never_the_edge() {
    let b = bands();
    // The shank alone, as the first band: it is not the flute, so there is no usable edge.
    let no_flute = FaceV2Job { flute: None, bands: &b[1..], ..job(&b, &[]) };
    let why = refusal(&params(), &no_flute);
    assert!(why.contains("needs the flute of the tool"), "{why}");
    // With the flute the same job plans.
    assert!(face_v2(&params(), &job(&b, &[])).is_ok());
}

/// #8900: the last row comes from the lattice of the kernel and stands up to one of its steps under its
/// exact place. The proof of cover read that as a band left uncut and refused 32 of the 256 inch widths here.
#[test]
fn every_inch_width_is_planned_and_a_real_gap_is_still_refused() {
    let b = [Band { name: "flute".into(), lo: 0.0, hi: 15.0, r: 3.175 }];
    let p = FaceParams { tool_diameter: 6.35, stepover: 3.0, ..params() };
    let width = |w: f64| face_v2(&p, &FaceV2Job { stock: [-50.8, -0.5 * w, 50.8, 0.5 * w], flat_width: 6.35, ..job(&b, &[]) });
    let refused: Vec<String> = (64..320).map(|k| f64::from(k) * 25.4 / 64.0).filter_map(|w| width(w).err().map(|e| format!("{w}: {e}"))).collect();
    assert!(refused.is_empty(), "{} of 256 widths are refused: {:?}", refused.len(), refused.first());
    assert!(width(27.384_375).is_ok(), "1 5/64 in");
    // The same rows with a gap of 0.01 mm: between two rows, and at the far edge.
    let rows = [(0.0, -5.0, 85.0), (4.0, -5.0, 85.0)];
    assert!(stock::uncovered(&rows, [0.0, 0.0, 80.0, 4.0], 1.995).is_some_and(|w| w.contains("Y1.995 to Y2.005")));
    assert!(stock::uncovered(&rows, [0.0, 0.0, 80.0, 6.01], 2.0).is_some_and(|w| w.contains("Y6.000 to Y6.010")));
}
