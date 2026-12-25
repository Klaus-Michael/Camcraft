//! Move simulation: the timeline law that turns generated toolpaths
//! into time.
//!
//! Provenance: our own design; time = distance ÷ rate is general
//! machining arithmetic (machine-tool handbooks), and the traverse
//! numbers ride the `.mch` kinematics specced in
//! `docs/CNC-INTERMEDIATE.md` - the same machine file the post reads,
//! so the simulation and the program disagree about nothing.
//!
//! The chain is the truth (M1.6's law): the sim walks the expanded
//! moves - rapids, feeds, plunge hops, tapping retracts - never the
//! cycle records, and so it sees exactly what verify saw and the
//! overlay draws. Since M5.1 stage G the chain carries its ORIENTATIONS
//! too: every seg knows the A/B/C letters it starts and ends with
//! (`cl::pose`'s canonical convention - the same letters the post
//! commands), the machine's deg/min rates pace the turning legs, and
//! a frame's tool axis interpolates by each family's own clock. A
//! prismatic document - every one this sim ever ran before stage G -
//! holds `home` letters throughout: identical totals, identical
//! frames. Cycles contribute one thing only: their dwell, the
//! seconds the machine waits at the bottom, which the move chain
//! cannot express (a zero-length move would poison the distance
//! laws). Between operations the sim inserts the connector rapid the
//! machine physically makes, so one document is one continuous
//! timeline.
//!
//! On a tilt-chain machine (#4500) the machine does not turn the
//! stream's A/B letters themselves but the JOINT ANGLES the post's
//! `chainAngles` solves from them - the same `cl::tilt_chain::Chain::solve`
//! the travel check runs. The replay turns those joints: the rotary
//! legs' time divides the joint change, and each seg carries the joint
//! words it starts and ends with for the readout. A machine without
//! the chain keeps the letters everywhere, bit for bit as before.

use crate::cl::{ArcMove, Move, MoveKind, Toolpath};
use crate::geometry::Point3;
use serde_json::Value;
use std::collections::BTreeMap;
use std::f64::consts::PI;
#[path = "sim_connector.rs"]
mod connector;
pub use connector::ConnectorLeg;
/// Operation steps (#2608), so `camcraft_app::sim` re-exports them.
pub use crate::sim_steps::OpStarts;

/// Axis traverse rates, mm/min, read off the machine's X/Y/Z rapids.
/// The default stands in when a machine file names no usable axis:
/// the shipped 3-axis VMC's own numbers. The rotary rates (M5.1
/// stage G) are degrees per minute under their OWN roof - an angle's
/// pace never crosses into the mm/min fields above (stage C's unit
/// law, kept) - indexed by RS-274 address: `[0]` is A, `[1]` is B,
/// `[2]` is C. `None` is the unstated-limit law again: a machine that
/// states no rate for a letter is given no wait for it; the timeline
/// never invents a pause the file did not promise.
#[derive(Clone, Debug, PartialEq)]
pub struct Traverse {
    pub xy: f64,
    pub z: f64,
    pub rot: [RotRate; 3],
    /// The machine's two-rotary tilt chain (#4500): an A-about-X and a
    /// B-about-Y pair with their nest words, read from the same
    /// rotaries the strokes ride in. Its solve turns the stream pose's
    /// letters into the joint angles the machine actually rotates
    /// (`cl::tilt_chain`, the post's own rule). `Default` (no pair)
    /// keeps every word a letter - the prismatic and the plain rotary
    /// machine's law, bit for bit.
    pub chain: crate::cl::tilt_chain::Chain,
}

/// One rotary's stated rates, degrees per minute.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RotRate {
    /// Coordinated (G1) pace - what turns the head while the cut runs.
    pub normal: Option<f64>,
    /// Positioning (G0) pace - what turns the head through the air.
    pub rapid: Option<f64>,
}

impl Default for Traverse {
    fn default() -> Self {
        Self {
            xy: 6000.0,
            z: 4000.0,
            rot: [RotRate::default(); 3],
            chain: crate::cl::tilt_chain::Chain::default(),
        }
    }
}

fn rate(v: Option<&Value>) -> Option<f64> {
    let v = v?.as_f64()?;
    (v.is_finite() && v > 0.0).then_some(v)
}

/// The RS-274 rotary address as its timeline slot: A turns about X,
/// B about Y, C about Z - everything else is not a letter the post's
/// motion model commands (`pose.rs`'s convention, same inventory
/// `machine::is_rotary_letter` keeps).
fn rot_slot(letter: &str) -> Option<usize> {
    match letter {
        "A" => Some(0),
        "B" => Some(1),
        "C" => Some(2),
        _ => None,
    }
}

impl Traverse {
    /// The rapid rates from a parsed `.mch`: XY takes the *slowest*
    /// horizontal rapid (a simultaneous two-axis move is paced by its
    /// slowest axis), Z its own. Unreadable files leave the defaults
    /// standing. Since stage G the rotary entries carry the same
    /// `speeds` shape under `kinematics.static.rotaries`, in degrees
    /// per minute, and land in the letter's own slot (an A/B/C letter
    /// that is not an address - a Q slide - is not a rotation the
    /// post's motion model commands, and joins nothing).
    #[must_use]
    pub fn from_machine(m: &Value) -> Self {
        let mut t = Self::default();
        for r in m
            .get("kinematics")
            .and_then(|k| k.get("static"))
            .and_then(|s| s.get("rotaries"))
            .and_then(|a| a.as_array())
            .map(|v| v.iter())
            .unwrap_or_default()
        {
            let Some(i) = r
                .get("letter")
                .and_then(Value::as_str)
                .and_then(rot_slot)
            else {
                continue;
            };
            let sp = r.get("speeds");
            t.rot[i] = RotRate {
                normal: sp.and_then(|s| rate(s.get("normal"))),
                rapid: sp.and_then(|s| rate(s.get("rapid"))),
            };
        }
        // #4500: the tilt chain the SAME entries state - an A-about-X
        // and a B-about-Y pair, with the parent and turns-part words
        // the mirror carries. The replay turns the joints its solve
        // gives (`cl::tilt_chain`, the post's own rule); a machine
        // that states no pair (and the raw `.mch` tree, whose rotaries
        // this grammar does not restate) keeps the letters.
        t.chain = crate::cl::tilt_chain::Chain::from_rotaries(
            m.get("kinematics")
                .and_then(|k| k.get("static"))
                .and_then(|s| s.get("rotaries"))
                .unwrap_or(&Value::Null),
        );
        let Some(axes) = m
            .get("kinematics")
            .and_then(|k| k.get("static"))
            .and_then(|s| s.get("axes"))
            .and_then(|a| a.as_array())
        else {
            return t;
        };
        let mut xy: Option<f64> = None;
        for ax in axes {
            let dir: Vec<f64> = ax
                .get("direction")
                .and_then(|d| d.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
                .unwrap_or_default();
            let Some(rapid) = ax.get("speeds").and_then(|s| rate(s.get("rapid"))) else {
                continue;
            };
            // A Z-dominant direction owns the Z rate; anything else
            // participates in the XY pace.
            let dz = dir.get(2).copied().unwrap_or(0.0).abs();
            if dz > 0.5 {
                t.z = rapid;
            } else {
                xy = Some(xy.map_or(rapid, |c| c.min(rapid)));
            }
        }
        if let Some(v) = xy {
            t.xy = v;
        }
        t
    }

    /// Simultaneous-axis rapid time: each axis travels on its own
    /// rate; the move ends when its slowest axis arrives. The rotary
    /// legs' time joins through [`Traverse::rot_secs`] at the move
    /// law, so this stays the linear story - and the prismatic guard
    /// (no usable traverse rates, no time) its history had.
    fn rapid_secs(&self, d: Point3) -> f64 {
        if !(self.xy > 0.0 && self.z > 0.0) {
            return 0.0;
        }
        60.0 * (d.x.abs() / self.xy)
            .max(d.y.abs() / self.xy)
            .max(d.z.abs() / self.z)
    }

    /// The rotary leg: each commanded letter arrives on its own rate
    /// and the axis group waits for its slowest. An unstated rate is
    /// no wait at all (the timeline will not invent a pause the file
    /// did not promise), and a letter with no motion contributes zero
    /// - the same totals the linear law would take on a zero leg.
    fn rot_secs(&self, dabc: [f64; 3], rapid: bool) -> f64 {
        let mut best: f64 = 0.0;
        for (i, d) in dabc.iter().enumerate() {
            let r = if rapid {
                self.rot[i].rapid.or(self.rot[i].normal)
            } else {
                self.rot[i].normal.or(self.rot[i].rapid)
            };
            if let Some(r) = r.filter(|r| r.is_finite() && *r > 0.0) {
                best = best.max(60.0 * d.abs() / r);
            }
        }
        best
    }
}

/// One traversed move on the timeline. Arcs stay exact (the sweep is
/// interpolated by angle, never pre-flattened - display and verify
/// flatten, the timeline should not).
#[derive(Clone, Debug, PartialEq)]
pub struct Seg {
    pub from: Point3,
    pub to: Point3,
    pub arc: Option<ArcMove>,
    /// Travel time in seconds (0 for a zero-length move).
    pub secs: f64,
    /// Standstill at the end - a cycle dwell, 0.0 for nearly every seg.
    pub dwell: f64,
    /// The feed the readout shows while moving; None means rapid.
    pub feed: Option<f64>,
    /// Index into [`Script::ops`].
    pub op: usize,
    /// The commanded A/B/C letters (canonical degrees, `cl::pose`'s
    /// convention) at the move's start and end (M5.1 stage G).
    /// `(X, X)` is a no-turn move - and every move ever scripted
    /// before stage G has `X = [0, 0, 0]` at both ends.
    pub abc: ([f64; 3], [f64; 3]),
    /// The linear legs' own travel time and the rotary legs' (stage
    /// G): a coordinated move drives every axis at once and waits for
    /// its slowest, so `secs == pl.max(rl)` (dwell-free) and `at()`
    /// advances each family's fraction by its own clock, arriving and
    /// holding early exactly like the axes do. `rl = 0` and `pl =
    /// secs` on every prismatic move - bit-identical to the law that
    /// walked one shared fraction before stage G.
    pub pl: f64,
    pub rl: f64,
    /// #4500: the machine's JOINT words this seg commands at its start
    /// and end - the tilt chain's solve of the pose letters (`abc`,
    /// which keep those letters for the axis law) - on the rotary
    /// clock `rl` divides. `None` on every seg of a machine without
    /// the chain, and on a seg whose pose the solve refuses: the
    /// letters the display kept stand in, and no word is invented.
    pub rot: Option<([f64; 3], [f64; 3])>,
    /// #4266, display only: the rotary axis line a work-turning rotary
    /// turns the work about, when the script builder read one (the
    /// stated op/machine line through the WCS origin, else the free
    /// fit - the very line `verify::posed_steel` judges the turning
    /// steel about). `None` on every machine without one: the playback
    /// keeps today's tip-relative draw. No law reads it; the default
    /// leaves every verdict untouched.
    pub work: Option<WorkTurn>,
}

/// A rotary axis line in the world frame: a point on the line and a
/// direction (the script builder normalizes it; a degenerate one
/// leaves no turn - the fallback draw). #4266, display only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkTurn {
    pub origin: [f64; 3],
    pub dir: [f64; 3],
}

/// What the readout says at a point in time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Readout {
    /// Nothing to show (empty script, or standing past the end).
    Idle,
    /// Moving under G0.
    Rapid,
    /// Moving at this feed, mm/min.
    Feed(f64),
    /// Standing at a cycle bottom for this many seconds.
    Dwell(f64),
}

/// The machine's state at one instant of the script.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub pos: Point3,
    /// The operation being executed, if any.
    pub op: Option<usize>,
    pub readout: Readout,
    /// The timeline is spent (t at or past total).
    pub done: bool,
    /// The commanded tool axis (unit, tip-to-spindle, `cl::pose`'s
    /// convention) at this instant - the letters mid-travel while a
    /// turning move runs, its endpoints otherwise. Every frame of a
    /// prismatic program is exactly `[0.0, 0.0, 1.0]`.
    pub axis: [f64; 3],
    /// #4500: the machine's joint words commanded at this instant -
    /// the seg's [`Seg::rot`] interpolated on the rotary clock, the
    /// words the post wrote and the machine rotates. `None` keeps the
    /// letter reading on every machine without a tilt chain (the
    /// readout falls back to the axis's own letters, as it always
    /// read).
    pub rot: Option<[f64; 3]>,
    /// The segment's work-turn line ([`Seg::work`]), passed through
    /// unchanged - the playhead's turn angle is read off `axis` about
    /// it by the display. #4266, display only.
    pub work: Option<WorkTurn>,
}

/// A whole document's timeline. `cum[i]` is the *end* of `segs[i]`'s
/// window (travel plus dwell) and `total == cum.last()`; segment `i`
/// starts at `cum[i-1]` (0.0 for the first).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script {
    /// Operation names in document order, the ones the script runs.
    pub ops: Vec<String>,
    pub segs: Vec<Seg>,
    pub cum: Vec<f64>,
    pub total: f64,
    /// Past [`MAX_SIM_SEGS`], or where the next window would take the
    /// sum past any finite time (#5675), the build stops; the UI must
    /// say so. The segments kept are the finite prefix.
    pub truncated: bool,
    /// #5741: ascending `segs` indices of the connector rapids (air, no move).
    pub connectors: Vec<usize>,
    /// #2902: axis-separated legs (`Z` lift, `X/Y` traverse, `Z` drop)
    /// keyed by connector segment index in `segs`, keeping one logical
    /// segment and one `connectors` entry per connector.
    pub connector_paths: BTreeMap<usize, Vec<ConnectorLeg>>,
}

/// The overlay vertex budget's sibling: a pathological cache (millions
/// of file-loaded moves) must not turn every frame into a
/// million-segment allocation. Past it the script ends early and
/// `truncated` speaks.
pub const MAX_SIM_SEGS: usize = 1 << 20;

impl Script {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.segs.is_empty()
    }

    /// #2902: the axis-separated legs of connector segment `seg`, when
    /// `seg` was built by [`script`].
    #[must_use]
    pub fn connector_legs(&self, seg: usize) -> Option<&[ConnectorLeg]> {
        self.connector_paths.get(&seg).map(Vec::as_slice)
    }

    /// The machine at time `t` (seconds). Out-of-range t clamps:
    /// before 0 is the untouched start, past the end stands at the
    /// final point with `done`.
    #[must_use]
    pub fn at(&self, t: f64) -> Frame {
        let home = || [0.0, 0.0, 1.0];
        let Some(first) = self.segs.first() else {
            return Frame {
                pos: Point3::new(0.0, 0.0, 0.0),
                op: None,
                readout: Readout::Idle,
                done: true,
                axis: home(),
                rot: None,
                work: None,
            };
        };
        // A non-finite time reads as the end. No recursion: a total that
        // is itself not finite (a hand-made script) must not loop here
        // (#5675); it falls to the end branch or the idle tail below.
        let t = if t.is_finite() { t } else { self.total };
        if t <= 0.0 {
            return Frame {
                pos: first.from,
                op: Some(first.op),
                readout: Readout::Idle,
                done: false,
                axis: seg_axis(first, 0.0),
                rot: first.rot.map(|(w0, _)| w0),
                work: first.work,
            };
        }
        if t >= self.total {
            // The program is over; the machine stands where it ended.
            // Checked against the total directly - the window walk
            // below cannot be trusted for one ULP at the tail.
            let last = self.segs.last().unwrap_or(first);
            return Frame {
                pos: last.to,
                op: Some(last.op),
                readout: Readout::Idle,
                done: true,
                axis: seg_axis(last, 1.0),
                rot: last.rot.map(|(_, w1)| w1),
                work: last.work,
            };
        }
        // The first segment whose window ends after t; nothing past
        // the end has one, and the clamp makes the last hold.
        let i = self.cum.partition_point(|&e| e <= t).min(self.segs.len() - 1);
        let s = &self.segs[i];
        let start = if i == 0 { 0.0 } else { self.cum[i - 1] };
        let local = t - start;
        if local < s.secs {
            let f = if s.secs > 0.0 {
                (local / s.secs).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let g = leg_frac(s.rl, f, s.secs);
            Frame {
                pos: self
                    .connector_legs(i)
                    .map_or_else(|| at_seg(s, leg_frac(s.pl, f, s.secs)), |legs| connector::pos_at(legs, local)),
                op: Some(s.op),
                readout: match s.feed {
                    Some(v) => Readout::Feed(v),
                    None => Readout::Rapid,
                },
                done: false,
                axis: seg_axis(s, g),
                rot: s.rot.map(|(w0, w1)| {
                    [w0[0] + (w1[0] - w0[0]) * g, w0[1] + (w1[1] - w0[1]) * g, w0[2] + (w1[2] - w0[2]) * g]
                }),
                work: s.work,
            }
        } else if local - s.secs < s.dwell {
            Frame {
                pos: s.to,
                op: Some(s.op),
                readout: Readout::Dwell(s.dwell),
                done: false,
                axis: seg_axis(s, 1.0),
                rot: s.rot.map(|(_, w1)| w1),
                work: s.work,
            }
        } else {
            // Past every window (or a float whisper of one at the
            // tail): the machine stands where it ended. `done` reads
            // the total directly, so no rounding of the window walk
            // can claim it early.
            Frame {
                pos: s.to,
                op: Some(s.op),
                readout: Readout::Idle,
                done: t >= self.total,
                axis: seg_axis(s, 1.0),
                rot: s.rot.map(|(_, w1)| w1),
                work: s.work,
            }
        }
    }
}

/// One axis family's fraction at shared-time fraction `f` of a move
/// of `secs` whose family leg needs `leg` of them: the family runs
/// its own clock at full stroke and holds at 1.0 once arrived -
/// stage G's coordinated-motion law in one line. `leg == 0` (a
/// family nothing moves in, every family before stage G) arrives at
/// the start and holds; a zero-length move (`secs == 0`) is at its
/// end by definition.
pub(crate) fn leg_frac(leg: f64, f: f64, secs: f64) -> f64 {
    if secs <= 0.0 {
        return 1.0;
    }
    if leg <= 0.0 {
        return 1.0;
    }
    if leg >= secs {
        // The pace-setting family: exact on the shared clock.
        return f;
    }
    (f * secs / leg).min(1.0)
}

/// The tool axis at letters-fraction `g` of a segment's turn, by
/// `cl::pose`'s own composition: the letters interpolate linearly
/// (each rotary runs its own stroke - the straight line between two
/// commanded addresses IS the machine's motion), and the vector is
/// rebuilt FROM the letters, never round-tripped through floats the
/// way the pose law demands. Both endpoints vertical - every
/// prismatic move - gives the home vector bit-for-bit.
fn seg_axis(s: &Seg, g: f64) -> [f64; 3] {
    let [a0, b0, c0] = s.abc.0;
    let [a1, b1, c1] = s.abc.1;
    if (a0, b0, c0) == (a1, b1, c1) {
        // No turn at all: the endpoint letters ARE the held pose.
        return crate::cl::angles_to_axis([a1, b1, c1]).unwrap_or([0.0, 0.0, 1.0]);
    }
    let lerp = [
        a0 + (a1 - a0) * g,
        b0 + (b1 - b0) * g,
        c0 + (c1 - c0) * g,
    ];
    crate::cl::angles_to_axis(lerp).unwrap_or([0.0, 0.0, 1.0])
}

/// The point at fraction `f` along a segment (arc-aware; the angle
/// law is `arc_chords`' exact survivor - measured off `from`, so no
/// rounding accumulates).
fn at_seg(s: &Seg, f: f64) -> Point3 {
    point_along(s.from, s.to, s.arc, f)
}

/// The point at fraction `f` along the move `from..to` (straight, or
/// the arc `arc`): the tool's drawn position, shared by the timeline
/// and the playback's partial cut (#1516), so the material removed
/// mid-move ends exactly where the tool is drawn.
pub(crate) fn point_along(from: Point3, to: Point3, arc: Option<ArcMove>, f: f64) -> Point3 {
    let straight = |f: f64| {
        Point3::new(
            from.x + (to.x - from.x) * f,
            from.y + (to.y - from.y) * f,
            from.z + (to.z - from.z) * f,
        )
    };
    let Some(arc) = arc else {
        return straight(f);
    };
    if !arc.plane.is_xy() {
        // XZ / YZ (M11.2 A): the same angle law in the arc's own
        // plane (`cl::plane`), the normal coordinate lerping.
        return arc.point_at(from, to, f).unwrap_or_else(|| straight(f));
    }
    let o = arc.center;
    let ra = ((from.x - o.x).powi(2) + (from.y - o.y).powi(2)).sqrt();
    let rb = ((to.x - o.x).powi(2) + (to.y - o.y).powi(2)).sqrt();
    let r = ra.max(rb);
    let a0 = (from.y - o.y).atan2(from.x - o.x);
    let a1 = (to.y - o.y).atan2(to.x - o.x);
    let mut d = if arc.ccw { a1 - a0 } else { a0 - a1 };
    d = d.rem_euclid(2.0 * PI);
    if !r.is_finite() || !d.is_finite() || r <= f64::EPSILON || d <= 0.0 {
        // The straight-chord fallback of arc_chords, matched: a
        // degenerate arc still moves somewhere honest.
        return straight(f);
    }
    let th = a0 + if arc.ccw { d * f } else { -d * f };
    // A synchronized thread dip ramps its radius with angle and Z.
    let r = ra + (rb - ra) * f;
    Point3::new(
        o.x + r * th.cos(),
        o.y + r * th.sin(),
        from.z + (to.z - from.z) * f,
    )
}

/// The XY sweep of an arc about `o` in direction `ccw`, as
/// `(radius, sweep)` - `arc_chords`' angle law in one place. A
/// degenerate answer (radius 0, non-finite) is `(0.0, 0.0)`.
fn arc_sweep(a: Point3, b: Point3, o: crate::geo2d::Point2, ccw: bool) -> (f64, f64) {
    let ra = ((a.x - o.x).powi(2) + (a.y - o.y).powi(2)).sqrt();
    let rb = ((b.x - o.x).powi(2) + (b.y - o.y).powi(2)).sqrt();
    let r = ra.max(rb);
    let a0 = (a.y - o.y).atan2(a.x - o.x);
    let a1 = (b.y - o.y).atan2(b.x - o.x);
    let mut d = if ccw { a1 - a0 } else { a0 - a1 };
    d = d.rem_euclid(2.0 * PI);
    if r.is_finite() && d.is_finite() && r > f64::EPSILON && d > 0.0 {
        (r, d)
    } else {
        (0.0, 0.0)
    }
}

/// Distance of a move: the exact arc length over Z, or the straight
/// 3-D distance - the same geometric law `chords` flattens for
/// display and verify.
fn path_len(m: &Move) -> f64 {
    let dz = m.to.z - m.from.z;
    let dxy = || {
        ((m.to.x - m.from.x).powi(2) + (m.to.y - m.from.y).powi(2)).sqrt()
    };
    match m.arc {
        None => (dxy().powi(2) + dz * dz).sqrt(),
        // XZ / YZ (M11.2 A): in-plane arc length over the normal rise.
        Some(arc) if !arc.plane.is_xy() => arc
            .length(m.from, m.to)
            .unwrap_or_else(|| (dxy().powi(2) + dz * dz).sqrt()),
        Some(arc) => {
            let (r, d) = arc_sweep(m.from, m.to, arc.center, arc.ccw);
            let xy = if d > 0.0 { r * d } else { dxy() };
            (xy * xy + dz * dz).sqrt()
        }
    }
}

fn delta(a: Point3, b: Point3) -> Point3 {
    Point3::new(b.x - a.x, b.y - a.y, b.z - a.z)
}

/// One move's two leg times (stage G): the linear legs' time and the
/// rotary legs', feeds dividing the path through the feed word, G0
/// dividing through the axis rapids, the commanded ROTARY WORDS dividing
/// through the machine's deg/min rates (the tilt chain's joints on a
/// chain machine, the letters on every other - #4500), and a move with
/// nothing to say (no usable feed where a feed belongs) falls back to
/// the rapid law on its linear legs - never zero, never a hang. The move
/// takes the longer leg and waits for it: coordinated motion.
fn move_legs(m: &Move, tr: &Traverse, dabc: [f64; 3]) -> (f64, f64) {
    let rl = match m.kind {
        MoveKind::Rapid => tr.rot_secs(dabc, true),
        MoveKind::Feed | MoveKind::Plunge => tr.rot_secs(dabc, false),
    };
    let pl = match m.kind {
        MoveKind::Rapid => tr.rapid_secs(delta(m.from, m.to)),
        MoveKind::Feed | MoveKind::Plunge => match m.feed {
            Some(f) if f.is_finite() && f > 0.0 => 60.0 * path_len(m) / f,
            _ => tr.rapid_secs(delta(m.from, m.to)),
        },
    };
    (pl, rl)
}

/// #5675: the one finite-duration law of the timeline. Each window and
/// each dwell joins the running sum only while the sum stays finite;
/// finite moves far outside any machine envelope can still add up to
/// infinity, and an infinite total has no playhead.
fn finite_sum(cum: f64, secs: f64) -> Option<f64> {
    let next = cum + secs;
    next.is_finite().then_some(next)
}

/// The build stops at the first window that would leave finite time:
/// the finite prefix is kept, marked `truncated`, and the log names
/// the operation. An operation is listed only while one of its
/// windows is kept: `first_seg` is the segment count when its name was
/// pushed, so a stop before its first window takes the name off again.
fn stop_unbounded(sc: &mut Script, name: &str, first_seg: usize) {
    tracing::warn!("sim: the timeline of {name} runs past any finite time; the replay stops before it");
    if sc.segs.len() == first_seg {
        sc.ops.pop(); // no window of it is kept
    }
    sc.truncated = true;
}

/// The dwell each move of `t` ends with, index-aligned with
/// `t.moves`. A dwell rides the move that reaches its cycle bottom
/// (the agreement law guarantees the chain got there; the fallback
/// seats it at the group's last move, honestly). The move loop adds a
/// move's dwell right after its travel, so the timeline meets travel
/// and dwell in the order the machine runs them (#5675).
fn move_dwells(t: &Toolpath) -> Vec<f64> {
    let n = t.moves.len();
    let mut out = vec![0.0f64; n];
    for (ci, c) in t.cycles.iter().enumerate() {
        if c.dwell <= 0.0 || !c.dwell.is_finite() {
            continue;
        }
        let g0 = c.first_move.min(n);
        let g1 = t
            .cycles
            .get(ci + 1)
            .map_or(n, |nx| nx.first_move.max(g0).min(n));
        if g0 >= g1 {
            continue;
        }
        let anchor = t
            .moves
            .get(g0..g1)
            .and_then(|s| {
                s.iter().position(|m| {
                    m.kind != MoveKind::Rapid && (m.to.z - c.bottom_z).abs() <= 1e-6
                })
            })
            .map_or(g1 - 1, |k| g0 + k);
        // Two finite dwells on one move can still sum past finite
        // time; the move loop's `finite_sum` stops the build there.
        if let Some(d) = out.get_mut(anchor) {
            *d += c.dwell;
        }
    }
    out
}

/// The timeline for a run of operations: `(name, path)` pairs in
/// document order (the caller has walked the tree; hidden and
/// never-generated ones are already left out).
#[must_use]
pub fn script<'a>(ops: impl IntoIterator<Item = (&'a str, &'a Toolpath)>, tr: &Traverse) -> Script {
    script_capped(ops, tr, MAX_SIM_SEGS)
}

/// [`script`] with its segment cap named, so a test reaches the cap
/// without a million moves (#5741).
#[must_use]
pub(crate) fn script_capped<'a>(
    ops: impl IntoIterator<Item = (&'a str, &'a Toolpath)>,
    tr: &Traverse,
    cap: usize,
) -> Script {
    let mut sc = Script::default();
    let mut cum: f64 = 0.0;
    let mut last: Option<(Point3, f64)> = None;
    // The letters the controller is holding when this move's block is
    // read (M5.1 stage G): canonical form, home vertical, stated by
    // each cut move's axis and unchanged through rapids and op
    // connectors - the same modal law the post writes A/B/C words by
    // and `verify` reads an unposed move as vertical with.
    let mut held = [0.0f64; 3];
    // #4500: the machine's JOINT words alongside them - the same solve
    // the post's `chainAngles` and the travel check run over the
    // commanded letters (`cl::tilt_chain`). The words ride the modal
    // law `held` rides: they carry through rapids and connectors, and
    // each leaning feed solves from the held state the check keeps.
    // A machine without the chain never solves: the words are the
    // letters, and the timeline is the letter law bit for bit.
    let mut words = [0.0f64; 3];
    // The words carry their solve status with them: a pose the solve
    // refused stays refused wherever the timeline carries the words
    // (a repeat at the held letters, a rapid, the op connector), so
    // the cache never dresses a refused pose in joint words again.
    let mut words_ok = true;
    'ops: for (name, t) in ops {
        let Some(path_start) = t.start() else {
            continue; // an empty path contributes no time and no name
        };
        if !path_start.is_finite() {
            // Nowhere to stand at the start is not a slow path, it is
            // a corrupt cache; it contributes nothing, and says so.
            tracing::warn!("sim: {name} starts nowhere finite and is left out");
            continue;
        }
        if sc.segs.len() >= cap {
            sc.truncated = true;
            break;
        }
        let oi = sc.ops.len();
        sc.ops.push(name.to_owned());
        let first_seg = sc.segs.len();
        // The connector the machine makes between programs: a rapid
        // from where the last one ended, attributed to the operation
        // it arrives for (its tool is in the spindle). Kept as one
        // logical `Seg` and one `connectors` entry while routing its
        // Z/XY legs through clearance/opening height (#2902).
        if let Some((prev, prev_open_z)) = last
            && prev != path_start
        {
            let pose = connector::ConnectorPose { op: oi, held, words, words_ok };
            let Some((seg, legs, next)) =
                connector::build(prev, prev_open_z, path_start, tr, cum, pose)
            else {
                stop_unbounded(&mut sc, name, first_seg);
                break 'ops;
            };
            let seg_idx = sc.segs.len();
            sc.connectors.push(seg_idx);
            sc.connector_paths.insert(seg_idx, legs);
            sc.segs.push(seg);
            cum = next;
            sc.cum.push(cum);
        }
        // One seg per move, index-aligned with the move list; each seg
        // carries its move's dwell (#5675: travel and dwell join the
        // sum in machine order, so a stop keeps a chronological prefix).
        let dwells = move_dwells(t);
        // The check's held state, fresh for this program (the post's
        // engine resets it at each SECTION): each lean solves from the
        // last leaning pose of this program alone (#4500).
        let mut chain_held: Option<[f64; 2]> = None;
        let mut warned_refusal = false;
        let mut here = path_start;
        for (k, m) in t.moves.iter().enumerate() {
            if sc.segs.len() >= cap {
                sc.truncated = true;
                break;
            }
            let (from, to) = if m.is_finite() {
                (m.from, m.to)
            } else {
                // The cache is validated on its way here; a corrupt
                // move stands still and says so, keeping the
                // move-index alignment the dwell pass depends on.
                tracing::warn!("sim: a non-finite move of {name} stands in as no motion");
                (here, here)
            };
            here = to;
            // The letters this move ends holding (the modal law with
            // verify's reading: a rapid commands no angle and keeps
            // the held pose; a cut that states one turns to it; a cut
            // that states none is vertical, which is what law (c)
            // already cuts it as). A corrupt move's axis is a non-
            // direction - vertical is the honest read of that too.
            let next = if m.is_finite() {
                match m.kind {
                    MoveKind::Rapid => held,
                    MoveKind::Feed | MoveKind::Plunge => m
                        .axis
                        .and_then(crate::cl::normalize_axis)
                        .map_or([0.0; 3], crate::cl::axis_to_angles),
                }
            } else {
                held
            };
            // #4500: the machine's joint words for this move - the same
            // `Chain::solve` the prelude's `chainAngles` and the travel
            // check run over the commanded letters. A machine without a
            // tilt chain never solves, and a pose the solve refuses
            // (the post refuses the whole program there) falls back to
            // the letters for the leg's time, but stays REFUSED in the
            // cache: the words carry their solve status with them, so a
            // repeat of the refused pose never dresses it in joint
            // words again. A rapid or a corrupt move commands no angle:
            // the words hold, as the letters do.
            let (jnext, words1, words1_ok) = if !m.is_finite() || m.kind == MoveKind::Rapid {
                ((tr.chain.has_pair() && words_ok).then_some(words), words, words_ok)
            } else if m.rotary.is_some() || !tr.chain.has_pair() {
                (None, next, words_ok)
            } else if next == held {
                // The words follow the letters' own modal law: a move
                // whose letters hold holds its words too - and their
                // solve status - so no move charges a rotary leg for a
                // turn that no word commands (the round-5 probe: op 2's
                // first move at the last program's lean charged 0.59049
                // s where the letters held [10, 20]).
                (words_ok.then_some(words), words, words_ok)
            } else {
                match tr.chain.solve(next, chain_held, true) {
                    Ok(s) => {
                        chain_held = s.held;
                        (Some(s.joints), s.joints, true)
                    }
                    Err(why) => {
                        if !warned_refusal {
                            // One line per path: a refused nest refuses
                            // every two-turn move of it, and one move's
                            // line says as much as each one's would.
                            tracing::warn!(
                                "sim: {name}: the pose's joint angles are unsolved (further refusals of this path stay silent): {why}"
                            );
                            warned_refusal = true;
                        }
                        (None, next, false)
                    }
                }
            };
            let dabc = [words1[0] - words[0], words1[1] - words[1], words1[2] - words[2]];
            let (pl, rl) = if m.is_finite() {
                move_legs(m, tr, dabc)
            } else {
                (0.0, 0.0)
            };
            let secs = pl.max(rl);
            let dwell = dwells.get(k).copied().unwrap_or(0.0);
            // The window of a move is its travel, then its dwell: it
            // joins whole or not at all, so a dwell that would leave
            // finite time drops its move as well and nothing after it
            // is kept.
            let Some(next_cum) = finite_sum(cum, secs).and_then(|c| finite_sum(c, dwell)) else {
                stop_unbounded(&mut sc, name, first_seg);
                break 'ops;
            };
            // The seg turns from the held words to the reached ones:
            // both ends are machine states only when the held ones were
            // solved, so a turn out of a refused pose carries no words
            // either.
            let rot = if words_ok { jnext.map(|j| (words, j)) } else { None };
            sc.segs.push(Seg {
                from,
                to,
                arc: if m.is_finite() { m.arc } else { None },
                secs,
                dwell,
                feed: if m.kind == MoveKind::Rapid {
                    None
                } else {
                    m.feed
                },
                op: oi,
                abc: (held, next),
                pl,
                rl,
                rot,
                work: None,
            });
            held = next;
            words = words1;
            words_ok = words1_ok;
            cum = next_cum;
            sc.cum.push(cum);
        }
        last = Some((here, path_start.z)); // last finite endpoint and opening Z
    }
    sc.total = cum;
    sc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{Cycle, CycleKind};
    use crate::geo2d::Point2;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    fn near(a: Point3, b: Point3, tol: f64) -> bool {
        (a.x - b.x).abs() < tol && (a.y - b.y).abs() < tol && (a.z - b.z).abs() < tol
    }

    #[test]
    fn rapid_secs_take_the_slowest_axis() {
        let tr = Traverse {
            xy: 6000.0,
            z: 4000.0,
            ..Default::default()
        };
        // 60 mm XY arrives at 0.6 s; the 10 mm Z leg at 0.15 s - the
        // move is over at 0.6.
        assert!((tr.rapid_secs(delta(p(0.0, 0.0, 0.0), p(60.0, 0.0, -10.0))) - 0.6).abs() < 1e-9);
        // A pure-Z move is paced by Z alone.
        assert!((tr.rapid_secs(delta(p(0.0, 0.0, 0.0), p(0.0, 0.0, 40.0))) - 0.6).abs() < 1e-9);
        assert_eq!(tr.rapid_secs(delta(p(5.0, 5.0, 5.0), p(5.0, 5.0, 5.0))), 0.0);
    }

    #[test]
    fn feed_time_is_distance_over_feed() {
        let tr = Traverse::default();
        let m = Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(30.0, 0.0, 0.0), Some(500.0));
        let (pl, rl) = move_legs(&m, &tr, [0.0; 3]);
        assert!((pl.max(rl) - 3.6).abs() < 1e-9); // 30 mm at 500 mm/min
        // A feed move that lost its feed word falls back to G0 pace.
        let lost = Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(60.0, 0.0, 0.0), None);
        let (pl, rl) = move_legs(&lost, &tr, [0.0; 3]);
        assert!((pl.max(rl) - 0.6).abs() < 1e-9);
    }

    #[test]
    fn script_runs_a_path_end_to_end() {
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(10.0, 0.0, 10.0), None));
        t.moves.push(Move::new(
            MoveKind::Plunge,
            p(10.0, 0.0, 10.0),
            p(10.0, 0.0, 0.0),
            Some(100.0),
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(10.0, 0.0, 0.0),
            p(20.0, 0.0, 0.0),
            Some(600.0),
        ));
        let sc = script([("C1", &t)], &tr);
        assert_eq!(sc.ops.len(), 1);
        assert_eq!(sc.segs.len(), 3);
        assert!(near(sc.at(0.0).pos, p(0.0, 0.0, 10.0), 1e-12));
        assert_eq!(sc.at(0.0).op, Some(0));
        assert!(!sc.at(0.0).done);
        // Mid-plunge is halfway down, and says its feed.
        let plunge = sc.segs[1].secs; // 60 s·mm/100 mm = 6.0
        assert!((plunge - 6.0).abs() < 1e-9);
        let f = sc.at(sc.cum[0] + plunge / 2.0);
        assert!((f.pos.z - 5.0).abs() < 1e-9);
        assert!(matches!(f.readout, Readout::Feed(v) if (v - 100.0).abs() < 1e-9));
        // The whole thing, then past the end.
        let e = sc.at(sc.total + 1.0);
        assert!(near(e.pos, p(20.0, 0.0, 0.0), 1e-9));
        assert!(e.done);
        assert_eq!(e.readout, Readout::Idle);
    }

    #[test]
    fn windows_never_overlap_and_boundaries_are_continuous() {
        // The cum[i] contract at(): at a boundary t == cum[i], the
        // next segment's from wins - and chaining makes that equal
        // the previous segment's to.
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 5.0), p(30.0, 0.0, 5.0), None));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(30.0, 0.0, 5.0),
            p(30.0, 40.0, 5.0),
            Some(1000.0),
        ));
        let sc = script([("A", &t)], &tr);
        let b = sc.at(sc.cum[0] - 1e-12);
        let c = sc.at(sc.cum[0]);
        assert!(near(b.pos, c.pos, 1e-6), "the boundary stands in one place");
        assert!(matches!(c.readout, Readout::Feed(_)), "after the boundary it cuts");
    }

    #[test]
    fn connector_rapids_join_operations() {
        let tr = Traverse::default();
        let mut a = Toolpath::default();
        a.moves.push(Move::new(
            MoveKind::Feed,
            p(0.0, 0.0, 0.0),
            p(10.0, 0.0, 0.0),
            Some(1000.0),
        ));
        let mut b = Toolpath::default();
        b.moves.push(Move::new(
            MoveKind::Feed,
            p(50.0, 0.0, 0.0),
            p(60.0, 0.0, 0.0),
            Some(1000.0),
        ));
        let sc = script([("A", &a), ("B", &b)], &tr);
        assert_eq!(sc.segs.len(), 3); // move, connector, move
        assert_eq!(sc.segs[1].op, 1); // connector arrives for B
        assert_eq!(sc.segs[1].feed, None);
        assert!((sc.segs[1].secs - 0.4).abs() < 1e-9); // 40 mm XY at 6000
        assert_eq!(sc.at(0.0).op, Some(0));
        assert_eq!(sc.at(sc.total - 1e-9).op, Some(1));
    }

    #[test]
    fn dwell_sits_after_the_move_that_reaches_bottom() {
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(0.0, 0.0, 10.0), None));
        t.moves.push(Move::new(
            MoveKind::Plunge,
            p(0.0, 0.0, 10.0),
            p(0.0, 0.0, -5.0),
            Some(100.0),
        ));
        t.moves.push(Move::new(
            MoveKind::Rapid,
            p(0.0, 0.0, -5.0),
            p(0.0, 0.0, 10.0),
            None,
        ));
        t.cycles.push(Cycle {
            kind: CycleKind::Drill,
            xy: Point2::new(0.0, 0.0),
            r_z: 10.0,
            bottom_z: -5.0,
            entry_z: 0.0,
            peck: 0.0,
            dwell: 1.0,
            first_move: 0, deep: None,
        });
        let sc = script([("D1", &t)], &tr);
        assert!((sc.segs[1].dwell - 1.0).abs() < 1e-12);
        // The dwell window belongs to the plunge's end: at its middle
        // the tool stands at the bottom and the readout says DWELL.
        let mid = sc.cum[1] - sc.segs[1].dwell / 2.0;
        let f = sc.at(mid);
        assert!(near(f.pos, p(0.0, 0.0, -5.0), 1e-12));
        assert!(matches!(f.readout, Readout::Dwell(v) if (v - 1.0).abs() < 1e-12));
        // And it shifted the retract's whole window later.
        assert!(sc.cum[2] > sc.cum[1]);
    }

    #[test]
    fn arc_positions_are_exact_on_the_circle() {
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        // Quarter ccw arc, r = 10 about the origin, from +X to +Y.
        let m = Move::new(
            MoveKind::Feed,
            p(10.0, 0.0, 0.0),
            p(0.0, 10.0, 0.0),
            Some(100.0 * 10.0 * PI / 2.0), // arc length × 100: secs = 0.6
        )
        .with_arc(Point2::new(0.0, 0.0), true);
        let (pl, rl) = move_legs(&m, &tr, [0.0; 3]);
        assert!((pl.max(rl) - 0.6).abs() < 1e-9);
        t.moves.push(m);
        let sc = script([("A", &t)], &tr);
        let a = sc.at(0.0);
        let m2 = sc.at(0.3);
        let b = sc.at(0.6);
        assert!(near(a.pos, p(10.0, 0.0, 0.0), 1e-9));
        assert!(
            near(m2.pos, p(10.0 / 2f64.sqrt(), 10.0 / 2f64.sqrt(), 0.0), 1e-9),
            "the halfway point is 45 degrees, not a chord midpoint"
        );
        assert!(near(b.pos, p(0.0, 10.0, 0.0), 1e-9));
        // The circle: every sample keeps its radius.
        for k in 0..=10 {
            let r = sc.at(0.6 * k as f64 / 10.0);
            let rr = (r.pos.x * r.pos.x + r.pos.y * r.pos.y).sqrt();
            assert!((rr - 10.0).abs() < 1e-9);
        }
    }

    #[test]
    fn thread_dip_playback_interpolates_radius_at_interior_points() {
        for ccw in [false, true] {
            let from = p(5.6, 0.0, 20.0);
            let to = p(-5.9, 0.0, 19.0);
            let arc = Some(ArcMove::xy(Point2::new(0.0, 0.0), ccw));
            for f in [0.25, 0.5, 0.75] {
                let q = point_along(from, to, arc, f);
                let radius = 5.6 + 0.3 * f;
                let angle = if ccw { PI * f } else { -PI * f };
                assert!(near(q, p(radius * angle.cos(), radius * angle.sin(), 20.0 - f), 1e-10),
                    "playback must agree with the posted linear radius ramp at {f}: {q:?}");
            }
            assert!(near(point_along(from, to, arc, 0.5),
                p(0.0, if ccw { 5.75 } else { -5.75 }, 19.5), 1e-10));
        }
    }

    #[test]
    fn empty_and_pathological_input_stay_calm() {
        let tr = Traverse::default();
        let s = script([], &tr);
        assert_eq!(s.total, 0.0);
        assert_eq!(s.at(1.0).readout, Readout::Idle);
        assert!(s.at(1.0).done);
        let empty = Toolpath::default();
        assert!(script([("E", &empty)], &tr).segs.is_empty());
        // Non-finite moves stand in as no motion: the position never
        // goes NaN, no time passes, nothing panics.
        let mut bad = Toolpath::default();
        bad.moves.push(Move::new(
            MoveKind::Rapid,
            p(1.0, 2.0, 3.0),
            p(f64::NAN, 0.0, 0.0),
            None,
        ));
        bad.moves.push(Move::new(
            MoveKind::Feed,
            p(f64::NAN, 0.0, 0.0),
            p(1.0, 2.0, 3.0),
            Some(100.0),
        ));
        let sc = script([("X", &bad)], &tr);
        assert_eq!(sc.segs.len(), 2); // alignment kept: one seg per move
        assert_eq!(sc.segs[0].secs, 0.0);
        assert_eq!(sc.total, 0.0);
        let f = sc.at(1e9);
        assert!(near(f.pos, p(1.0, 2.0, 3.0), 1e-12));
        assert!(f.done);
        // A path starting nowhere finite is left out entirely, loudly.
        let mut rot = Toolpath::default();
        rot.moves.push(Move::new(
            MoveKind::Feed,
            p(f64::NAN, 0.0, 0.0),
            p(1.0, 1.0, 0.0),
            Some(100.0),
        ));
        let sc = script([("R", &rot)], &tr);
        assert!(sc.is_empty());
        assert_eq!(sc.at(0.0).readout, Readout::Idle);
    }

    #[test]
    fn traverse_reads_the_machine_file() {
        let m: Value =
            serde_json::from_str(include_str!("../../../assets/machines/3axis-vmc.mch")).unwrap();
        let tr = Traverse::from_machine(&m);
        assert_eq!(
            tr,
            Traverse {
                xy: 6000.0,
                z: 4000.0,
                rot: [RotRate::default(); 3],
                chain: crate::cl::tilt_chain::Chain::default(),
            }
        );
        assert_eq!(Traverse::from_machine(&Value::Null), Traverse::default());
    }

    // ---- M5.1 stage G: the kinematic timeline ----------------------------

    #[test]
    fn a_tilthead_file_turns_the_rotary_slots() {
        // The parts-tree machine: A and B state 5000 deg/min rapid,
        // 2000 normal, through the mirror's rotary speeds block -
        // parsed here in the same static grammar the mirror emits.
        let m = serde_json::json!({
            "kinematics": { "static": { "axes": [], "rotaries": [
                {"letter": "A", "type": "rotary", "direction": [1.0, 0.0, 0.0],
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
                {"letter": "B", "type": "rotary", "direction": [0.0, 1.0, 0.0],
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
                {"letter": "U", "type": "rotary"},
            ] } }
        });
        let tr = Traverse::from_machine(&m);
        assert_eq!(tr.rot[0].rapid, Some(5000.0));
        assert_eq!(tr.rot[0].normal, Some(2000.0));
        assert_eq!(tr.rot[1].rapid, Some(5000.0), "B turns too");
        assert_eq!(tr.rot[2], RotRate::default(), "no C on this head");
    }

    #[test]
    fn a_rapid_never_turns_the_head() {
        // The modal law the post writes by and stamp.rs keeps: an A/B/C
        // word rides the CUT block that changes the pose, never a G0 -
        // even a rapid whose cache entry carries an axis (which the
        // generators never write, but the timeline must not invent a
        // turn from) turns nothing and takes only its linear time.
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(5000.0),
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(30.0, 0.0, 10.0), None)
                .with_axis(crate::cl::angles_to_axis([0.0, 90.0, 0.0]).unwrap()),
        );
        let sc = script([("A", &t)], &tr);
        assert!((sc.segs[0].secs - 0.3).abs() < 1e-9, "a rapid turns nothing");
        assert_eq!(sc.segs[0].abc, ([0.0; 3], [0.0; 3]));
        assert!(sc.segs[0].rl == 0.0);
        assert_eq!(sc.at(0.15).axis, [0.0, 0.0, 1.0], "the pose never left home");
    }

    #[test]
    fn the_head_turns_on_the_move_that_commands_it() {
        // The post's own motion model (fanuc_post's RTCP test): the
        // letters ride the block of the move that changes them, so a
        // coordinated G1 that ends posed 90 deg of B spends its turn
        // leg at the NORMAL rate - 90 deg at 2000 deg/min is 2.7 s,
        // pacing the whole move if the linear legs are quicker.
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(5000.0),
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(
                MoveKind::Feed,
                p(0.0, 0.0, 0.0),
                p(30.0, 0.0, 0.0),
                Some(6000.0),
            )
            .with_axis(crate::cl::angles_to_axis([0.0, 90.0, 0.0]).unwrap()),
        );
        let sc = script([("A", &t)], &tr);
        assert!((sc.segs[0].secs - 2.7).abs() < 1e-9, "the head paced the line");
        // Each family runs its own clock: the XY legs need 0.3 s of
        // the 2.7 s the head takes, so halfway through their leg the
        // table is at x = 15, and from 0.3 s on the position HOLDS at
        // the endpoint while B keeps turning - arrival, then a wait
        // for the slowest axis, exactly as the real axes do.
        let q = sc.at(0.15);
        assert!((q.pos.x - 15.0).abs() < 1e-9, "the linear legs pace themselves");
        assert!(
            (q.axis[0] - (90.0f64 * (0.15 / 2.7)).to_radians().sin()).abs() < 1e-12,
            "the head barely started"
        );
        let f = sc.at(0.5);
        assert!((f.pos.x - 30.0).abs() < 1e-9, "the fast legs hold");
        let g = sc.at(2.7 * 0.5);
        assert!((g.axis[0] - (45.0f64).to_radians().sin()).abs() < 1e-9, "B at 45 mid-turn");
        assert!((g.axis[2] - (45.0f64).to_radians().cos()).abs() < 1e-9);
        let e = sc.at(2.7);
        assert!(
            e.axis[0] > 1.0 - 1e-12 && e.axis[1].abs() < 1e-12 && e.axis[2].abs() < 1e-12,
            "the endpoint pose is the commanded one: {:?}",
            e.axis
        );
    }

    #[test]
    fn prismatic_programs_never_learn_the_head_moved() {
        // Stage G's purity law, the same shape every earlier stage
        // kept: no letters, no turn legs, no frame tilt - the axis
        // reads EXACTLY home through a whole 2.5-D program, and the
        // timelines are what they always were.
        let tr = Traverse {
            rot: [
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(5000.0),
                },
                RotRate::default(),
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(0.0, 0.0, 2.0), None));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(0.0, 0.0, 2.0),
            p(20.0, 0.0, 2.0),
            Some(1000.0),
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(20.0, 0.0, 2.0),
            p(20.0, 10.0, 2.0),
            Some(1000.0),
        ));
        let sc = script([("P", &t)], &tr);
        for k in 0..=20 {
            let f = sc.at(sc.total * k as f64 / 20.0);
            assert_eq!(f.axis, [0.0, 0.0, 1.0], "a prismatic frame tilted at t={k}");
        }
        // The totals are the M1.6 arithmetic, untouched by the
        // rotary rates the same machine states: 8 mm Z rapid at 4000,
        // 20 mm and 10 mm feeds at 1000.
        let want = 60.0 * 8.0 / 4000.0 + 60.0 * 20.0 / 1000.0 + 60.0 * 10.0 / 1000.0;
        assert!((sc.total - want).abs() < 1e-9);
    }

    #[test]
    fn an_unposed_cut_sends_the_letters_home() {
        // The modal law the post writes and verify reads: a cut that
        // states no axis IS vertical to the machine model - so the
        // move after a tilted row turns back through the head's leg,
        // and the turn is paced (and a pose change between the two
        // is what the sweep law of stage G's verify half exists for).
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(3000.0),
                    rapid: None,
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(
                MoveKind::Feed,
                p(0.0, 0.0, 0.0),
                p(10.0, 0.0, 0.0),
                Some(1000.0),
            )
            .with_axis(crate::cl::angles_to_axis([0.0, 60.0, 0.0]).unwrap()),
        );
        t.moves.push(Move::new(
            MoveKind::Rapid,
            p(10.0, 0.0, 0.0),
            p(10.0, 5.0, 0.0),
            None,
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(10.0, 5.0, 0.0),
            p(20.0, 5.0, 0.0),
            Some(1000.0),
        ));
        let sc = script([("P", &t)], &tr);
        // The letters ride an axis round-trip (60 deg -> vector ->
        // letters), so they speak with float accents: tolerance in,
        // exactness out of the comparison.
        let close = |a: [f64; 3], b: [f64; 3]| {
            a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
        };
        assert_eq!(sc.segs[0].abc.0, [0.0; 3], "home at the start of program");
        assert!(close(sc.segs[0].abc.1, [0.0, 60.0, 0.0]));
        // The rapid carries the tilt (post modal: no new word).
        assert!(close(sc.segs[1].abc.0, [0.0, 60.0, 0.0]) && sc.segs[1].abc.0 == sc.segs[1].abc.1);
        // The unposed cut returns home: 60 deg back at 3000 is 1.2 s,
        // inside the 0.6 s of 10 mm at 1000 - the turn paces it.
        assert!(close(sc.segs[2].abc.0, [0.0, 60.0, 0.0]));
        assert_eq!(sc.segs[2].abc.1, [0.0; 3], "home is home, exactly");
        assert!((sc.segs[2].secs - 1.2).abs() < 1e-9, "the way home was the slow leg");
    }

    #[test]
    fn leg_windows_meet_at_the_boundary_letters() {
        // Continuity, frame by frame: the pose at the last breath of
        // one seg is the pose at the first of the next, across turns,
        // holds, and resets - the chain a real controller walks.
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(2000.0),
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(5.0, 0.0, 0.0), Some(500.0))
                .with_axis(crate::cl::angles_to_axis([30.0, 30.0, 0.0]).unwrap()),
        );
        t.moves.push(Move::new(
            MoveKind::Rapid,
            p(5.0, 0.0, 0.0),
            p(5.0, 0.0, 8.0),
            None,
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(5.0, 0.0, 8.0),
            p(9.0, 0.0, 8.0),
            Some(500.0),
        ));
        let sc = script([("C", &t)], &tr);
        for i in 0..sc.segs.len() - 1 {
            let a = sc.at(sc.cum[i] - 1e-9);
            let b = sc.at(sc.cum[i]);
            let d = (a.axis[0] * b.axis[0]
                + a.axis[1] * b.axis[1]
                + a.axis[2] * b.axis[2])
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            assert!(d < 0.01, "the head jumped {d} deg across the seg boundary {i}");
        }
        // And every frame states a UNIT vector - the contract pose.rs
        // demands of any axis the stream carries.
        for k in 0..=40 {
            let f = sc.at(sc.total * k as f64 / 40.0);
            let len = f.axis[0] * f.axis[0] + f.axis[1] * f.axis[1] + f.axis[2] * f.axis[2];
            assert!((len - 1.0).abs() < 1e-12, "a non-unit axis at t={k}");
        }
    }

    /// The hand-built segs for the work-line test below: straight
    /// prismatic moves with the stated letters, rotary leg and work
    /// line (the builder writes the same shape).
    fn wseg(op: usize, secs: f64, dwell: f64, abc: ([f64; 3], [f64; 3]), rl: f64, work: Option<WorkTurn>) -> Seg {
        Seg {
            from: p(10.0 * op as f64, 0.0, 10.0),
            to: p(10.0 * (op + 1) as f64, 0.0, 10.0),
            arc: None,
            secs,
            dwell,
            feed: Some(600.0),
            op,
            abc,
            pl: secs,
            rl,
            rot: None,
            work,
        }
    }

    #[test]
    fn script_at_rides_the_work_line_and_none_outside_it() {
        use crate::machine_view::frame_turn;
        // The seeded rotary axis line: an A rotary through the WCS
        // origin - the value shell::sim_script feeds the builder.
        let a_line = WorkTurn { origin: [0.0, 0.0, 0.0], dir: [1.0, 0.0, 0.0] };
        let mut sc = Script {
            ops: vec!["turning".to_owned(), "drill".to_owned()],
            ..Script::default()
        };
        // Op 0 turns the work: a 2 s move tilting the head to -Y (the
        // A letter runs the whole rotary leg), then a 1 s dwell.
        sc.segs = vec![
            // Op 0 turns the work: a 2 s move tilting the head to -Y
            // (the A letter runs the whole rotary leg), then a 1 s
            // dwell.
            wseg(0, 2.0, 1.0, ([0.0; 3], [90.0, 0.0, 0.0]), 2.0, Some(a_line)),
            // Op 1 is prismatic: no work line anywhere in it.
            wseg(1, 1.0, 0.0, ([90.0, 0.0, 0.0], [90.0, 0.0, 0.0]), 0.0, None),
        ];
        sc.cum = vec![3.0, 4.0];
        // The stand runs past the last window: the past-window arm is
        // reachable before the final stand this way.
        sc.total = 4.5;

        // The empty script stands nowhere and carries no line - all
        // three of its entry arms say None.
        let e = Script::default();
        assert_eq!(e.at(0.0).work, None);
        assert_eq!(e.at(99.0).work, None);
        assert_eq!(e.at(f64::NAN).work, None);

        // Before the first window: the start of the rotary op, its
        // line already stated.
        assert_eq!(sc.at(-1.0).work, Some(a_line));
        assert_eq!(sc.at(0.0).work, Some(a_line));

        // Mid-move: the seeded line rides the frame, origin and dir
        // exactly as seeded, and the turn angle read off the frame's
        // axis follows the pose about it - a quarter turn split over
        // the move, growing toward the commanded 90 deg.
        let m1 = sc.at(1.0);
        assert_eq!(m1.work, Some(a_line));
        assert_eq!(m1.work.unwrap().origin, [0.0; 3]);
        assert_eq!(m1.work.unwrap().dir, [1.0, 0.0, 0.0]);
        let g1 = frame_turn(&a_line, m1.axis).unwrap();
        let m2 = sc.at(1.5);
        assert_eq!(m2.work, Some(a_line));
        let g2 = frame_turn(&a_line, m2.axis).unwrap();
        assert!((g1 + std::f64::consts::FRAC_PI_4).abs() < 1e-12, "{g1}");
        assert!((g2 + 3.0 * std::f64::consts::FRAC_PI_8).abs() < 1e-12, "{g2}");
        assert!(g1.abs() < g2.abs(), "the turn follows the pose at the playhead");

        // The dwell window: the move's line still rides the frame,
        // and the pose has arrived at its commanded tilt.
        let d = sc.at(2.5);
        assert_eq!(d.readout, Readout::Dwell(1.0));
        assert_eq!(d.work, Some(a_line));
        let gd = frame_turn(&a_line, d.axis).unwrap();
        assert!((gd + std::f64::consts::FRAC_PI_2).abs() < 1e-12, "{gd}");

        // The prismatic op's window: no work line mid-move.
        assert_eq!(sc.at(3.5).work, None);

        // The past-window arm: the last seg's own line (None here -
        // op 1 is prismatic), still not the final stand.
        let w = sc.at(4.2);
        assert!(!w.done);
        assert_eq!(w.work, None);

        // Past the end: the final stand carries the last seg's line,
        // None on this prismatic program - and a non-finite t walks
        // the same arm.
        assert!(sc.at(5.0).done);
        assert_eq!(sc.at(5.0).work, None);
        assert!(sc.at(f64::NAN).done);
        assert_eq!(sc.at(f64::NAN).work, None);
    }
}

#[cfg(test)]
#[path = "sim_tests.rs"]
mod sim_tests;

#[cfg(test)]
#[path = "sim_finite_tests.rs"]
mod sim_finite_tests;
