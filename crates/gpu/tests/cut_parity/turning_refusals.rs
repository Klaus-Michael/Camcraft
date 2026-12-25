//! What `CutInput::check` takes and refuses of a turning item (#2628,
//! #7861): the hull's vertex count at and past each limit, each vertex
//! slot, and the radius 0 of a sharp blade. The kernel and the CPU law
//! both ask this check first, so these tests need no GPU adapter.
//! Provenance: this codebase's own refusal rules; our own tests.
use super::fixtures::{fixture, LATHE_NOSE};
use camcraft_gpu::{cut_cpu, CutInput, CutItem, CUT_HULL_MAX, KIND_LATHE};

const HULL: &str = "not 1 to 10 finite points";
const SIZE: &str = "not a tool size";
/// The largest coordinate an item may carry, in mm (`cut::MAX_CUT_COORD`,
/// which the crate does not export).
const LIMIT: f32 = 1.0e6;

/// One recorded turning item, made a sharp blade (`r` 0) whose hull is
/// the first `n` points of a convex ten-sided ring; every slot is finite.
fn turning(n: usize) -> CutInput {
    let mut input = fixture(LATHE_NOSE).input;
    input.items.truncate(1);
    let it = &mut input.items[0];
    assert_eq!(it.kind, KIND_LATHE, "the fixture holds turning items");
    it.r = 0.0;
    it.hull = std::array::from_fn(|k| {
        let (s, c) = (k as f32 * std::f32::consts::TAU / CUT_HULL_MAX as f32).sin_cos();
        [5.0 + c, s]
    });
    it.hull_n = u32::try_from(n).expect("a small count");
    input
}

fn accepted(input: &CutInput, what: &str) {
    input.check().unwrap_or_else(|e| panic!("{what} is a good item: {e}"));
    cut_cpu(input).unwrap_or_else(|e| panic!("{what} is cut: {e}"));
}

fn refused(n: usize, what: &str, needle: &str, change: impl Fn(&mut CutItem)) {
    let mut input = turning(n);
    change(&mut input.items[0]);
    let err = input.check().expect_err(what);
    assert!(err.contains("item 0") && err.contains(needle), "{what}: {err:?} does not name {needle:?}");
}

#[test]
fn a_turning_hull_of_one_to_ten_points_is_accepted_and_no_other_count() {
    for n in 1..=CUT_HULL_MAX {
        accepted(&turning(n), &format!("a hull of {n} points"));
    }
    for n in [0, CUT_HULL_MAX + 1] {
        refused(n, &format!("a hull of {n} points"), HULL, |_| {});
    }
    refused(1, "the largest count", HULL, |it| it.hull_n = u32::MAX);
}

#[test]
fn a_bad_number_in_any_vertex_of_a_full_turning_hull_is_refused() {
    let past = LIMIT * 1.5;
    for slot in 0..CUT_HULL_MAX {
        for part in 0..2 {
            for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, past, -past] {
                refused(CUT_HULL_MAX, &format!("vertex {slot}, part {part}, {v}"), HULL, |it| it.hull[slot][part] = v);
            }
            for v in [LIMIT, -LIMIT] {
                let mut input = turning(CUT_HULL_MAX);
                input.items[0].hull[slot][part] = v;
                input.check().unwrap_or_else(|e| panic!("vertex {slot}, part {part} at the limit {v}: {e}"));
            }
        }
    }
}

#[test]
fn a_turning_radius_may_be_zero_but_not_negative_or_nan() {
    accepted(&turning(4), "a sharp blade");
    for r in [-1.0e-3, f32::NEG_INFINITY, f32::NAN, f32::INFINITY] {
        refused(4, &format!("the radius {r}"), SIZE, |it| it.r = r);
    }
}
