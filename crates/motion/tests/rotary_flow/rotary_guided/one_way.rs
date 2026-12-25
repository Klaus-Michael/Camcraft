//! The default links of Rotary Guided stay byte-identical (#6464):
//! with the link option at its default (one way, Lift links), the
//! program is the one the #6461 kernel rode - moves, poses, feeds and
//! notes - on the suite's three link shapes: a cylinder whose guide
//! changes hand, a tapered root with held ends, and a parted bar whose
//! passes split at air.
//!
//! The digests were read off the #6461 kernel (`84e77f3e4`, and again
//! on `486509c8d` after its ridge spacing: unchanged) before the link
//! options existed, over values quantized to the CL's micron
//! lattice (`cl::lattice`), so the pins hold on every platform and a
//! change to the default program trips them, never silently.
//! #6919 moved the kernel's turn and azimuth reads off the platform
//! `libm` (`det_trig`): the tapered root's and the parted bar's
//! digests changed then, by the sign of sub-micron zeros alone (a
//! retract centre at `y = -5.4e-15` reads `-0.000000` where it read
//! `0.000000`); every quantized value is otherwise the same.
//!
//! Provenance: FNV-1a over a canonical text read, as the Rotary Flow
//! Lift digest (#5084); our own fixtures.

use camcraft_motion::cl::{Toolpath, lattice};

use super::parts::*;

/// FNV-1a over every move's kind, ends, feed, pose and C, then the
/// notes, each float on the micron lattice.
pub(super) fn digest(path: &Toolpath) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |s: &str| {
        for b in s.as_bytes().iter().chain(b"|") {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    let p = |q: camcraft_motion::geometry::Point3| format!("{:.6}|{:.6}|{:.6}", lattice(q.x), lattice(q.y), lattice(q.z));
    for m in &path.moves {
        eat(&format!("{:?}", m.kind));
        eat(&p(m.from));
        eat(&p(m.to));
        eat(&format!("{:?}", m.feed.map(lattice)));
        eat(&format!("{:?}", m.axis.map(|a| [lattice(a[0]), lattice(a[1]), lattice(a[2])])));
        eat(&format!("{:?}", m.rotary.map(lattice)));
    }
    for n in &path.notes {
        eat(n);
    }
    h
}

/// The hand-change twist of `guides` (left below 20, right above).
fn hand_change(v: f64) -> f64 {
    0.004 * (v - 20.0) * (v - 20.0)
}

#[test]
fn the_default_links_are_the_program_the_kernel_rode_before_the_options() {
    let tool = ball(4.0);
    let p = params(&tool, Some(2.0));
    let guide = curve(12.0, hand_change, 0.0, 40.0, 400);
    let a = digest(&plan(&[guide], &cylinder(), &p).expect("the hand change plans"));

    let root = body(|v, _| 6.0 + 2.0 * v / 40.0, 0.0, 40.0, 10, 64);
    let stock = body(|_, _| 9.0, -10.0, 50.0, 2, 48);
    let mut q = params(&tool, Some(2.0));
    q.stock = Some(&stock);
    q.climb = false;
    let b = digest(&plan(&[helix(8.0, 30.0, 0.0, 40.0)], &root, &q).expect("the tapered root plans"));

    let mut parted = body(|_, _| 10.0, 0.0, 15.5, 5, 64);
    parted.extend(body(|_, _| 10.0, 24.5, 40.0, 5, 64));
    let c = digest(&plan(&[helix(12.0, 80.0, 0.0, 40.0)], &parted, &params(&tool, Some(2.0))).expect("the parted bar plans"));

    assert_eq!([a, b, c], [0x73db8c652dddecae, 0x1239f63fc8f7c9d6, 0xb7e29e8801c930be], "the default program moved: [{a:#x}, {b:#x}, {c:#x}]");
}
