//! Provenance: issue #4308's band order for open contour sources (all
//! items at one radial band before the next), pinned with a synthetic
//! band cutter.
//! Gate map: covers camcraft_motion::machining2d (contour_finish).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geometry::Point3;
use camcraft_motion::machining2d::{ContourFinish, ContourParams, GenError, Lead, Side, contour_finish_each};
use camcraft_motion::machining3d::Entry3D;

const CLEAR: f64 = 20.0;

fn params(leave: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: leave,
        clearance_z: CLEAR,
        retract_z: 10.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 3.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// One cut of a band: a dive at x = the band's allowance, one feed along
/// Y, and no rise - the join must lift the tool, not the band.
fn band_cut(bp: &ContourParams) -> Toolpath {
    let x = bp.stock_to_leave;
    let top = Point3::new(x, 0.0, CLEAR);
    let down = Point3::new(x, 0.0, -3.0);
    let end = Point3::new(x, 30.0, -3.0);
    Toolpath::new(vec![
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, CLEAR), top, None),
        Move::new(MoveKind::Plunge, top, down, Some(bp.plunge_feed)),
        Move::new(MoveKind::Feed, down, end, Some(bp.feed)),
    ])
}

#[test]
fn each_band_cuts_all_items_at_its_allowance_before_the_next_band() {
    let p = params(0.1);
    let f = ContourFinish { allowance: 0.4, passes: 2, spring_passes: 1 };
    let mut seen = Vec::new();
    let path = contour_finish_each(&p, &f, Some(600.0), |bp| {
        seen.push((bp.stock_to_leave, bp.feed));
        // Two items in each band: both carry the same allowance.
        let mut band = band_cut(bp);
        let mut second = band_cut(bp).moves;
        if let (Some(end), Some(first)) = (band.moves.last().map(|m| m.to), second.first_mut()) {
            first.from = end;
        }
        band.moves.extend(second);
        Ok(band)
    })
    .expect("bands");
    let want = [(0.5, 1000.0), (0.3, 600.0), (0.1, 600.0), (0.1, 600.0)];
    assert_eq!(seen.len(), want.len(), "{seen:?}");
    for ((leave, feed), (l, fd)) in seen.iter().zip(want) {
        assert!((leave - l).abs() < 1e-12 && (feed - fd).abs() < 1e-12, "{seen:?}");
    }
    // The cutting feeds come in band order, two items for each band.
    let xs: Vec<f64> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.x).collect();
    let order = [0.5, 0.5, 0.3, 0.3, 0.1, 0.1, 0.1, 0.1];
    assert_eq!(xs.len(), order.len(), "{xs:?}");
    assert!(xs.iter().zip(order).all(|(a, b)| (a - b).abs() < 1e-12), "{xs:?}");
    // No keep-down link crosses a band: the tool is at clearance at each
    // band start, and the path is continuous.
    for w in path.moves.windows(2) {
        assert_eq!(w[0].to, w[1].from, "a gap in the joined path");
        if w[1].kind == MoveKind::Rapid && (w[1].to.x - w[0].to.x).abs() > 1e-12 {
            assert_eq!(w[1].from.z, CLEAR, "a band link travels below clearance: {:?}", w[1]);
        }
    }
    // The floor allowance stays at the operation's: each band reads the
    // same depth.
    assert!(path.moves.iter().all(|m| m.to.z >= -3.0 - 1e-12));
}

#[test]
fn a_failed_later_band_refuses_the_operation_by_band() {
    let p = params(0.0);
    let f = ContourFinish { allowance: 0.3, passes: 2, spring_passes: 0 };
    let mut k = 0;
    let err = contour_finish_each(&p, &f, None, |bp| {
        k += 1;
        if k == 3 { Err(GenError::Invalid("the offset run meets the part".into())) } else { Ok(band_cut(bp)) }
    })
    .expect_err("the third band fails");
    let msg = err.to_string();
    assert!(msg.contains("finishing band 3 of 3") && msg.contains("the offset run meets the part"), "{msg}");
}

#[test]
fn an_empty_band_and_bad_values_are_refused_by_name() {
    let p = params(0.0);
    let f = ContourFinish::DEFAULT;
    let err = contour_finish_each(&p, &f, None, |_| Ok(Toolpath::new(Vec::new()))).expect_err("empty band");
    assert!(err.to_string().contains("rough band 1 of 2") && err.to_string().contains("no cutting move"), "{err}");
    let bad = ContourFinish { allowance: -1.0, passes: 1, spring_passes: 0 };
    let err = contour_finish_each(&p, &bad, None, |bp| Ok(band_cut(bp))).expect_err("negative allowance");
    assert!(err.to_string().contains("finish allowance"), "{err}");
    let err = contour_finish_each(&p, &f, Some(0.0), |bp| Ok(band_cut(bp))).expect_err("zero finish feed");
    assert!(err.to_string().contains("finish feed"), "{err}");
}
