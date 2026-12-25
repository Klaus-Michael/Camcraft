//! The numbers that a shipped post writes for a ride (#6594 S3a): a move is
//! rounded two times, to whole micrometres in the `.cnc` stream and then to
//! the last digit of the program, measured from the work offset. For a
//! straight move the rounding is a fixed share of the budget ([`Words::half`]).
//! An arc is not judged by a share: a small change of its ends or centre can
//! turn a short arc into nearly a whole circle, and some posts move the centre
//! by whole digits (`arcCentreFit`). [`Words::arc`] gives the arcs as they are
//! written, and the ride rule proves each of them. It holds for the posts of
//! [`JUDGED_POSTS`] only.
//! Provenance: our own design (#6594) over our own stream and post rules
//! (#3442, #4656); RS-274 / ISO 6983 centre format. No HSMWorks material
//! consulted.

use camcraft_geometry::level_edge::{Piece, P2};

use crate::cl::{short_arc_on_lattice, ArcPlane};

/// The stream's step, mm.
const STREAM_MM: f64 = 0.001;
/// How close to the middle between two digits a number may be, in digits:
/// nearer, the post may round it to either side.
const TIE: f64 = 1e-6;
/// The most that the rounding may change the turn of an arc, radians.
const TURN_MAX: f64 = 0.5;
/// The radius limit of the posts that fit the centre, in output steps
/// (0.002 mm, 0.0002 in), a hair inside it as `arcCentreFit` takes it.
const FIT_STEPS: f64 = 2.0 * 0.999;

/// How far under half a turn an arc may already be split, radians: the two
/// posts that split do it over half a turn, each with its own rounding.
const SPLIT: f64 = 1e-6;

/// The shipped posts whose arcs [`Words::arc`] gives. Read one by one: each
/// writes an XY arc as one block, with the centre as increments or (the two
/// Heidenhain posts) as a position, but TinyG and RichAuto write two blocks
/// for an arc over half a turn. A post that is not here is refused, so a new
/// post must be read, and added with its form.
pub(super) const JUDGED_POSTS: &[&str] = &[
    "Fanuc",
    "Haas",
    "Siemens 840D",
    "Siemens 810M",
    "Heidenhain",
    "Heidenhain Klartext",
    "Mazak",
    "Tormach PathPilot",
    "grblHAL",
    "TinyG",
    "LinuxCNC",
    "Grbl 1.1",
    "FluidNC",
    "Doosan DNM",
    "Makera Carvera",
    "Mach4",
    "RichAuto DSP A11",
    "Mach3",
    "Centroid CNC12 Mill",
];

/// How the program of one operation is written.
#[derive(Debug, Clone, Copy)]
pub(super) struct Words {
    /// The work offset, mm, as the stream states it.
    origin: [f64; 3],
    inch: bool,
}

impl Words {
    pub(super) fn new(origin: [f64; 3], inch: bool) -> Self {
        Self { origin: origin.map(|v| (v * 1e6).round() / 1e6), inch }
    }

    /// The origin lies on whole micrometres, so a metric post writes the
    /// numbers of the stream and rounds nothing more.
    fn on_grid(&self) -> bool {
        self.origin.iter().all(|v| (v / STREAM_MM - (v / STREAM_MM).round()).abs() < 1e-5)
    }

    /// The output steps that a shipped post can use here, mm: four decimals
    /// in inch, three or four in mm. Some posts write mm for each document.
    fn steps(&self) -> &'static [f64] {
        if self.inch { &[0.000_1 * 25.4, 0.001, 0.000_1] } else { &[0.001, 0.000_1] }
    }

    /// The most that one word of a straight move is off, mm.
    pub(super) fn half(&self) -> f64 {
        let again = if !self.inch && self.on_grid() { 0.0 } else { self.steps().iter().fold(0.0_f64, |m, s| m.max(s * 0.5)) };
        STREAM_MM * 0.5 + again
    }

    /// The written point `p`, measured from the origin in digits of `step`.
    fn at(&self, p: P2, step: f64) -> Option<P2> {
        Some([digits((stream(p[0]) - self.origin[0]) / step)?, digits((stream(p[1]) - self.origin[1]) / step)?])
    }

    /// The moves that the posts write for the level arc from `a` to `b` about
    /// `c` at height `z`, in the frame of the arc, or why the rounding does
    /// not keep it an arc.
    pub(super) fn arc(&self, a: P2, b: P2, c: P2, ccw: bool, z: f64) -> Result<Vec<Piece>, &'static str> {
        const TIED: &str = "a number of an arc lies between two digits of the program";
        let turn = Piece::arc(a, b, c, ccw).ok_or("an arc has no turn")?.turn();
        let straight = short_arc_on_lattice([a[0], a[1], z], [b[0], b[1], z], (c[0], c[1]), ccw, ArcPlane::Xy);
        let mut out: Vec<Piece> = Vec::new();
        // The same numbers from another step or form are judged one time.
        let mut add = |p: Option<Piece>, turn: f64| {
            let p = p.filter(|p| (p.turn() - turn).abs() <= TURN_MAX).ok_or("the rounding of an arc turns it into another arc")?;
            if !out.iter().any(|o| alike(o, &p)) {
                out.push(p);
            }
            Ok::<(), &'static str>(())
        };
        let half = halves(a, b, c, ccw);
        for &step in self.steps() {
            let back = |p: P2| [p[0] * step + self.origin[0], p[1] * step + self.origin[1]];
            let (s, e) = (self.at(a, step).ok_or(TIED)?, self.at(b, step).ok_or(TIED)?);
            if straight {
                // The stream writes such an arc as the straight move to its end.
                add(Some(Piece::Line { a: back(s), b: back(e) }), 0.0)?;
                continue;
            }
            let centre = [(stream(c[0]) - self.origin[0]) / step, (stream(c[1]) - self.origin[1]) / step];
            let pair = |x: f64, y: f64| Some([digits(x)?, digits(y)?]);
            // The centre words: as increments from the written start, as
            // increments from the start of the stream, or as a position.
            let near = pair(centre[0] - s[0], centre[1] - s[1]).ok_or(TIED)?;
            let plain = pair((stream(c[0]) - stream(a[0])) / step, (stream(c[1]) - stream(a[1])) / step).ok_or(TIED)?;
            let place = pair(centre[0], centre[1]).ok_or(TIED)?;
            let from = |i: P2| [s[0] + i[0], s[1] + i[1]];
            let mut centres = vec![from(near), from(plain), place];
            // `None`: the posts that fit the centre refuse the arc by name.
            centres.extend(fitted(near, [e[0] - s[0], e[1] - s[1]]).map(from));
            for w in centres {
                add(Piece::arc(back(s), back(e), back(w), ccw), turn)?;
            }
            if let Some(m) = half {
                // Two blocks: the middle point is rounded, but the second
                // centre is an increment from the point that is not rounded.
                let at = [(m[0] - self.origin[0]) / step, (m[1] - self.origin[1]) / step];
                let w = pair(at[0], at[1]).ok_or(TIED)?;
                let i = pair(centre[0] - at[0], centre[1] - at[1]).ok_or(TIED)?;
                add(Piece::arc(back(s), back(w), back(from(plain)), ccw), turn * 0.5)?;
                add(Piece::arc(back(w), back(e), back([w[0] + i[0], w[1] + i[1]]), ccw), turn * 0.5)?;
            }
        }
        Ok(out)
    }
}

/// The middle point, mm and not rounded, of an arc of the stream that TinyG
/// and RichAuto can write in two blocks: one over half a turn.
fn halves(a: P2, b: P2, c: P2, ccw: bool) -> Option<P2> {
    let [a, b, c] = [a, b, c].map(|p| p.map(stream));
    let turn = Piece::arc(a, b, c, ccw)?.turn();
    let (r, t) = ((a[0] - c[0]).hypot(a[1] - c[1]), (a[1] - c[1]).atan2(a[0] - c[0]) + turn * 0.5);
    (turn.abs() >= std::f64::consts::PI - SPLIT).then(|| [c[0] + r * t.cos(), c[1] + r * t.sin()])
}

/// The same written move, to the rounding of this arithmetic.
fn alike(p: &Piece, q: &Piece) -> bool {
    const NONE: f64 = 1e-9;
    let near = |p: &P2, q: &P2| (p[0] - q[0]).abs() <= NONE && (p[1] - q[1]).abs() <= NONE;
    match (p, q) {
        (Piece::Line { a, b }, Piece::Line { a: u, b: v }) => near(a, u) && near(b, v),
        (Piece::Arc { c, r, ramp, t0, turn }, Piece::Arc { c: d, r: s, ramp: n, t0: u, turn: v }) => {
            near(c, d) && [(r, s), (ramp, n), (t0, u), (turn, v)].iter().all(|(x, y)| (*x - *y).abs() <= NONE * 1e-3)
        }
        _ => false,
    }
}

/// A coordinate as the stream states it, mm.
fn stream(v: f64) -> f64 {
    (v / STREAM_MM).round() * STREAM_MM
}

/// `v` rounded to whole digits, or `None` where the side is not sure.
fn digits(v: f64) -> Option<f64> {
    let n = v.round();
    (v.is_finite() && (v - n).abs() <= 0.5 - TIE).then_some(n)
}

/// The centre that `arcCentreFit` (crates/post/src/post/arc_fit.rs) writes
/// for the increment `near` and the end `to`, all in digits from the written
/// start: the least move of the centre, two digits at most on each axis, that
/// brings the two radii inside the limit, then the least difference.
fn fitted(near: P2, to: P2) -> Option<P2> {
    let gap = |i: P2| {
        let (rs, re) = (i[0].hypot(i[1]), (to[0] - i[0]).hypot(to[1] - i[1]));
        if rs >= 0.5 && re >= 0.5 { (rs - re).abs() } else { f64::INFINITY }
    };
    let moves = || (-2..=2_i32).flat_map(|u| (-2..=2_i32).map(move |v| (u, v)));
    moves()
        .map(|(u, v)| (u * u + v * v, [near[0] + f64::from(u), near[1] + f64::from(v)]))
        .map(|(d, i)| (d, gap(i), i))
        .filter(|(_, g, _)| *g <= FIT_STEPS)
        .min_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)))
        .map(|(_, _, i)| i)
}

#[cfg(test)]
#[path = "exact_words_tests.rs"]
mod tests;
