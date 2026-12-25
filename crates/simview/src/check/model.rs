//! The machine-part collision of `camcraft-sim check` (#2586): the model
//! is posed at its machine position (work position + origin), and along
//! each move the spindle and the parts that carry it must not meet the
//! table and the parts that carry the work. Each straight piece of a
//! move (an arc's chords) is judged as a sweep: the driven joints are
//! linear, so each body translates on a straight line, and the swept
//! body is tested whole (#3641; no contact passes between two samples).
//! A body that is not convex is tested on its convex hull: a clear hull
//! proves the contact clear; a hull that meets is named as not judged. A machine file with a `urdf`
//! block is judged on its URDF model (#3641): each finding and each pass
//! says "judged on a URDF machine model". Else the part tree is mapped to
//! the generated model of #2584, and each says "judged on a generated
//! model": its bodies are loose.
//! Provenance: ISO 841 axis nomenclature; the model is
//! `camcraft_sim::machine_model`; the body test is the separating axis
//! theorem (`sat`).

use std::borrow::Cow;

use camcraft_post::machine::{MovingSide, PartKind, TreePart};
use camcraft_sim::cl::Move;
use camcraft_sim::geometry::Point3;
use camcraft_sim::machine_model::{
    generate, spec_of_tree, Body, BodyKind, BodySource, JointKind, MachineModel, SpindleSpec, ToolStationSpec, TreeKind, TreeRow, TreeSide,
    TreeSpec,
};

use super::frames::span;
use super::inputs::MachineFile;
use super::program::Program;
use super::report::{Frame, Position, Report};
use super::sat::{boxes_overlap, is_convex, overlap, Hull};
use super::urdf;

const CHECK: &str = "machine model";
/// The sagitta of the chords an arc is followed by, mm.
const CHORD: f64 = 0.001;
/// A touch closer than this is not a collision, mm.
const TOL: f64 = 0.01;
/// A body corner that moves this much (mm) off the body's translation
/// turns the body.
const MOVE_DUST: f64 = 1e-6;
/// The not-judged contacts named one by one; the rest are counted.
const UNPROVED_SHOWN: usize = 10;

/// The part tree as the rows of the shared map
/// (`machine_model::spec_of_tree`, #6868): each fact copied, none decided.
fn rows(m: &MachineFile) -> Vec<TreeRow<'_>> {
    m.tree.parts.iter().map(row).collect()
}

fn row(p: &TreePart) -> TreeRow<'_> {
    TreeRow {
        id: &p.id,
        name: &p.name,
        kind: match p.kind {
            PartKind::Table => TreeKind::Table,
            PartKind::Head => TreeKind::Head,
            PartKind::Linear => TreeKind::Linear,
            PartKind::Rotary => TreeKind::Rotary,
        },
        parent: p.parent,
        travel: p.travel,
        axis: p.axis,
        pivot: p.pivot,
        offset: p.offset,
        side: p.moving_side.map(|s| match s {
            MovingSide::Tool => TreeSide::Tool,
            MovingSide::Table => TreeSide::Table,
        }),
        sign: p.direction.sign(),
        spindle: p.spindle_body.map(|b| SpindleSpec { diameter: b.diameter, length: b.length }),
        tool_station: p.tool_station.map(|t| ToolStationSpec { max_tool_length: t.max_tool_length, max_tool_diameter: t.max_tool_diameter }),
    }
}

/// For each pose key (a part id, or an axis letter on a URDF model): the
/// program axis and the sign of its value; `None` poses it at zero.
type Keys = Vec<(String, Option<(usize, f64)>)>;

/// The model that `check` judges on, ready to pose: the URDF model where
/// the machine file states one, else the generated model.
#[derive(Clone, Debug)]
pub struct Posable<'a> {
    pub model: Cow<'a, MachineModel>,
    /// Whether each part is on the spindle side.
    pub head: Vec<bool>,
    keys: Keys,
    pub source: BodySource,
}

impl Posable<'_> {
    /// The bodies with the tool tip at machine position `at`.
    ///
    /// # Errors
    /// The refusal of [`MachineModel::pose`].
    pub fn pose(&self, at: [f64; 3]) -> Result<Vec<Body>, String> {
        self.model.pose(&self.values(at))
    }

    /// The value of each joint of the model at machine position `at`.
    #[must_use]
    pub fn values(&self, at: [f64; 3]) -> Vec<(&str, f64)> {
        self.keys.iter().map(|(k, d)| (k.as_str(), d.map_or(0.0, |(i, sign)| at.get(i).copied().unwrap_or(0.0) * sign))).collect()
    }

    /// Whether a program axis moves its part against the program (`"direction": -1`
    /// in the machine file). The playback draws the tool where the program
    /// puts it, so such a machine is not drawn until the picture says which
    /// frame it shows.
    #[must_use]
    pub fn inverted(&self) -> bool {
        self.keys.iter().any(|(_, d)| d.is_some_and(|(_, sign)| sign < 0.0))
    }

    /// This model, owning its bodies.
    #[must_use]
    pub fn into_owned(self) -> Posable<'static> {
        Posable { model: Cow::Owned(self.model.into_owned()), head: self.head, keys: self.keys, source: self.source }
    }
}

/// The model of `m` that `check` judges on, or why there is none (the
/// words of its NOT JUDGED line).
///
/// # Errors
/// A URDF model with no known spindle side; a part tree that maps to no
/// generated model.
pub fn posable(m: &MachineFile) -> Result<Posable<'_>, String> {
    if let Some(u) = &m.urdf {
        if !u.tool_link {
            let why = "the urdf block states no tool_link: the spindle side of the URDF model is not known";
            return Err(format!("{}: {why}", m.name));
        }
        let Some(head) = urdf::head_side(&u.model) else {
            let why = "the tool_link carries the table_link: the spindle side of the URDF model is not known";
            return Err(format!("{}: {why}", m.name));
        };
        let keys: Keys = u.letters.iter().map(|l| (l.clone(), urdf::program_axis(l).map(|k| (k, 1.0)))).collect();
        return Ok(Posable { model: Cow::Borrowed(&u.model), head, keys, source: BodySource::Urdf });
    }
    if m.tree.parts.is_empty() {
        return Err(format!("{} states no part tree (kinematics.default.parts): no model is generated", m.name));
    }
    let TreeSpec { spec, drives, head_side } = spec_of_tree(&rows(m)).map_err(|e| format!("{}: {e}", m.name))?;
    let model = generate(&spec)?;
    let keys: Keys = spec
        .parts
        .iter()
        .zip(&drives)
        .filter(|(part, _)| part.joint != JointKind::Fixed)
        .map(|(part, d)| (part.id.clone(), *d))
        .collect();
    Ok(Posable { model: Cow::Owned(model), head: head_side, keys, source: BodySource::Generated })
}

/// Judge each section whose origin is given on the model of `m` ([`posable`]).
pub fn check(program: &Program, m: Option<&MachineFile>, report: &mut Report) {
    let Some(m) = m else {
        return report.not_judged(CHECK, "no machine file is given (--machine)");
    };
    let p = match posable(m) {
        Ok(p) => p,
        Err(why) => return report.not_judged(CHECK, &why),
    };
    // The notes of a URDF model are in the header (`super::header`).
    if p.source == BodySource::Generated {
        for n in &p.model.notes {
            report.note(n);
        }
    }
    sweep(program, m, &p, report);
}

/// What a move does to the two sides of the model.
enum Hit {
    /// Two convex bodies meet (head side, work side), first at machine `at`.
    Proved(usize, usize, [f64; 3]),
    /// The convex hulls of two bodies meet, and one of them is not convex.
    Hull(usize, usize),
}

/// The pose of `p` with the tool tip at work position `w`, the origin `o`
/// added.
fn pose_at(p: &Posable, o: [f64; 3], w: Point3) -> Result<(Vec<Body>, [f64; 3]), String> {
    let at = [w.x + o[0], w.y + o[1], w.z + o[2]];
    Ok((p.pose(at)?, at))
}

/// The straight translation that takes body `x` to body `y` (the same
/// body at two poses); `None` when it also turns.
fn translation(x: &Body, y: &Body) -> Option<[f64; 3]> {
    let corners = |b: &Body| b.triangles.iter().flat_map(|t| [t.a, t.b, t.c]).collect::<Vec<Point3>>();
    let (cx, cy) = (corners(x), corners(y));
    let (Some(p), Some(q)) = (cx.first(), cy.first()) else { return Some([0.0; 3]) };
    let d = [q.x - p.x, q.y - p.y, q.z - p.z];
    let rigid = cx.len() == cy.len()
        && cx.iter().zip(&cy).all(|(p, q)| (q.x - p.x - d[0]).abs() <= MOVE_DUST && (q.y - p.y - d[1]).abs() <= MOVE_DUST && (q.z - p.z - d[2]).abs() <= MOVE_DUST);
    rigid.then_some(d)
}

/// How far (mm) the bodies' relative path along the chord `a`-`b` of
/// `mv` may stand off the true path: zero on a straight move. On an
/// arc of radius r, a chord whose half angle is h stands off the arc,
/// point for point at the same sweep, by at most r h² (twice its
/// sagitta); a joint map of three unit axes stretches a program
/// distance by at most √3 (4 covers both).
fn bulge(mv: &Move, a: Point3, b: Point3) -> f64 {
    let Some(arc) = &mv.arc else { return 0.0 };
    let pl = arc.plane;
    let (cu, cv) = pl.center_uv(arc.center);
    let r = [mv.from, mv.to].iter().map(|p| {
        let (u, v, _) = pl.uvw(*p);
        (u - cu).hypot(v - cv)
    }).fold(0.0, f64::max);
    let ((ua, va, _), (ub, vb, _)) = (pl.uvw(a), pl.uvw(b));
    let half = ((ub - ua).hypot(vb - va) / 2.0).min(r);
    let sagitta = r - (r * r - half * half).max(0.0).sqrt();
    4.0 * sagitta
}

/// Judge `mv` (in the frame of origin `o`): each head-side body swept
/// along each chord of the move, against each work-side body. The first
/// proved meeting wins; else the first meeting of convex hulls.
fn judge_move(p: &Posable, convex: &[bool], mv: &Move, o: [f64; 3]) -> Result<Option<Hit>, String> {
    let steel_of = |b: &Body, side: bool| p.head.get(b.part).copied().unwrap_or(!side) == side && b.kind != BodyKind::ToolEnvelope;
    let mut hull_hit = None;
    // The pose at the end of one chord is the pose at the start of the next.
    let mut last: Option<(Point3, Vec<Body>, [f64; 3])> = None;
    for (a, b) in mv.segments3(CHORD) {
        let tol = TOL - bulge(mv, a, b);
        let (pa, at_a) = match last.take() {
            Some((p, bodies, at)) if p == a => (bodies, at),
            _ => pose_at(p, o, a)?,
        };
        let (pb, at_b) = pose_at(p, o, b)?;
        let hulls: Vec<Option<Hull>> = pa.iter().map(|x| Hull::new(&x.triangles)).collect();
        for (i, x) in pa.iter().enumerate() {
            if !steel_of(x, true) {
                continue;
            }
            for (j, y) in pa.iter().enumerate() {
                if !steel_of(y, false) || !matches!(y.kind, BodyKind::Block | BodyKind::Link) {
                    continue;
                }
                let (Some(hx), Some(hy)) = (&hulls[i], &hulls[j]) else { continue };
                let (Some(dx), Some(dy)) = (translation(x, &pb[i]), translation(y, &pb[j])) else {
                    return Err("a body turns along the move: the sweep judges a straight translation only".into());
                };
                // The head-side body as seen from the work-side body.
                let d = [dx[0] - dy[0], dx[1] - dy[1], dx[2] - dy[2]];
                let meets = |f: f64| {
                    let s = hx.swept([d[0] * f, d[1] * f, d[2] * f]);
                    boxes_overlap(&s, hy, tol) && overlap(&s, hy, tol)
                };
                if !meets(1.0) {
                    continue;
                }
                if !(convex[i] && convex[j]) {
                    hull_hit.get_or_insert(Hit::Hull(i, j));
                    continue;
                }
                // The first contact along the chord: the sweep only grows with f.
                let (mut lo, mut hi) = (0.0, 1.0);
                if meets(0.0) {
                    hi = 0.0;
                }
                while hi - lo > 1e-9 {
                    let mid = 0.5 * (lo + hi);
                    if meets(mid) { hi = mid } else { lo = mid }
                }
                let at = [at_a[0] + (at_b[0] - at_a[0]) * hi, at_a[1] + (at_b[1] - at_a[1]) * hi, at_a[2] + (at_b[2] - at_a[2]) * hi];
                return Ok(Some(Hit::Proved(i, j, at)));
            }
        }
        last = Some((b, pb, at_b));
    }
    Ok(hull_hit)
}

/// Pose `model` along each judged move and report each first hit.
fn sweep(program: &Program, m: &MachineFile, p: &Posable, report: &mut Report) {
    let (model, head, source) = (&*p.model, &p.head, p.source);
    let steel = |b: &Body, side: bool| head.get(b.part).copied() == Some(side) && b.kind != BodyKind::ToolEnvelope;
    if !model.bodies.iter().any(|b| steel(b, true)) || !model.bodies.iter().any(|b| steel(b, false)) {
        return report.not_judged(CHECK, &format!("{}: the model has no steel body on the spindle side or on the work side (see the notes)", m.name));
    }
    let convex: Vec<bool> = model.bodies.iter().map(|b| is_convex(&b.triangles)).collect();
    let (mut judged, mut found, mut unproved) = (0usize, 0usize, 0usize);
    for s in &program.sections {
        // #5120: the posed machine model is #2592's; an indexed section is named, not judged.
        if s.index_a.is_some() {
            continue;
        }
        let Some((first, last)) = span(&s.lines, &s.skip) else { continue };
        let Some(o) = s.origin else {
            report.not_judged(CHECK, &format!("lines {first}-{last}: no machine position is given for G{} (--wcs)", 53 + s.offset));
            continue;
        };
        for ((mv, line), skip) in s.moves.iter().zip(&s.lines).zip(&s.skip) {
            if *skip {
                continue;
            }
            judged += 1;
            let hit = match judge_move(p, &convex, mv, o) {
                Ok(h) => h,
                Err(e) => return report.not_judged(CHECK, &format!("line {line}: {e}")),
            };
            match hit {
                None => {}
                Some(Hit::Proved(i, j, at)) => {
                    let (a, b) = (&model.bodies[i], &model.bodies[j]);
                    found += 1;
                    let what = match source {
                        BodySource::Urdf => format!("the body of link {} meets link {}", a.part_id, b.part_id),
                        BodySource::Generated => format!(
                            "the {} body of part {} meets part {}",
                            if a.kind == BodyKind::Spindle { "spindle" } else { "slide" },
                            a.part_id,
                            b.part_id
                        ),
                    };
                    let what = format!("line {line}: {what} at machine X{:.3} Y{:.3} Z{:.3} ({})", at[0], at[1], at[2], source.judged_on());
                    report.fail_at(CHECK, &what, Position { x: at[0], y: at[1], z: at[2], frame: Frame::Machine });
                }
                Some(Hit::Hull(i, j)) => {
                    unproved += 1;
                    if unproved <= UNPROVED_SHOWN {
                        let (a, b) = (&model.bodies[i].part_id, &model.bodies[j].part_id);
                        let what = match (convex[i], convex[j]) {
                            (false, false) => format!("links {a} and {b} are not convex and their convex hulls meet"),
                            (false, true) => format!("link {a} is not convex and its convex hull meets link {b}"),
                            _ => format!("link {b} is not convex and its convex hull meets link {a}"),
                        };
                        report.not_judged(CHECK, &format!("line {line}: {what}: the contact is not judged"));
                    }
                }
            }
        }
    }
    if unproved > UNPROVED_SHOWN {
        report.not_judged(CHECK, &format!("{} more moves: a convex hull meets and the contact is not judged", unproved - UNPROVED_SHOWN));
    }
    if judged > 0 && found == 0 && unproved == 0 {
        report.pass(CHECK, &format!("{judged} moves: the spindle side clears the work side ({})", source.judged_on()));
    }
}
