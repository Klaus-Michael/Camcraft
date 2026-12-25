//! The program's cut XY bounding box (#1882), published to a script as
//! `programBounds` before `onOpen`, and arc linearization for a control
//! that has no G2/G3 (`linearizeArcs`, `chordTolerance`).
//!
//! Provenance: our own code. The extremes of an arc are its endpoints
//! and the quarter points that its sweep passes (`judge::move_extremes`,
//! general geometry); the chords are `cl::Move::segments3`, the one
//! sagitta law of the code base. A sheet-cutting control (a waterjet
//! table) checks the program extent against its travel before it runs.

use super::cnc::{MoveRec, Record};
use super::js::Script;
use super::PostError;
use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use serde_json::{json, Value};

/// The `cl::Move` that a stream record traverses from `from`.
fn as_move(from: (f64, f64, f64), m: &MoveRec) -> Move {
    let mv = Move::new(m.kind, Point3::new(from.0, from.1, from.2), Point3::new(m.x, m.y, m.z), m.feed);
    match m.center {
        Some((u, v)) => mv.with_arc_in(Point2::new(u, v), m.ccw, m.plane),
        None => mv,
    }
}

/// Whether a feed of a simultaneous section turns the tool or the part: its
/// angles differ from the ones that stand. Published as `programTurnsInCut`
/// (#8076), so a header can say what such a cut needs before the program
/// starts. A record with no angles holds the ones that stand ([`super::dump`]
/// states zero angles on the first upright move after a tilt), and it is
/// upright where nothing stands yet.
pub fn turns_in_cut(records: &[Record]) -> bool {
    const STEP: f64 = 1e-4; // degrees, under each post's output step
    let (mut turning, mut held) = (false, None::<[f64; 3]>);
    for r in records {
        match r {
            Record::Param { name, value } if name == "SectionMode" => {
                turning = value.as_str() == Some(super::SectionMode::SIMULTANEOUS_5_AXIS_STR);
                held = None;
            }
            Record::Section { begin: false } => turning = false,
            Record::Move(m) if turning => {
                let abc = m.abc.or(held).unwrap_or_default();
                let turns = held.is_some_and(|h| h.iter().zip(abc).any(|(h, a)| (h - a).abs() > STEP));
                if turns && m.kind != MoveKind::Rapid {
                    return true;
                }
                if turns || held.is_none() {
                    held = Some(abc);
                }
            }
            _ => {}
        }
    }
    false
}

/// The XY box of every cutting record (feeds, plunges, arcs at their
/// quarter points, cycle centres), as `{minX, maxX, minY, maxY}` in mm,
/// or `null` when the stream cuts nothing. Rapids do not count: the box
/// is where material is cut. A non-finite point is skipped, never
/// published as a bound. A stated `StartX`, `StartY` or `StartZ` that is
/// not a finite number is refused by name.
pub fn bounds(records: &[Record]) -> Result<Value, PostError> {
    let mut pos = (0.0f64, 0.0f64, 0.0f64);
    let mut b: Option<[f64; 4]> = None;
    let mut grow = |x: f64, y: f64| {
        if !(x.is_finite() && y.is_finite()) {
            return;
        }
        let r = b.get_or_insert([x, x, y, y]);
        *r = [r[0].min(x), r[1].max(x), r[2].min(y), r[3].max(y)];
    };
    for r in records {
        match r {
            Record::Param { name, value } => match name.as_str() {
                "StartX" => pos.0 = super::wcs_rotate::read_finite(value, "StartX")?,
                "StartY" => pos.1 = super::wcs_rotate::read_finite(value, "StartY")?,
                "StartZ" => pos.2 = super::wcs_rotate::read_finite(value, "StartZ")?,
                _ => {}
            },
            Record::Move(m) => {
                if m.kind != MoveKind::Rapid {
                    for p in crate::machine::move_extremes(&as_move(pos, m)) {
                        grow(p.x, p.y);
                    }
                }
                pos = (m.x, m.y, m.z);
            }
            Record::Cycle(c) => {
                grow(c.x, c.y);
                pos = (c.x, c.y, c.r_z);
            }
            Record::Touch(t) => pos = (t.expect[0], t.expect[1], t.expect[2]),
            Record::Retreat(t) => pos = (t.expect[0], t.expect[1], t.expect[2]),
            Record::Guard(g) => pos = (g.to[0], g.to[1], g.to[2]),
            _ => {}
        }
    }
    Ok(b.map_or(Value::Null, |[x0, x1, y0, y1]| json!({ "minX": x0, "maxX": x1, "minY": y0, "maxY": y1 })))
}

/// The chord tolerance (mm) when the script asks for linear arcs
/// (`linearizeArcs = true`, read after `onOpen`, so a script may set it
/// there from a declared option), `None` when it does not. `chordTolerance`
/// defaults to 0.01 mm; a stated value that is not a positive finite
/// number is refused by name.
pub fn linearize_tolerance(s: &mut Script) -> Result<Option<f64>, PostError> {
    if !super::js::is_true(&s.eval_src("typeof linearizeArcs !== \"undefined\" && linearizeArcs === true")?) {
        return Ok(None);
    }
    let stated = !super::js::is_true(&s.eval_src("typeof chordTolerance === \"undefined\"")?);
    match s.number_global("chordTolerance")? {
        Some(t) if t.is_finite() && t > 0.0 => Ok(Some(t)),
        None if !stated => Ok(Some(DEFAULT_CHORD_TOL)),
        _ => Err(PostError::Refused(
            "this post script states linearizeArcs, but its chordTolerance is not a positive number of millimetres".into(),
        )),
    }
}

/// The chord tolerance when a script asks for linear arcs and states
/// none, mm.
pub const DEFAULT_CHORD_TOL: f64 = 0.01;

/// What one move record posts as: under `linearizeArcs` (`tol` stated)
/// an arc posts as its chords (#1882); any other record posts as itself.
pub fn pieces(from: (f64, f64, f64), m: &MoveRec, tol: Option<f64>) -> Result<Vec<MoveRec>, PostError> {
    match (tol, m.center) {
        (Some(t), Some(_)) => arc_pieces(from, m, t),
        _ => Ok(vec![m.clone()]),
    }
}

/// The straight pieces of an arc record from `from`, at sagitta `tol`:
/// each piece is a feed record with the arc's feed and angles, the
/// last ending exactly on the arc's end point.
pub fn arc_pieces(from: (f64, f64, f64), m: &MoveRec, tol: f64) -> Result<Vec<MoveRec>, PostError> {
    let mv = as_move(from, m);
    let mut arcs = vec![mv];
    if let Some(arc) = mv.arc {
        let (au, av, aw) = arc.plane.uvw(mv.from);
        let (bu, bv, bw) = arc.plane.uvw(mv.to);
        let (cu, cv) = arc.plane.center_uv(arc.center);
        // Equal in-plane endpoints denote a full circle in a posted stream.
        // segments3 treats them as zero sweep, so tessellate two half arcs.
        if au == bu && av == bv {
            let mid = arc
                .plane
                .point(2.0 * cu - au, 2.0 * cv - av, aw * 0.5 + bw * 0.5);
            arcs = vec![Move { to: mid, ..mv }, Move { from: mid, ..mv }];
        }
    }
    let mut out = Vec::new();
    for arc_move in arcs {
        let segments = arc_move.segments3(tol);
        if let Some(arc) = arc_move.arc {
            let (au, av, _) = arc.plane.uvw(arc_move.from);
            let (bu, bv, _) = arc.plane.uvw(arc_move.to);
            let (cu, cv) = arc.plane.center_uv(arc.center);
            let ra = (au - cu).hypot(av - cv);
            let rb = (bu - cu).hypot(bv - cv);
            let start = (av - cv).atan2(au - cu);
            let end = (bv - cv).atan2(bu - cu);
            let sweep =
                if arc.ccw { end - start } else { start - end }.rem_euclid(std::f64::consts::TAU);
            // segments3 has a hard cap. Check its original curvature before
            // posting: more straight subdivisions cannot recover a lost arc.
            let half_step_sin = (sweep / (4.0 * segments.len().max(1) as f64)).sin();
            let error = ra.max(rb) * 2.0 * half_step_sin * half_step_sin + (ra - rb).abs();
            if !error.is_finite() || error > tol {
                return Err(PostError::Refused(format!(
                    "arc subdivision limit cannot meet chordTolerance {tol} mm"
                )));
            }
        }
        out.extend(segments.into_iter().map(|(_, b)| MoveRec {
            x: b.x,
            y: b.y,
            z: b.z,
            center: None,
            ..m.clone()
        }));
    }
    // The record's own end point closes the arc, bit for bit.
    match out.last_mut() {
        Some(last) => (last.x, last.y, last.z) = (m.x, m.y, m.z),
        None => out.push(MoveRec {
            center: None,
            ..m.clone()
        }),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::ArcPlane;

    fn sample_feed() -> Record {
        Record::Move(MoveRec {
            kind: MoveKind::Feed,
            x: 10.0,
            y: 5.0,
            z: -1.0,
            feed: Some(500.0),
            center: None,
            ccw: false,
            plane: ArcPlane::Xy,
            abc: None,
        })
    }

    #[test]
    fn only_a_feed_that_turns_in_a_simultaneous_section_is_a_turning_cut() {
        let go = |kind, a: f64| match sample_feed() {
            Record::Move(m) => Record::Move(MoveRec { kind, abc: Some([a, 0.0, 0.0]), ..m }),
            r => r,
        };
        let run = |mode: &str, moves: &[(MoveKind, f64)]| {
            let mut r = vec![Record::Param { name: "SectionMode".into(), value: json!(mode) }, Record::Section { begin: true }];
            r.extend(moves.iter().map(|(k, a)| go(*k, *a)));
            r.push(Record::Section { begin: false });
            turns_in_cut(&r)
        };
        use MoveKind::{Feed, Rapid};
        let sim = super::super::SectionMode::SIMULTANEOUS_5_AXIS_STR;
        assert!(run(sim, &[(Rapid, 0.0), (Feed, 0.0), (Feed, 1.0)]));
        assert!(!run(sim, &[(Rapid, 0.0), (Feed, 0.0), (Rapid, 9.0), (Feed, 9.0)]), "it turns between the cuts only");
        assert!(!run("3+2 indexed", &[(Rapid, 0.0), (Feed, 1.0)]));
        // A move with no angles holds the pose that stands; it is upright when it is the first.
        let silent = |kind| match sample_feed() {
            Record::Move(m) => Record::Move(MoveRec { kind, abc: None, ..m }),
            r => r,
        };
        let mode = || Record::Param { name: "SectionMode".into(), value: json!(sim) };
        assert!(!turns_in_cut(&[mode(), go(Rapid, 4.0), silent(Feed), go(Feed, 4.0)]));
        assert!(turns_in_cut(&[mode(), go(Rapid, 4.0), silent(Feed), go(Feed, 0.0)]));
        assert!(!turns_in_cut(&[mode(), silent(Rapid), go(Feed, 0.0)]));
        assert!(turns_in_cut(&[mode(), silent(Rapid), go(Feed, 4.0)]));
        // Steps under the threshold add up.
        assert!(run(sim, &[(Rapid, 0.0), (Feed, 0.000_08), (Feed, 0.000_16)]));
        assert!(!turns_in_cut(&[]));
    }

    #[test]
    fn bounds_refuses_non_finite_and_non_numeric_start_params() {
        let bad_values = [
            json!("abc"),
            json!("NaN"),
            json!("inf"),
            json!("-inf"),
            json!("1e999"),
            Value::Null,
            json!(true),
            json!(false),
        ];
        for param in ["StartX", "StartY", "StartZ"] {
            let want = format!("stream parameter {param} must be a finite number");
            for value in &bad_values {
                let recs = vec![
                    Record::Param { name: param.into(), value: value.clone() },
                    sample_feed(),
                ];
                let err = bounds(&recs).expect_err("malformed start param must be refused");
                assert!(
                    matches!(err, PostError::Refused(ref msg) if msg == &want),
                    "{param}={value:?}: expected {want:?}, got {err:?}"
                );
            }
        }
    }

    #[test]
    fn bounds_allows_missing_and_valid_start_params() {
        let missing = bounds(&[sample_feed()]).expect("missing start params default to nominal 0");
        assert_eq!(missing, json!({ "minX": 0.0, "maxX": 10.0, "minY": 0.0, "maxY": 5.0 }));

        let valid = bounds(&[
            Record::Param { name: "StartX".into(), value: json!(2.0) },
            Record::Param { name: "StartY".into(), value: json!(1.0) },
            Record::Param { name: "StartZ".into(), value: json!(30.0) },
            sample_feed(),
        ])
        .expect("finite start params succeed");
        assert_eq!(valid, json!({ "minX": 2.0, "maxX": 10.0, "minY": 1.0, "maxY": 5.0 }));
    }
}
