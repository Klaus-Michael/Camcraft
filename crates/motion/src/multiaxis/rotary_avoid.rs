//! The "Do not touch" entries of the radially posed rotary finishes
//! (#7407): Rotary Parallel and Rotary Guided kept clear of the #2055
//! items by [`super::rotary_keepout`]. Each pass stops short of an item
//! and goes on after it, and every link the kind writes over the gap (the
//! Lift of Guided, the radial relink of Parallel) is read against the same
//! keep-out and refused by name, with the remedy, where it comes too near.
//!
//! Provenance: our own composition (#7407), moved out of `rotary.rs` and
//! `rotary_guided.rs` to keep them at their size.

use std::collections::HashSet;

use crate::cl::{Move, MoveKind, TiltedFrame, Toolpath};
use crate::finishing3d::Finish3DParams;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::verify::AvoidSpec;

use super::axis::Axis;
use super::radial::RadialHeights;
use super::rotary_guided::{RotaryGuidedParams, guided};
use super::rotary_guided_twist::KIND;
use super::rotary_keepout::Keepout;
use super::tilt::AxisControl;

/// The Rotary Guided program over `facets` about the stated axis `ax`:
/// passes end to end, steered by the picked `guides` (3D polylines,
/// on or off the model).
pub fn rotary_guided(
    guides: &[Vec<Point3>],
    facets: &[Triangle],
    ax: &Axis,
    p: &RotaryGuidedParams<'_>,
    c: &AxisControl,
) -> Result<Toolpath, GenError> {
    guided(guides, (facets, ax), p, (c, None), 0.0)
}

/// [`rotary_guided`] kept clear of the "Do not touch" items `avoid`: each
/// pass stops short of them and goes on after them, and a Lift link that
/// comes too near one is refused by name.
pub fn rotary_guided_avoiding(
    guides: &[Vec<Point3>],
    (facets, ax): (&[Triangle], &Axis),
    p: &RotaryGuidedParams<'_>,
    (c, avoid): (&AxisControl, Option<&AvoidSpec>),
) -> Result<Toolpath, GenError> {
    guided_avoiding(guides, (facets, ax), p, (c, avoid), 0.0)
}

/// [`rotary_guided_avoiding`] with `p.tool` the real tool grown by the
/// stock to leave `leave` (`rotary_leave`; 0 for none): the leads read
/// each flat foot of the tool that much lower (#8018's second review).
pub(super) fn guided_avoiding(
    guides: &[Vec<Point3>],
    (facets, ax): (&[Triangle], &Axis),
    p: &RotaryGuidedParams<'_>,
    (c, avoid): (&AxisControl, Option<&AvoidSpec>),
    leave: f64,
) -> Result<Toolpath, GenError> {
    let keep = avoid.and_then(|a| Keepout::of(a, p.tool.diameter * 0.5, &|t| t.to_vec()));
    let mut path = guided(guides, (facets, ax), p, (c, keep.as_ref()), leave)?;
    path.notes.extend(keep.iter().flat_map(|k| k.notes(KIND, &|q| q)));
    Ok(path)
}

/// [`super::rotary_parallel_over_stated`] kept clear of the "Do not
/// touch" items `avoid`: the cut stops short of them, and a relink that
/// comes too near one is refused by name.
#[allow(clippy::too_many_arguments)]
pub fn rotary_parallel_over_stated_avoiding(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    picked: Option<&[Triangle]>,
    ax: Axis,
    p: &Finish3DParams,
    c: &AxisControl,
    radial: RadialHeights,
    avoid: Option<&AvoidSpec>,
) -> Result<Toolpath, GenError> {
    super::rotary::rotary_parallel_about(facets, stock, picked, ax, p, c, (radial, avoid))
}

/// A move's ends, bit for bit.
fn key(m: &Move) -> [u64; 6] {
    [m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z].map(f64::to_bits)
}

/// Rotary Parallel's laid-frame raster `base` (vertical-ball tips, the
/// axis the local x line, `f` the laid frame) trimmed clear of `avoid`,
/// then linked by `relink`. Every move the relink writes that is not a
/// kept cut (a retract, index, plunge or ramp) is read against the
/// keep-out and refused by name where it comes too near; the stop notes
/// reach the path. With nothing protected, `relink` alone.
pub(super) fn laid(
    avoid: Option<&AvoidSpec>,
    (r, f): (f64, &TiltedFrame),
    base: Toolpath,
    relink: impl FnOnce(&Toolpath) -> Result<Toolpath, GenError>,
) -> Result<Toolpath, GenError> {
    let Some(k) = avoid.and_then(|a| Keepout::of(a, r, &|t| f.local_facets(t))) else {
        return relink(&base);
    };
    let base = k.parallel(&base, r)?;
    let cuts: HashSet<[u64; 6]> = base.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(key).collect();
    let mut out = relink(&base)?;
    let ax = Axis { origin: Point3::ZERO, dir: Point3::new(1.0, 0.0, 0.0) };
    let up = |p: Point3| Point3::new(p.x, p.y, p.z + r);
    for m in out.moves.iter().filter(|m| !cuts.contains(&key(m))) {
        k.link(&ax, "Rotary Parallel", &[up(m.from), up(m.to)])?;
    }
    out.notes.extend(k.notes("Rotary Parallel", &|q| f.to_world(q)));
    Ok(out)
}
