//! An exact point-location index over a sliced `Region` (#3615, #7515): a
//! Y-bucket grid over the region's own edges that answers material membership
//! with the same arithmetic, in the same order, as `Region::contains` - bit
//! for bit - while a query reads only the edges listed in the bucket of its
//! Y, and the long edges whose Y span can hold it. The even-odd (ray-crossing)
//! point-in-polygon rule, the uniform-grid broad phase and interval stabbing
//! over sorted end points are standard computational-geometry practice; no
//! HSMWorks material is used.

use crate::geo2d::{Point2, Region};

/// About this many edges share one bucket (#7515: the bucket count is a
/// cost choice only, never a verdict).
const EDGES_PER_BUCKET: usize = 4;

/// An edge that spans more buckets than this is kept once in the long list
/// instead of once in each bucket (#7515): a few long edges then neither
/// fill the grid nor make it coarser. Like the bucket count, it moves only
/// memory and time.
const LONG_SPAN: usize = 4;

/// A Y-bucket edge index over one region. An edge is `pts[i] -> pts[(i + 1)
/// % n]` of one loop, read from the region itself, so the index keeps no
/// copy of a point (#7515: the Y-slab index it replaces kept every edge, its
/// Y bounds and `usize` slab lists - 133 bytes for each edge on a relief).
/// The buckets and the long list are a broad phase only: every edge read is
/// tested with the source's exact half-open test.
pub(super) struct SliceIndex {
    /// The least `ylo` and the greatest `yhi` of the edges that can cross.
    y0: f64,
    y1: f64,
    /// Buckets per unit of Y; 0 when there is one bucket.
    scale: f64,
    buckets: usize,
    /// Bucket `k`'s runs are `slots[start[k]..start[k + 1]]`.
    start: Vec<u32>,
    /// `(loop, point)`: a run of `lens` edges of that loop from that point,
    /// each from a point to the next one of its loop.
    slots: Vec<(u32, u32)>,
    /// The number of edges in each run of `slots`, 1 to 255.
    lens: Vec<u8>,
    /// The edges that span more than [`LONG_SPAN`] buckets, each listed once,
    /// sorted by `ylo`; in no bucket.
    long: Vec<Long>,
    /// Positions in `long`, sorted by `yhi`, greatest first.
    tops: Vec<u32>,
}

/// A long edge: its slot and the source's span of it.
#[derive(Clone, Copy)]
struct Long {
    ylo: f64,
    yhi: f64,
    at: (u32, u32),
}

/// A cached slice with its index, so the cached `Region` is not scanned again
/// on every point query (M2.5 E: `surface` probes thousands of slices).
pub(super) struct IndexedSlice {
    region: Region,
    /// `None` when the region is too large for the index's `u32` numbers
    /// (#7515): every query then reads the region itself, exact and slower,
    /// so a section that slices is never read as a failed one.
    index: Option<SliceIndex>,
}

impl IndexedSlice {
    pub(super) fn new(region: Region) -> Self {
        let index = SliceIndex::new(&region);
        Self { region, index }
    }

    /// A section that is read for its loops only (#7121: law (c)'s own
    /// section of a plane in a shared slab, read once for its samples and
    /// not cached). Building an index for it cost more than its one read.
    /// A point query reads the region itself: the same answer.
    pub(super) fn unindexed(region: Region) -> Self {
        Self { region, index: None }
    }

    pub(super) fn region(&self) -> &Region {
        &self.region
    }

    /// Exactly [`Region::contains`] for the same point.
    pub(super) fn contains(&self, q: Point2) -> bool {
        match &self.index {
            Some(ix) => ix.contains(&self.region, q),
            None => {
                #[cfg(test)]
                read_edges(self.region.loops().iter().map(|l| l.points().len()).sum());
                self.region.contains(q)
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Edges that the point queries on this thread read (#7121): an index
    /// query counts the edges of its bucket and its long list, a query
    /// without an index every edge of the region. The tests read it.
    pub(super) static EDGE_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn read_edges(n: usize) {
    EDGE_READS.with(|c| c.set(c.get() + n));
}

#[cfg(test)]
thread_local! {
    /// The slot limit of the indexes built on this thread (#7515): the
    /// tests lower it to reach a section too large to number, which would
    /// need tens of GB at `u32::MAX`.
    pub(super) static LIMIT: std::cell::Cell<usize> = const { std::cell::Cell::new(u32::MAX as usize) };
}

#[cfg(not(test))]
const fn limit() -> usize {
    u32::MAX as usize
}

#[cfg(test)]
fn limit() -> usize {
    LIMIT.with(std::cell::Cell::get)
}

/// The source's half-open Y span of an edge, `[ylo, yhi)`: empty for a
/// horizontal edge and for a NaN-bounded one, which never cross.
fn span(a: Point2, b: Point2) -> (f64, f64) {
    if a.y <= b.y { (a.y, b.y) } else { (b.y, a.y) }
}

/// Every edge of `region` as the source walks it: loop `l`, point `i`, from
/// `pts[i]` to `pts[(i + 1) % n]`, with a span that can cross.
fn edges(region: &Region) -> impl Iterator<Item = (usize, usize, Point2, Point2)> + '_ {
    region.loops().iter().enumerate().flat_map(|(l, lp)| {
        let pts = lp.points();
        let n = if pts.len() < 2 { 0 } else { pts.len() };
        (0..n).filter_map(move |i| {
            let (a, b) = (*pts.get(i)?, *pts.get((i + 1) % n)?);
            let (ylo, yhi) = span(a, b);
            (ylo < yhi).then_some((l, i, a, b))
        })
    })
}

/// Whether the edge from point `i` of a loop's `pts` crosses the ray from
/// `q`: the source's half-open test and `x_at`, with the same operands in
/// the same order.
fn crosses(pts: &[Point2], i: usize, q: Point2) -> bool {
    #[cfg(test)]
    read_edges(1);
    let j = if i + 1 < pts.len() { i + 1 } else { 0 };
    let (Some(&a), Some(&b)) = (pts.get(i), pts.get(j)) else {
        return false;
    };
    let (ylo, yhi) = span(a, b);
    q.y >= ylo && q.y < yhi && q.x < a.x + (q.y - a.y) * (b.x - a.x) / (b.y - a.y)
}

/// Whether the edge at `at` extends the open run `(loop, next point,
/// length)`: the same loop, the next point, and room in the `u8` count. A
/// run of length 0 is no run.
fn continues((l, next, n): (u32, u32, u8), at: (u32, u32)) -> bool {
    n > 0 && n < u8::MAX && l == at.0 && next == at.1
}

/// [`crosses`] for a long edge.
fn long_crosses(loops: &[crate::geo2d::Loop], e: &Long, q: Point2) -> bool {
    loops
        .get(e.at.0 as usize)
        .is_some_and(|l| crosses(l.points(), e.at.1 as usize, q))
}

impl SliceIndex {
    /// The index of `region`; `None` when its slots or its loop and point
    /// numbers do not fit `u32`.
    pub(super) fn new(region: &Region) -> Option<Self> {
        Self::within(region, limit(), EDGES_PER_BUCKET)
    }

    /// [`Self::new`] with at most `limit` runs in place of `u32::MAX`, and
    /// about `per` edges to a bucket (the tests vary both).
    fn within(region: &Region, limit: usize, per: usize) -> Option<Self> {
        let (mut count, mut y0, mut y1) = (0usize, f64::INFINITY, f64::NEG_INFINITY);
        for (_, _, a, b) in edges(region) {
            let (ylo, yhi) = span(a, b);
            count += 1;
            y0 = y0.min(ylo);
            y1 = y1.max(yhi);
        }
        let buckets = (count / per.max(1)).max(1);
        let scale = buckets as f64 / (y1 - y0);
        let ok =
            buckets > 1 && y0.is_finite() && y1.is_finite() && scale.is_finite() && scale > 0.0;
        let mut index = Self {
            y0,
            y1,
            scale: if ok { scale } else { 0.0 },
            buckets: if ok { buckets } else { 1 },
            start: Vec::new(),
            slots: Vec::new(),
            lens: Vec::new(),
            long: Vec::new(),
            tops: Vec::new(),
        };
        let number = |v: usize| u32::try_from(v).ok();
        // Each bucket's runs, counted as `fill` will make them: the run
        // that each bucket has open (loop, next point, length).
        let mut runs = vec![0usize; index.buckets];
        let mut open = vec![(0u32, 0u32, 0u8); index.buckets];
        for (l, i, a, b) in edges(region) {
            let (ylo, yhi) = span(a, b);
            let at = (number(l)?, number(i)?);
            let Some(ks) = index.listed(ylo, yhi) else {
                index.long.push(Long { ylo, yhi, at });
                continue;
            };
            for k in ks {
                let (Some(o), Some(c)) = (open.get_mut(k), runs.get_mut(k)) else {
                    return None;
                };
                if continues(*o, at) {
                    *o = (o.0, o.1.wrapping_add(1), o.2 + 1);
                } else {
                    *o = (at.0, at.1.wrapping_add(1), 1);
                    *c += 1;
                }
            }
        }
        drop(open);
        let total: usize = runs.iter().sum();
        if total > limit || index.long.len() > limit {
            return None;
        }
        index.long.shrink_to_fit();
        index.long.sort_by(|a, b| a.ylo.total_cmp(&b.ylo));
        let mut tops = (0..index.long.len())
            .map(number)
            .collect::<Option<Vec<u32>>>()?;
        let top = |k: &u32| index.long.get(*k as usize).map_or(f64::NAN, |e| e.yhi);
        tops.sort_by(|a, b| top(b).total_cmp(&top(a)));
        index.tops = tops;
        index.fill(region, &runs, total, limit)?;
        Some(index)
    }

    /// The bucket of `y`, never decreasing as `y` grows: `y - y0` and the
    /// product with a positive scale are each correctly rounded, so they
    /// keep the order, and so do the floor and the clamp. An edge listed
    /// from the bucket of its `ylo` to that of its `yhi` is thus listed in
    /// the bucket of every Y of its span.
    fn bucket(&self, y: f64) -> usize {
        let t = (y - self.y0) * self.scale;
        if t.is_nan() || t <= 0.0 {
            0
        } else if t >= self.buckets as f64 {
            self.buckets - 1
        } else {
            (t as usize).min(self.buckets - 1)
        }
    }

    /// The buckets that list an edge of span `[ylo, yhi)`, or `None` for a
    /// long edge, which goes to the long list. Build and fill both ask this.
    fn listed(&self, ylo: f64, yhi: f64) -> Option<std::ops::RangeInclusive<usize>> {
        let (lo, hi) = (self.bucket(ylo), self.bucket(yhi));
        (hi.saturating_sub(lo) < LONG_SPAN).then_some(lo..=hi)
    }

    /// Lists each short edge once in every bucket of its span, in the
    /// source's order, as runs of edges that follow each other in one loop
    /// (`per` runs in each bucket, `total` in all, as `within` counted
    /// them); `None` when a slot offset passes `limit`.
    fn fill(&mut self, region: &Region, per: &[usize], total: usize, limit: usize) -> Option<()> {
        let fits = |v: usize| (v <= limit).then(|| u32::try_from(v).ok()).flatten();
        let number = |v: usize| u32::try_from(v).ok();
        let mut start = Vec::with_capacity(per.len() + 1);
        let mut at = 0usize;
        start.push(0);
        for &c in per {
            at += c;
            start.push(fits(at)?);
        }
        let mut next: Vec<usize> = start.iter().map(|&s| s as usize).collect();
        let (mut slots, mut lens) = (vec![(0u32, 0u32); total], vec![0u8; total]);
        for (l, i, a, b) in edges(region) {
            let (ylo, yhi) = span(a, b);
            let Some(ks) = self.listed(ylo, yhi) else {
                continue;
            };
            let slot = (number(l)?, number(i)?);
            for k in ks {
                let (n, s) = (next.get_mut(k)?, *start.get(k)? as usize);
                let last = n.checked_sub(1).filter(|&j| j >= s);
                let run = last.and_then(|j| Some((j, *slots.get(j)?, *lens.get(j)?)));
                match run {
                    Some((j, (rl, ri), m))
                        if continues((rl, ri.wrapping_add(u32::from(m)), m), slot) =>
                    {
                        *lens.get_mut(j)? += 1;
                    }
                    _ => {
                        *slots.get_mut(*n)? = slot;
                        *lens.get_mut(*n)? = 1;
                        *n += 1;
                    }
                }
            }
        }
        self.start = start;
        self.slots = slots;
        self.lens = lens;
        Some(())
    }

    /// The source test over the edges listed in the query's bucket and the
    /// long edges that can span its Y. Every short edge whose span holds
    /// `q.y` is listed in that bucket once. Every long edge whose span holds
    /// it has `ylo <= q.y`, a prefix of `long`, and `yhi > q.y`, a prefix of
    /// `tops`, so the shorter prefix holds it once. An edge read whose span
    /// does not hold `q.y` fails the test, so the XOR runs over exactly the
    /// source's crossing set; parity is associative.
    pub(super) fn contains(&self, region: &Region, q: Point2) -> bool {
        // The source counts no crossing for a non-finite Y, nor below the
        // least or at the greatest edge bound.
        if !(q.y.is_finite() && q.y >= self.y0 && q.y < self.y1) {
            return false;
        }
        let k = self.bucket(q.y);
        let (Some(&s), Some(&e)) = (self.start.get(k), self.start.get(k + 1)) else {
            return false;
        };
        let loops = region.loops();
        let mut inside = false;
        let runs = self.slots.get(s as usize..e as usize).unwrap_or_default();
        for (&(l, i), &n) in runs
            .iter()
            .zip(self.lens.get(s as usize..e as usize).unwrap_or_default())
        {
            if let Some(pts) = loops.get(l as usize).map(|l| l.points()) {
                for i in i as usize..i as usize + usize::from(n) {
                    inside ^= crosses(pts, i, q);
                }
            }
        }
        if self.long.is_empty() {
            return inside;
        }
        let below = self.long.partition_point(|e| e.ylo <= q.y);
        let top = |k: &u32| self.long.get(*k as usize).is_some_and(|e| e.yhi > q.y);
        let above = self.tops.partition_point(top);
        if below <= above {
            for e in self.long.get(..below).unwrap_or_default() {
                inside ^= long_crosses(loops, e, q);
            }
        } else {
            for &k in self.tops.get(..above).unwrap_or_default() {
                inside ^= self
                    .long
                    .get(k as usize)
                    .is_some_and(|e| long_crosses(loops, e, q));
            }
        }
        inside
    }
}

#[cfg(test)]
#[path = "slice_index_tests.rs"]
mod tests;
