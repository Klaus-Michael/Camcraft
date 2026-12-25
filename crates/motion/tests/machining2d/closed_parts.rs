//! #6729: the first pass of each closed 2D Contour chain runs on the part threads.
//! The results are the same on 1 and 4 threads. A panic or a refusal stays in its
//! own slot, and a cancel set before the parts makes every slot `Cancelled`.
//! Gate map: covers camcraft_motion::machining2d (contour_parts, closed_first_passes),
//! camcraft_motion::parallel (map_parts, PART_PANICKED) and camcraft_motion::cancel (Scope).
//! Provenance: our own design (docs/decisions/6729-sketch-contour-threads.md). No vendor material consulted.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use camcraft_motion::cancel::Scope;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::machining2d::{ClosedChain, ContourParams, FirstPass, GenError, Lead, Side, closed_first_passes};

fn pool(n: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new().num_threads(n).build().expect("pool")
}

fn circle(cx: f64, cy: f64, r: f64, n: usize) -> Vec<Point2> {
    (0..n)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / n as f64;
            Point2::new(cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

fn cp() -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -1.0,
        stepdown: 0.5,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Inside,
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

/// Five closed circles of different radii, all cut inside.
fn five_circles() -> Vec<Vec<Point2>> {
    [8.0, 10.0, 12.0, 14.0, 16.0].iter().map(|&r| circle(0.0, 0.0, r, 64)).collect()
}

fn chains(rings: &[Vec<Point2>]) -> Vec<ClosedChain<'_>> {
    rings
        .iter()
        .map(|pts| ClosedChain { pts, side: Side::Inside, climb: true })
        .collect()
}

/// The largest x of a region, which names its circle (the ring of radius r has max x = r).
fn max_x(r: &Region) -> f64 {
    r.bounds().map_or(f64::NAN, |(_, hi)| hi.x)
}

fn is_radius(r: &Region, want: f64) -> bool {
    (max_x(r) - want).abs() < 1e-9
}

fn passes(threads: usize, rings: &[Vec<Point2>], area: impl Fn(Region, Side) -> Result<Region, GenError> + Sync + Send) -> Vec<Result<FirstPass, GenError>> {
    let cp = cp();
    pool(threads).install(|| {
        closed_first_passes(&chains(rings), &cp, None, area).expect("the part runner")
    })
}

#[test]
fn closed_first_passes_are_the_same_on_1_and_4_threads() {
    let rings = five_circles();
    let one = passes(1, &rings, |r, _| Ok(r));
    let four = passes(4, &rings, |r, _| Ok(r));
    assert_eq!(one.len(), 5);
    assert_eq!(four.len(), 5);
    for (a, b) in one.iter().zip(&four) {
        let a = a.as_ref().expect("1 thread: a part refused");
        let b = b.as_ref().expect("4 threads: a part refused");
        assert_eq!(a.region, b.region);
        assert_eq!(a.first, b.first);
        let path = a.first.as_ref().expect("first contour");
        assert!(!path.moves.is_empty(), "a closed circle gave no moves");
    }
    for slot in &four {
        assert!(slot.is_ok());
    }
}

#[test]
fn a_panic_in_one_part_is_a_refusal_in_its_slot() {
    let rings = five_circles();
    let area = |r: Region, _: Side| {
        if is_radius(&r, 12.0) {
            panic!("test panic in one part");
        }
        Ok(r)
    };
    let out = passes(4, &rings, area);
    match &out[2] {
        Err(e) => assert!(e.to_string().contains(camcraft_motion::parallel::PART_PANICKED), "wrong refusal: {e}"),
        Ok(_) => panic!("slot 2 should be a refusal"),
    }
    for (i, slot) in out.iter().enumerate() {
        if i != 2 {
            assert!(slot.is_ok(), "slot {i} should be Ok");
        }
    }
}

#[test]
fn a_cancel_set_before_the_parts_gives_cancelled_in_every_slot() {
    let rings = five_circles();
    let cp = cp();
    let out = pool(4).install(|| {
        let _scope = Scope::install(Arc::new(AtomicBool::new(true)));
        closed_first_passes(&chains(&rings), &cp, None, |r, _| Ok(r)).expect("the part runner")
    });
    assert_eq!(out.len(), 5);
    for slot in &out {
        assert!(matches!(slot, Err(GenError::Cancelled)), "every slot should be Cancelled");
    }
}

#[test]
fn area_refusals_stay_in_their_own_slots() {
    let rings = five_circles();
    let area = |r: Region, _: Side| {
        if is_radius(&r, 10.0) {
            return Err(GenError::Invalid("first".into()));
        }
        if is_radius(&r, 14.0) {
            return Err(GenError::Invalid("second".into()));
        }
        Ok(r)
    };
    for threads in [1, 4] {
        let out = passes(threads, &rings, area);
        assert!(matches!(&out[1], Err(GenError::Invalid(m)) if m == "first"), "{threads} threads: slot 1");
        assert!(matches!(&out[3], Err(GenError::Invalid(m)) if m == "second"), "{threads} threads: slot 3");
        for i in [0, 2, 4] {
            assert!(out[i].is_ok(), "slot {i} should be Ok on {threads} threads");
        }
    }
}
