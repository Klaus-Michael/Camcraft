//! The operations that cut a replaced thread (#6374, slice S6a): the hole
//! radius that a thread mill needs on a tap-drill bore, and the post clause
//! that a tap or a thread mill cuts the thread of its callout.
//!
//! A Thread operation reads its nominal size from its holes: the hole radius
//! is the basic minor radius D1 / 2 and the teeth cut the thread depth past
//! it (ISO 724). A tap-drill bore is wider than D1 (6.8 against 6.647 mm for
//! M8x1.25), so on that radius the mill would cut 8.153 mm. The callout says
//! what the thread is, so the hole list of a Thread operation takes D1 / 2.
//! That moves the crests in, never out: no gouge law is changed, and the
//! laws then hold the crests to the nominal major diameter.
//!
//! The solid law reads a thread against the bore that the model shows, so it
//! gets that bore too ([`ThreadWalls`]): the tap-drill radius that the callout
//! was built with. The toolpath never reads it. A radius that the user types
//! gets it only where it is the basic minor radius of the callout.
//!
//! Provenance: our own rules over `thread_callouts`; ISO 724 basic minor
//! diameter from `camcraft_tools::thread_table`. No vendor material consulted.

use std::collections::HashMap;

use camcraft_tools::thread_mill as form;
use camcraft_tools::thread_table::{ThreadHand, basic_minor};

use crate::cl::{Move, MoveKind, Toolpath};
use crate::drilling::{CycleChoice, Hole};
use crate::geometry::{Point3, quat_rotate_point, transform_point};
use crate::machining2d::ThreadForm;
use crate::operation::{OpParams, SrcRef};
use crate::thread_callouts::{self, Entity, ThreadCallout, World};
use crate::thread_holes::AXIS_MATCH_MM;
use crate::tools::{Tool, ToolKind};
use crate::{model, setup_align};

/// The most that a cut major diameter may differ from the callout, mm.
const MAJOR_TOL_MM: f64 = 0.02;
/// The most that a cut pitch may differ, mm. M5x0.8 and No.10-32 are 0.006 apart.
const PITCH_TOL_MM: f64 = 0.001;

/// `o + d * k`.
fn along(o: Point3, d: Point3, k: f64) -> Point3 {
    Point3::new(o.x + d.x * k, o.y + d.y * k, o.z + d.z * k)
}

/// One callout with its axis in the frame of a setup.
struct Placed {
    model: String,
    callout: ThreadCallout,
    origin: Point3,
    dir: Point3,
    bottom: f64,
    top: f64,
}

impl Placed {
    /// Whether a hole from `a` to `b` stands on this thread: both ends on its
    /// axis, and the two extents share more than a point.
    fn holds(&self, a: Point3, b: Point3) -> bool {
        let s = |p: Point3| (p - self.origin).dot(self.dir);
        let off = |p: Point3| {
            let d = p - along(self.origin, self.dir, s(p));
            d.dot(d).sqrt()
        };
        let (lo, hi) = (s(a).min(s(b)), s(a).max(s(b)));
        off(a) <= AXIS_MATCH_MM && off(b) <= AXIS_MATCH_MM && lo < self.top && hi > self.bottom
    }
}

impl Placed {
    /// Whether the part of the cut from `a` to `b` that lies in the extent of
    /// this callout stands on its axis. A tap feeds from its R plane: past
    /// the end of the thread the path may leave a tilted axis by more than the
    /// match limit without leaving the thread, so the axis error is read on
    /// the clipped interval only (an R plane of 10 or of 125 says the same).
    fn holds_within(&self, a: Point3, b: Point3) -> bool {
        let s = |p: Point3| (p - self.origin).dot(self.dir);
        let (sa, sb) = (s(a), s(b));
        let (lo, hi) = (self.bottom, self.top);
        let (t0, t1) = if (sb - sa).abs() > 1e-12 {
            let (u, v) = ((lo - sa) / (sb - sa), (hi - sa) / (sb - sa));
            (u.min(v).max(0.0), u.max(v).min(1.0))
        } else if sa > lo && sa < hi {
            (0.0, 1.0)
        } else {
            return false;
        };
        if !(t0 < t1 || (sb - sa).abs() <= 1e-12) {
            return false;
        }
        let at = |t: f64| along(a, b - a, t);
        self.holds(at(t0), at(t1))
    }
}

fn placed(world: &World, name: &str, entity: &Entity, setup: Option<&str>) -> Vec<Placed> {
    let Some(replaced) = thread_callouts::of(world, entity) else { return Vec::new() };
    let pose = setup_align::pose_in(world, entity, setup).unwrap_or_default();
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    replaced
        .callouts
        .iter()
        .filter_map(|c| {
            let f = &replaced.original.record.threads.iter().find(|t| t.id == c.id)?.found;
            let dir = quat_rotate_point(pose.rot, p(f.axis_dir));
            let len = dir.dot(dir).sqrt();
            (len.is_finite() && len > 0.0).then(|| Placed {
                model: name.to_owned(),
                callout: c.clone(),
                origin: transform_point(p(f.axis_origin), pose.pos, pose.rot),
                dir: along(Point3::ZERO, dir, 1.0 / len),
                bottom: f.bottom,
                top: f.top,
            })
        })
        .collect()
}

/// The callouts that an operation on `src` can meet: those of its own model,
/// or of every part when it works on the stock or on picks. A model that is
/// the raw stock only is no part (`stock_source`): its bore is not finished.
fn placed_for(world: &World, src: &SrcRef, setup: Option<&str>) -> Vec<Placed> {
    let own = match src {
        SrcRef::Entity(name) => Some(name),
        _ => None,
    };
    let raw = if own.is_none() { crate::stock_source::stock_only_model(world) } else { None };
    model::named_entities(world)
        .into_iter()
        .filter(|(n, e)| model::is_model(world, e) && own.map_or_else(|| crate::stock_source::judged(world, e, raw), |o| o == n))
        .flat_map(|(n, e)| placed(world, &n, &e, setup))
        .collect()
}

/// The callouts that a CUT can meet: those of its source, and of every other
/// finished part of the document. A path goes where its coordinates say, so
/// it can cut into the replaced thread of a part that is not its source (a
/// pattern copy, or a translated second plate).
fn placed_reach(world: &World, src: &SrcRef, setup: Option<&str>) -> Vec<Placed> {
    let mut all = placed_for(world, src, setup);
    if let SrcRef::Entity(own) = src {
        let others = placed_for(world, &SrcRef::Stock, setup).into_iter().filter(|c| &c.model != own);
        all.extend(others);
    }
    all
}

fn ends(h: &Hole) -> (Point3, Point3) {
    (Point3::new(h.xy.x, h.xy.y, h.entry_z), Point3::new(h.xy.x, h.xy.y, h.floor_z))
}

/// Give each hole of an internal Thread operation that stands on a callout
/// the basic minor radius of its thread. Every other operation and every
/// other hole stay as they are.
pub fn take_thread_radii(world: &World, src: &SrcRef, setup: Option<&str>, params: &mut OpParams) {
    let OpParams::Thread { holes, external: false, .. } = params else { return };
    let callouts = placed_for(world, src, setup);
    for h in holes {
        let (a, b) = ends(h);
        if let Some(c) = callouts.iter().find(|c| c.holds(a, b)) {
            h.radius = basic_minor(&c.callout.spec) / 2.0;
        }
    }
}

/// How near a hole radius is to the basic minor radius of its callout, mm, to
/// be that thread: the round-off of a typed or saved number.
const MINOR_TOL_MM: f64 = 1e-6;

/// The bores that stand under the holes of a Thread operation, as their
/// callouts state them: for the solid law's thread grant only.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThreadWalls(pub(crate) Vec<(Hole, f64)>);

impl ThreadWalls {
    /// The bore of each hole of an internal Thread operation that is the
    /// thread of its callout. A hole that stands on two different callouts, a
    /// radius that is not the one of the thread, and a bore narrower than the
    /// thread's minor circle state nothing: the law then reads the hole as
    /// every other one.
    #[must_use]
    pub fn of(world: &World, src: &SrcRef, setup: Option<&str>, params: &OpParams) -> Self {
        let OpParams::Thread { holes, external: false, .. } = params else { return Self::default() };
        let callouts = placed_for(world, src, setup);
        Self(holes.iter().filter_map(|h| Some((*h, stated_bore(&callouts, h)?))).collect())
    }

    /// The same bores with each hole moved by `f`: a WCS yaw turns the holes of a job.
    #[must_use]
    pub fn turned(&self, f: impl Fn(crate::geo2d::Point2) -> crate::geo2d::Point2) -> Self {
        Self(self.0.iter().map(|(h, w)| (Hole { xy: f(h.xy), ..*h }, *w)).collect())
    }

    /// The bore that stands under `h`, for the region of the crest law.
    #[must_use]
    pub fn under(&self, h: &Hole) -> Option<f64> {
        self.0.iter().find(|(o, _)| o.xy == h.xy && o.radius == h.radius).map(|(_, w)| *w)
    }

    /// `bores` with the stated bore on each one that is such a hole: the same
    /// place, radius and floor (the entry can move down to a step, #6125).
    #[must_use]
    pub fn on(&self, mut bores: Vec<crate::verify::ThreadBore>) -> Vec<crate::verify::ThreadBore> {
        for b in &mut bores {
            let floor = b.exit.or(b.opening_floor);
            b.wall = self.0.iter().find(|(h, _)| h.xy == b.xy && h.radius == b.minor && Some(h.floor_z) == floor).map(|(_, w)| *w);
        }
        bores
    }
}

/// The radius of the bore that `callouts` state under the thread hole `h`.
fn stated_bore(callouts: &[Placed], h: &Hole) -> Option<f64> {
    let (a, b) = ends(h);
    let mut on = callouts.iter().filter(|c| c.holds(a, b)).map(|c| &c.callout);
    let first = on.next()?;
    let bore = first.tap_drill_mm / 2.0;
    let fits = (h.radius - basic_minor(&first.spec) / 2.0).abs() <= MINOR_TOL_MM && bore >= h.radius;
    (fits && on.all(|c| c.spec == first.spec && c.tap_drill_mm == first.tap_drill_mm)).then_some(bore)
}

/// The thread that an operation cuts in one hole.
#[derive(Clone)]
struct Cut {
    /// The hole as the operation holds it, mouth and floor.
    a: Point3,
    b: Point3,
    /// Where the path cuts in that hole: the stored floor is not it, because a
    /// stated bottom, a break-through and the run past the exit move it.
    driven: Option<(Point3, Point3)>,
    major: f64,
    pitch: f64,
    hand: ThreadHand,
    /// Why the cut is no plain single-start 60 degree thread, when it is not.
    odd: Option<&'static str>,
}

impl Cut {
    /// The cut of a pattern copy.
    fn shifted(&self, [x, y, z]: [f64; 3]) -> Self {
        let by = |p: Point3| Point3::new(p.x + x, p.y + y, p.z + z);
        Cut { a: by(self.a), b: by(self.b), driven: self.driven.map(|(a, b)| (by(a), by(b))), ..self.clone() }
    }

    /// Whether this cut is a thread in the hole of `c`: the path cuts there.
    /// Outside the hole of the operation only a thread wider than the bore
    /// cuts: a small tap goes through a large bore above its own hole.
    fn meets(&self, c: &Placed) -> bool {
        let Some((a, b)) = self.driven else { return c.holds(self.a, self.b) };
        c.holds_within(a, b) && (self.major > c.callout.tap_drill_mm || c.holds(self.a, self.b))
    }
}

/// The length that `path` cuts along the hole from `a` to `b`: over its feeds
/// for a tap, over its arcs for a thread mill (`mill`: the height of its teeth
/// over the tip). `within` is how far off the axis the tool centre goes.
/// `None` when the path has no such move.
fn driven(path: &Toolpath, a: Point3, b: Point3, within: f64, mill: Option<f64>) -> Option<(Point3, Point3)> {
    let up = a - b;
    let len = up.dot(up).sqrt();
    if !(len.is_finite() && len > 0.0) {
        return None;
    }
    let dir = along(Point3::ZERO, up, 1.0 / len);
    let s = |p: Point3| (p - b).dot(dir);
    let near = |p: Point3| {
        let d = p - along(b, dir, s(p));
        d.dot(d).sqrt() <= within
    };
    let cutting = |m: &&Move| m.kind != MoveKind::Rapid && (mill.is_none() || m.arc.is_some()) && near(m.from) && near(m.to);
    let (lo, hi) = path
        .moves
        .iter()
        .filter(cutting)
        .flat_map(|m| [s(m.from), s(m.to)])
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    (lo <= hi).then(|| (along(b, dir, hi + mill.unwrap_or(0.0)), along(b, dir, lo)))
}

/// The internal threads that `params` with `tool` cuts, each where `path` (the
/// path that posts) cuts it. A thread mill whose
/// pitch does not resolve cuts none: the generator refuses it by name.
fn cuts(tool: &Tool, params: &OpParams, path: &Toolpath) -> Vec<Cut> {
    match params {
        OpParams::Drill { holes, cross, cycle: CycleChoice::Tap | CycleChoice::FloatingTap | CycleChoice::Auto, .. } if tool.kind == ToolKind::Tap => {
            let radial = cross.iter().map(|c| (along(c.origin, c.dir, -c.entry_d), along(c.origin, c.dir, -c.floor_d)));
            holes
                .iter()
                .map(ends)
                .chain(radial)
                .map(|(a, b)| Cut { a, b, driven: driven(path, a, b, AXIS_MATCH_MM, None), major: tool.diameter, pitch: tool.pitch, hand: tool.thread_hand, odd: None })
                .collect()
        }
        OpParams::Thread { holes, pitch, hand, passes, external: false, .. } if form::is_thread_mill(tool.kind) => {
            let Ok(pitch) = form::resolve_pitch(tool, *pitch) else { return Vec::new() };
            let odd = if tool.thread_form != ThreadForm::Iso60 {
                Some("another thread form")
            } else if passes.starts != 1 {
                Some("a multi-start thread")
            } else {
                None
            };
            let teeth = f64::from(form::rows(tool)) * pitch;
            let hand = if *hand == crate::cl::ThreadHand::Left { ThreadHand::Left } else { ThreadHand::Right };
            holes
                .iter()
                .map(|h| {
                    let (a, b) = ends(h);
                    let major = 2.0 * (h.radius + tool.thread_form.depth(pitch, false));
                    Cut { a, b, driven: driven(path, a, b, major / 2.0, Some(teeth)), major, pitch, hand, odd }
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Each cut of a callout by a program operation, at each place that the post
/// writes it (the copies of a pattern folder too): the operation, the cut and
/// the callout.
fn each_cut(world: &World, ops: &[(String, Entity)], mut see: impl FnMut(&str, &Cut, &Placed)) {
    if !model::named_entities(world).iter().any(|(_, e)| thread_callouts::of(world, e).is_some()) {
        return;
    }
    for (name, e, shifts) in crate::posting::pattern::placed_sections(world, ops) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let Some(cache) = model::toolpath_of(world, &e) else { continue };
        let Some(tool) = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)) else { continue };
        let cuts = cuts(&tool, &op.params, &cache.path);
        if cuts.is_empty() {
            continue;
        }
        let callouts = placed_reach(world, &op.src, op.setup.as_deref());
        for cut in shifts.iter().flat_map(|by| cuts.iter().map(|c| c.shifted(*by))) {
            callouts.iter().filter(|c| cut.meets(c)).for_each(|c| see(&name, &cut, c));
        }
    }
}

/// The program operations that cut the thread of each callout of `model`, or
/// why that is not known: a program with an operation that is not generated, or
/// not current, has no path to read. No operation at all cuts none.
pub fn cut_by(world: &World, model: &str) -> Result<HashMap<u32, Vec<String>>, String> {
    let mut out: HashMap<u32, Vec<String>> = HashMap::new();
    if crate::active_program::membership(world).active.is_empty() {
        return Ok(out);
    }
    each_cut(world, &crate::posting::program_ops(world)?, |op, cut, c| {
        if c.model == model && mismatch(op, cut, c).is_none() {
            let ops = out.entry(c.callout.id).or_default();
            if !ops.iter().any(|o| o == op) {
                ops.push(op.to_owned());
            }
        }
    });
    Ok(out)
}

/// The post clause: each program operation that cuts another thread than the
/// callout of the hole says.
#[must_use]
pub fn problems(world: &World) -> Vec<String> {
    let mut out = Vec::new();
    // An unreadable operation list is named by the gate itself.
    let ops = crate::posting::program_ops(world).unwrap_or_default();
    each_cut(world, &ops, |op, cut, c| out.extend(mismatch(op, cut, c)));
    out
}

fn mismatch(op: &str, cut: &Cut, c: &Placed) -> Option<String> {
    let spec = &c.callout.spec;
    let near = |a: f64, b: f64, tol: f64| (a - b).abs() <= tol; // false for a NaN: named
    if cut.odd.is_none() && cut.hand == spec.hand && near(cut.major, spec.major_mm, MAJOR_TOL_MM) && near(cut.pitch, spec.pitch_mm, PITCH_TOL_MM) {
        return None;
    }
    let what = cut.odd.map_or_else(
        || format!("a {:.3} x {:.4} mm {} thread", cut.major, cut.pitch, if cut.hand.is_right() { "right-hand" } else { "left-hand" }),
        str::to_owned,
    );
    Some(format!(
        "{op}: cuts {what} in the hole at ({:.3}, {:.3}, {:.3}), whose thread callout on '{}' is {} - use a tool for that thread, or detect the holes of the operation again",
        cut.a.x + 0.0,
        cut.a.y + 0.0,
        cut.a.z + 0.0,
        c.model,
        c.callout.label(),
    ))
}

#[cfg(test)]
#[path = "thread_callout_ops_tests.rs"]
mod tests;
