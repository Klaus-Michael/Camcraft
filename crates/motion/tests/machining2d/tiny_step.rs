//! A step too small to ladder is refused by name, never allocated (#691).
//! Gate map: covers motion::machining2d::face (band, pass_budget),
//! motion::machining2d::levels (cut_levels), motion::machining2d::pocket
//! (the posting-lattice step door) and motion::machining2d::waterscan
//! (ring chaining of a shattered center), through Face, 2D Contour and 2D Pocket.
//! Provenance: our own regression - a 1e-9 mm stepover aborted the
//! process on a ~96 GB allocation; #6048 adds the pocket posting-lattice door.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::load::DEFAULT_OPTIMAL_LOAD;
use camcraft_motion::machining2d::{
    contour, face, pocket, ContourParams, FaceParams, GenError, Lead, PocketParams, PocketStrategy, Side, MAX_PASSES,
};

fn square(s: f64) -> Region {
    let l = Loop::new(vec![Point2::new(0.0, 0.0), Point2::new(s, 0.0), Point2::new(s, s), Point2::new(0.0, s)]);
    Region::new(vec![l.expect("loop")]).expect("region")
}

fn fp(stepover: f64, stepdown: Option<f64>) -> FaceParams {
    FaceParams {
        holes: Default::default(),
        tool_diameter: 6.0,
        edge_over: [0.0; 2],
        stepover,
        clearance_z: 15.0,
        cut_z: 9.5,
        top_z: stepdown.map(|_| 10.0),
        stepdown,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false, blend_radius: None,
        stock_top: None,
    }
}

fn cp(stepdown: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -1.0,
        stepdown,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn by_name(what: &str, r: Result<impl Sized, GenError>, word: &str) {
    match r {
        Err(GenError::Invalid(m)) => {
            assert!(m.contains(word) && m.contains("passes"), "{what}: refused, but not by name: {m}");
        }
        Err(e) => panic!("{what}: wrong refusal {e:?}"),
        Ok(_) => panic!("{what}: a {word} that needs past {MAX_PASSES} passes ran"),
    }
}

#[test]
fn a_face_stepover_too_small_to_ladder_is_refused_by_name() {
    by_name("face 1e-9 stepover", face(&square(10.0), &fp(1e-9, None)), "stepover");
    // Below the coordinate's float resolution: the ladder could never advance.
    by_name("face 1e-300 stepover", face(&square(10.0), &fp(1e-300, None)), "stepover");
}

#[test]
fn a_stepdown_too_small_to_ladder_is_refused_by_name_on_face_and_contour() {
    by_name("staged face 1e-9 stepdown", face(&square(10.0), &fp(2.0, Some(1e-9))), "stepdown");
    by_name("contour 1e-9 stepdown", contour(&square(10.0), &cp(1e-9)), "stepdown");
}

#[test]
fn a_small_but_real_step_still_generates() {
    let f = face(&square(10.0), &fp(0.05, Some(0.05)));
    assert!(f.is_ok(), "0.05 mm face: {:?}", f.err());
    let c = contour(&square(10.0), &cp(0.05));
    assert!(c.is_ok(), "0.05 mm contour stepdown: {:?}", c.err());
}

// #6048: a 2D Pocket step below the 1 um posting lattice posts moves that
// round to the same word. The door refuses it by name, never posts it -
// one rule for the class, every strategy (#6068 review).
fn pk(diameter: f64, stepover: f64, strategy: PocketStrategy, load: f64) -> PocketParams {
    PocketParams {
        blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        tool_diameter: diameter,
        stepover,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: None,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 3.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy,
        entry: Entry3D::Plunge,
        helix_radius: diameter * 0.5,
        optimal_load: load,
        blend_turns: false,
    }
}

fn pocket_by_name(what: &str, r: Result<impl Sized, GenError>, word: &str) {
    match r {
        Err(GenError::Invalid(m)) => {
            assert!(
                m.contains(word) && m.contains("posting lattice"),
                "{what}: refused, but not by name: {m}"
            );
        }
        Err(e) => panic!("{what}: wrong refusal {e:?}"),
        Ok(_) => panic!("{what}: a {word} below the posting lattice was not refused"),
    }
}

#[test]
fn a_pocket_step_below_the_posting_lattice_is_refused_by_name() {
    // Optimal-load derived step (the #5980 law): load 0.004 on a 0.1 mm tool
    // steps the rings by 0.4 um, below the 1 um lattice.
    pocket_by_name(
        "pocket OffsetRings tool0.1 load0.004",
        pocket(&square(2.0), &pk(0.1, 5.0, PocketStrategy::OffsetRings, 0.004)),
        "optimal-load step",
    );
    // A direct stepover below the lattice.
    pocket_by_name(
        "pocket Waterline stepover4e-4",
        pocket(&square(2.0), &pk(1.0, 4e-4, PocketStrategy::Waterline, DEFAULT_OPTIMAL_LOAD)),
        "stepover",
    );
    // #6068 review: one rule for the class - every strategy's passes are
    // spaced by the step, so the door guards them all.
    pocket_by_name(
        "pocket Zigzag stepover4e-4",
        pocket(&square(2.0), &pk(1.0, 4e-4, PocketStrategy::Zigzag, DEFAULT_OPTIMAL_LOAD)),
        "stepover",
    );
    pocket_by_name(
        "pocket Auto stepover4e-4",
        pocket(&square(2.0), &pk(1.0, 4e-4, PocketStrategy::Auto, DEFAULT_OPTIMAL_LOAD)),
        "stepover",
    );
}

#[test]
fn a_pocket_step_at_or_above_the_lattice_still_generates() {
    // A legal step is never refused by the posting-lattice door.
    let w = pocket(&square(2.0), &pk(1.0, 0.05, PocketStrategy::Waterline, DEFAULT_OPTIMAL_LOAD));
    assert!(w.is_ok(), "0.05 mm waterline stepover: {:?}", w.err());
    // Optimal-load step at load 0.05 on a 0.1 mm tool = 0.005 mm, above the lattice.
    let o = pocket(&square(2.0), &pk(0.1, 5.0, PocketStrategy::OffsetRings, 0.05));
    assert!(o.is_ok(), "0.005 mm optimal-load step: {:?}", o.err());
    // #6068 review: the class rule keeps a legal Zigzag step too.
    let z = pocket(&square(2.0), &pk(1.0, 0.05, PocketStrategy::Zigzag, DEFAULT_OPTIMAL_LOAD));
    assert!(z.is_ok(), "0.05 mm zigzag stepover: {:?}", z.err());
}

// #6069: a legal ring step over a large span would tile more rings than
// the pass budget allows. Offset rings refuse it by name before the ring
// loop runs, like the face, levels and circular ladders.
#[test]
fn a_ring_pocket_over_the_pass_budget_is_refused_by_name() {
    // 300 mm square, 1 mm tool: the cutter-center area is ~299 mm wide, so
    // a 0.001 mm ring step asks for ~149 500 rings, over MAX_PASSES.
    // Waterline steps by the stepover; OffsetRings by load x D (0.001 x 1 mm).
    for (strategy, load) in [(PocketStrategy::Waterline, DEFAULT_OPTIMAL_LOAD), (PocketStrategy::OffsetRings, 0.001)] {
        let t = std::time::Instant::now();
        by_name(
            &format!("pocket {strategy:?} 300 mm at 0.001 mm"),
            pocket(&square(300.0), &pk(1.0, 0.001, strategy, load)),
            "stepover",
        );
        assert!(t.elapsed().as_secs() < 10, "{strategy:?}: refused only after {:?}", t.elapsed());
    }
}

/// One engraved stroke: an oval the tool can or cannot enter. `rx`/`ry`
/// are the half-widths. Vertices go counter-clockwise so the loop is material.
fn stroke(i: usize, rx: f64, ry: f64, n: usize) -> Loop {
    let cx = i as f64 * 3.0;
    let pts: Vec<Point2> = (0..n)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / n as f64;
            Point2::new(cx + rx * a.cos(), ry * a.sin())
        })
        .collect();
    Loop::new(pts).expect("stroke loop")
}

/// Wide strokes (1.2 mm across, inside the 0.7–1.5 mm letter range) with a
/// few narrow ones (0.5 mm) the 0.79375 mm end mill cannot enter. After the
/// tool-radius erosion only the wide strokes remain, as separate loops.
fn letter_strokes(wide: usize, narrow: usize) -> Region {
    let mut loops = Vec::with_capacity(wide + narrow);
    for i in 0..wide {
        loops.push(stroke(i, 0.60, 1.00, 16));
    }
    for i in 0..narrow {
        loops.push(stroke(wide + i, 0.25, 0.80, 12));
    }
    Region::new(loops).expect("letter strokes")
}

fn letter_pocket() -> PocketParams {
    PocketParams {
        top_z: 0.0,
        bottom_z: -0.2,
        stepdown: 0.2,
        ..pk(0.79375, 0.4, PocketStrategy::OffsetRings, DEFAULT_OPTIMAL_LOAD)
    }
}

// #7121: found next to the reported case, not its cause (that is in the
// verifier's shank and holder law). In a 2D Pocket of many small strokes the
// wide parts stay and the narrow parts vanish; the chain search then tested
// every remaining loop against every other. One level must answer in seconds
// with a path for the wide strokes.
// A refusal that the whole pocket is narrower than the tool is the wrong
// answer: the wide strokes can be cut.
fn time_letter_pocket(wide: usize) -> Result<(std::time::Duration, usize), String> {
    let region = letter_strokes(wide, 4);
    let params = letter_pocket();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let t = std::time::Instant::now();
        let r = pocket(&region, &params);
        let _ = tx.send((t.elapsed(), r));
    });
    match rx.recv_timeout(std::time::Duration::from_secs(10)) {
        Err(_) => Err(format!("{wide} wide letter strokes: no answer in 10s")),
        Ok((elapsed, Ok(tp))) => Ok((elapsed, tp.moves.len())),
        Ok((elapsed, Err(GenError::Invalid(m)))) if m.contains("narrower than the tool") => {
            Err(format!("mixed-width letters refused as narrower than the tool after {elapsed:?}: {m}"))
        }
        Ok((elapsed, Err(e))) => Err(format!("refused after {elapsed:?}: {e}")),
    }
}

// #7121 baseline on 3abb5717d, debug, one level, offset rings, 0.79375 mm
// end mill, before the piece skip: 40 strokes 130 ms and 920 moves, 80
// strokes 771 ms, 160 strokes 5.80 s, 400 strokes no answer in 10 s.
#[test]
fn a_pocket_of_shattered_letter_strokes_answers_within_seconds() {
    let (small_t, small_n) = time_letter_pocket(40).expect("40 strokes");
    assert_eq!(small_n, 920, "the path of 40 wide strokes changed");
    assert!(small_t.as_millis() < 2_000, "40 strokes took {small_t:?}");
    let (wide_t, wide_n) = time_letter_pocket(400).expect("400 strokes");
    assert_eq!(wide_n, 9_200, "400 strokes did not keep one path per stroke");
    assert!(wide_t.as_secs() < 10, "400 strokes took {wide_t:?}");
}
