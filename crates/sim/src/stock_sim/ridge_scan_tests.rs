//! #7666: the indexed ridge rest scan reads what the full loop read. Each
//! fixture is read with every segment for every point (the loop of before
//! #7666, `SegIndex::all`) and through the bucket index at several bucket
//! sizes, and compared bit for bit: each column's `walk` and `flank`, and
//! the whole `RidgeRead`. Our own fixtures: plates and a bumpy height
//! field, rasters, closed rings, XY arcs, crossing paths, segments on the
//! buckets' borders and on the box tests' edges, zero-length segments,
//! columns far from every segment, one segment, no segment.

use super::super::kernel::part_surface;
use super::super::ridge::{column_normal, reach};
use super::super::ridge_index::SegIndex;
use super::super::scan::center_segments_tagged;
use super::*;
use crate::cl::{Move, MoveKind};

/// xorshift64*: a seeded, dependency-free sequence.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A square grid of `n` x `n` cells over `side` mm, heights from `z`.
fn grid(n: usize, side: f64, z: &dyn Fn(f64, f64) -> f64) -> Vec<Triangle> {
    let s = side / n as f64;
    let p = |i: usize, j: usize| p3(s * i as f64, s * j as f64, z(s * i as f64, s * j as f64));
    let mut f = Vec::new();
    for i in 0..n {
        for j in 0..n {
            f.push(Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)));
            f.push(Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1)));
        }
    }
    f
}

fn feed(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Feed, a, b, Some(1000.0))
}

/// A serpentine raster of tool-tip moves along X over `[0, side]`, rows
/// `step` apart from `y0`, each row cut into pieces of `piece`, riding
/// `z(x, y)`.
fn raster(side: f64, y0: f64, step: f64, piece: f64, z: &dyn Fn(f64, f64) -> f64) -> Vec<Move> {
    let mut moves = Vec::new();
    let n = (side / piece).round().max(1.0) as usize;
    let mut row = 0usize;
    let mut last: Option<Point3> = None;
    while y0 + step * row as f64 <= side {
        let y = y0 + step * row as f64;
        let xs: Vec<f64> = (0..=n).map(|k| side * k as f64 / n as f64).collect();
        let xs: Vec<f64> = if row.is_multiple_of(2) { xs } else { xs.into_iter().rev().collect() };
        let pts: Vec<Point3> = xs.iter().map(|&x| p3(x, y, z(x, y))).collect();
        if let (Some(l), Some(&f)) = (last, pts.first()) {
            moves.push(feed(l, f)); // the step to the next row, joined
        }
        moves.extend(pts.windows(2).map(|w| feed(w[0], w[1])));
        last = pts.last().copied();
        row += 1;
    }
    moves
}

/// The fixture: a model, a centre path and the scan's numbers.
struct Case {
    name: &'static str,
    facets: Vec<Triangle>,
    segs: Vec<Seg>,
    arcs: Vec<Option<ScanArc>>,
    rings: Vec<u32>,
    r: f64,
    tol: f64,
    skin: f64,
}

impl Case {
    /// The centre path of tool-tip `moves` for ball `r`, by the scan's own
    /// tessellation (`envelope_scan_lift`).
    fn of_moves(name: &'static str, facets: Vec<Triangle>, moves: &[Move], r: f64, tol: f64, skin: f64) -> Case {
        let (segs, arcs, rings) = center_segments_tagged(moves, r, (tol * 0.25).max(1e-9));
        Case { name, facets, segs, arcs, rings, r, tol, skin }
    }

    /// A centre path of bare segments: no arc, no ring.
    fn of_segs(name: &'static str, facets: Vec<Triangle>, segs: Vec<Seg>, r: f64, tol: f64) -> Case {
        let n = segs.len();
        Case { name, facets, segs, arcs: vec![None; n], rings: vec![0; n], r, tol, skin: 0.0 }
    }
}

/// What the comparisons saw, so that none of them is empty.
#[derive(Default, Debug)]
struct Seen {
    columns: usize,
    two_contacts: usize,
    flanked: usize,
    rest: usize,
    scallop: usize,
    bucketed: usize,
}

fn same_read(a: &RidgeRead, b: &RidgeRead) -> bool {
    let at = |p: Option<Point2>| p.map(|p| (p.x.to_bits(), p.y.to_bits()));
    a.rest_mm.to_bits() == b.rest_mm.to_bits()
        && at(a.rest_at) == at(b.rest_at)
        && a.scallop_mm.to_bits() == b.scallop_mm.to_bits()
        && at(Some(a.scallop_at)) == at(Some(b.scallop_at))
}

/// Reads `case` by the full loop and by the index at each bucket size
/// (None: the shipped size) and asserts every reading is the same, bits
/// included.
fn agree(case: &Case, seen: &mut Seen) {
    let (r, tol, skin) = (case.r, case.tol, case.skin);
    let (mut bx0, mut by0, mut bx1, mut by1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for v in case.facets.iter().flat_map(|t| [t.a, t.b, t.c]) {
        (bx0, bx1, by0, by1) = (bx0.min(v.x), bx1.max(v.x), by0.min(v.y), by1.max(v.y));
    }
    // `envelope_scan_lift`'s lattice and floor.
    let cell = ((r - skin) * 0.125).max(1e-4).max((bx1 - bx0) / 1023.0).max((by1 - by0) / 1023.0);
    let margin = r + cell;
    let (x0, y0) = (bx0 - margin, by0 - margin);
    let nx = (((bx1 - bx0 + 2.0 * margin) / cell).ceil() as usize).max(1);
    let ny = (((by1 - by0 + 2.0 * margin) / cell).ceil() as usize).max(1);
    let part = part_surface(&case.facets, x0, y0, cell, nx, ny);
    let floor = cell * cell / (2.0 * (r - skin));
    let lat = Lattice { part: &part, x0, y0, cell, nx, ny };
    let (rr, params) = (r - skin, (r, tol, floor, skin));
    let band = rr + tol + floor;
    let reach = reach(rr, band, tol);
    let slack = cell.max(3.0 * tol);
    let access = Access::new(&case.facets, r);
    let (segs, arcs, rings) = (&case.segs[..], &case.arcs[..], &case.rings[..]);
    let g = (band + skin, reach, slack);
    // The full loop's reading of each column with surface, as `ridge_rest` reads it.
    let full = Path::new(segs, arcs, rings, |b| SegIndex::all(b.len()));
    let mut columns = Vec::new();
    for iy in 0..ny {
        for ix in 0..nx {
            let Some(&t) = part.get(ix + iy * nx).filter(|t| t.is_finite()) else {
                continue;
            };
            let p = p3(x0 + (ix as f64 + 0.5) * cell, y0 + (iy as f64 + 0.5) * cell, t);
            let n = column_normal(&part, nx, ny, ix, iy, cell);
            let q = if skin > 0.0 { super::super::scan_leave::lift(p, p3(n[0], n[1], n[2]), skin) } else { p };
            let (w, f) = (walk(q, &full, band), flank(q, n, &full, &access, g));
            seen.columns += 1;
            seen.two_contacts += usize::from(w.1 >= 2);
            seen.flanked += usize::from(f.is_some());
            columns.push((ix, iy, q, n, w, f));
        }
    }
    let (whole, ..) = ridge_rest_by(&case.facets, segs, arcs, rings, &lat, params, |b, _| SegIndex::all(b.len()));
    seen.rest += usize::from(whole.rest_mm > 0.0);
    seen.scallop += usize::from(whole.scallop_mm > 0.0);
    for size in [None, Some(reach / 3.0), Some(reach * 0.37), Some(reach * 2.5), Some(1e-3)] {
        let index = |b: &[Box2], g: &[f64]| match size {
            None => SegIndex::new(b, g),
            Some(s) => SegIndex::with_size(b, g, s),
        };
        let fast = Path::new(segs, arcs, rings, |b| index(b, &[band, reach]));
        seen.bucketed += usize::from(fast.index.bucketed());
        for &(ix, iy, q, n, w0, f0) in &columns {
            let w1 = walk(q, &fast, band);
            assert!(
                w0.0.to_bits() == w1.0.to_bits() && w0.1 == w1.1,
                "{}: walk at column {ix},{iy} (size {size:?}): full {w0:?}, indexed {w1:?}",
                case.name
            );
            let f1 = flank(q, n, &fast, &access, g);
            assert!(
                f0.map(f64::to_bits) == f1.map(f64::to_bits),
                "{}: flank at column {ix},{iy} (size {size:?}): full {f0:?}, indexed {f1:?}",
                case.name
            );
        }
        let (read, ..) = ridge_rest_by(&case.facets, segs, arcs, rings, &lat, params, index);
        assert!(same_read(&whole, &read), "{}: the RidgeRead differs at size {size:?}", case.name);
    }
}

fn plate(side: f64) -> Vec<Triangle> {
    grid(8, side, &|_, _| 0.0)
}

/// Ring moves round `(cx, cy)`: closed squares and closed circles of XY
/// arcs, at radii `from + k * step`.
fn rings(cx: f64, cy: f64, from: f64, step: f64, count: usize, arcs: bool) -> Vec<Move> {
    let mut moves = Vec::new();
    for k in 0..count {
        let a = from + step * k as f64;
        if arcs {
            let (e, w) = (p3(cx + a, cy, 0.0), p3(cx - a, cy, 0.0));
            moves.push(feed(e, w).with_arc(crate::geo2d::Point2::new(cx, cy), true));
            moves.push(feed(w, e).with_arc(crate::geo2d::Point2::new(cx, cy), true));
        } else {
            let c = [p3(cx - a, cy - a, 0.0), p3(cx + a, cy - a, 0.0), p3(cx + a, cy + a, 0.0), p3(cx - a, cy + a, 0.0)];
            for j in 0..4 {
                moves.push(feed(c[j], c[(j + 1) % 4]));
            }
        }
        if k + 1 < count {
            // The step out to the next ring: a rapid, so each ring stays closed.
            let b = from + step * (k + 1) as f64;
            let (s, t) = if arcs { (p3(cx + a, cy, 0.0), p3(cx + b, cy, 0.0)) } else { (p3(cx - a, cy - a, 0.0), p3(cx - b, cy - b, 0.0)) };
            moves.push(Move::new(MoveKind::Rapid, s, t, None));
        }
    }
    moves
}

#[test]
fn the_indexed_scan_equals_the_full_loop_bit_for_bit() {
    let mut seen = Seen::default();
    let flat = |_: f64, _: f64| 0.0;
    let bumps = |x: f64, y: f64| 0.6 * (x * 0.9).sin() * (y * 0.7).cos() + 0.3 * ((x + y) * 1.7).sin();
    let mut cases = vec![
        // Rows 0.6 apart: two contacts in the band (rest).
        Case::of_moves("raster, band", plate(12.0), &raster(12.0, 0.3, 0.6, 0.5, &flat), 1.0, 0.05, 0.0),
        // Rows 1.7 apart: past the band, flanked (scallop).
        Case::of_moves("raster, scallop", plate(12.0), &raster(12.0, 0.2, 1.7, 0.5, &flat), 1.0, 0.05, 0.0),
        Case::of_moves("closed squares", plate(12.0), &rings(6.0, 6.0, 0.7, 1.5, 4, false), 1.0, 0.05, 0.0),
        Case::of_moves("closed arc rings", plate(12.0), &rings(6.0, 6.0, 0.9, 1.6, 4, true), 1.0, 0.05, 0.0),
        Case::of_moves("bumps, skin", grid(24, 12.0, &bumps), &raster(12.0, 0.25, 1.1, 0.4, &bumps), 1.2, 0.05, 0.2),
        Case::of_moves("bumps", grid(24, 12.0, &bumps), &raster(12.0, 0.1, 1.3, 0.3, &bumps), 1.0, 0.02, 0.0),
    ];
    // A path that crosses itself: a pentagram and a figure eight of chords.
    let star: Vec<Move> = (0..=5)
        .map(|k| {
            let a = std::f64::consts::TAU * (2 * k) as f64 / 5.0;
            p3(6.0 + 4.5 * a.cos(), 6.0 + 4.5 * a.sin(), 0.0)
        })
        .collect::<Vec<_>>()
        .windows(2)
        .map(|w| feed(w[0], w[1]))
        .chain((0..=64).map(|k| k as f64 * std::f64::consts::TAU / 64.0).collect::<Vec<_>>().windows(2).map(|w| {
            let at = |t: f64| p3(6.0 + 4.0 * t.sin(), 6.0 + 2.5 * (2.0 * t).sin(), 0.0);
            feed(at(w[0]), at(w[1]))
        }))
        .collect();
    cases.push(Case::of_moves("crossing", plate(12.0), &star, 1.0, 0.05, 0.0));
    // A seeded path of feeds and XY arcs over the bumps (a climbing arc
    // piece is read by a numeric search: slow in debug, so one seed).
    {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let mut at = p3(rng.range(0.0, 12.0), rng.range(0.0, 12.0), 0.0);
        let mut moves = Vec::new();
        for _ in 0..30 {
            let q = p3(rng.range(0.0, 12.0), rng.range(0.0, 12.0), bumps(at.x, at.y));
            let m = feed(at, q);
            moves.push(if rng.next() < 0.4 { m.with_arc(crate::geo2d::Point2::new((at.x + q.x) / 2.0, (at.y + q.y) / 2.0), rng.next() < 0.5) } else { m });
            at = q;
        }
        cases.push(Case::of_moves("seeded", grid(24, 12.0, &bumps), &moves, 1.0, 0.05, 0.0));
    }
    // Dyadic numbers (r 1, tol 0, cell 1/8, floor 1/128): columns stand at
    // odd sixteenths, so segments ending at `q - reach` or `q - band` put
    // columns exactly on the box tests' edges, and on the buckets' borders
    // (the shipped bucket is `reach` = 2 wide from `x0 - 2`).
    let band = 1.0 + 1.0 / 128.0;
    let mut edge = Vec::new();
    for k in 0..6 {
        let q = 1.0625 + 0.5 * k as f64;
        for e in [q - 2.0, q - band, q + 2.0, q + band] {
            edge.push((p3(e, 1.0625, 1.0), p3(e, 6.0625, 1.0))); // along Y, its X edge at a column
            edge.push((p3(1.0625, e, 1.0), p3(6.0625, e, 1.0))); // along X
            edge.push((p3(e, e, 1.0), p3(e, e, 1.0))); // zero length
        }
    }
    cases.push(Case::of_segs("box edges and bucket borders", plate(8.0), edge, 1.0, 0.0));
    // Zero-length segments in a raster.
    let mut zero = Vec::new();
    for k in 0..12 {
        let y = 0.5 + 0.9 * k as f64;
        for j in 0..12 {
            let (a, b) = (p3(j as f64, y, 1.0), p3(j as f64 + 1.0, y, 1.0));
            zero.extend([(a, a), (a, b), (b, b)]);
        }
    }
    cases.push(Case::of_segs("zero-length", plate(12.0), zero, 1.0, 0.05));
    // A short raster in one corner of a 40 mm plate: most columns are far.
    let corner: Vec<Seg> = (0..4).map(|k| (p3(1.0, 1.0 + 1.6 * k as f64, 2.0), p3(6.0, 1.0 + 1.6 * k as f64, 2.0))).collect();
    cases.push(Case::of_segs("far columns", plate(40.0), corner, 2.0, 0.05));
    cases.push(Case::of_segs("one segment", plate(12.0), vec![(p3(3.0, 6.0, 1.0), p3(9.0, 6.5, 1.0))], 1.0, 0.05));
    cases.push(Case::of_segs("no segment", plate(12.0), Vec::new(), 1.0, 0.05));
    for case in &cases {
        agree(case, &mut seen);
    }
    // None of the comparisons is empty.
    assert!(seen.columns > 100_000 && seen.two_contacts > 1000 && seen.flanked > 1000, "{seen:?}");
    assert!(seen.rest >= 3 && seen.scallop >= 3 && seen.bucketed >= 5 * (cases.len() - 1), "{seen:?}");
}

#[test]
fn the_buckets_hold_every_segment_that_a_box_test_passes() {
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    for trial in 0..40 {
        let n = 1 + (rng.next() * 300.0) as usize;
        let boxes: Vec<Box2> = (0..n)
            .map(|_| {
                let (x, y) = (rng.range(-20.0, 20.0), rng.range(-20.0, 20.0));
                let long = if rng.next() < 0.1 { 30.0 } else { 1.5 };
                let (w, h) = if rng.next() < 0.2 { (0.0, 0.0) } else { (rng.range(0.0, long), rng.range(0.0, long)) };
                (x, x + w, y, y + h)
            })
            .collect();
        let grows = [rng.range(0.0, 2.0), rng.range(0.0, 4.0)];
        let size = [None, Some(0.01), Some(0.3), Some(7.0)][trial % 4];
        let index = size.map_or_else(|| SegIndex::new(&boxes, &grows), |s| SegIndex::with_size(&boxes, &grows, s));
        assert!(index.bucketed(), "trial {trial}: {n} boxes are bucketed");
        // Points at random, and on each box's grown edges and their neighbours.
        let mut qs: Vec<(f64, f64)> = (0..200).map(|_| (rng.range(-30.0, 30.0), rng.range(-30.0, 30.0))).collect();
        for &(x0, x1, y0, y1) in boxes.iter().take(40) {
            for g in grows {
                for x in [x0 - g, x1 + g] {
                    for y in [y0 - g, y1 + g, (y0 + y1) / 2.0] {
                        for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                            let nudge = |v: f64, d: f64| if d > 0.0 { v.next_up() } else if d < 0.0 { v.next_down() } else { v };
                            qs.push((nudge(x, dx), nudge(y, dy)));
                        }
                    }
                }
            }
        }
        for (x, y) in qs {
            let listed: Vec<usize> = index.near(p3(x, y, 0.0)).collect();
            assert!(listed.windows(2).all(|w| w[0] < w[1]), "trial {trial}: the list is in stream order, once each");
            for (i, &(x0, x1, y0, y1)) in boxes.iter().enumerate() {
                for g in grows {
                    // The readers' own box test, as `walk` and `flank` write it.
                    let fails = x < x0 - g || x > x1 + g || y < y0 - g || y > y1 + g;
                    assert!(fails || listed.binary_search(&i).is_ok(), "trial {trial}: segment {i} passes at ({x}, {y}) but is not listed");
                }
            }
        }
    }
}

#[test]
fn the_index_reads_every_segment_where_it_cannot_bucket() {
    let boxes: Vec<Box2> = (0..10).map(|k| (k as f64, k as f64 + 1.0, 0.0, 1.0)).collect();
    let every = |index: &SegIndex, q: Point3| index.near(q).eq(0..10);
    for grows in [[1.0, f64::NAN], [f64::INFINITY, 1.0], [1.0, f64::NEG_INFINITY]] {
        let index = SegIndex::new(&boxes, &grows);
        assert!(!index.bucketed() && every(&index, p3(50.0, 50.0, 0.0)), "a grow of {grows:?} reads every segment");
    }
    let mut odd = boxes.clone();
    odd[4] = (f64::NAN, 5.0, 0.0, 1.0);
    let index = SegIndex::new(&odd, &[1.0, 2.0]);
    assert!(!index.bucketed() && every(&index, p3(50.0, 50.0, 0.0)), "a NaN box reads every segment");
    odd[4] = (4.0, f64::INFINITY, 0.0, 1.0);
    assert!(!SegIndex::new(&odd, &[1.0, 2.0]).bucketed(), "an infinite box reads every segment");
    let index = SegIndex::new(&boxes, &[1.0, 2.0]);
    assert!(index.bucketed());
    for q in [p3(f64::NAN, 0.5, 0.0), p3(0.5, f64::NAN, 0.0), p3(f64::INFINITY, 0.5, 0.0), p3(0.5, f64::NEG_INFINITY, 0.0)] {
        assert!(every(&index, q), "a point {q:?} that is not finite reads every segment");
    }
    let none = SegIndex::new(&[], &[1.0, 2.0]);
    assert_eq!(none.near(p3(0.0, 0.0, 0.0)).count(), 0, "no segment, nothing listed");
}

/// The work is bounded: a 40 mm raster of 0.5 mm pieces (6,500 segments)
/// is read with each point handed at most an eighth of the segments. The
/// full loop of before #7666 hands each point all of them.
#[test]
fn the_scan_hands_each_point_few_segments() {
    let r = 1.5;
    let facets = plate(40.0);
    let case = Case::of_moves("work", facets, &raster(40.0, 0.25, 0.5, 0.5, &|_, _| 0.0), r, 0.02, 0.0);
    let n = case.segs.len() as u64;
    assert!(n > 6_000, "{n} segments");
    let cell = r * 0.125;
    let margin = r + cell;
    let nx = ((40.0 + 2.0 * margin) / cell).ceil() as usize;
    let part = part_surface(&case.facets, -margin, -margin, cell, nx, nx);
    let lat = Lattice { part: &part, x0: -margin, y0: -margin, cell, nx, ny: nx };
    let surface = part.iter().filter(|t| t.is_finite()).count() as u64;
    let params = (r, 0.02, cell * cell / (2.0 * r), 0.0);
    let (_, asked, looked) = ridge_rest_by(&case.facets, &case.segs, &case.arcs, &case.rings, &lat, params, SegIndex::new);
    assert!(asked >= surface, "every column with surface asks: {asked} of {surface}");
    assert!(
        looked <= asked * n / 8,
        "{looked} segments handed out for {asked} points ({} each) of {n} segments",
        looked / asked.max(1)
    );
}
