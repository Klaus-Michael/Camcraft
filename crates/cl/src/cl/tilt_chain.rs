//! The joint angles of a two-rotary tilt chain (#4417): which angles an
//! A rotary about X and a B rotary about Y must hold so that the tool
//! stands on the axis the stream's letters state, for the nest order
//! that the machine file gives, chosen from the angles the rotaries
//! already hold.
//!
//! One rule, one implementation: this module sits next to the pose law
//! it solves for ([`super::pose`]). Every consumer - the post's `G43.4`
//! prelude (`chainAngles`, through the host call in `post::tilt_chain`
//! over the `post::machine` facade), the machine travel check
//! (`post::machine::tilt_chain`'s `JointTrack`) and the simulation's
//! replay timeline (#4500) - calls the same [`Chain::solve`] with the
//! same held state, so the replay turns the angles the post writes and
//! the check judges.
//!
//! Provenance: the product of rotations along a serial chain (J. J.
//! Craig, "Introduction to Robotics", ch. 2-3) and our own pose law
//! (`cl::pose`: axis = Ry(B)·Rx(A)·Z, B the outer factor). A head chain
//! puts its outer (parent) rotary on the left of the product; a table
//! chain turns the work, so the tool seen from the work takes the
//! inverse and the rotary nearest the work is on the left. The inverse
//! kinematics of one pose is Craig ch. 3-4: the two solutions of a
//! wrist, and the singular pose where the outer joint is free.

use serde_json::Value;

/// Below this, an angle (degrees) or a component is zero.
const DUST: f64 = 1e-9;

/// The largest turn (deg) of either tilt rotary between two poses of one
/// cut, beyond the angle between their tool axes. The two joint
/// solutions of a pose are 180 deg apart in A, so the nearer one is never
/// more than 90 deg past the axis change while both are inside the
/// travel (a path near the pole turns A fast for a small axis change).
/// A larger turn means that the continuous branch left the travel and
/// only the other branch is left: a flip.
pub const CUT_TURN_MAX: f64 = 90.0;

/// Which letter is the outer factor of the chain's tool-axis product.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltNest {
    /// B is the outer factor, as in the pose law: the letters are the
    /// joint angles.
    Letters,
    /// A is the outer factor: the joint angles are solved again.
    AOuter,
    /// The file does not say which rotary carries the other.
    Unstated,
}

/// One rotary of the tilt pair, as the post script reads it
/// (`machine.rotaries`).
#[derive(Clone, Debug, PartialEq)]
pub struct Rotary {
    pub name: String,
    pub direction: [f64; 3],
    pub travel: Option<(f64, f64)>,
    pub parent: Option<String>,
    pub turns_part: Option<bool>,
    /// The control reads the word negated (`table_rh`).
    pub table_rh: bool,
    /// The rotary turns without end and the control keeps a multi-turn
    /// position (#7522): no stated travel and an explicit `rollover:
    /// false`. Only such a B is unwound to the nearest turn.
    pub multi_turn: bool,
}

/// The tilt pair of a machine: an A rotary about X and a B rotary about
/// Y. None when the machine does not state both.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chain {
    pair: Option<(Rotary, Rotary)>,
}

/// A finite number out of a JSON value, or nothing.
fn num(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// The first rotary named `letter` in the `rotaries` array, when its
/// direction lies along component `k` (0 X, 1 Y) within 0.998 of its
/// length squared - the posts' own test. The array carries the rotaries
/// under `name` (the script's `machine.rotaries`) or under `letter`
/// (the machine mirror's `kinematics.static.rotaries`): the same
/// rotaries, in the two shapes the post grammar states them.
fn tilting(rotaries: &[Value], letter: &str, k: usize) -> Option<Rotary> {
    let r = rotaries.iter().find(|r| {
        r.get("name")
            .or_else(|| r.get("letter"))
            .and_then(Value::as_str)
            .is_some_and(|n| n.eq_ignore_ascii_case(letter))
    })?;
    let d = r.get("direction").and_then(Value::as_array).filter(|d| d.len() == 3)?;
    let direction = [num(d.first())?, num(d.get(1))?, num(d.get(2))?];
    let n2 = direction.iter().map(|v| v * v).sum::<f64>();
    if !(n2 > 0.0 && direction[k] * direction[k] >= 0.998 * n2) {
        return None;
    }
    let travel = r
        .get("travel")
        .and_then(Value::as_array)
        .filter(|t| t.len() == 2)
        .and_then(|t| Some((num(t.first())?, num(t.get(1))?)));
    let multi_turn = travel.is_none() && r.get("rollover").and_then(Value::as_bool) == Some(false);
    Some(Rotary {
        name: letter.to_owned(),
        direction,
        travel,
        parent: r.get("parent").and_then(Value::as_str).map(str::to_ascii_uppercase),
        turns_part: r.get("turnsPart").and_then(Value::as_bool),
        table_rh: r.get("signConvention").and_then(Value::as_str) == Some("table_rh"),
        multi_turn,
    })
}

/// A finite pose angle as it is read back from the serialized stream:
/// the word's 0.001 deg lattice, the same rounding the post's stream
/// dump applies to every angle it writes.
#[must_use]
pub fn lattice_angle(v: f64) -> f64 {
    (v * 1000.0).round() as i64 as f64 / 1000.0
}

/// The nest of the pair: see [`TiltNest`].
#[must_use]
pub fn tilt_nest(a: &Rotary, b: &Rotary) -> TiltNest {
    let b_on_a = b.parent.as_deref() == Some("A");
    let a_on_b = a.parent.as_deref() == Some("B");
    let outer_a = match (a.turns_part, b.turns_part) {
        // A head chain: the parent is the outer factor.
        (Some(false), Some(false)) if b_on_a => true,
        (Some(false), Some(false)) if a_on_b => false,
        // A table chain: the rotary nearest the work is the outer factor.
        (Some(true), Some(true)) if b_on_a => false,
        (Some(true), Some(true)) if a_on_b => true,
        // A table under a head: the table is the outer factor.
        (Some(true), Some(false)) => true,
        (Some(false), Some(true)) => false,
        _ => return TiltNest::Unstated,
    };
    if outer_a { TiltNest::AOuter } else { TiltNest::Letters }
}

/// The solution of one pose.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The joint angles [A, B, C] the post writes (unsigned, at the
    /// word's 0.001 deg).
    pub joints: [f64; 3],
    /// True when the joints are the letters as they come (no branch was
    /// chosen): the post keeps its own record of the pose.
    pub letters: bool,
    /// The held state after this pose.
    pub held: Option<[f64; 2]>,
    /// The refusal of a cut that has no continuous branch from the held
    /// angles to this pose. The joints are still the nearest solution.
    pub broken: Option<String>,
}

fn snap(v: f64) -> f64 {
    if v.abs() < DUST { 0.0 } else { v }
}

fn wrap(v: f64) -> f64 {
    let mut x = v % 360.0;
    if x > 180.0 {
        x -= 360.0;
    } else if x <= -180.0 {
        x += 360.0;
    }
    x
}

/// The word the control reads for `angle`: signed, at 0.001 deg.
fn word(r: &Rotary, angle: f64) -> f64 {
    lattice_angle(if r.table_rh { -angle } else { angle })
}

fn in_travel(r: &Rotary, angle: f64) -> bool {
    let w = word(r, angle);
    r.travel.is_none_or(|(lo, hi)| (lo..=hi).contains(&w))
}

/// The principal solution [A, B] (B in -90..90) of Rx(A)·Ry(B)·Z for the
/// axis of the pose-law letters `a`, `b`, at the word's 0.001 deg.
fn principal(a: f64, b: f64) -> [f64; 2] {
    if a.abs() <= DUST || b.abs() <= DUST {
        // One factor is the identity: the two products are equal.
        return [a, b];
    }
    let (sa, ca) = a.to_radians().sin_cos();
    let (sb, cb) = b.to_radians().sin_cos();
    let v = [sb * ca, -sa, cb * ca];
    let b1 = v[0].clamp(-1.0, 1.0).asin();
    let a1 = if b1.cos() < 1e-12 { 0.0 } else { (-v[1]).atan2(v[2]) };
    [lattice_angle(snap(a1.to_degrees())), lattice_angle(snap(b1.to_degrees()))]
}

/// The tool axis of the joints [A, B] on the chain Rx(A)·Ry(B)·Z.
fn chain_axis(j: [f64; 2]) -> [f64; 3] {
    let (sa, ca) = j[0].to_radians().sin_cos();
    let (sb, cb) = j[1].to_radians().sin_cos();
    [sb, -sa * cb, ca * cb]
}

/// The angle (deg) between the tool axes of two joint poses.
fn axis_change(from: [f64; 2], to: [f64; 2]) -> f64 {
    let (u, v) = (chain_axis(from), chain_axis(to));
    let dot = u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    dot.clamp(-1.0, 1.0).acos().to_degrees()
}

/// #8085: does a machine with these rotaries post a turn of the part
/// about X as an angle about X, the short way round? The verify walk
/// may then cross the B seam of the pose law (B -180 and B 180, one
/// pose) the short way.
///
/// True only for a lone A along X (or -X), the machine's only rotary,
/// that does not state it turns the tool: the 4-axis posts write the
/// tool angle about X and take the turn the short way.
///
/// Every other machine is false, the long way (the conservative side):
/// - Any A/B pair. Nested B outer or unstated, the letters are posted
///   as they come, so B -180 then B 180 turns the long way. Nested A
///   outer, [`Chain::solve`] takes the principal A in (-180, 180] and
///   picks a branch with no wrap: at the bottom pole the joints go from
///   A -179.95 to A 179.95, a full turn that a rapid posts (#8225
///   pre-review B1).
/// - A lone B, a lone A that turns the tool, a machine with a C or any
///   second rotary, and no rotary.
#[must_use]
pub fn posts_a_turn_short(rotaries: &Value) -> bool {
    let rs = rotaries.as_array().map(Vec::as_slice).unwrap_or(&[]);
    rs.len() == 1 && tilting(rs, "A", 0).is_some_and(|a| a.turns_part != Some(false))
}

/// The tool axis of the pose-law letters [A, B]: Ry(B)·Rx(A)·Z.
fn letters_axis(j: [f64; 2]) -> [f64; 3] {
    let (sa, ca) = j[0].to_radians().sin_cos();
    let (sb, cb) = j[1].to_radians().sin_cos();
    [sb * ca, -sa, cb * ca]
}

/// The joints of a table chain whose B rides on A and turns without end
/// (#7522). The letters are the joints, but B is the stream's angle
/// plus the whole turns that bring it nearest to the held B, so a cut
/// across B +-180 turns B by the small step, never by a turn back. At
/// A = +-90 every B gives the same tool axis, so the held B is kept.
/// A cut that turns A or B more than [`CUT_TURN_MAX`] past the change
/// of its tool axis is `broken`, as on the other nests.
fn unwound(letters: [f64; 2], held: Option<[f64; 2]>, cut: bool) -> Step {
    let [a, b] = letters;
    let pole = (a.abs() - 90.0).abs() < 5e-4;
    let bj = match held {
        Some(h) if pole => h[1],
        Some(h) => lattice_angle(b + 360.0 * ((h[1] - b) / 360.0).round()),
        None => b,
    };
    let chosen = [a, bj];
    let broken = held.filter(|_| cut).and_then(|h| {
        let (da, db) = ((chosen[0] - h[0]).abs(), (chosen[1] - h[1]).abs());
        let (letter, deg) = if da >= db { ("A", da) } else { ("B", db) };
        let (u, v) = (letters_axis(h), letters_axis(chosen));
        let change = (u[0] * v[0] + u[1] * v[1] + u[2] * v[2]).clamp(-1.0, 1.0).acos().to_degrees();
        (deg > CUT_TURN_MAX + change + 1e-9).then(|| {
            format!(
                "tilted cut has no continuous A/B joint branch from A{} B{} to A{} B{} - rotary {letter} would turn {} deg inside the cut",
                h[0],
                h[1],
                chosen[0],
                chosen[1],
                lattice_angle(deg)
            )
        })
    });
    Step { joints: [a, bj, 0.0], letters: false, held: Some(chosen), broken }
}

impl Chain {
    /// The tilt pair of the script's `machine.rotaries` array (or the
    /// machine mirror's `kinematics.static.rotaries` - see [`tilting`]).
    #[must_use]
    pub fn from_rotaries(rotaries: &Value) -> Self {
        let rs = rotaries.as_array().map(Vec::as_slice).unwrap_or(&[]);
        let pair = tilting(rs, "A", 0).zip(tilting(rs, "B", 1));
        Self { pair }
    }

    /// True when the machine states the A-about-X and B-about-Y pair.
    #[must_use]
    pub fn has_pair(&self) -> bool {
        self.pair.is_some()
    }

    /// The refusal of joints that leave a tilt rotary's travel, in the
    /// post's words. None on a machine without the pair.
    #[must_use]
    pub fn travel_refusal(&self, joints: [f64; 3]) -> Option<String> {
        let (ra, rb) = self.pair.as_ref()?;
        [(ra, joints[0]), (rb, joints[1])].into_iter().find_map(|(r, v)| {
            let (lo, hi) = r.travel?;
            let w = word(r, v);
            (!(lo..=hi).contains(&w))
                .then(|| format!("tilted move commands {} {w} deg, outside rotary travel {lo}..{hi} deg", r.name))
        })
    }

    /// The joint angles for the pose-law `letters` (deg), chosen from the
    /// `held` joints [A, B] of the last leaning pose (None: nothing held
    /// in this section). `cut`: the pose ends a feed move.
    ///
    /// The rule (#4417):
    /// 1. Away from B = +-90 a pose has two solutions, 180 deg apart in A.
    ///    With nothing held, take the first inside the travel (principal
    ///    first). With angles held, take the one nearest to them.
    /// 2. At B = +-90 any A gives the same axis: keep the held A.
    /// 3. When no solution is inside the travel, keep the principal one
    ///    so that the travel refusal names it.
    /// 4. A cut that turns a rotary more than [`CUT_TURN_MAX`] past the
    ///    change of its tool axis has no continuous branch: `broken`
    ///    names the two poses.
    /// 5. On a table chain whose B rides on A and turns without end
    ///    ([`Rotary::multi_turn`]), B takes the nearest whole turn of the
    ///    held B (#7522, `unwound`).
    ///
    /// # Errors
    /// A chain whose joints cannot be solved, in the post's words.
    pub fn solve(&self, letters: [f64; 3], held: Option<[f64; 2]>, cut: bool) -> Result<Step, String> {
        let same = |joints| Step { joints, letters: true, held, broken: None };
        let Some((ra, rb)) = &self.pair else { return Ok(same(letters)) };
        if !letters.iter().all(|angle| angle.is_finite()) {
            return Err("tilted move has a non-finite pose angle".into());
        }
        // Use the same input that the post reads after serialization.
        let [a, b, c] = letters.map(lattice_angle);
        for (r, v, k, axis) in [(ra, a, 0, "X"), (rb, b, 1, "Y")] {
            if v.abs() > DUST && r.direction[k] < 0.0 {
                return Err(format!(
                    "tilted move turns rotary {}, stated along -{axis} in a two-rotary tilt chain - the post writes the pose angle unnegated, so the machine would turn the other way",
                    r.name
                ));
            }
        }
        if rb.multi_turn && c.abs() <= DUST && tilt_nest(ra, rb) == TiltNest::Letters {
            return Ok(unwound([a, b], held, cut));
        }
        let one_turn = a.abs() <= DUST || b.abs() <= DUST;
        if a.abs() <= DUST && b.abs() <= DUST {
            return Ok(same([a, b, c])); // upright: no branch to choose
        }
        match tilt_nest(ra, rb) {
            TiltNest::Letters => return Ok(same([a, b, c])),
            TiltNest::Unstated if one_turn => return Ok(same([a, b, c])),
            TiltNest::Unstated => {
                return Err("tilted move turns A and B - the machine file does not state which of the two rotaries carries the other, so their joint angles are unknown".to_owned());
            }
            TiltNest::AOuter if c.abs() > DUST => {
                if one_turn {
                    return Ok(same([a, b, c]));
                }
                return Err("tilted move turns A, B and C on a chain where A is the outer rotary - the joint angles of that pose are not solved".to_owned());
            }
            TiltNest::AOuter => {}
        }
        let first = principal(a, b);
        let singular = (first[1].abs() - 90.0).abs() < 5e-4;
        let candidates: Vec<[f64; 2]> = if singular {
            // Any A gives the tool axis of B = +-90: keep the held A.
            vec![[held.map_or(first[0], |h| h[0]), first[1]]]
        } else {
            vec![first, [lattice_angle(wrap(first[0] + 180.0)), lattice_angle(wrap(180.0 - first[1]))]]
        };
        let fits: Vec<[f64; 2]> = candidates.iter().copied().filter(|j| in_travel(ra, j[0]) && in_travel(rb, j[1])).collect();
        let turn = |j: &[f64; 2], h: &[f64; 2]| (j[0] - h[0]).abs() + (j[1] - h[1]).abs();
        let chosen = match (held, fits.first()) {
            (_, None) => first,
            (None, Some(j)) => *j,
            (Some(h), Some(j)) => fits.iter().copied().fold(*j, |best, x| if turn(&x, &h) < turn(&best, &h) { x } else { best }),
        };
        let broken = held.filter(|_| cut).and_then(|h| {
            let (da, db) = ((chosen[0] - h[0]).abs(), (chosen[1] - h[1]).abs());
            let (letter, deg) = if da >= db { ("A", da) } else { ("B", db) };
            (deg > CUT_TURN_MAX + axis_change(h, chosen) + 1e-9).then(|| {
                format!(
                    "tilted cut has no continuous A/B joint branch inside the rotary travel from A{} B{} to A{} B{} - rotary {letter} would turn {} deg inside the cut",
                    h[0],
                    h[1],
                    chosen[0],
                    chosen[1],
                    lattice_angle(deg)
                )
            })
        });
        Ok(Step { joints: [chosen[0], chosen[1], c], letters: false, held: Some(chosen), broken })
    }
}
