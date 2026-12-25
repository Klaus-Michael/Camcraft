//! Standalone boring: circular interpolation to a finished hole wall
//! (M2.4 C).
//!
//! Provenance: back-boring and single-diameter boring by helical/
//! circular interpolation - a cutter smaller than the finished hole
//! riding a circle whose rim is the wall - is standard milling practice
//! described in machine-tool handbooks (it is what a machining center
//! does when the bore is wider than any bar it carries). Written
//! clean-room from that surface definition; the slide cycle M1.6 kept
//! in `drilling` is a different strategy and stays what it was.
//!
//! The law in one line: the cutter center rides `rc = hole_radius -
//! tool_radius - leave`, so the disc's rim stands on the finished wall,
//! and concentric rings walk outward from the centre at each level.
//! Their floor bands overlap; the last ring finishes the wall. The
//! rings are the shared circle ring set (#3755/#3756): exact G2/G3
//! arcs, linked at depth by the ring law, a lift only with a reason.
//! The entry family certifies against the cutter-center disk exactly
//! where the material opens: a counterbore-shaped step (`stepped`)
//! would promise the fold's hidden ring to nobody, so it is declined
//! for this strategy by name - the word M1.6's bore cycle already
//! speaks. A through hole's last level drops the exit allowance under
//! the floor, the same parting gift the cycles pay.
//!
//! Prime Directive: the wall is a circle only the model's own recognition
//! draws (`holes` arrive as params data, like the drill's); a tool too
//! wide to enter the mouth, a hole with no floor under its entry, and
//! every non-finite number are refused before any move is built. A
//! floor band too small to resolve or an excessive radial ring count
//! is refused by name before the plan is allocated (#1566).

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::entry::{Entry3D, helix_radius_refusal};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::Links;

use super::arcs::Seg;
use super::bore_core::{CORE_TOL, MAX_BORE_RINGS, bore_ring_count, max_bore_diameter};
use super::bore_helix::{self, BoreStrategy};
use super::circular::circular_flat::CircularDisk;
use super::circular::{ring_chords, ring_loop, ring_walk};
use super::face::GenError;
use super::levels::{Cert, Motion, run_level_walks};
use super::pass_start::{PassStart, StartSide};
use super::ring_links::RingLinks;

/// One finished round hole the ride is paid to. `xy`/`radius` are the
/// model's wall; `floor_z` is where the rim's bottom edge stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoreHole {
    pub xy: Point2,
    pub radius: f64,
    /// The material's entry surface at this hole.
    pub top_z: f64,
    /// The hole's floor.
    pub floor_z: f64,
    pub through: bool,
    /// The recognition folded a counterbore into this hole; the hidden
    /// ring is another operation's promise (declined below).
    pub stepped: bool,
}

impl BoreHole {
    fn all_finite(&self) -> bool {
        self.xy.x.is_finite()
            && self.xy.y.is_finite()
            && self.radius.is_finite()
            && self.top_z.is_finite()
            && self.floor_z.is_finite()
    }
}

/// The boring ride's numbers. One ladder per hole, holes hopped at
/// `retract_z` (or clearance) the way the pocket family hops islands.
#[derive(Clone, Debug, PartialEq)]
pub struct BoreParams {
    pub holes: Vec<BoreHole>,
    pub tool_diameter: f64,
    /// The cutter's corner radius: 0 for a square end mill, between 0
    /// and `tool_diameter / 2` for a bull nose, half the diameter for a
    /// ball. It sets how far the cutter reaches at a through hole's
    /// floor plane (#1556, [`bore_floor_reach`]).
    pub corner_radius: f64,
    /// Wall allowance: the rim stands `leave` short of the model's
    /// circle. `0.0` finishes to nominal.
    pub stock_to_leave: f64,
    /// Axial bite per level.
    pub stepdown: f64,
    /// Below-floor overtravel on through holes, the cycles' exit law.
    pub through_allowance: f64,
    pub clearance_z: f64,
    pub retract_z: Option<f64>,
    pub feed: f64,
    pub plunge_feed: f64,
    /// CCW (climb on the wall) when true.
    pub climb: bool,
    /// The rings' chord sagitta budget (#3756): the ride posts exact
    /// arcs, and the budget sizes the ring polygons the dives and the
    /// links are placed on.
    pub tolerance: f64,
    pub entry: Entry3D,
    pub helix_radius: f64,
    /// Rings (the ladder) or one helix per hole (#2830). A helical bore
    /// reads `stepdown` as its pitch (Z per turn) and ignores `entry`,
    /// `helix_radius` and the level links: it has one level.
    pub strategy: BoreStrategy,
    /// Level transitions and links (M11.2 C/D) within each hole's
    /// ladder; [`Links::PLANAR`] is every earlier bore.
    pub links: Links,
}

impl BoreParams {
    pub(super) fn validate(&self) -> Result<(), GenError> {
        let mut finite = [
            self.tool_diameter,
            self.corner_radius,
            self.stock_to_leave,
            self.stepdown,
            self.through_allowance,
            self.clearance_z,
            self.feed,
            self.plunge_feed,
            self.tolerance,
            self.helix_radius,
        ]
        .into_iter()
        .all(f64::is_finite);
        finite &= self.retract_z.is_none_or(f64::is_finite);
        finite &= self.holes.iter().all(BoreHole::all_finite);
        if !finite {
            return Err(GenError::Invalid("parameters must be finite".into()));
        }
        if self.holes.is_empty() {
            return Err(GenError::Invalid("boring needs at least one hole".into()));
        }
        if self.tool_diameter <= 0.0 {
            return Err(GenError::Invalid("tool diameter must be positive".into()));
        }
        if self.corner_radius < 0.0 || self.corner_radius > self.tool_diameter * 0.5 + CORE_TOL {
            return Err(GenError::Invalid(format!(
                "a {:.3} mm corner radius does not fit a {:.3} mm cutter (0 up to half its diameter)",
                self.corner_radius, self.tool_diameter
            )));
        }
        if self.stock_to_leave < 0.0 || self.stepdown <= 0.0 || self.through_allowance < 0.0 {
            return Err(GenError::Invalid(
                "leave and through allowance must be non-negative, stepdown positive".into(),
            ));
        }
        if self.feed <= 0.0 || self.plunge_feed <= 0.0 || self.tolerance <= 0.0 {
            return Err(GenError::Invalid("feeds and tolerance must be positive".into()));
        }
        if self.clearance_z
            < self
                .holes
                .iter()
                .map(|h| h.top_z)
                .fold(f64::NEG_INFINITY, f64::max)
        {
            return Err(GenError::Invalid("clearance plane below a hole entry".into()));
        }
        // The hop must clear the tops the ride crosses between holes.
        let top = self
            .holes
            .iter()
            .map(|h| h.top_z)
            .fold(f64::NEG_INFINITY, f64::max);
        if self.retract_z.is_some_and(|rz| rz < top) {
            return Err(GenError::Invalid("retract plane sits inside the material".into()));
        }
        self.links.validate().map_err(|e| GenError::Invalid(e.into()))?;
        // #4704: the one helix law, for the entry too (it read only the
        // transition, so a Helix entry of radius 0 plunged). The fit is
        // the ladder's, per hole, against the room.
        if let Some(why) = helix_radius_refusal(self.entry, &self.links, self.helix_radius, None) {
            return Err(GenError::Invalid(why));
        }
        for h in &self.holes {
            if h.radius <= 0.0 {
                return Err(GenError::Invalid("hole radius must be positive".into()));
            }
            if h.floor_z >= h.top_z {
                return Err(GenError::Invalid(
                    "a bored hole must have its floor below its entry".into(),
                ));
            }
            // #261 part 2: a refusal about this hole points at its mouth.
            let mouth = Point3::new(h.xy.x, h.xy.y, h.top_z);
            if h.stepped {
                return Err(GenError::invalid_at(
                    format!(
                        "hole at ({}, {}) carries a counterbore fold - circular boring finishes \
                         the wall it can see and would silently miss the ring it cannot - run Detect holes on \
                         the Bore op: it lists a ring that opens at the mouth as its own hole and names one \
                         that does not (machine that one from the other side)",
                        h.xy.x, h.xy.y
                    ),
                    mouth,
                ));
            }
            // The mouth door: the rim's circle must stay inside the
            // wall - a cutter that cannot enter the hole mouth has no
            // ride to post (never let the rc <= 0 door below become a
            // silent empty path).
            let rc = h.radius - (self.tool_diameter * 0.5 + self.stock_to_leave);
            if rc <= 0.0 {
                return Err(GenError::invalid_at(
                    format!(
                        "a {} mm cutter has no circle left inside the {} mm hole at ({}, {})",
                        self.tool_diameter,
                        h.radius * 2.0,
                        h.xy.x,
                        h.xy.y
                    ),
                    mouth,
                ));
            }
            // #2830: a helix has its own floor and slope doors; the ring
            // plan's budget does not apply to it.
            if self.strategy != BoreStrategy::Rings {
                bore_helix::check(self, h, mouth)?;
                continue;
            }
            let through = h.through.then_some(self.through_allowance);
            if bore_ring_count(h.radius, self.tool_diameter, self.corner_radius, self.stock_to_leave, through).is_none() {
                return Err(GenError::invalid_at(
                    format!(
                        "the {:.3} mm hole at ({:.3}, {:.3}) cannot bore with a {:.3} mm cutter and {:.3} mm corner radius: \
                         the floor reach must be positive and resolvable, and the radial plan must fit within {MAX_BORE_RINGS} rings \
                         (maximum hole diameter {:.3} mm). Use a flat end mill, a larger tool, or a pocket operation",
                        h.radius * 2.0, tidy(h.xy.x), tidy(h.xy.y), self.tool_diameter,
                        self.corner_radius,
                        max_bore_diameter(self.tool_diameter, self.corner_radius, self.stock_to_leave, through),
                    ),
                    mouth,
                ));
            }
        }
        Ok(())
    }
}

/// A coordinate as a refusal prints it: noise under the printed
/// precision reads 0.000, never -0.000.
fn tidy(v: f64) -> f64 {
    if v.abs() < 5e-4 { 0.0 } else { v }
}

/// Circular-interpolation boring over a hole list (world coordinates,
/// the recognition's own frame). Returns `Ok(empty)` never: every hole
/// passed validation, so every hole earns moves.
pub fn bore(p: &BoreParams) -> Result<Toolpath, GenError> {
    bore_started(p, PassStart::Auto)
}

/// [`bore`] with the shared pass order (#3360): `Auto` is [`bore`] byte
/// for byte; `Outside` cuts each level's wall ring first and walks in;
/// `Inside` is the centre-out order (the disk has no inner wall).
pub fn bore_started(p: &BoreParams, pass_start: PassStart) -> Result<Toolpath, GenError> {
    p.validate()?;
    if let Some(why) = bore_helix::helical_pass_start_refusal(p.strategy, pass_start) {
        return Err(GenError::Invalid(why));
    }
    if let Some(why) = bore_helix::helical_entry_refusal(p.strategy, p.entry) {
        return Err(GenError::Invalid(why));
    }
    if let BoreStrategy::Helical { spring_pass } = p.strategy {
        return finished(bore_helix::ride(p, spring_pass)?);
    }
    let r = p.tool_diameter * 0.5;
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    // #3360/#3402: Outside cuts each level's wall ring first, a full tool
    // width along the hole wall in uncut stock. The family warning law
    // names that cut in the path notes, never silently.
    if pass_start == PassStart::Outside
        && let Some(note) = StartSide::from(pass_start).wall_first_note()
    {
        b.note(note);
    }

    for h in &p.holes {
        let rc = h.radius - (r + p.stock_to_leave);
        // Air below the floor for a through hole; the cycles' exit
        // allowance, in the ride's own words.
        let bottom = if h.through {
            h.floor_z - p.through_allowance
        } else {
            h.floor_z
        };
        // The cutter-center disk: every dive and link chord certifies
        // inside it, the pocket's law on the wall circle's inside. The
        // shared tessellation (#3756): every ring vertex is one of its
        // vertices, as in the Circular family.
        let disk = super::circular::disk(h.xy, rc);
        let cert = disk.as_ref().map(Cert::Region);
        // #871: a part-way refusal hands back the holes bored so far.
        let through = h.through.then_some(p.through_allowance);
        let count = bore_ring_count(h.radius, p.tool_diameter, p.corner_radius, p.stock_to_leave, through)
            .ok_or_else(|| GenError::Invalid("bore radial plan exceeds its floor reach or ring budget".into()))?;
        // #3756: the rings are the shared circle ring set (#3755): a
        // polygon of `tolerance`-budgeted chords - what the dives and the
        // links are placed on - whose cut rides the polygon's two exact
        // half-turn arcs (#1558), G3 for climb, G2 otherwise. Consecutive
        // rings start on opposite rays (#5872), so the ring law joins them
        // at depth. #3360 keeps the order and the entry sweep: ring `k`
        // (1 the innermost, `count` the wall ring) sits `count - k`
        // offsets in from the wall; Auto and Inside walk centre-out,
        // Outside cuts the wall ring first and walks in.
        let mut passes: Vec<Vec<Point2>> = Vec::with_capacity(count + 1);
        let mut runs: Vec<Vec<Seg>> = Vec::with_capacity(count + 1);
        let mut order: Vec<usize> = (1..=count).collect();
        if pass_start == PassStart::Outside {
            order.reverse();
        }
        for (i, &k) in order.iter().enumerate() {
            let rho = rc * (k as f64 / count as f64);
            let phase = if i.is_multiple_of(2) { 0 } else { ring_chords(rho, p.tolerance) / 2 };
            let ring = ring_loop(h.xy, rho, p.climb, phase, p.tolerance);
            if i == 0 {
                // #3360/#1556: the dive lands at the centre and the radial
                // sweep opens the innermost ring - the dive's disc and the
                // sweep cover the floor inside it, whatever the ratio.
                let Some(&s) = ring.first() else {
                    return Err(GenError::Invalid("bore ring has no start".into()));
                };
                passes.push(vec![h.xy, s]);
                runs.push(vec![Seg::Line(vec![h.xy, s])]);
            }
            runs.push(ring_walk(h.xy, &ring, p.climb));
            passes.push(ring);
        }
        // #3756: the ring law links the level's rings at depth; a lift
        // happens only where the link cannot be proved, and the tally
        // names the reason on the path.
        let mut ring_links =
            RingLinks::new(None, r, None).map_err(|e| e.with_ghost_moves(b.moves()))?;
        ring_links.circular = Some(CircularDisk {
            center: h.xy,
            radius: rc,
            climb: p.climb,
            stepover: rc / count as f64,
            inside_out: pass_start != PassStart::Outside,
            rings: count,
        });
        let zs = super::equal_steps::cut_levels_for(h.top_z, &p.links.approach,bottom, p.stepdown).map_err(|e| e.with_ghost_moves(b.moves()))?;
        // Each hole's own ladder and entry surface (M11.3 B): a fresh
        // motion per hole, so no hole reads another's top of cut.
        let mut hole = Motion::new(p.clearance_z, p.retract_z, p.feed, p.plunge_feed);
        if p.entry != Entry3D::Plunge {
            hole = hole
                .with_entry(p.entry, p.helix_radius)
                .with_arc_radius(p.tool_diameter);
        }
        // #1665: the bore is a ring ladder. Its ramp entry rides the first
        // cut (the radial sweep) at the ramp angle, never the chord from
        // the last ring start to the centre, which is only one ring radius
        // long and so descends at up to 84 deg on a small hole.
        let mut hole = hole
            .with_arc_radius(p.tool_diameter)
            .with_links(p.links, p.helix_radius)
            .with_ring_zig();
        // The user chose a ramp or a helix: a small ring takes the many legs its
        // angle needs. A plunge bore keeps the 64-leg law, so a cutter that may
        // not plunge into solid is still refused by name (#1036), not ramped.
        if p.entry != Entry3D::Plunge {
            hole = hole.with_zig_legs(crate::links::MAX_BORE_ZIG_LEGS);
        }
        if h.top_z.is_finite() {
            hole.top_z = h.top_z.min(hole.clearance_z);
        }
        let hole = hole.with_ring_links(Some(ring_links));

        // The cross between holes is `run_level_walks`' own first-entry
        // law: it lifts to clearance, positions over the dive point,
        // and only then opens the ladder - the same motion the pocket
        // posts between its islands, so no second hop is added here.
        run_level_walks(&mut b, &passes, &zs, &hole, Some(&runs), cert.as_ref(), cert.as_ref());
        // Close this hole at the clearance plane so the next hole's
        // hop (or the path's end) starts from a safe Z.
        let cur = b.at();
        b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, p.clearance_z), None);
    }

    finished(b.finish())
}

/// The doors every finished bore passes, either strategy: the approach
/// law and the finite horizon.
fn finished(path: Toolpath) -> Result<Toolpath, GenError> {
    if let Some(why) = crate::approach::refusal(&path) {
        // #261 part 3: the moves built so far ride the refusal, display-only.
        return Err(GenError::Invalid(why).with_ghost(&path));
    }
    if !path.all_finite() {
        return Err(GenError::Invalid("path left the finite horizon".into()));
    }
    debug_assert!(!path.moves.is_empty(), "a validated bore posts moves");
    Ok(path)
}
