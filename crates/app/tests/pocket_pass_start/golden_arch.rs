//! #5608 / #5356: the fig8 2D Pocket goldens of `kernel_baseline` keep one
//! byte-exact file for each platform whose output differs. macOS arm64
//! tessellates the two vertical waist cylinders of `fig8.step` with
//! one-ULP libm differences (#5356), so its waist perimeters carry other
//! vertices on the same straight waist chords than x86_64 does. This pin
//! reads the two files of each such case on every platform and proves that
//! they hold the same toolpath: the same notes, the same warning kinds,
//! the same non-Feed moves, and Feed runs (one Z, one feed word) with the
//! same start and end whose vertices each lie, in order, within
//! `CHORD_TOL_UM` of the other run's feeds. A changed start point, ring
//! order, level, link, arc or feed fails here, so neither file can drift
//! alone.
//!
//! Since #7918 `ARM64_CASES` is empty: all five fig8 Pocket cases record
//! byte-identical files on x86_64 Linux and macOS arm64, so every pair
//! file went by the rule above. The pin stays in place: a case that
//! differs on arm64 again gets a pair file, and this test holds it.
//!
//! Provenance: our own test; an ordered point-to-polyline match in the
//! spirit of the discrete Frechet distance (Eiter and Mannila, 1994).

use super::kernel_baseline::{ARM64_CASES, arm64_golden, x86_64_golden};
use crate::common::cl_read::golden_text;

/// How far (µm, the dump's unit) a Feed vertex of one golden may lie from
/// the feeds of the other. The dump rounds to 1 µm, so a vertex on a chord
/// reads up to about 0.7 µm off it; 1.5 µm leaves room for that rounding
/// and is far below the operation's tolerance.
const CHORD_TOL_UM: f64 = 1.5;

/// One move line of the dump: its word, its end point and the rest of
/// the line (feed, arc centre, sweep).
#[derive(Debug, Clone, PartialEq)]
struct Mv {
    kind: String,
    p: [i64; 3],
    rest: String,
}

/// The parts of one dump that this pin compares.
#[derive(Clone)]
struct Dump {
    moves: Vec<Mv>,
    notes: Vec<String>,
    /// `; warning:` lines with the `at: <index>` field taken out.
    warnings: Vec<String>,
}

fn parse(text: &str) -> Dump {
    let mut d = Dump { moves: Vec::new(), notes: Vec::new(), warnings: Vec::new() };
    for line in text.lines() {
        if let Some(n) = line.strip_prefix("; note: ") {
            d.notes.push(n.to_string());
        } else if let Some(w) = line.strip_prefix("; warning: ") {
            d.warnings.push(without_index(w));
        } else if line.starts_with(';') || line.starts_with("START") {
            continue;
        } else {
            let words: Vec<&str> = line.split_whitespace().collect();
            assert!(words.len() >= 4, "not a move line: {line:?}");
            let num = |s: &str| s.parse::<i64>().unwrap_or_else(|e| panic!("{line:?}: {e}"));
            d.moves.push(Mv {
                kind: words[0].to_string(),
                p: [num(words[1]), num(words[2]), num(words[3])],
                rest: words[4..].join(" "),
            });
        }
    }
    d
}

/// `ShankHit { at: 4228, part: true }` -> `ShankHit { part: true }`.
fn without_index(w: &str) -> String {
    let Some(i) = w.find("at: ") else { return w.to_string() };
    let tail = &w[i + 4..];
    let digits = tail.find(|c: char| !c.is_ascii_digit()).unwrap_or(tail.len());
    let tail = &tail[digits..];
    let tail = tail.strip_prefix(", ").unwrap_or(tail);
    format!("{}{}", &w[..i], tail)
}

/// The distance (µm) from `q` to the segment `a`..`c` in XY, and how far
/// (µm) along the segment its nearest point lies.
fn project(a: [i64; 3], c: [i64; 3], q: [i64; 3]) -> (f64, f64) {
    let (ax, ay) = (a[0] as f64, a[1] as f64);
    let (dx, dy) = (c[0] as f64 - ax, c[1] as f64 - ay);
    let (qx, qy) = (q[0] as f64 - ax, q[1] as f64 - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { ((qx * dx + qy * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (((qx - t * dx).powi(2) + (qy - t * dy).powi(2)).sqrt(), t * len2.sqrt())
}

/// One piece of a dump: a move that is not a Feed, or a run of Feeds at
/// one Z with one feed word, with the point that the run starts from.
#[derive(Debug, Clone, PartialEq)]
enum Piece {
    Move(Mv),
    Run { from: [i64; 3], rest: String, pts: Vec<[i64; 3]> },
}

fn pieces(moves: &[Mv]) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut at = moves.first().map_or([0; 3], |m| m.p);
    for m in moves {
        let joins = match out.last() {
            Some(Piece::Run { rest, pts, .. }) => {
                m.kind == "Feed" && *rest == m.rest && pts.last().is_some_and(|l| l[2] == m.p[2])
            }
            _ => false,
        };
        if joins {
            if let Some(Piece::Run { pts, .. }) = out.last_mut() {
                pts.push(m.p);
            }
        } else if m.kind == "Feed" {
            out.push(Piece::Run { from: at, rest: m.rest.clone(), pts: vec![m.p] });
        } else {
            out.push(Piece::Move(m.clone()));
        }
        at = m.p;
    }
    out
}

/// Each vertex of the run `a` lies within `CHORD_TOL_UM` of the polyline
/// `b` (from `b_from`), in order: a vertex never matches an earlier
/// segment of `b`, or an earlier point of the same segment, than the
/// vertex before it.
fn follows(a: &[[i64; 3]], b_from: [i64; 3], b: &[[i64; 3]]) -> bool {
    let poly: Vec<[i64; 3]> = std::iter::once(b_from).chain(b.iter().copied()).collect();
    let (mut seg, mut along) = (0usize, 0.0f64);
    for q in a {
        let found = (seg..poly.len().saturating_sub(1)).find_map(|s| {
            let (d, t) = project(poly[s], poly[s + 1], *q);
            (d <= CHORD_TOL_UM && (s > seg || t >= along - CHORD_TOL_UM)).then_some((s, t))
        });
        let Some(at) = found else { return false };
        (seg, along) = at;
    }
    true
}

/// Two pieces are the same cut: equal moves, or runs from the same point
/// to the same point with the same feed word, each following the other.
fn same_piece(x: &Piece, a: &Piece) -> bool {
    match (x, a) {
        (Piece::Move(m), Piece::Move(n)) => m == n,
        (Piece::Run { from: fx, rest: rx, pts: px }, Piece::Run { from: fa, rest: ra, pts: pa }) => {
            fx == fa && rx == ra && px.last() == pa.last() && follows(px, *fa, pa) && follows(pa, *fx, px)
        }
        _ => false,
    }
}

/// The count of each distinct warning, sorted by text.
fn tally(warnings: &[String]) -> Vec<(String, usize)> {
    let mut t: Vec<(String, usize)> = Vec::new();
    for w in warnings {
        match t.iter_mut().find(|(k, _)| k == w) {
            Some((_, n)) => *n += 1,
            None => t.push((w.clone(), 1)),
        }
    }
    t.sort();
    t
}

/// The two dumps hold the same toolpath. `Err` names the first
/// difference.
fn compare(x: &Dump, a: &Dump) -> Result<(), String> {
    if x.notes != a.notes {
        return Err(format!("notes differ: {:?} vs {:?}", x.notes, a.notes));
    }
    let (tx, ta) = (tally(&x.warnings), tally(&a.warnings));
    let kinds = |t: &[(String, usize)]| t.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>();
    if kinds(&tx) != kinds(&ta) {
        return Err(format!("warning kinds differ: {tx:?} vs {ta:?}"));
    }
    // A warning that rides each move (a shank hit) counts each extra
    // vertex too; every other warning counts the same.
    let extra = x.moves.len().abs_diff(a.moves.len());
    for ((k, nx), (_, na)) in tx.iter().zip(&ta) {
        let ok = if k.starts_with("ShankHit") { nx.abs_diff(*na) <= extra } else { nx == na };
        if !ok {
            return Err(format!("{k}: {nx} vs {na} (moves {} vs {})", x.moves.len(), a.moves.len()));
        }
    }
    let (px, pa) = (pieces(&x.moves), pieces(&a.moves));
    if px.len() != pa.len() {
        return Err(format!("{} pieces vs {}", px.len(), pa.len()));
    }
    if let Some(i) = (0..px.len()).find(|&i| !same_piece(&px[i], &pa[i])) {
        return Err(format!("piece {i} differs: {:?} vs {:?}", px[i], pa[i]));
    }
    Ok(())
}

fn golden(name: &str) -> String {
    golden_text(name).unwrap_or_else(|e| panic!("{e}")).replace("\r\n", "\n")
}

/// #5356 pin: for each case with a macOS arm64 golden, the two goldens
/// differ (else the arm64 file is stale and goes), and they hold the same
/// toolpath.
#[test]
fn fig8_pocket_arm64_goldens_hold_the_x86_64_toolpath() {
    for case in ARM64_CASES {
        let (x86, arm) = (golden(&x86_64_golden(case)), golden(&arm64_golden(case)));
        assert_ne!(x86, arm, "{case}: the arm64 golden equals the x86_64 one; delete it and its ARM64_CASES entry");
        if let Err(e) = compare(&parse(&x86), &parse(&arm)) {
            panic!("{case}: the arm64 golden is not the x86_64 toolpath: {e}");
        }
    }
}

/// The pin rejects a real change: a Feed vertex moved 10 µm off its
/// feeds, a changed feed word, a dropped plunge and a changed note.
#[test]
fn the_arch_pin_rejects_a_changed_toolpath() {
    // The source is any fig8 Pocket golden with a plunge and straight
    // Feed vertices. waterline_auto was ARM64_CASES[0] while the pair
    // files existed; #7918 emptied the list (all cases record
    // byte-identical files on both platforms), and the pin still proves
    // the comparison rejects a changed toolpath.
    let x86 = parse(&golden(&x86_64_golden("waterline_auto")));
    assert_eq!(compare(&x86, &x86), Ok(()));
    // A Feed vertex between two long Feeds that turn less than 30 degrees:
    // 10 µm across the feed is far from both of them.
    let mv = &x86.moves;
    let len = |a: [i64; 3], b: [i64; 3]| (((b[0] - a[0]).pow(2) + (b[1] - a[1]).pow(2)) as f64).sqrt();
    let i = (mv.len() / 2..mv.len() - 1)
        .find(|&i| {
            let feeds = [i - 1, i, i + 1].iter().all(|&j| mv[j].kind == "Feed" && mv[j].p[2] == mv[i].p[2]);
            let (a, b, c) = (mv[i - 1].p, mv[i].p, mv[i + 1].p);
            let (l1, l2) = (len(a, b), len(b, c));
            let dot = ((b[0] - a[0]) * (c[0] - b[0]) + (b[1] - a[1]) * (c[1] - b[1])) as f64;
            feeds && l1 > 200.0 && l2 > 200.0 && dot > l1 * l2 * 0.866
        })
        .expect("a straight Feed vertex");
    let (a, c) = (mv[i - 1].p, mv[i + 1].p);
    let l = len(a, c);
    let mut off = x86.clone();
    off.moves[i].p[0] -= (10.0 * (c[1] - a[1]) as f64 / l).round() as i64;
    off.moves[i].p[1] += (10.0 * (c[0] - a[0]) as f64 / l).round() as i64;
    assert!(compare(&x86, &off).is_err(), "a vertex 10 um off its feeds must fail");
    let mut slow = x86.clone();
    slow.moves[i].rest = "F1".into();
    assert!(compare(&x86, &slow).is_err(), "a changed feed word must fail");
    let plunge = mv.iter().rposition(|m| m.kind == "Plunge").expect("a plunge");
    let mut short = x86.clone();
    short.moves.remove(plunge);
    assert!(compare(&x86, &short).is_err(), "a dropped plunge must fail");
    let mut noted = x86.clone();
    noted.notes.push("other".into());
    assert!(compare(&x86, &noted).is_err(), "a changed note must fail");
}

#[test]
fn runs_match_only_on_the_same_feeds_in_the_same_order() {
    let o = [0, 0, 0];
    let pts = |v: &[(i64, i64)]| v.iter().map(|&(x, y)| [x, y, 0]).collect::<Vec<_>>();
    let line = pts(&[(1000, 0)]);
    // On the feed (0 um), 1 um off it, and a duplicate: the same cut.
    let on = pts(&[(500, 0), (700, 1), (700, 1), (1000, 0)]);
    assert!(follows(&on, o, &line) && follows(&line, o, &on));
    // 10 um off the feed is another cut.
    let off = pts(&[(500, 10), (1000, 0)]);
    assert!(!follows(&off, o, &line));
    // A step back along the same feed is another cut.
    let fwd = pts(&[(300, 0), (600, 0), (1000, 0)]);
    let back = pts(&[(600, 0), (300, 0), (1000, 0)]);
    assert!(!follows(&back, o, &fwd));
    // A corner cut short is another cut.
    let corner = pts(&[(1000, 0), (1000, 1000)]);
    let short = pts(&[(1000, 1000)]);
    assert!(!follows(&corner, o, &short));
    // Pieces: one run for the feeds at one Z; a Z change starts another.
    let f = |x: i64, y: i64, z: i64| Mv { kind: "Feed".into(), p: [x, y, z], rest: "F1".into() };
    let runs = pieces(&[f(0, 0, 0), f(10, 0, 0), f(10, 0, -1)]);
    assert_eq!(runs.len(), 2, "{runs:?}");
}

#[test]
fn the_warning_index_is_taken_out() {
    assert_eq!(without_index("ShankHit { at: 4228, part: true }"), "ShankHit { part: true }");
    assert_eq!(without_index("PlungeIntoStock { at: 2 }"), "PlungeIntoStock {  }");
    assert_eq!(without_index("FluteShort { at: 4214, flute_mm: 20.0, depth_mm: 20.5 }"), "FluteShort { flute_mm: 20.0, depth_mm: 20.5 }");
}
