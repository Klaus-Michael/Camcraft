//! Server-issued challenge nonce for the UI link handshake (#8343):
//! prevents replaying a captured `(nonce, token_proof)` pair in a later session.
//! Provenance: our own design over `link::token_proof` and `link::constant_time_eq`.

use serde_json::{json, Value};

use super::{constant_time_eq, token_proof, FORMAT};

/// A random 64-bit nonce for the hello handshake (seeded via `RandomState`).
#[must_use]
pub fn new_nonce() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut h = RandomState::new().build_hasher();
    h.write_u128(nanos);
    h.write_u32(std::process::id());
    format!("{:016x}", h.finish())
}

/// The server's opening challenge line with its fresh nonce (#8343).
#[must_use]
pub fn challenge_line(server_nonce: &str) -> String {
    json!({ "camcraft_link": FORMAT, "challenge": server_nonce }).to_string()
}

/// Combine a client nonce and server challenge nonce for replay-proof auth (#8343).
#[must_use]
pub fn combined_nonce(client_nonce: &str, server_nonce: &str) -> String {
    format!("{client_nonce}:{server_nonce}")
}

/// Client hello line answering a server challenge nonce (#8343).
#[must_use]
pub fn hello_line_with_challenge(token: &str, client_nonce: &str, server_nonce: &str) -> String {
    let full = combined_nonce(client_nonce, server_nonce);
    json!({
        "camcraft_link": FORMAT,
        "token_proof": token_proof(token, &full, "client"),
        "nonce": client_nonce
    }).to_string()
}

/// Validate a client hello against this session's server challenge (#8343).
/// Rejects plaintext `token` fallback and replays from other sessions.
#[must_use]
pub fn hello_matches_challenge(line: &[u8], token: &str, server_nonce: &str) -> Option<String> {
    if server_nonce.is_empty() {
        return None;
    }
    let Ok(v) = serde_json::from_slice::<Value>(line) else { return None };
    if v.get("camcraft_link").and_then(Value::as_u64) != Some(u64::from(FORMAT)) {
        return None;
    }
    let client_nonce = v.get("nonce").and_then(Value::as_str)?;
    let proof = v.get("token_proof").and_then(Value::as_str)?;
    let full = combined_nonce(client_nonce, server_nonce);
    if constant_time_eq(proof.as_bytes(), token_proof(token, &full, "client").as_bytes()) {
        return Some(token_proof(token, &full, "server"));
    }
    None
}
