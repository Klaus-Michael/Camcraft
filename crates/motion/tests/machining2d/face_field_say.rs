//! #8123: a Face refusal names the page field, the bad value and one correction.
//! Gate map: covers camcraft_motion::machining2d (face).

use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{FaceParams, GenError, face, face_picked};
use camcraft_motion::path_picks::{PathPick, PathPicks};

fn params() -> FaceParams {
    FaceParams {
        tool_diameter: 6.0,
        edge_over: [0.0; 2],
        stepover: 3.0,
        clearance_z: 5.0,
        cut_z: -2.0,
        top_z: None,
        stepdown: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        holes: Default::default(),
        stock_top: None,
    }
}

fn said(p: &FaceParams) -> String {
    match face(&Region::empty(), p) {
        Ok(_) => panic!("an empty region was cut"),
        Err(e) => e.to_string(),
    }
}

fn names(msg: &str, field: &str) {
    assert!(msg.contains(field), "{msg}");
    assert!(
        msg.contains("Set ")
            || msg.contains("Raise ")
            || msg.contains("Choose ")
            || msg.contains("Pick "),
        "a correction: {msg}"
    );
}

#[test]
fn face_refusals_name_the_field_and_a_correction() {
    let mut low_clearance = params();
    low_clearance.top_z = Some(1.0);
    low_clearance.stepdown = Some(0.5);
    low_clearance.clearance_z = 1.0;
    let msg = said(&low_clearance);
    names(&msg, "Clearance Z");
    assert!(msg.contains("1"), "{msg}");

    let mut step = params();
    step.top_z = Some(1.0);
    step.stepdown = Some(0.0);
    let msg = said(&step);
    names(&msg, "Stepdown");
    assert!(msg.contains("0"), "{msg}");

    let mut wide = params();
    wide.stepover = 0.0;
    let msg = said(&wide);
    names(&msg, "Stepover (Y spacing)");

    let mut tool = params();
    tool.tool_diameter = 0.0;
    let msg = said(&tool);
    names(&msg, "Tool diameter");

    let mut feed = params();
    feed.feed = 0.0;
    let msg = said(&feed);
    names(&msg, "Feed");

    let mut plunge = params();
    plunge.plunge_feed = -1.0;
    let msg = said(&plunge);
    names(&msg, "Plunge feed");
    assert!(msg.contains("-1"), "{msg}");

    match face(&Region::empty(), &params()) {
        Err(GenError::Empty(msg)) => {
            assert!(msg.contains("empty footprint"), "{msg}");
            assert!(msg.contains("area"), "{msg}");
            names(&msg, "empty footprint");
        }
        other => panic!("expected an empty footprint, got {other:?}"),
    }
}

/// Stating both automatic corners leaves the unpicked raster, for an odd
/// and an even row count, climb and conventional.
#[test]
fn stated_automatic_corners_match_the_unpicked_raster() {
    let region = Region::new(vec![
        Loop::new(vec![
            Point2::new(-20.0, -10.0),
            Point2::new(20.0, -10.0),
            Point2::new(20.0, 10.0),
            Point2::new(-20.0, 10.0),
        ])
        .unwrap(),
    ])
    .unwrap();
    let (lo, hi) = region.bounds().unwrap();
    for (stepover, climb) in [(3.0, true), (3.5, true), (3.0, false), (3.5, false)] {
        let mut p = params();
        p.stepover = stepover;
        p.climb = climb;
        let (start, exit) =
            FaceParams::automatic_corners((lo, hi), p.tool_diameter, stepover, p.edge_over, climb)
                .expect("corners");
        let stated = PathPicks {
            start: vec![PathPick::xy(start)],
            exit: vec![PathPick::xy(exit)],
            tabs: Vec::new(),
        };
        let auto = face(&region, &p).expect("automatic path");
        let got = face_picked(&region, &p, 0.0, None, None, &stated).expect("stated path");
        assert_eq!(auto, got, "stepover {stepover} climb {climb}");
    }
}
