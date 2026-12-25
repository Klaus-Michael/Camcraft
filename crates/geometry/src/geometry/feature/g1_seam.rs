//! The G1 seam rule of [`chains`] (#2209): one smooth crease is one edge.
//!
//! Provenance: our own design notes; "a B-rep edge is the maximal
//! tangent-continuous curve between two faces" is the textbook definition,
//! approximated here on a mesh. No vendor material consulted.
//!
//! The face rule of [`chains`] joins two feature edges only when they
//! bound one planar face in common. Where a crease runs between two curved
//! surfaces (a conical chamfer above a cylindrical wall), each chord of the
//! crease has a different planar strip on both sides, so no two chords
//! share a face and the crease fell apart into chord-long pieces. This rule
//! joins two edges at a vertex when all of these hold:
//!
//! - both edges separate the SAME two welded patches
//!   ([`Features::facet_patch`]), or both are the rim of one open sheet
//!   patch, or both are a sharp crease INSIDE the same one patch (below),
//!   so a smooth seam inside one patch never joins and the edges of two
//!   unrelated surfaces never join;
//! - the vertex has exactly these two lines: real feature edges (a
//!   boundary, a non-manifold or degenerate edge, or a crease between two
//!   patches each count) and sharp creases inside one patch, so a vertex
//!   where three or more lines meet stays a corner;
//! - the directed turn is at most [`CHAIN_TANGENT_DEG`], so a real corner
//!   of the crease splits.
//!
//! A sharp crease inside one patch (#6930): on a gentle ring (a 24-sided
//! broach form with cambered sides) the corner bend is under
//! [`CREASE_DEG`] near the caps, so the weld joins all the sides into one
//! patch, while mid-height the corner bends past it and the pick shows it.
//! Its two facets are then in one patch, and it has no patch pair. Such a
//! crease is a line here only when the weld's own oriented test
//! ([`TopEdge::sharp`]) proves the bend; an unknown bend is no line, so it
//! never joins (and, being no pick either, never needs to).
//!
//! A source-face line inside one patch (#6930, with [`chains_in`]): where
//! the bend stays under [`CREASE_DEG`] all along, only the import's
//! source-face partition (#6582) makes the crease a pick. The caller then
//! lists the source faces of each pickable in-patch crease
//! ([`SourceSides`]). Such a crease is a line when its two source faces
//! differ, and two lines join only with the same patch AND the same two
//! source faces. A crease inside one source face (a smooth seam), one the
//! list misses (no pick: unknown bend, coplanar), or one of another face
//! pair never joins; a sharp one the list misses still counts as a line,
//! so it can only make a corner.
//!
//! The rule only adds joins: it moves no point and drops no edge, so the
//! joined chain keeps every original chord in order.

use super::*;

/// The two distinct welded patches a two-facet crease separates (sorted),
/// `(patch, u32::MAX)` for the rim of an open sheet (one facet), or `None`
/// for any other edge.
fn patch_pair(features: &Features, e: &TopEdge) -> Option<(u32, u32)> {
    if e.kind == EdgeKind::Boundary && e.n_facets == 1 {
        let p = *features.facet_patch.get(e.facets[0] as usize)?;
        return (p != u32::MAX).then_some((p, u32::MAX));
    }
    if e.n_facets != 2 || e.kind != EdgeKind::Crease {
        return None;
    }
    let p0 = *features.facet_patch.get(e.facets[0] as usize)?;
    let p1 = *features.facet_patch.get(e.facets[1] as usize)?;
    (p0 != p1).then_some(if p0 < p1 { (p0, p1) } else { (p1, p0) })
}

/// The source faces on both sides of one pickable crease inside one
/// welded patch (#6930), from the source-face partition of the import
/// (#6582): `faces` sorted, equal when both facets lie in one source face.
/// The caller lists each such crease that the pick shows, ascending by
/// `edge`; a list that is not strictly ascending counts as no list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceSides {
    /// Index into [`Features::edges`].
    pub edge: u32,
    pub faces: (u32, u32),
}

/// The source sides of each edge of `pickable` (ascending, as the pick
/// rule lists them) that is a two-facet crease inside one welded patch,
/// with `face_of` the source face of a facet. A facet without a source
/// face leaves its crease out (no line, so no join). The pick graph and
/// the re-import follow both build their chains on this one list.
#[must_use]
pub fn source_sides(features: &Features, pickable: &[u32], face_of: impl Fn(usize) -> Option<u32>) -> Vec<SourceSides> {
    let side = |ei: u32| -> Option<SourceSides> {
        let e = features.edges.get(ei as usize)?;
        in_patch(features, e)?;
        let (a, b) = (face_of(e.facets[0] as usize)?, face_of(e.facets[1] as usize)?);
        Some(SourceSides { edge: ei, faces: (a.min(b), a.max(b)) })
    };
    pickable.iter().filter_map(|&ei| side(ei)).collect()
}

/// The one welded patch that both facets of a two-facet crease lie in.
fn in_patch(features: &Features, e: &TopEdge) -> Option<u32> {
    if e.kind != EdgeKind::Crease || e.n_facets != 2 {
        return None;
    }
    let p0 = *features.facet_patch.get(e.facets[0] as usize)?;
    let p1 = *features.facet_patch.get(e.facets[1] as usize)?;
    (p0 == p1 && p0 != u32::MAX).then_some(p0)
}

/// The side key of a line inside one patch: the patch, and with a
/// partition the two source faces. Without a partition only a sharp crease
/// ([`TopEdge::sharp`]) has one; with a partition a listed crease has one
/// when it is sharp or separates two source faces. `None` for any other edge.
fn inner_key(features: &Features, sides: Option<&[SourceSides]>, i: u32, e: &TopEdge) -> Option<(u32, Option<(u32, u32)>)> {
    let p = in_patch(features, e)?;
    let Some(list) = sides else {
        return e.sharp.then_some((p, None));
    };
    let s = list.binary_search_by_key(&i, |s| s.edge).ok().and_then(|k| list.get(k))?.faces;
    (e.sharp || s.0 != s.1).then_some((p, Some(s)))
}

/// A line of the vertex count: an edge the pick shows - everything but a
/// crease whose two facets lie in one welded patch (a tessellation seam),
/// unless that crease is sharp or (with a partition) separates two source
/// faces. Conservative: a degenerate edge, or a sharp crease the list
/// misses, counts, so it can only block a join.
fn is_line(features: &Features, sides: Option<&[SourceSides]>, i: u32, e: &TopEdge) -> bool {
    e.kind != EdgeKind::Crease || patch_pair(features, e).is_some() || e.sharp || inner_key(features, sides, i, e).is_some()
}

/// Do `a` and `b` bound the same sides: one patch pair, or one patch with
/// the same source faces on both sides?
fn same_sides(features: &Features, sides: Option<&[SourceSides]>, (ia, a): (u32, &TopEdge), (ib, b): (u32, &TopEdge)) -> bool {
    match (patch_pair(features, a), patch_pair(features, b)) {
        (Some(pa), Some(pb)) => pa == pb,
        (None, None) => matches!((inner_key(features, sides, ia, a), inner_key(features, sides, ib, b)), (Some(x), Some(y)) if x == y),
        _ => false,
    }
}

/// The list when it is strictly ascending, else none: an unsorted list
/// could miss a line and join across a branch, so it is refused whole,
/// back to the sharp-only rule.
fn sorted(sides: Option<&[SourceSides]>) -> Option<&[SourceSides]> {
    sides.filter(|l| l.windows(2).all(|w| w[0].edge < w[1].edge))
}

/// The lines inside one patch (#6930: a sharp crease, or a listed source
/// line). The trail walk of [`chains`] takes each only along its seam
/// pairs, so a branch or a corner the seam rule refused never joins in the
/// walk through a component that other rules made.
pub(super) fn inner_lines(features: &Features, sides: Option<&[SourceSides]>) -> HashSet<u32> {
    let sides = sorted(sides);
    (0..features.edges.len())
        .filter_map(|i| u32::try_from(i).ok())
        .filter(|&i| features.edges.get(i as usize).is_some_and(|e| inner_key(features, sides, i, e).is_some()))
        .collect()
}

/// Edge pairs `(vertex, a, b)` that the G1 seam rule joins, from the
/// per-vertex incidence list [`chains`] builds. Total on any input: a
/// dangling index or an unweldable position refuses the join, never panics.
pub(super) fn seam_joins(
    features: &Features,
    sides: Option<&[SourceSides]>,
    incident: &HashMap<u32, Vec<u32>>,
    lattice: &[Pos],
) -> Vec<(u32, u32, u32)> {
    let sides = sorted(sides);
    let cos_max = CHAIN_TANGENT_DEG.to_radians().cos();
    let mut out = Vec::new();
    for (v, list) in incident {
        let mut lines = list.iter().copied().filter(|&i| features.edges.get(i as usize).is_some_and(|e| is_line(features, sides, i, e)));
        let (Some(ia), Some(ib), None) = (lines.next(), lines.next(), lines.next()) else {
            continue;
        };
        let (Some(ea), Some(eb)) = (features.edges.get(ia as usize), features.edges.get(ib as usize)) else {
            continue;
        };
        if !same_sides(features, sides, (ia, ea), (ib, eb)) {
            continue;
        }
        let pos = |i: u32| lattice.get(i as usize).copied();
        if let (Some(q), Some(pa), Some(pb)) = (pos(*v), pos(other_end(ea, *v)), pos(other_end(eb, *v)))
            && tangent_at(q, pa, pb, cos_max)
        {
            out.push((*v, ia, ib));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lattice points of the tests: a straight line along x, 1 mm a step,
    /// with point 9 off to the side (a 90 degree turn at point 1).
    fn lattice() -> Vec<Pos> {
        let mut l: Vec<Pos> = (0..4).map(|i| (i * 1_000_000, 0, 0)).collect();
        l.extend((4..9).map(|i| (0, i * 1_000_000, 0)));
        l.push((1_000_000, 1_000_000, 0));
        l
    }

    /// A two-facet crease from `a` to `b` whose facets are `f0`, `f1`.
    fn crease(a: u32, b: u32, f0: u32, f1: u32, sharp: bool) -> TopEdge {
        TopEdge { a, b, kind: EdgeKind::Crease, facets: [f0, f1, 0], n_facets: 2, sharp }
    }

    /// Features with these edges; facets 0..4 are patch 0, 4..8 patch 1.
    fn features(edges: Vec<TopEdge>) -> Features {
        Features { facet_patch: vec![0, 0, 0, 0, 1, 1, 1, 1], edges, ..Features::default() }
    }

    fn joins(f: &Features) -> Vec<(u32, u32, u32)> {
        joins_in(f, None)
    }

    fn joins_in(f: &Features, sides: Option<&[SourceSides]>) -> Vec<(u32, u32, u32)> {
        let mut incident: HashMap<u32, Vec<u32>> = HashMap::new();
        for (i, e) in f.edges.iter().enumerate() {
            incident.entry(e.a).or_default().push(i as u32);
            incident.entry(e.b).or_default().push(i as u32);
        }
        let mut out = seam_joins(f, sides, &incident, &lattice());
        out.sort_unstable();
        out
    }

    /// The source sides of edges `0..`, in order: `faces[i]` for edge `i`.
    fn sides(faces: &[(u32, u32)]) -> Vec<SourceSides> {
        faces.iter().zip(0u32..).map(|(&faces, edge)| SourceSides { edge, faces }).collect()
    }

    /// #6930: a shallow crease (no piece is sharp) that two source faces
    /// meet along, cut into two pieces inside one welded patch.
    #[test]
    fn two_shallow_source_pieces_inside_one_patch_join() {
        let f = features(vec![crease(0, 1, 0, 1, false), crease(1, 2, 2, 3, false)]);
        assert_eq!(joins_in(&f, Some(&sides(&[(3, 7), (3, 7)]))), vec![(1, 0, 1)]);
        // Without the partition the same pieces are no lines (and no picks).
        assert!(joins(&f).is_empty());
    }

    #[test]
    fn a_sharp_piece_joins_a_shallow_piece_of_the_same_source_faces() {
        // The issue's ring: the bend passes the weld limit mid-height only.
        let f = features(vec![crease(0, 1, 0, 1, true), crease(1, 2, 2, 3, false)]);
        assert_eq!(joins_in(&f, Some(&sides(&[(3, 7), (3, 7)]))), vec![(1, 0, 1)]);
    }

    #[test]
    fn a_smooth_seam_inside_one_source_face_never_joins() {
        let f = features(vec![crease(0, 1, 0, 1, false), crease(1, 2, 2, 3, false)]);
        assert!(joins_in(&f, Some(&sides(&[(3, 3), (3, 3)]))).is_empty());
        // A seam inside one source face never joins a source line either.
        assert!(joins_in(&f, Some(&sides(&[(3, 7), (3, 3)]))).is_empty());
    }

    #[test]
    fn source_pieces_of_other_source_faces_never_join() {
        let f = features(vec![crease(0, 1, 0, 1, false), crease(1, 2, 2, 3, false)]);
        assert!(joins_in(&f, Some(&sides(&[(3, 7), (3, 8)]))).is_empty());
    }

    #[test]
    fn a_third_source_line_keeps_the_vertex_a_corner() {
        let f = features(vec![crease(0, 1, 0, 1, false), crease(1, 2, 2, 3, false), crease(1, 9, 0, 2, false)]);
        assert!(joins_in(&f, Some(&sides(&[(3, 7), (3, 7), (7, 8)]))).is_empty());
        // A sharp branch the list misses still counts as a line.
        let f = features(vec![crease(0, 1, 0, 1, false), crease(1, 2, 2, 3, false), crease(1, 9, 0, 2, true)]);
        assert!(joins_in(&f, Some(&sides(&[(3, 7), (3, 7)]))).is_empty());
    }

    #[test]
    fn source_pieces_of_two_touching_solids_never_join() {
        // The same source ids, but each piece inside its own welded patch.
        let f = features(vec![crease(0, 1, 0, 1, false), crease(1, 2, 4, 5, false)]);
        assert!(joins_in(&f, Some(&sides(&[(3, 7), (3, 7)]))).is_empty());
    }

    #[test]
    fn an_unlisted_or_unsorted_source_list_never_joins_a_shallow_piece() {
        let f = features(vec![crease(0, 1, 0, 1, false), crease(1, 2, 2, 3, false)]);
        // A piece the pick does not show (unknown bend, coplanar) is not listed.
        assert!(joins_in(&f, Some(&sides(&[(3, 7)]))).is_empty());
        assert!(joins_in(&f, Some(&[])).is_empty());
        let mut l = sides(&[(3, 7), (3, 7)]);
        l.reverse();
        assert!(joins_in(&f, Some(&l)).is_empty(), "an unsorted list is no list");
        let dup = [SourceSides { edge: 0, faces: (3, 7) }, SourceSides { edge: 0, faces: (3, 7) }, SourceSides { edge: 1, faces: (3, 7) }];
        assert!(joins_in(&f, Some(&dup)).is_empty(), "a repeated edge is no list");
    }

    #[test]
    fn a_real_corner_of_a_source_line_still_splits() {
        let f = features(vec![crease(1, 0, 0, 1, false), crease(0, 4, 2, 3, false)]);
        assert!(joins_in(&f, Some(&sides(&[(3, 7), (3, 7)]))).is_empty());
    }

    #[test]
    fn two_sharp_pieces_inside_one_patch_join() {
        let f = features(vec![crease(0, 1, 0, 1, true), crease(1, 2, 2, 3, true)]);
        assert_eq!(joins(&f), vec![(1, 0, 1)]);
    }

    #[test]
    fn a_smooth_seam_inside_one_patch_never_joins() {
        let f = features(vec![crease(0, 1, 0, 1, true), crease(1, 2, 2, 3, false)]);
        assert!(joins(&f).is_empty());
        let f = features(vec![crease(0, 1, 0, 1, false), crease(1, 2, 2, 3, false)]);
        assert!(joins(&f).is_empty());
    }

    #[test]
    fn a_third_sharp_line_keeps_the_vertex_a_corner() {
        // Point 9 is off the line: a branch of one more sharp crease.
        let f = features(vec![crease(0, 1, 0, 1, true), crease(1, 2, 2, 3, true), crease(1, 9, 0, 2, true)]);
        assert!(joins(&f).is_empty());
    }

    #[test]
    fn sharp_pieces_of_two_patches_that_touch_never_join() {
        // Two solids touch at point 1: one sharp crease each, in line.
        let f = features(vec![crease(0, 1, 0, 1, true), crease(1, 2, 4, 5, true)]);
        assert!(joins(&f).is_empty());
    }

    #[test]
    fn a_sharp_piece_never_joins_a_crease_between_two_patches() {
        let f = features(vec![crease(0, 1, 0, 1, true), crease(1, 2, 2, 4, true)]);
        assert!(joins(&f).is_empty());
    }

    #[test]
    fn a_real_corner_of_a_sharp_crease_still_splits() {
        // In along x to point 0, out along y: 90 degrees.
        let f = features(vec![crease(1, 0, 0, 1, true), crease(0, 4, 2, 3, true)]);
        assert!(joins(&f).is_empty());
    }

    #[test]
    fn a_dangling_facet_or_point_refuses_without_a_panic() {
        let f = features(vec![crease(0, 1, 0, 99, true), crease(1, 2, 2, 3, true)]);
        assert!(joins(&f).is_empty());
        let f = features(vec![crease(0, 1, 0, 1, true), crease(1, 77, 2, 3, true)]);
        assert!(joins(&f).is_empty());
        let mut bad = Features { facet_patch: vec![u32::MAX; 4], ..Features::default() };
        bad.edges = vec![crease(0, 1, 0, 1, true), crease(1, 2, 2, 3, true)];
        assert!(joins(&bad).is_empty());
    }
}
