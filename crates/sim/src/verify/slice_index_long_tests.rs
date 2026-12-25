//! Tests of `slice_index`'s long list and limit (#7515): an edge that spans
//! more than `LONG_SPAN` buckets is read from the long list, the grid keeps
//! its bucket count, every answer is still `Region::contains`, and a section
//! past the index's limit reads the region itself. Our own fixtures.

use super::super::{EDGES_PER_BUCKET, IndexedSlice, LIMIT, SliceIndex};
use super::{agree, agree_with, index, region, relief_sections, steps};
use crate::geo2d::{Point2, Region};

/// A comb of `teeth` teeth 1 mm wide on a 2 mm pitch, 0.5 to 100 mm tall, on
/// a rail at Y 0 to 0.5; `top` turns it over, hanging from a rail at Y 100
/// to 100.5. A Y in the rail crosses only the rail's two end edges.
fn comb(teeth: usize, top: bool) -> Region {
    let w = 2.0 * teeth as f64;
    let mut pts = vec![(0.0, 0.0), (w, 0.0)];
    for t in (0..teeth).rev() {
        let x = 2.0 * t as f64;
        pts.extend([
            (x + 1.5, 0.5),
            (x + 1.5, 100.0),
            (x + 0.5, 100.0),
            (x + 0.5, 0.5),
        ]);
    }
    if top {
        pts = pts.into_iter().rev().map(|(x, y)| (x, 100.5 - y)).collect();
    }
    region("comb", vec![pts])
}

#[test]
fn a_rail_query_reads_no_tooth_edge() {
    for top in [false, true] {
        let c = comb(64, top);
        let ix = index("comb", &c);
        let edges = super::super::edges(&c).count();
        assert_eq!(
            ix.buckets,
            edges / EDGES_PER_BUCKET,
            "top {top}: the grid was made coarser"
        );
        assert_eq!(ix.long.len(), 128, "top {top}: every tooth edge is long");
        let y = if top { 100.25 } else { 0.25 };
        let below = ix.long.partition_point(|e| e.ylo <= y);
        let above = ix
            .tops
            .partition_point(|&k| ix.long.get(k as usize).is_some_and(|e| e.yhi > y));
        assert_eq!(
            below.min(above),
            0,
            "top {top}: {below} long edges below, {above} above"
        );
        let k = ix.bucket(y);
        let listed = ix.start.get(k + 1).zip(ix.start.get(k)).map(|(e, s)| e - s);
        assert!(
            listed.is_some_and(|n| n <= 2),
            "top {top}: the rail's bucket lists {listed:?}"
        );
        agree(&format!("comb, top {top}"), &c, &steps(-1.0, 129.0, 520));
    }
}

/// Two combs that interleave: teeth up from a bottom rail to staggered
/// heights, and teeth down from a top rail to staggered depths, each a
/// trapezoid with odd slopes. The long edges' spans overlap in every way,
/// so both prefixes of the long list hold edges that do not cross.
#[test]
fn long_edges_of_mixed_spans_read_as_region_contains() {
    let n = 32;
    let w = 4.0 * n as f64;
    let (mut up, mut down) = (vec![(0.0, -1.0), (w, -1.0)], vec![(w, 101.0), (0.0, 101.0)]);
    for t in (0..n).rev() {
        let (x, h) = (
            4.0 * t as f64,
            20.0 + (t * 37 % 79) as f64 + 0.1 * (t % 3) as f64,
        );
        up.extend([
            (x + 1.7, 0.0),
            (x + 1.3, h),
            (x + 0.4, h),
            (x + 0.1 + 0.01 * t as f64, 0.0),
        ]);
    }
    for t in 0..n {
        let (x, d) = (
            4.0 * t as f64 + 2.0,
            5.0 + (t * 53 % 71) as f64 + 0.37 * (t % 2) as f64,
        );
        down.extend([
            (x + 0.1, 100.0),
            (x + 0.4 + 0.003 * t as f64, d),
            (x + 1.3, d),
            (x + 1.7, 100.0),
        ]);
    }
    let r = region("interleaved", vec![up, down]);
    let ix = index("interleaved", &r);
    assert!(ix.long.len() > 64, "{} long edges", ix.long.len());
    // The long list ascends in `ylo`; `tops` descends in `yhi`.
    assert!(
        ix.long.windows(2).all(|w| w[0].ylo <= w[1].ylo),
        "long is not sorted by ylo"
    );
    let yhi = |k: u32| ix.long.get(k as usize).map_or(f64::NAN, |e| e.yhi);
    assert!(
        ix.tops.windows(2).all(|w| yhi(w[0]) >= yhi(w[1])),
        "tops is not sorted by yhi, greatest first"
    );
    agree("interleaved", &r, &steps(-1.0, w + 1.0, 8 * n + 4));
}

/// A section the index cannot number (here: more slots than the lowered
/// limit) keeps no index, and every query reads the region itself, so the
/// answer is still `Region::contains` and never a failed slice.
#[test]
fn a_section_past_the_index_limit_reads_the_region_itself() {
    let mut regions: Vec<(String, Region)> = relief_sections()
        .into_iter()
        .map(|(z, r)| (format!("relief at {z}"), r))
        .collect();
    regions.push(("comb".into(), comb(16, false)));
    for (tag, r) in regions {
        assert!(
            SliceIndex::new(&r).is_some_and(|ix| !ix.slots.is_empty()),
            "{tag}: no slots"
        );
        LIMIT.with(|l| l.set(0));
        let s = IndexedSlice::new(r.clone());
        LIMIT.with(|l| l.set(u32::MAX as usize));
        assert!(s.index.is_none(), "{tag}: an index past its limit was kept");
        let (lo, hi) = r
            .bounds()
            .unwrap_or((Point2::new(0.0, 0.0), Point2::new(1.0, 1.0)));
        for y in steps(lo.y - 0.5, hi.y + 0.5, 97) {
            for x in steps(lo.x - 0.5, hi.x + 0.5, 89) {
                let q = Point2::new(x, y);
                assert_eq!(s.contains(q), r.contains(q), "{tag}: ({x}, {y})");
            }
        }
        assert!(
            IndexedSlice::new(r).index.is_some(),
            "{tag}: an index at the full limit is kept"
        );
    }
}

/// One bucket over a 1,200-point ring: its edges are kept as runs, the
/// longest of 255 edges, and still read as `Region::contains`.
#[test]
fn runs_of_many_edges_read_as_region_contains() {
    let ring: Vec<(f64, f64)> = (0..1200)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / 1200.0;
            let r = 5.0 + 0.3 * (k % 5) as f64;
            (5.0 + r * a.cos(), 5.0 + r * a.sin())
        })
        .collect();
    let r = region("ring", vec![ring]);
    let Some(ix) = SliceIndex::within(&r, u32::MAX as usize, usize::MAX) else {
        panic!("ring: no index");
    };
    assert_eq!(ix.buckets, 1);
    assert!(
        ix.lens.contains(&u8::MAX),
        "no run of 255 edges: {:?}",
        ix.lens
    );
    agree_with("ring, one bucket", &r, &steps(-1.0, 11.0, 60), &ix);
}

/// A bucket that lists the last edge of one loop (point 3 of the square)
/// and then edge 4 of the next loop: a run never joins two loops.
#[test]
fn runs_never_join_two_loops() {
    let square = vec![(0.0, 0.0), (1.0, 0.0), (1.0, 10.0), (0.0, 10.0)];
    let ell = vec![
        (4.0, 6.0),
        (5.0, 6.0),
        (5.0, 8.0),
        (4.0, 9.0),
        (3.0, 8.0),
        (3.0, 1.0),
        (4.0, 1.0),
    ];
    let r = region("square and ell", vec![square, ell]);
    let Some(ix) = SliceIndex::within(&r, u32::MAX as usize, 3) else {
        panic!("square and ell: no index");
    };
    let first: Vec<(u32, u32)> = ix
        .slots
        .get(..ix.start.get(1).map_or(0, |&e| e as usize))
        .unwrap_or_default()
        .to_vec();
    assert_eq!(first, vec![(0, 1), (0, 3), (1, 4), (1, 6)], "bucket 0");
    agree_with(
        "square and ell, 3 edges a bucket",
        &r,
        &steps(-1.0, 6.0, 70),
        &ix,
    );
    agree("square and ell", &r, &steps(-1.0, 6.0, 70));
}
