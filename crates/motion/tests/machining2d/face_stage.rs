//! #6549: a Face with a stepdown and no Top Z stages from the stock top
//! (two 0.5 mm passes for 1 mm of stock), and every plunge rapids to a
//! plunge height over the material before it feeds down.
//!
//! Gate map (#6549): covers camcraft_motion::machining2d (face, face_stage).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{face_over, face_over_kept, FaceHoles, FaceKeep, FaceParams, GenError};

fn plate() -> Region {
    let (hx, hy) = (20.0, 10.0);
    Region::new(vec![Loop::new(vec![
        Point2::new(-hx, -hy),
        Point2::new(hx, -hy),
        Point2::new(hx, hy),
        Point2::new(-hx, hy),
    ])
    .unwrap()])
    .unwrap()
}

/// Face at Z 0 under clearance 26, stock top at +1.
fn p(stepdown: Option<f64>, stock_top: Option<f64>) -> FaceParams {
    FaceParams {
        tool_diameter: 12.0,
        edge_over: [0.0; 2],
        stepover: 8.0,
        clearance_z: 26.0,
        cut_z: 0.0,
        top_z: None,
        stepdown,
        feed: 500.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        holes: FaceHoles::default(),
        stock_top,
    }
}

fn run(p: &FaceParams) -> Toolpath {
    face_over(&plate(), p, 0.0, None).expect("a face path")
}

fn refuses(p: &FaceParams, reason: &str) {
    let err = face_over(&plate(), p, 0.0, None).expect_err("unsafe Face must refuse");
    assert_eq!(err, GenError::Invalid(reason.into()));
}

/// The Z of each level a feed move cuts at, in order, once each.
fn levels(t: &Toolpath) -> Vec<f64> {
    let mut zs: Vec<f64> = Vec::new();
    for m in t.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        if zs.last() != Some(&m.to.z) {
            zs.push(m.to.z);
        }
    }
    zs
}

/// The Z each plunge starts from and ends at.
fn plunges(t: &Toolpath) -> Vec<(f64, f64)> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (m.from.z, m.to.z)).collect()
}

#[test]
fn stepdown_without_top_z_cuts_two_half_millimetre_passes() {
    let t = run(&p(Some(0.5), Some(1.0)));
    assert_eq!(levels(&t), vec![0.5, 0.0], "1 mm of stock, 0.5 mm stepdown: two passes");
    assert!(t.notes.iter().any(|n| n.contains("staged from the stock top")), "the staging is stated: {:?}", t.notes);
}

#[test]
fn plunge_rapids_to_the_feed_height_over_the_stock() {
    let t = run(&p(Some(0.5), Some(1.0)));
    let ps = plunges(&t);
    assert_eq!(ps.len(), 2);
    // First level: over the stock top (1) by the 2 mm plunge height; the
    // second level: over the level above (0.5).
    assert_eq!(ps[0], (3.0, 0.5), "first plunge feeds only from stock top + 2");
    assert_eq!(ps[1], (2.5, 0.0), "second plunge feeds only from the cut level + 2");
}

#[test]
fn one_level_plunge_stops_over_the_stock_not_the_clearance_plane() {
    let t = run(&p(None, Some(1.0)));
    assert_eq!(levels(&t), vec![0.0]);
    assert_eq!(plunges(&t), vec![(3.0, 0.0)]);
}

#[test]
fn unknown_stock_keeps_the_whole_drop_at_plunge_feed() {
    let t = run(&p(None, None));
    assert_eq!(levels(&t), vec![0.0]);
    assert_eq!(plunges(&t), vec![(26.0, 0.0)]);
}

#[test]
fn stock_within_one_stepdown_stays_one_level() {
    for stock in [0.75, 1.0] {
        let t = run(&p(Some(1.0), Some(stock)));
        assert_eq!(levels(&t), vec![0.0]);
        assert!(!t.notes.iter().any(|n| n.contains("staged from the stock top")));
    }
}

#[test]
fn a_set_top_z_without_stock_feeds_later_levels_from_the_level_above() {
    let mut q = p(Some(0.5), None);
    q.top_z = Some(1.0);
    let t = run(&q);
    // No stock top: the first drop starts at the clearance plane as before;
    // the second level is entered over the cut level above (0.5 + 2).
    assert_eq!(plunges(&t), vec![(26.0, 0.5), (2.5, 0.0)]);
}

#[test]
fn a_keepout_on_the_level_feeds_from_the_stock_top_not_the_level_above() {
    let at = |_z: f64| Ok(center_keepout());
    let keep = FaceKeep { names: "box".into(), at: &at };
    let t = face_over_kept(&plate(), &p(Some(0.5), Some(1.0)), 0.0, None, Some(&keep)).expect("a path");
    let ps = plunges(&t);
    assert!(ps.len() >= 2, "{ps:?}");
    assert!(ps.iter().all(|&(from, _)| from == 3.0), "every drop stops at stock top + 2: {ps:?}");
}

fn center_keepout() -> Region {
    Region::new(vec![Loop::new(vec![
        Point2::new(-2.0, -2.0),
        Point2::new(2.0, -2.0),
        Point2::new(2.0, 2.0),
        Point2::new(-2.0, 2.0),
    ])
    .unwrap()])
    .unwrap()
}

#[test]
fn a_lower_level_cannot_reopen_stock_that_the_previous_level_skipped() {
    let at = |z: f64| Ok(if z == 7.0 { center_keepout() } else { Region::empty() });
    let keep = FaceKeep { names: "box".into(), at: &at };
    let err = face_over_kept(&plate(), &p(Some(3.0), Some(10.0)), 0.0, None, Some(&keep))
        .expect_err("a shrinking keep-out can reopen a full step of uncleared stock");
    assert_eq!(err, GenError::Invalid("Face keep-out reopens material skipped by the previous level".into()));
}

#[test]
fn a_stepdown_with_neither_stock_nor_top_refuses() {
    refuses(&p(Some(0.5), None), "Face stepdown needs a stock top or an explicit Top Z");
}

#[test]
fn a_top_below_stock_must_still_obey_the_first_stepdown() {
    let mut q = p(Some(1.0), Some(8.0));
    q.top_z = Some(4.0);
    refuses(&q, "Face stock above Top Z exceeds the first stepdown");
    q.stock_top = Some(5.0);
    assert_eq!(levels(&run(&q)), vec![4.0, 3.0, 2.0, 1.0, 0.0]);
}

#[test]
fn auto_staging_refuses_a_first_cut_at_or_above_clearance() {
    for stock in [6.0, 10.0] {
        let q = FaceParams { clearance_z: 5.0, ..p(Some(1.0), Some(stock)) };
        refuses(&q, "clearance plane not above the first cut level");
    }
}

#[test]
fn auto_staging_checks_the_material_even_when_the_first_cut_is_below_clearance() {
    let mut q = FaceParams { clearance_z: 5.5, ..p(Some(1.0), Some(6.0)) };
    refuses(&q, "Face clearance plane below the staged material top");
    q.clearance_z = 6.0;
    let t = run(&q);
    assert_eq!(levels(&t), vec![5.0, 4.0, 3.0, 2.0, 1.0, 0.0]);
    assert_eq!(plunges(&t)[0], (6.0, 5.0));
}

#[test]
fn face_ladder_cannot_lose_a_level_to_tolerance_or_post_rounding() {
    // #8211: a rest under the post gap goes into the last bite, no level
    // stands nearer than the gap.
    for stock in [0.5000000001, 0.5003] {
        assert_eq!(levels(&run(&p(Some(0.5), Some(stock)))), vec![0.0], "{stock}");
    }
    // A Top Z nearer the cut than the gap, as the user set it, still refuses.
    let q = FaceParams { top_z: Some(0.005), ..p(Some(0.5), Some(0.3)) };
    refuses(&q, "Face levels are too close to post as distinct heights");
    let q = FaceParams { clearance_z: 1.005, ..p(Some(1.5), Some(1.0)) };
    let t = run(&q);
    assert_eq!(levels(&t), vec![0.0]);
    assert_eq!(plunges(&t), vec![(1.005, 0.0)]);
    let q = FaceParams { clearance_z: 0.005, ..p(Some(1.5), Some(0.0)) };
    refuses(&q, "Face levels are too close to post as distinct heights");
    assert_eq!(plunges(&run(&FaceParams { clearance_z: 0.01, ..q })), vec![(0.01, 0.0)]);
}

/// #8211: an f32 part top 2e-7 mm under a stated stock of 5 mm: ten
/// levels, the last bite one stepdown and that rest deep, never deeper.
#[test]
fn a_rest_under_the_post_gap_goes_into_the_last_bite() {
    let stock = 5.0 + 2e-7;
    let zs = levels(&run(&p(Some(0.5), Some(stock))));
    assert_eq!(zs.len(), 10, "{zs:?}");
    assert_eq!(zs.last(), Some(&0.0));
    let bites: Vec<f64> = std::iter::once(stock).chain(zs.iter().copied()).collect::<Vec<_>>().windows(2).map(|w| w[0] - w[1]).collect();
    assert!(bites.iter().all(|&b| (0.01..=0.5 + 2e-7 + 1e-12).contains(&b)), "{bites:?}");
}

/// #8211: the last bite takes a rest only under the post gap and under 2%
/// of the stepdown. 0.51 mm over a 0.5 mm stepdown (a rest at the gap) is
/// two levels; a 0.005 mm rest over a 0.02 mm stepdown (25%) is refused.
#[test]
fn a_rest_at_the_gap_or_over_two_percent_of_the_stepdown_is_no_part_of_the_last_bite() {
    let zs = levels(&run(&p(Some(0.5), Some(0.51))));
    assert_eq!(zs.len(), 2, "{zs:?}");
    assert_eq!(zs.last(), Some(&0.0));
    let q = FaceParams { cut_z: 0.0, ..p(Some(0.02), Some(0.045)) };
    refuses(&q, "Face levels are too close to post as distinct heights");
}

#[test]
fn stepdown_must_advance_at_the_actual_coordinate_without_a_deeper_bite() {
    let stock = 1e16;
    for step in [1.0, 1.5] {
        let q = FaceParams { clearance_z: stock + 8.0, cut_z: stock - 10.0, ..p(Some(step), Some(stock)) };
        refuses(&q, "Face stepdown cannot advance by the requested depth at this Z");
    }
}

#[test]
fn face_depth_inputs_refuse_non_finite_values_and_a_span_that_overflows() {
    refuses(&p(Some(f64::NAN), Some(1.0)), "parameters must be finite");
    refuses(&p(Some(0.5), Some(f64::INFINITY)), "parameters must be finite");
    let err = face_over(&plate(), &p(Some(0.0), Some(1.0)), 0.0, None).expect_err("stepdown 0");
    let msg = err.to_string();
    assert!(
        msg.contains("Stepdown") && msg.contains("Set Stepdown above 0"),
        "{msg}"
    );
    let q = FaceParams { clearance_z: f64::MAX, cut_z: -f64::MAX, ..p(Some(1.0), Some(f64::MAX)) };
    refuses(&q, "Face stepdown material span must be finite");
}

/// A band across the plate, `w` either side of X 0, as a keep-out.
fn band(w: f64) -> Region {
    Region::new(vec![Loop::new(vec![
        Point2::new(-w, -30.0),
        Point2::new(w, -30.0),
        Point2::new(w, 30.0),
        Point2::new(-w, 30.0),
    ])
    .unwrap()])
    .unwrap()
}

/// The keep-out of the top level (Z 7) is the band of half width 2; the
/// lower levels read the band of half width `lower`.
fn shrinking(lower: f64) -> Result<Toolpath, GenError> {
    let at = move |z: f64| Ok(band(if z == 7.0 { 2.0 } else { lower }));
    let keep = FaceKeep { names: "box".into(), at: &at };
    face_over_kept(&plate(), &p(Some(3.0), Some(10.0)), 0.0, None, Some(&keep))
}

#[test]
fn polygon_jitter_between_levels_faces_and_keeps_the_upper_keepout() {
    // 0.03 mm strips: the jitter of two polygonized keep-outs, not a reopening.
    let t = shrinking(1.97).expect("a keep-out that loses only jitter faces");
    assert_eq!(levels(&t), vec![7.0, 4.0, 1.0, 0.0]);
    for m in t.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        let (lo, hi) = (m.from.x.min(m.to.x), m.from.x.max(m.to.x));
        assert!(hi <= -2.0 + 1e-6 || lo >= 2.0 - 1e-6, "a lower level cut into the upper keep-out: {m:?}");
    }
}

#[test]
fn a_keepout_that_loses_more_than_jitter_refuses() {
    // 0.2 mm strips: wider than any polygon jitter.
    let err = shrinking(1.8).expect_err("a keep-out that reopens a strip of stock must refuse");
    assert_eq!(err, GenError::Invalid("Face keep-out reopens material skipped by the previous level".into()));
}

#[test]
fn the_jitter_edge_is_twice_keep_jitter() {
    // 0.09 mm strips join; 0.11 mm strips refuse (2 x 0.05 mm).
    assert!(shrinking(1.91).is_ok(), "a 0.09 mm loss is jitter");
    assert!(shrinking(1.89).is_err(), "a 0.11 mm loss reopens stock");
}

#[test]
fn stock_over_top_z_by_rounding_only_adds_no_air_level() {
    // A tilted frame's stock top can land a few ULP over the exact Top Z.
    let mut q = p(Some(3.0), Some(10.0 + 1e-14));
    q.top_z = Some(10.0);
    let zs = levels(&run(&q));
    assert_eq!(zs.len(), 4, "no zero-depth level at Top Z: {zs:?}");
    assert!((zs[0] - 7.0).abs() < 1e-9, "{zs:?}");
}
