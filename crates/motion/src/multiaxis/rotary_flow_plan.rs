//! Rotary Flow's pass pattern, planned once and held per stepdown level
//! (#7573). A band's pattern is its flow passes - each pushed out until
//! the ball clears the mesh (`flow_pass`) - and the cut sense each is
//! walked in (`orient_band`). Nearly all of a level's planning time is
//! spent here; the hold, the air split, the links and the proof that
//! follow are cheap.
//!
//! The pattern reads the band's frame ([`Basis`]), its two guides, the
//! radial drop, the mesh, the ball, the chord budget, the band's pass
//! count and the climb flag. A stepdown ladder (`rotary_flow_ladder`)
//! calls the kernel once per level with all of those the same: the
//! levels differ only in their [`super::rotary_ladder::AirSpec`] (the
//! floor, the level above's floor, the air count), and the pattern
//! never reads it - the hold and the span split run on the pattern
//! afterwards, in `rotary_flow_family`. So one [`PatternMemo`], made by
//! one ladder call and handed only to that call's levels, keeps each
//! band's pattern once and hands the same pattern to every level.
//!
//! The memo is keyed on everything the pattern reads that can differ
//! between two kernel calls of one ladder: the whole frame (`Basis` by
//! value - a frame that carries a pose law a level turns off, such as
//! the flat-face law of #7344, plans a second pattern), the band, and
//! the numbers. A key that misses plans afresh; it never guesses.
//!
//! Provenance: our own memoization of the kernel's own pass planning;
//! no vendor material consulted.

use std::cell::{Cell, OnceCell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::radial_drop::RadialDrop;
use super::rotary_flow_pass::flow_pass;
use super::rotary_flow_ramp::SeamLink;
use super::rotary_flow_sense::{orient_band, SenseCtx};
use super::rotary_flow_spiral::SpiralOut;
use super::rotary_flow_unwrap::{Basis, Unwrapped};

/// One band's planned pattern: its passes' ball centres, each walked
/// in its cut sense, which way each runs, and whether any pass reached
/// the chord depth cap.
pub(super) struct BandPattern {
    pub band: Vec<Vec<Point3>>,
    pub forward: Vec<bool>,
    pub capped: bool,
    /// The seam links between the passes, planned once like them where a
    /// stepdown cuts a lap spiral (`rotary_flow_wind`).
    pub seams: OnceCell<Vec<SeamLink>>,
}

/// What one band's pattern reads.
pub(super) struct Passes<'x> {
    pub ax: &'x Axis,
    pub basis: &'x Basis,
    pub facets: &'x [Triangle],
    pub boxes: &'x [[f64; 6]],
    pub a: &'x Unwrapped,
    pub b: &'x Unwrapped,
    pub drop: &'x RadialDrop,
    pub sense: &'x SenseCtx<'x>,
    /// The band, 0-based.
    pub k: usize,
    /// The passes it cuts, of `count` across the band.
    pub passes: Range<usize>,
    pub count: usize,
    pub r: f64,
    pub tol_chord: f64,
    pub climb: bool,
}

/// The memo's key: the frame by value, then every number the pattern
/// reads. The references (`ax`, the mesh, the guides, the drop) are
/// one ladder call's own, the same for every level (module note).
#[derive(Clone, PartialEq)]
struct Key {
    basis: Basis,
    k: usize,
    passes: Range<usize>,
    count: usize,
    r: u64,
    tol_chord: u64,
    climb: bool,
    /// The continuous spiral over the band, not its passes.
    wind: bool,
}

impl Key {
    fn of(w: &Passes<'_>, wind: bool) -> Self {
        Key {
            wind,
            basis: w.basis.clone(),
            k: w.k,
            passes: w.passes.clone(),
            count: w.count,
            r: w.r.to_bits(),
            tol_chord: w.tol_chord.to_bits(),
            climb: w.climb,
        }
    }
}

/// The patterns one stepdown ladder planned, and how many times it
/// planned one.
#[derive(Default)]
pub(super) struct PatternMemo {
    held: RefCell<Vec<(Key, Rc<BandPattern>)>>,
    plans: Cell<usize>,
}

impl PatternMemo {
    /// How many band patterns were planned (not handed on).
    pub fn plans(&self) -> usize {
        self.plans.get()
    }
}

/// The band's passes: the memo's own where it holds one under the same
/// key, else planned (and kept, when there is a memo).
pub(super) fn plan_band(memo: Option<&PatternMemo>, w: &Passes<'_>) -> Result<Rc<BandPattern>, GenError> {
    held_or(memo, w, false, || plan(w))
}

/// The continuous spiral over the band (one curve, `wind`'s), kept and
/// handed on the same way.
pub(super) fn plan_wind(
    memo: Option<&PatternMemo>,
    w: &Passes<'_>,
    wind: impl FnOnce() -> Result<SpiralOut, GenError>,
) -> Result<Rc<BandPattern>, GenError> {
    held_or(memo, w, true, || {
        let out = wind()?;
        Ok(BandPattern { band: vec![out.centers], forward: vec![true], capped: out.depth_capped, seams: OnceCell::new() })
    })
}

fn held_or(
    memo: Option<&PatternMemo>,
    w: &Passes<'_>,
    wind: bool,
    plan: impl FnOnce() -> Result<BandPattern, GenError>,
) -> Result<Rc<BandPattern>, GenError> {
    let Some(memo) = memo else { return plan().map(Rc::new) };
    let key = Key::of(w, wind);
    if let Some((_, hit)) = memo.held.borrow().iter().find(|(k, _)| *k == key) {
        return Ok(Rc::clone(hit));
    }
    let planned = Rc::new(plan()?);
    memo.plans.set(memo.plans.get() + 1);
    memo.held.borrow_mut().push((key, Rc::clone(&planned)));
    Ok(planned)
}

/// The kernel's own pass planning, as `flow_core` ran it in line.
fn plan(w: &Passes<'_>) -> Result<BandPattern, GenError> {
    let mut band: Vec<Vec<Point3>> = Vec::with_capacity(w.passes.len());
    let mut capped = false;
    for i in w.passes.clone() {
        let t = i as f64 / (w.count - 1) as f64;
        let out = flow_pass(w.ax, w.basis, w.facets, w.boxes, w.a, w.b, t, w.r, w.tol_chord, w.drop)?;
        capped |= out.depth_capped;
        band.push(out.centers);
    }
    let forward = orient_band(w.sense, &mut band, w.climb, w.k + 1)?;
    Ok(BandPattern { band, forward, capped, seams: OnceCell::new() })
}

#[cfg(test)]
#[path = "rotary_flow_plan_tests.rs"]
mod tests;
