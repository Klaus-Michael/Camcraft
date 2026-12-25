//! Provenance: issue #4308's band order for a pick list of closed rings and
//! open runs together (the rings and runs of one radial band before the
//! next band), pinned on a synthetic square and a synthetic run cutter.
//! Gate map: covers camcraft_motion::machining2d (contour_finish).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::Point3;
use camcraft_motion::machining2d::{
    ContourFinish, ContourParams, GenError, Lead, Side, contour_finish_bands,
    contour_finish_rings_runs,
};
use camcraft_motion::machining3d::Entry3D;

const CLEAR: f64 = 20.0;
/// The run stands well clear of the square, at x = RUN_X + its allowance.
const RUN_X: f64 = 100.0;

fn square() -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(0.0, 0.0),
            Point2::new(40.0, 0.0),
            Point2::new(40.0, 40.0),
            Point2::new(0.0, 40.0),
        ])
        .expect("loop"),
    ])
    .expect("square")
}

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
        lead: Lead::Arc { radius: 2.0 },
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

/// The runs of one band: a dive at x = RUN_X + the band's allowance and one
/// feed along Y, with no rise - the join must lift the tool.
fn run_cut(bp: &ContourParams) -> Toolpath {
    let x = RUN_X + bp.stock_to_leave;
    let top = Point3::new(x, 0.0, CLEAR);
    let down = Point3::new(x, 0.0, -3.0);
    let end = Point3::new(x, 30.0, -3.0);
    Toolpath::new(vec![
        Move::new(MoveKind::Rapid, top, top, None),
        Move::new(MoveKind::Plunge, top, down, Some(bp.plunge_feed)),
        Move::new(MoveKind::Feed, down, end, Some(bp.feed)),
    ])
}

/// Each feed move tagged: `true` for a run cut, `false` for a ring cut.
fn kinds(path: &Toolpath) -> Vec<(bool, f64)> {
    path.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .map(|m| (m.to.x >= RUN_X - 1e-9, m.feed.unwrap_or(f64::NAN)))
        .collect()
}

#[test]
fn each_band_cuts_its_rings_then_its_runs_before_the_next_band() {
    let p = params(0.1);
    let f = ContourFinish {
        allowance: 0.4,
        passes: 1,
        spring_passes: 1,
    };
    let mut seen = Vec::new();
    let path = contour_finish_rings_runs(&square(), None, &p, &f, Some(600.0), |bp| {
        seen.push((bp.stock_to_leave, bp.feed));
        Ok(run_cut(bp))
    })
    .expect("bands");
    let want = [(0.5, 1000.0), (0.1, 600.0), (0.1, 600.0)];
    assert_eq!(seen.len(), want.len(), "{seen:?}");
    for ((leave, feed), (l, fd)) in seen.iter().zip(want) {
        assert!(
            (leave - l).abs() < 1e-12 && (feed - fd).abs() < 1e-12,
            "{seen:?}"
        );
    }
    // The rings of a band are the rings alone, band for band.
    let rings = contour_finish_bands(&square(), None, &p, &f, Some(600.0)).expect("rings alone");
    let ring_cuts = |t: &Toolpath| -> Vec<Move> {
        t.moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.to.x < RUN_X - 1e-9)
            .cloned()
            .collect()
    };
    assert_eq!(
        ring_cuts(&path),
        ring_cuts(&rings),
        "the runs change no ring cut"
    );
    // Band order: rings, then the run, three times; the run of each band at
    // its own allowance and feed.
    let k = kinds(&path);
    let runs_at: Vec<usize> = k
        .iter()
        .enumerate()
        .filter(|(_, (run, _))| *run)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(runs_at.len(), 3, "one run cut for each band: {k:?}");
    assert_eq!(runs_at[2], k.len() - 1, "the last band ends with its run");
    assert!(
        runs_at[0] > 0 && runs_at.windows(2).all(|w| w[1] > w[0] + 1),
        "rings come before each band's run: {k:?}"
    );
    let run_x: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.to.x >= RUN_X - 1e-9)
        .map(|m| m.to.x)
        .collect();
    let order = [RUN_X + 0.5, RUN_X + 0.1, RUN_X + 0.1];
    assert!(
        run_x.iter().zip(order).all(|(a, b)| (a - b).abs() < 1e-12),
        "{run_x:?}"
    );
    assert!(
        k[..runs_at[0] + 1]
            .iter()
            .all(|(_, fd)| (fd - 1000.0).abs() < 1e-12),
        "the rough band rides the feed"
    );
    assert!(
        k[runs_at[0] + 1..]
            .iter()
            .all(|(_, fd)| (fd - 600.0).abs() < 1e-12),
        "the later bands ride the finish feed"
    );
    // The path is continuous, and each travel between a ring and a run, or
    // between two bands, is at clearance.
    for w in path.moves.windows(2) {
        assert_eq!(w[0].to, w[1].from, "a gap in the joined path");
        let far = (w[1].to.x - w[1].from.x).abs() > 50.0;
        if w[1].kind == MoveKind::Rapid && far {
            assert!(
                w[1].from.z == CLEAR && w[1].to.z == CLEAR,
                "a ring-run link travels below clearance: {:?}",
                w[1]
            );
        }
    }
    // The floor allowance stays at the operation's.
    assert!(path.moves.iter().all(|m| m.to.z >= -6.0 - 1e-12));
}

#[test]
fn a_failed_run_refuses_the_operation_by_band_after_the_rings_of_the_band() {
    let p = params(0.0);
    let f = ContourFinish {
        allowance: 0.3,
        passes: 1,
        spring_passes: 0,
    };
    let mut k = 0;
    let err = contour_finish_rings_runs(&square(), None, &p, &f, None, |bp| {
        k += 1;
        if k == 2 {
            Err(GenError::Invalid("the offset run meets the part".into()))
        } else {
            Ok(run_cut(bp))
        }
    })
    .expect_err("the run of the second band fails");
    let msg = err.to_string();
    assert!(
        msg.contains("finishing band 2 of 2") && msg.contains("the offset run meets the part"),
        "{msg}"
    );
}

#[test]
fn a_band_whose_runs_do_not_cut_is_refused_by_name() {
    let p = params(0.0);
    let err = contour_finish_rings_runs(&square(), None, &p, &ContourFinish::DEFAULT, None, |_| {
        Ok(Toolpath::new(Vec::new()))
    })
    .expect_err("an empty run band");
    let msg = err.to_string();
    assert!(
        msg.contains("rough band 1 of 2")
            && msg.contains("open runs of the band have no cutting move"),
        "{msg}"
    );
}
