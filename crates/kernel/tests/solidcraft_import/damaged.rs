//! Deterministic container and manifest mutation cases for
//! `solidcraft_import::damaged_files_never_panic_or_hang` (#7824). Every
//! case pins either its clean refusal diagnostic or the exact reason the
//! damaged copy still imports.
//! Provenance: our own mutation cases over the sample design; ZIP layout is PKWARE APPNOTE.TXT.

use crate::sc_util::{DamagedOutcome, Parts, assert_damaged_outcomes, sample_bytes};

const BODIES_SIZE_ERR: &str = "entry 'cache/bodies.bin': 4863833 bytes, the directory says 4863832";
const BODIES_DEFLATE_ERR: &str = "entry 'cache/bodies.bin': corrupt deflate data";
const BODIES_CRC_ERR: &str = "entry 'cache/bodies.bin': CRC-32 mismatch";
const NO_EOCD_ERR: &str = "no ZIP end-of-directory record";
const MODEL_SIZE_ERR: &str = "entry 'cache/model.json': 79654 bytes, the directory says 79653";
const BAD_JSON_ERR: &str = "cache/model.json is not valid JSON";
const STALE_DOC_ERR: &str = "model cache is stale: its document digest does not match document.json";
const UNREAD_META: &str = "unread format-8 manifest string metadata";

const BYTES_OUTCOMES: [DamagedOutcome; 48] = [
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(BODIES_SIZE_ERR),
    DamagedOutcome::Refused(BODIES_SIZE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(BODIES_SIZE_ERR),
    DamagedOutcome::Refused(BODIES_SIZE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(BODIES_CRC_ERR),
    DamagedOutcome::Refused(BODIES_SIZE_ERR),
    DamagedOutcome::Refused(BODIES_SIZE_ERR),
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(BODIES_CRC_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_SIZE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(BODIES_SIZE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(MODEL_SIZE_ERR),
    DamagedOutcome::Refused(BODIES_SIZE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(BODIES_CRC_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(NO_EOCD_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_DEFLATE_ERR),
    DamagedOutcome::Refused(BODIES_SIZE_ERR),
];

const MANIFEST_OUTCOMES: [DamagedOutcome; 16] = [
    DamagedOutcome::Refused(BAD_JSON_ERR),
    DamagedOutcome::Accepted(UNREAD_META),
    DamagedOutcome::Accepted(UNREAD_META),
    DamagedOutcome::Refused(BAD_JSON_ERR),
    DamagedOutcome::Refused(STALE_DOC_ERR),
    DamagedOutcome::Refused(BAD_JSON_ERR),
    DamagedOutcome::Refused(BAD_JSON_ERR),
    DamagedOutcome::Accepted(UNREAD_META),
    DamagedOutcome::Accepted(UNREAD_META),
    DamagedOutcome::Accepted(UNREAD_META),
    DamagedOutcome::Accepted(UNREAD_META),
    DamagedOutcome::Accepted(UNREAD_META),
    DamagedOutcome::Refused(BAD_JSON_ERR),
    DamagedOutcome::Refused(BAD_JSON_ERR),
    DamagedOutcome::Refused(BAD_JSON_ERR),
    DamagedOutcome::Accepted(UNREAD_META),
];

/// xorshift64*: a fixed, reproducible stream.
fn next(s: &mut u64) -> u64 {
    *s ^= *s >> 12;
    *s ^= *s << 25;
    *s ^= *s >> 27;
    s.wrapping_mul(0x2545_f491_4f6c_dd1d)
}

pub(super) fn run_damaged_cases() {
    let original = sample_bytes();
    let parts = Parts::sample();
    let manifest = parts.get("cache/model.json");
    let mut seed = 0x1456_5c5c_1456_5c5c_u64;
    let mut cases: Vec<(String, Vec<u8>, DamagedOutcome)> = Vec::with_capacity(64);
    for (i, &want) in BYTES_OUTCOMES.iter().enumerate() {
        let mut b = original.clone();
        for _ in 0..1 + next(&mut seed) % 8 {
            let at = (next(&mut seed) % b.len() as u64) as usize;
            b[at] = next(&mut seed) as u8;
        }
        if i % 4 == 0 {
            b.truncate((next(&mut seed) % b.len() as u64) as usize);
        }
        cases.push((format!("bytes {i}"), b, want));
    }
    // Manifest text damage behind a valid container: the JSON and table paths.
    for (i, &want) in MANIFEST_OUTCOMES.iter().enumerate() {
        let mut m = manifest.clone();
        for _ in 0..1 + next(&mut seed) % 4 {
            let at = (next(&mut seed) % m.len() as u64) as usize;
            m[at] = b"0123456789[],:\"-"[(next(&mut seed) % 16) as usize];
        }
        let mut c = parts.clone();
        c.set("cache/model.json", m);
        cases.push((format!("manifest {i}"), c.build(), want));
    }
    assert_damaged_outcomes("mutations", cases, None, 8, 56);
}
