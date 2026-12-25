//! The canonical-rotation pin of `canon_ring` (#2238): Booth's scan answers
//! what a walk of all 2n rotations and mirrors answers, on every short ring.
//! Split out of `stitch.rs` with the file-size rule (root `AGENTS.md`,
//! "Code shape": no source file grows past about 400 lines). The walk
//! itself stays there.
//!
//! Provenance: our own test over our own ring canon; no vendor material.

use super::canon_ring;

fn reference(ring: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let n = ring.len();
    if n == 0 {
        return Vec::new();
    }
    let mut best = None;
    for start in 0..n {
        for step in [1, n - 1] {
            let walk: Vec<_> = (0..n).map(|k| ring[(start + k * step) % n]).collect();
            if best.as_ref().is_none_or(|old| walk < *old) {
                best = Some(walk);
            }
        }
    }
    best.unwrap_or_default()
}

#[test]
fn linear_canonical_ring_matches_all_short_rotations_and_mirrors() {
    assert_eq!(canon_ring(&[]), Vec::new());
    for len in 1..=7u32 {
        for mut code in 0..3usize.pow(len) {
            let ring: Vec<_> = (0..len)
                .map(|_| {
                    let digit = code % 3;
                    code /= 3;
                    (digit as i64, 0)
                })
                .collect();
            assert_eq!(canon_ring(&ring), reference(&ring), "{ring:?}");
        }
    }
}
