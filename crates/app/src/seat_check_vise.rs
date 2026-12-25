//! The placed built-in vises of a setup, with the parallels or blocks in them, against
//! the machined stock (#8305, `seat_check`).
//! Provenance: our own geometry over `vise_grip` and the vise frame.

use std::f64::consts::FRAC_PI_2;

use super::shims::{self, Kind, Shim};
use super::{Finding, Level, Scene, Steel, Step};
use crate::accessory::Accessory;
use crate::geometry::{Point3, quat_from_axis_angle, quat_rotate_point};
use crate::held_stock::{ALL, Foot, Plan, Range, TOL};
use crate::schema::Location;
use crate::vise::{ViseParams, ViseStyle};
use crate::vise_grip::{self, Rails, around};

const SPARE: &str = "it holds nothing: no stock stands between its jaws";

/// What was seen of one vise.
struct Seen<'a> {
    steel: &'a Steel,
    finding: Option<Finding>,
    /// Nothing of the stock is over its jaw opening, at any height.
    spare: bool,
}

/// The findings on the vises, and the vises that have the piece. `other`: other
/// steel under the part, or a chuck. Without it, a vise at a wrong height is held.
pub(super) fn judge_all<'a>(s: &'a Scene, other: bool) -> (Vec<Finding>, Vec<&'a Steel>) {
    let mut seen: Vec<Seen> = s.tagged.iter().filter_map(|v| v.def.vise.as_ref().map(|p| judge(s, v, p))).collect();
    // A spare vise stands on the same table: it goes up with the one that
    // holds the part. Its own height says nothing when another one holds it.
    let holders: Vec<&Steel> = seen.iter().filter(|v| !v.spare).map(|v| v.steel).collect();
    if !holders.is_empty() {
        let mut spare: Vec<&Steel> = Vec::new();
        seen.retain_mut(|v| {
            if v.spare {
                spare.push(v.steel);
            }
            !v.spare
        });
        let mut notes: Vec<Finding> = spare.iter().map(|v| super::note(s, v, SPARE)).collect();
        for v in &mut seen {
            let Some(f) = v.finding.as_mut().filter(|f| f.up != 0.0 && !f.steps.is_empty()) else { continue };
            for o in spare.iter().filter(|o| (o.at.pos.z - v.steel.at.pos.z).abs() <= TOL) {
                let mut to = o.at;
                to.pos.z += f.up;
                f.steps.push(Step::Move(o.name.clone(), to));
            }
        }
        notes.extend(seen.into_iter().filter_map(|v| v.finding));
        return (notes, holders);
    }
    // No vise has the part: other steel must hold it, or each of these is held.
    let held = !seen.is_empty() && super::alone::held(s);
    let alone = |v: Seen| {
        let level = v.finding.as_ref().is_some_and(|f| f.level == Level::Note);
        match (held && (level || other), level) {
            (true, _) => Some(super::note(s, v.steel, SPARE)),
            (false, true) => beside(s, v.steel),
            (false, false) => v.finding,
        }
    };
    (seen.into_iter().filter_map(alone).collect(), holders)
}

/// The hold on vise `v` that stands beside the stock at the right height, when it is
/// the only workholding: it goes under the middle of the stock and closes on it.
fn beside(s: &Scene, v: &Steel) -> Option<Finding> {
    let p = v.def.vise.as_ref()?;
    let mut f = s.hold(&v.name);
    (f.kind, f.what) = (super::HOLDS_NOTHING, format!("{SPARE}, and nothing else holds the part"));
    if !s.held.exact() {
        f.what.push_str(&format!(" for sure: the side faces of that stock are read to {:.3} mm only", s.held.cell()));
    }
    if super::alone::soft_jaws_at_it(s) {
        f.refusal = Some("soft jaws stand at the stock, and they need the vise round them".into());
        return Some(f);
    }
    let v_at = along_the_stock(s, p, v.at).unwrap_or(v.at);
    let plan = Plan::of(&v_at)?;
    let mid = middle(s, &plan);
    let floor = v.at.pos.z;
    match s.held.faces(&plan, (floor, floor + vise_grip::jaw_reach(p)), around(mid.0, p.jaw_width)) {
        Ok(Some(on)) => {
            let (closed, mut at) = vise_grip::closed_on(p, &plan, &v_at, on);
            let (dx, dy) = (plan.world(mid.0, 0.0), plan.world(0.0, 0.0));
            (at.pos.x, at.pos.y) = (at.pos.x + dx.0 - dy.0, at.pos.y + dx.1 - dy.1);
            if (closed.opening - p.opening).abs() > TOL {
                f.opening = Some((p.opening, closed.opening));
            }
            f.refusal = closed.check().err();
            f.steps = vec![Step::Vise(v.name.clone(), Box::new(closed)), Step::Move(v.name.clone(), at)];
        }
        Ok(None) => f.refusal = Some("its jaws do not reach the stock at this height".into()),
        Err(why) => f.refusal = Some(why),
    }
    Some(f)
}

/// The middle of the stock, in the frame of `plan`.
fn middle(s: &Scene, plan: &Plan) -> (f64, f64) {
    plan.local(0.5 * (s.all.min.x + s.all.max.x), 0.5 * (s.all.min.y + s.all.max.y))
}

/// `at`, turned to the nearest quarter turn when the stock has no side along the jaws
/// as they are: a corner of it would stand in them.
fn along_the_stock(s: &Scene, p: &ViseParams, at: Location) -> Option<Location> {
    let plan = Plan::of(&at)?;
    let x = quat_rotate_point(at.rot, Point3::new(1.0, 0.0, 0.0));
    let quarter = (x.y.atan2(x.x) / FRAC_PI_2).round() * FRAC_PI_2;
    let z = (at.pos.z, at.pos.z + vise_grip::jaw_reach(p));
    let side = s.held.outline(&plan, z, around(middle(s, &plan).0, p.jaw_width)).ok()?;
    let (lo, hi) = side.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o, f| (o.0.min(f.1), o.1.max(f.1)));
    if hi - lo <= s.held.tol {
        return Some(at);
    }
    Some(Location { rot: quat_from_axis_angle(2, quarter), ..at })
}

/// The floors of the other vises that have the piece between their jaws: the
/// part lies on all of them.
fn floors(s: &Scene, but: &Steel) -> Vec<(Plan, Foot)> {
    let others = s.tagged.iter().filter(|o| o.name != but.name);
    others
        .filter_map(|o| {
            let (p, plan) = (o.def.vise.as_ref()?, Plan::of(&o.at)?);
            let foot = (around(0.0, p.width), vise_grip::jaws(p));
            s.held.heights(&plan, foot).map(|_| (plan, foot))
        })
        .collect()
}

/// How far the faces `on` stand inside the jaws at `jaws`, on each side:
/// positive when the jaw does not touch.
fn gaps(jaws: Range, on: Range) -> (f64, f64) {
    (on.0 - jaws.0, jaws.1 - on.1)
}

fn touches(g: (f64, f64), tol: f64) -> bool {
    g.0.abs() <= tol && g.1.abs() <= tol
}

fn judge<'a>(s: &Scene, v: &'a Steel, p: &ViseParams) -> Seen<'a> {
    let seen = |finding, spare| Seen { steel: v, finding, spare };
    let mut f = s.hold(&v.name);
    let Some(plan) = Plan::of(&v.at) else {
        f.what = "its seat cannot be judged: it is tilted".into();
        f.refusal = Some("stand it upright, or give the setup its own stock".into());
        return seen(Some(f), false);
    };
    let (jaws, reach, floor, wide) = (vise_grip::jaws(p), vise_grip::jaw_reach(p), v.at.pos.z, around(0.0, p.jaw_width));
    let unread = |mut f: Finding, why: String| {
        f.what = format!("its seat cannot be judged: {why}");
        f
    };
    // In plan view, over the whole height: jaws that end under the stock
    // still grip it once it lies down on the floor.
    match s.held.faces(&plan, (s.all.min.z, s.all.max.z), wide) {
        Ok(Some(on)) if on.1.min(jaws.1) - on.0.max(jaws.0) > TOL => {}
        Ok(_) => {
            let up = s.all.min.z - floor;
            if up.abs() <= s.held.tol {
                return seen(Some(super::note(s, v, SPARE)), true);
            }
            f.what = format!("no stock stands between its jaws, and its floor is {:.3} mm {} the stock", up.abs(), if up > 0.0 { "under" } else { "over the lowest face of" });
            f.up = up;
            let mut to = v.at;
            to.pos.z += up;
            f.steps.push(Step::Move(v.name.clone(), to));
            return seen(Some(f), true);
        }
        Err(why) => return seen(Some(unread(f, why)), false),
    }

    let shims = shims::between(s, v, p, &plan);
    let on_top = shims::highest(&shims);
    let soft = super::soft::in_the_jaws(s, v, p, &plan);
    if !soft.is_empty() {
        return seen(super::soft::judge(s, v, p, &plan, &shims, &soft), false);
    }
    let under = on_top.first().map_or(0.0, |t| t.height);
    // Where the vise floor goes: the part comes down on the floor or on the
    // parallels, and what then stands between the jaws can be another section.
    let mut to = s.held.heights(&plan, (around(0.0, p.width), ALL)).map_or(s.all.min.z, |r| r.0) - under;
    let mut on = jaws;
    for _ in 0..3 {
        on = match s.held.faces(&plan, (to, to + reach), wide) {
            Ok(Some(on)) => on,
            Ok(None) => {
                f.what = format!("its jaws do not reach the stock that '{}' leaves", s.held.from);
                f.refusal = Some("the part stands higher than the jaws on what lies between them".into());
                return seen(Some(f), false);
            }
            Err(why) => return seen(Some(unread(f, why)), false),
        };
        let low = if on_top.is_empty() {
            s.held.heights(&plan, (around(0.0, p.width), on)).map(|r| r.0)
        } else {
            shims::lowest(&s.held, &on_top, &plan, on)
        };
        to = low.unwrap_or(s.all.min.z) - under;
    }
    let up = to - floor;
    let side = gaps(jaws, on);
    let loose: Vec<&Shim> = shims.iter().filter(|t| t.over.abs() > TOL || t.across()).collect();
    let tol = s.held.tol;
    if up.abs() <= tol && touches(side, tol) && loose.is_empty() {
        let lip = matches!(&p.style, ViseStyle::SelfCentering(sc) if sc.lip_height > 0.0);
        // The flanks slope away from a lip: that can be its grip, or a floor.
        let thin = on_an_edge(s, &plan, (to, to + reach), wide, on).map(|what| if lip { format!("{what}. {DOVETAIL}") } else { what });
        return seen(thin.and_then(|what| super::unless_seen(s.unchecked(&v.name, what), s.word.as_ref(), v)), false);
    }

    let mut what = Vec::new();
    if up.abs() > tol {
        let on_what = on_top.first().map_or("its floor".to_owned(), |t| format!("the {} on its floor", t.word()));
        what.push(if up > 0.0 {
            format!("the stock that '{}' leaves starts {up:.3} mm over {on_what}", s.held.from)
        } else {
            format!("the stock that '{}' leaves reaches {:.3} mm under the top of {on_what}", s.held.from, -up)
        });
    }
    for t in &loose {
        what.push(if t.across() {
            format!("the parallels '{}' do not run along its jaws", t.steel.name)
        } else {
            t.off_the_floor()
        });
    }
    let (off, into) = (side.0.max(side.1), -side.0.min(side.1));
    if off > tol {
        what.push(format!("a jaw stands {off:.3} mm off the stock"));
    }
    if into > tol {
        what.push(format!("a jaw stands {into:.3} mm in the stock"));
    }
    f.what = what.join(", ");
    f.up = if up.abs() > tol { up } else { 0.0 };

    // The word that the part hangs: a gap under it, and jaws that touch it
    // where they stand now.
    let now = s.held.faces(&plan, (floor, floor + reach), wide).ok().flatten();
    if up > tol && loose.is_empty() && let Some(now) = now.filter(|n| touches(gaps(jaws, *n), tol)) {
        let mut key = vec![now.0, now.1, reach, p.opening, p.jaw_width, under];
        key.extend(shims.iter().flat_map(Shim::sizes));
        let steel: Vec<&Steel> = std::iter::once(v).chain(shims.iter().map(|t| t.steel)).collect();
        f.hang = Some(s.hang(key, &steel));
    }
    steps(&mut f, v, p, &plan, &shims, on, (to, touches(side, tol)));
    let seat = if on_top.is_empty() {
        vise_grip::floor_seat(&s.held, p, &plan, 0.0, on, &floors(s, v))
    } else {
        shims::seat(&s.held, &on_top, &plan, on, &floors(s, v))
    };
    if let Err(why) = seat {
        f.refusal = Some(why);
    }
    seen(s.unless_said(f, v), false)
}

/// The undercut of a dovetail is not in the drawn jaw, so its flanks are not judged.
const DOVETAIL: &str = "The jaws have a dovetail lip: the flanks of a dovetail are not judged";

/// Material that is lower than this in the jaws is an edge and no side, mm.
const EDGE: f64 = 1.0;
/// How far the side can stand behind such an edge before it is said, mm.
const BEHIND: f64 = 0.5;

/// What to say when the jaws touch only an edge of a cut stock, as the thin floor
/// that a contour leaves round the part: the part itself stands off them.
pub(super) fn on_an_edge(s: &Scene, plan: &Plan, z: Range, wide: Range, on: Range) -> Option<String> {
    if !s.held.cut() || !s.held.exact() {
        return None;
    }
    // A jaw that is itself low, as over a grip step, asks for half of what it has. The
    // steel there goes on above the jaw: a side does, and a floor ends in the jaw.
    let side = s.held.faces_over(plan, z, wide, (EDGE.min(0.5 * (z.1 - z.0)), EDGE));
    let side = match side {
        Ok(side) => side,
        Err(why) => return Some(format!("its grip cannot be judged: {why}")),
    };
    // With nothing higher there, each column is of the edge.
    let (behind, off) = match side {
        Some(side) => (side, (side.0 - on.0).max(on.1 - side.1)),
        None => ((0.0, 0.0), f64::INFINITY),
    };
    if off <= BEHIND {
        return None;
    }
    let steel = s.held.height_outside(plan, z, wide, behind);
    let what = format!("the jaws hold {steel:.3} mm of steel, as a thin floor round the part is");
    Some(if off.is_finite() { format!("{what}; the part stands {off:.3} mm off them. Cut the floor away, or clamp on the part") } else { what })
}

/// The steps that stand vise `v` and its parallels at the floor height
/// `to.0`, closed on the faces `on` (unless they touch already, `to.1`).
fn steps(f: &mut Finding, v: &Steel, p: &ViseParams, plan: &Plan, shims: &[Shim], on: Range, to: (f64, bool)) {
    let (closed, mut at) = if to.1 { (p.clone(), v.at) } else { vise_grip::closed_on(p, plan, &v.at, on) };
    at.pos.z = to.0;
    if !to.1 {
        if (closed.opening - p.opening).abs() > TOL {
            f.opening = Some((p.opening, closed.opening));
        }
        if let Err(why) = closed.check() {
            f.refusal = Some(why);
        }
        f.steps.push(Step::Vise(v.name.clone(), Box::new(closed.clone())));
    }
    f.steps.push(Step::Move(v.name.clone(), at));
    for t in shims {
        let mut pose = t.steel.at;
        pose.pos.z = to.0;
        if let Kind::Bars { rails: Rails { thickness, length, along }, spacing, .. } = t.kind
            && !to.1
        {
            (pose.pos.x, pose.pos.y) = plan.world(along, 0.5 * (on.0 + on.1));
            // A pair that stood against both jaws does so again.
            if (spacing + 2.0 * thickness - p.opening).abs() <= TOL {
                let pair = Accessory::Parallels { height: t.height, thickness, length, spacing: closed.opening - 2.0 * thickness };
                if let Err(why) = pair.check() {
                    f.refusal = Some(why);
                }
                f.steps.push(Step::Accessory(t.steel.name.clone(), pair));
            }
        }
        f.steps.push(Step::Move(t.steel.name.clone(), pose));
    }
}
