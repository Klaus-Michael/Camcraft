//! #8490: keeps the text and the SHA-256 digest of each mounted post
//! script per path, so a cache hit computes no digest again ("Frame cost"
//! in crates/ui/AGENTS.md: a still frame computes nothing, the frame
//! target is under 10 ms). The text decides the key: an edit that keeps
//! the file's modified time still moves the key. The per-path compute
//! count lets the counter test pin the still-frame rule.
//! Provenance: this repo's own Frame cost rule (#2238). No vendor material.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use super::first_traverse_entry::sha256;

/// One kept script: the last text read and its digest. The compute count
/// lives in its own map ([`DIGEST_COMPUTES`]), so the text cap below can
/// clear the texts without moving a counter (#8516 review NIT).
struct Kept {
    text: String,
    digest: [u8; 32],
}

/// The cap on kept texts, the same limit `declares` uses
/// (`first_traverse_entry.rs`): a script is about 150 KB, so the map of
/// texts must not grow without bound. A clear costs one fresh digest per
/// path; correctness never depends on the cache.
const SEEN_MAX: usize = 8;

static KEPT_SCRIPTS: OnceLock<Mutex<HashMap<String, Kept>>> = OnceLock::new();

/// The per-path count of fresh digests. It holds one count per mounted
/// post path and never clears, so a text clear cannot reset the counter
/// test (#8516 review NIT).
static DIGEST_COMPUTES: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();

fn kept_scripts() -> &'static Mutex<HashMap<String, Kept>> {
    KEPT_SCRIPTS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn digest_computes() -> &'static Mutex<HashMap<String, u64>> {
    DIGEST_COMPUTES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lock() -> std::sync::MutexGuard<'static, HashMap<String, Kept>> {
    match kept_scripts().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn lock_computes() -> std::sync::MutexGuard<'static, HashMap<String, u64>> {
    match digest_computes().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Puts `entry` at `path`, clearing the map first when it is full (the
/// `declares` limit). Pure on its own map: the cap test pins it without
/// the shared state.
fn put_capped(kept: &mut HashMap<String, Kept>, path: &str, entry: Kept) {
    if kept.len() >= SEEN_MAX {
        kept.clear();
    }
    kept.insert(path.to_owned(), entry);
}

/// The digest of `text` for the post at `path`: the kept digest while the
/// text is unchanged (a cache hit computes nothing), and a fresh SHA-256
/// when it changed. The compute count moves only with a fresh digest.
pub(super) fn kept_digest(path: &str, text: &str) -> [u8; 32] {
    let mut kept = lock();
    // One filter/map chain, not a nested if: clippy collapsible_if stays
    // quiet and the cache-hit path is one expression.
    if let Some(digest) = kept.get(path).filter(|entry| entry.text == text).map(|entry| entry.digest) {
        return digest;
    }
    let digest = sha256(text.as_bytes());
    put_capped(&mut kept, path, Kept { text: text.to_owned(), digest });
    drop(kept);
    *lock_computes().entry(path.to_owned()).or_insert(0) += 1;
    digest
}

/// How many times the digest of the script at `path` was really computed
/// (#8490). A still frame computes nothing: the count does not move across
/// reads of an unchanged file. The counter test pins this ("Frame cost" in
/// crates/ui/AGENTS.md).
pub fn script_digest_computes(path: &str) -> u64 {
    lock_computes().get(path).copied().unwrap_or(0)
}

#[cfg(test)]
mod cap_tests {
    use super::{put_capped, Kept, SEEN_MAX};
    use std::collections::HashMap;

    #[test]
    fn the_text_map_clears_at_the_cap_and_keeps_no_stale_text() {
        let mut kept = HashMap::new();
        for i in 0..SEEN_MAX {
            put_capped(
                &mut kept,
                &format!("post-{i}"),
                Kept { text: format!("text-{i}"), digest: [0u8; 32] },
            );
        }
        assert_eq!(kept.len(), SEEN_MAX);
        // The 9th path fills the map: the clear drops every old text and
        // only the new entry stays.
        put_capped(&mut kept, "post-new", Kept { text: "text-new".into(), digest: [0u8; 32] });
        assert_eq!(kept.len(), 1);
        assert!(kept.contains_key("post-new"));
        assert!(!kept.contains_key("post-0"));
    }
}