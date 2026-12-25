//! #7472 with #7493: Rotary Parallel's one pass keeps clear of the op's
//! "Do not touch" items; its radial stepdown does not read them, so a
//! stepdown with items is refused by name - never a level cut through
//! them - while an empty list is no items and the same job plans.
//!
//! Provenance: our own fixture (the keyway file's round bar and blank).

use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::axis::Axis;
use camcraft_motion::multiaxis::{rotary_parallel_ladder, AxisControl, Ladder, ParallelJob, RadialHeights};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

use super::rotary_parallel_stepdown_wall::{bar, blank, finish};

#[test]
fn a_stepdown_with_do_not_touch_items_is_refused_by_name() {
    let (p, c, stock) = (finish(), AxisControl::default(), blank());
    let ax = Axis { origin: Point3::ZERO, dir: Point3::new(1.0, 0.0, 0.0) };
    let l = Ladder { stepdown: 1.0, max_passes: None };
    let facets = bar(false);
    // A patch of the bar's own skin on its +z side.
    let tris: Vec<Triangle> = facets.iter().filter(|t| t.a.z > 5.0 && t.b.z > 5.0 && t.c.z > 5.0).copied().collect();
    assert!(!tris.is_empty(), "the patch has facets");
    let g = ToolGeom { radius: 2.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 2.0, shank_len: 20.0, holder_radius: 8.0, holder_len: 20.0 };
    let spec = |items: Vec<AvoidItem>| AvoidSpec { items, cutter: Cutter { corner_r: 2.0, ..Cutter::flat(&g) }, clearance: 0.5 };
    let run = |avoid: Option<&AvoidSpec>| {
        let job = ParallelJob { facets: &facets, stock: Some(&stock), picked: None, ax, p: &p, c: &c, radial: RadialHeights::default(), leave: 0.0, avoid };
        rotary_parallel_ladder(&job, &l)
    };
    let none = spec(Vec::new());
    let plain = run(Some(&none)).expect("an empty list is no items: the bar roughs in levels");
    assert_eq!(format!("{plain:?}"), format!("{:?}", run(None).expect("the bar roughs in levels")), "an empty list is no list");
    let items = spec(vec![AvoidItem { label: "clamp pad".into(), tris, edges: Vec::new() }]);
    match run(Some(&items)) {
        Err(GenError::Invalid(m)) => assert_eq!(
            m,
            "Rotary Parallel: a stepdown is not read against \"Do not touch\" items (clamp pad) - clear them \
             on this operation, or leave the stepdown empty: the one pass keeps clear of them"
        ),
        other => panic!("a stepdown with items is refused by name, not {:?}", other.map(|p| p.moves.len())),
    }
}
