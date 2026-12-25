//! A fresh temporary NC path for the rotary verdict's posts. Split out
//! of `rotary_verify.rs` (#7472, the 400-line law).
//! Provenance: our own test helper.

pub(super) fn tmp_nc(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("camcraft-rotary-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}
