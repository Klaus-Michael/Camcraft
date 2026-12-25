//! #5769: the entry order of the post script that writes the program, as
//! the live first-traverse recheck reads it from the setup's mount in the
//! world (or from the script given at post time).
//!
//! A script that declares `traverseAtAxisTop = true` retracts the tool axis
//! to the top of its travel in each section, stops for the operator's
//! check of the tip height and the X/Y path, traverses X/Y at that top and
//! descends to the programmed start only in the column of the start point.
//! The programmed clearance height then governs the descent, not the X/Y
//! traverse: of the setup's steel, only what stands in that column is read
//! against it.
//!
//! Provenance: our own reading of the entry order that our own Klartext
//! post writes (`assets/posts/heidenhain-klartext.cps`, `onSection`); the
//! shop rule "never traverse through uncut stock or steel" (machine-tool
//! handbooks); SHA-256 per FIPS 180-4 (NIST Secure Hash Standard) for the
//! compile-time shipped-post digest (`#6078`). No vendor material consulted.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::fixture::FixtureBox;
use crate::machine::Machine;
use crate::tools::Tool;

/// Whether the script that writes the program makes each section's first
/// X/Y traverse at the top of the tool axis: `script` when the caller posts
/// through a given script, else the setup's mounted post.
///
/// Only a shipped post is taken at its declaration: each one that declares
/// it has a posting test of the real order. A user's own script, a post
/// that is gone, a script that does not load and one that declares nothing
/// read the strict way (the traverse at the clearance height), never
/// looser.
pub(super) fn at_axis_top(world: &World, setup: Option<&str>, script: Option<&str>) -> bool {
    with_script(world, setup, script, |text| shipped(text) && declares(text))
}

/// #5777: whether the script that writes the program indexes an A B
/// trunnion at the start of each section, so the first X/Y traverse runs
/// at the machine's safe Z and the tool comes down only in the column of
/// the start point. The shipped Haas post does so on a machine whose A
/// tilt about X carries a B platter about Z, both turning the part
/// (`trunnion()` in `assets/posts/haas.cps`): each section lifts with
/// `G53 G0 Z` to the safe Z, turns `G0 A B` (also to A0 B0 for an
/// upright setup: no section trusts where the last left the table), then
/// states X/Y at that height, then Z (`trunFor`, `xyFirst`).
///
/// Only the shipped script is taken at that order, to the byte, and only
/// while it declares `rotariesBeforeTraverse`. A user's copy, any other
/// post, any other machine, and a machine that states no safe Z (the post
/// then refuses the index) read the strict way, never looser.
pub(super) fn indexes_trunnion(world: &World, setup: Option<&str>, machine: Option<&Machine>, script: Option<&str>) -> bool {
    machine.is_some_and(ab_trunnion)
        && with_script(world, setup, script, |text| {
            shipped_in(text, SHIPPED_TRUNNION_INDEX_DIGESTS) && super::first_traverse_posed::declares_first(text)
        })
}

/// The test of `trunnion()` in the shipped Haas post, on the mounted
/// machine: rotaries named A and B, B riding on A, neither stated as not
/// turning the part, A's axis along X and B's along Z; and a stated safe
/// Z, without which the post refuses the index.
fn ab_trunnion(m: &Machine) -> bool {
    let rot = m.rotary_axes();
    let named = |n: &str| rot.iter().find(|a| a.name.eq_ignore_ascii_case(n)).copied();
    let along = |v: Option<[f64; 3]>, i: usize| {
        v.is_some_and(|d| {
            let n = d.iter().map(|c| c * c).sum::<f64>().sqrt();
            n.is_finite() && n > 0.0 && (d[i] / n).abs() >= 0.999
        })
    };
    let (Some(a), Some(b)) = (named("A"), named("B")) else {
        return false;
    };
    b.parent.as_deref().is_some_and(|p| p.eq_ignore_ascii_case("A"))
        && a.turns_part != Some(false)
        && b.turns_part != Some(false)
        && along(a.axis, 0)
        && along(b.axis, 2)
        && m.safe_retract_z.is_some_and(f64::is_finite)
}

/// `read` of the script that writes the program: `script` when the caller
/// posts through a given script, else the setup's mounted post. A post
/// that is gone or does not load reads `false`.
fn with_script(world: &World, setup: Option<&str>, script: Option<&str>, read: impl Fn(&str) -> bool) -> bool {
    match script {
        Some(text) => read(text),
        None => crate::posting::script_of(&crate::setup_mount::post_of(world, setup)).is_ok_and(|(_, text)| read(&text)),
    }
}

/// #8490: the SHA-256 digest of the text of the script that writes the
/// program, when the setup mounts a file post. The first-traverse cache and
/// the hold key carry this digest: the trust that a shipped post starts at
/// the top of the axis ([`shipped`]) reads the script text, and an edit
/// outside the app can keep the file's modified time, so no time or
/// revision is a sound key. A builtin post is interned once per process and
/// reads `None`; a file post whose script does not read digests to a fixed
/// marker, so its key moves when the file goes away or breaks.
/// The text and its digest ride a kept cache per path
/// (first_traverse_script_cache): a cache hit computes no digest
/// (#8490 review fix, the "Frame cost" rule).
pub(super) fn mounted_script_digest(world: &World, setup: Option<&str>) -> Option<[u8; 32]> {
    let post = crate::setup_mount::post_of(world, setup);
    if !matches!(post, crate::schema::PostRef::File(_)) {
        return None;
    }
    match crate::posting::script_of(&post) {
        Ok((path, text)) => Some(super::first_traverse_script_cache::kept_digest(&path, &text)),
        Err(_) => Some(UNREADABLE_SCRIPT),
    }
}

/// #8490: the fixed digest of the marker text for a mounted file post whose
/// script does not read. It keeps the cache key defined and moving with the
/// file's state.
#[allow(long_running_const_eval)]
const UNREADABLE_SCRIPT: [u8; 32] = sha256(b"camcraft 8490: the mounted post script is not readable");

/// Whether `text` matches, to the byte, the compile-time SHA-256 digest of a
/// shipped post that declares `traverseAtAxisTop = true` (`#6078`). Judging
/// against the build-time digest rather than `posting::builtin_post_text`
/// keeps `#2282` intact (no post script text is compiled into desktop
/// binaries) while refusing an in-place edit of the data-directory copy.
fn shipped(text: &str) -> bool {
    shipped_in(text, SHIPPED_AXIS_TOP_DIGESTS)
}

/// Whether `text` matches one of `digests` to the byte ([`shipped`]).
fn shipped_in(text: &str, digests: &[(&str, usize, [u8; 32])]) -> bool {
    let bytes = text.as_bytes();
    if !digests.iter().any(|(_, len, _)| *len == bytes.len()) {
        return false;
    }
    let digest = sha256(bytes);
    digests.iter().any(|(_, len, expected)| *len == bytes.len() && *expected == digest)
}

/// #5777: each shipped post whose posting tests pin the trunnion index at
/// every section start ([`indexes_trunnion`]), by registry name, byte
/// length and compile-time SHA-256 digest.
#[allow(long_running_const_eval)]
const SHIPPED_TRUNNION_INDEX_DIGESTS: &[(&str, usize, [u8; 32])] =
    &[compiled_post_digest("Haas", include_bytes!("../../../../assets/posts/haas.cps"))];

/// Each shipped post that declares `traverseAtAxisTop = true`, pinned by its
/// registry name, byte length, and compile-time SHA-256 digest (`#6078`).
/// Adding a second declaring post requires adding it here together with its
/// posting test of the real entry order (`docs/decisions/5769-live-first-traverse-recheck.md`).
/// Pinned against every post in `posting::BUILTINS` by unit test.
#[allow(long_running_const_eval)]
const SHIPPED_AXIS_TOP_DIGESTS: &[(&str, usize, [u8; 32])] =
    &[compiled_post_digest("Heidenhain Klartext", include_bytes!("../../../../assets/posts/heidenhain-klartext.cps"))];

const fn compiled_post_digest(name: &'static str, bytes: &[u8]) -> (&'static str, usize, [u8; 32]) {
    (name, bytes.len(), sha256(bytes))
}

const SHA256_H0: [u32; 8] =
    [0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a, 0x510e_527f, 0x9b05_688c, 0x1f83_d9ab, 0x5be0_cd19];

const SHA256_K: [u32; 64] = [
    0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4, 0xab1c_5ed5,
    0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe, 0x9bdc_06a7, 0xc19b_f174,
    0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f, 0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da,
    0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7, 0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967,
    0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc, 0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85,
    0xa2bf_e8a1, 0xa81a_664b, 0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070,
    0x19a4_c116, 0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
    0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7, 0xc671_78f2,
];

const fn sha256_compress(mut h: [u32; 8], bytes: &[u8], off: usize) -> [u32; 8] {
    let mut w = [0u32; 64];
    let mut i = 0;
    while i < 16 {
        let j = off + i * 4;
        w[i] = u32::from_be_bytes([bytes[j], bytes[j + 1], bytes[j + 2], bytes[j + 3]]);
        i += 1;
    }
    while i < 64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        i += 1;
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
    let mut r = 0;
    while r < 64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(SHA256_K[r]).wrapping_add(w[r]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
        r += 1;
    }
    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
    h[5] = h[5].wrapping_add(f);
    h[6] = h[6].wrapping_add(g);
    h[7] = h[7].wrapping_add(hh);
    h
}

/// FIPS 180-4 SHA-256, evaluated at compile time for the shipped posts and at
/// post time for the script being checked.
pub(super) const fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut h = SHA256_H0;
    let full = bytes.len() / 64;
    let mut blk = 0;
    while blk < full {
        h = sha256_compress(h, bytes, blk * 64);
        blk += 1;
    }
    let rem_start = full * 64;
    let rem = bytes.len() - rem_start;
    let mut tail = [0u8; 64];
    let mut k = 0;
    while k < rem {
        tail[k] = bytes[rem_start + k];
        k += 1;
    }
    tail[rem] = 0x80;
    if rem >= 56 {
        h = sha256_compress(h, &tail, 0);
        tail = [0u8; 64];
    }
    let bits = (bytes.len() as u64).wrapping_mul(8).to_be_bytes();
    let mut b = 0;
    while b < 8 {
        tail[56 + b] = bits[b];
        b += 1;
    }
    h = sha256_compress(h, &tail, 0);
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < 8 {
        let word = h[i].to_be_bytes();
        out[i * 4] = word[0];
        out[i * 4 + 1] = word[1];
        out[i * 4 + 2] = word[2];
        out[i * 4 + 3] = word[3];
        i += 1;
    }
    out
}

/// The most script texts [`declares`] keeps.
const SEEN_MAX: usize = 8;

/// The declaration of one script text, loaded once per text (a script
/// load runs the whole script). Keyed by the text itself: a hash that
/// collides must never lend one script the declaration of another.
fn declares(text: &str) -> bool {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Mutex::default);
    if let Some(v) = seen.lock().ok().and_then(|m| m.get(text).copied()) {
        return v;
    }
    let v = crate::post::dialect::traverses_at_axis_top(text).unwrap_or(false);
    if let Ok(mut m) = seen.lock() {
        if m.len() >= SEEN_MAX {
            m.clear();
        }
        m.insert(text.to_owned(), v);
    }
    v
}

/// The steel that the descent of an axis-top entry can meet: each box
/// whose X/Y footprint, grown by the largest radius of the tool, its shank
/// and its holder, holds the path's start. `names` stay beside their
/// boxes. A start or a radius that is not finite keeps every box (the
/// strict reading).
pub(super) fn in_start_column(path: &Toolpath, tool: &Tool, fixtures: &[FixtureBox], names: &[String]) -> (Vec<String>, Vec<FixtureBox>) {
    let widths = [tool.diameter, tool.shank_d, tool.holder_d];
    let r = if widths.iter().all(|d| d.is_finite()) { widths.iter().fold(0.0_f64, |a, d| a.max(d * 0.5)) } else { f64::INFINITY };
    let start = path.start().filter(|p| p.x.is_finite() && p.y.is_finite());
    let inside = |b: &FixtureBox| match start {
        Some(p) if r.is_finite() => p.x >= b.min.x - r && p.x <= b.max.x + r && p.y >= b.min.y - r && p.y <= b.max.y + r,
        _ => true,
    };
    let finite = |b: &FixtureBox| [b.min.x, b.max.x, b.min.y, b.max.y].iter().all(|v| v.is_finite());
    fixtures
        .iter()
        .enumerate()
        .filter(|(_, b)| !finite(b) || inside(b))
        .map(|(i, b)| (names.get(i).cloned().unwrap_or_default(), *b))
        .unzip()
}

#[cfg(test)]
mod tests {
    use super::{sha256, shipped, shipped_in, SHIPPED_AXIS_TOP_DIGESTS, SHIPPED_TRUNNION_INDEX_DIGESTS};
    use std::collections::HashSet;
    use std::path::Path;

    fn hex(bytes: [u8; 32]) -> String {
        let mut s = String::with_capacity(64);
        for b in bytes {
            use std::fmt::Write;
            let _ = write!(&mut s, "{b:02x}");
        }
        s
    }

    #[test]
    fn sha256_matches_fips_180_4_vectors() {
        let cases = [
            ("", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
            ("abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
            (
                "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
            (
                "abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu",
                "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(hex(sha256(input.as_bytes())), expected, "input len {}", input.len());
        }
    }

    /// #5777: each listed trunnion-indexing post is a shipped post whose
    /// file matches its digest and declares `rotariesBeforeTraverse`; an
    /// edited copy of it does not match.
    #[test]
    fn every_shipped_trunnion_index_post_matches_its_compiled_digest() {
        let posts_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts");
        for (name, _, _) in SHIPPED_TRUNNION_INDEX_DIGESTS {
            let file = crate::posting::BUILTINS.iter().find(|(b, _)| b == name).map(|(_, f)| f.0);
            let file = file.unwrap_or_else(|| panic!("{name} is not in BUILTINS"));
            let disk = std::fs::read_to_string(posts_dir.join(file)).unwrap_or_else(|e| panic!("read {file}: {e}"));
            assert!(shipped_in(&disk, SHIPPED_TRUNNION_INDEX_DIGESTS), "{name}: the shipped text matches its digest");
            assert!(crate::post::dialect::turns_rotaries_first(&disk).unwrap_or(false), "{name} declares rotariesBeforeTraverse");
            assert!(!shipped_in(&format!("{disk}\n"), SHIPPED_TRUNNION_INDEX_DIGESTS), "{name}: an edited copy does not match");
        }
    }

    #[test]
    fn every_shipped_axis_top_post_matches_its_compiled_digest() {
        let posts_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts");
        let names: Vec<&str> = SHIPPED_AXIS_TOP_DIGESTS.iter().map(|(n, _, _)| *n).collect();
        let unique: HashSet<&str> = names.iter().copied().collect();
        assert_eq!(unique.len(), names.len(), "duplicate entries in SHIPPED_AXIS_TOP_DIGESTS");

        for (name, file) in crate::posting::BUILTINS {
            let disk = std::fs::read_to_string(posts_dir.join(file.0))
                .unwrap_or_else(|e| panic!("read {}: {e}", file.0));
            let declares = crate::post::dialect::traverses_at_axis_top(&disk)
                .unwrap_or_else(|e| panic!("parse {}: {e}", file.0));
            let listed = unique.contains(name);
            assert_eq!(
                listed, declares,
                "{name} ({}): traverses_at_axis_top={declares} but listed={listed}",
                file.0
            );
            if listed {
                assert!(shipped(&disk), "{name}: exact shipped text must match compiled-in digest");
                let longer = format!("{disk}\n");
                assert!(!shipped(&longer), "{name}: length-changed copy must not match");
                let mut same_len = disk.into_bytes();
                let last = same_len.len().saturating_sub(1);
                same_len[last] = if same_len[last] == b' ' { b'\n' } else { b' ' };
                let same_len = String::from_utf8(same_len).expect("valid ASCII tail flip");
                assert!(!shipped(&same_len), "{name}: same-length single-byte edit must not match");
            }
        }
        for name in unique {
            assert!(
                crate::posting::BUILTINS.iter().any(|(b, _)| *b == name),
                "{name} in SHIPPED_AXIS_TOP_DIGESTS is not in BUILTINS"
            );
        }
    }
}
