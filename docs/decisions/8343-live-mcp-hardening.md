## #8343 - Harden live MCP approvals, external program verification, session cap, and link challenge

**Decided:**
1. **Approval target binding (`live_approval_paths.rs`, `live_approval.rs`):** `ApprovalRequest` stores the `resolved: Vec<PathBuf>` produced by `describe` (via `resolved_targets`). `resolve` also refuses dangling symbolic links. When the caller repeats an approved call, `gate` re-resolves those targets against `window.base`, consumes the grant, and refuses if any resolved target differs from what the operator saw.
2. **External MCP binary verification (`external_trust.rs`, `external_client.rs`):** `resolve_trusted` opens the original executable (on Windows with `FILE_SHARE_READ` so write and delete sharing are denied while held), hashes it once, snapshots its metadata identity (`(dev, ino, len, ctime, ctime_nsec)` on Unix; `(file_size, creation_time, last_write_time)` on Windows), and spawns the original path so sibling assets (built-in posts, launcher helpers, DLLs) remain accessible. Immediately after spawn and before sending `initialize`, `VerifiedProgram::verify_unchanged` re-checks the path's identity and stops the child if it changed.
3. **Tokenless live session cap (`listen.rs`, `listen_limits.rs`):** Time limits and notices live in `listen_limits.rs` (`SessionLimits`), keeping `listen.rs` under 400 lines. A tokenless live session uses `effective_max_session = max_session.max(idle)` (disabled when either is zero) so a user's `--mcp-idle-timeout` is never shortened, and it yields with `End::Expired` only when another client is actually waiting to connect.
4. **Server challenge nonce (`link.rs`, `link_challenge.rs`, `listen.rs`, `link_client.rs`):** On accept, the UI link sends a fresh `RandomState`-seeded `challenge` nonce. Clients answer with `hello_line_with_challenge`, and the server checks `hello_matches_challenge` (requiring proof over `client_nonce:server_nonce` and rejecting plaintext `token` fallback and replays from other sessions). Dead legacy `hello_line` and `hello_matches` were removed from `link.rs`.

**Why:** Closes the four same-user local hardening gaps reported in #8343 without breaking programs that resolve files relative to their own executable path or cutting off active sessions when no other client waits.

**Known remaining limits:**
- **Approval write open gap (item 1):** Because tools re-open the raw path after `LiveApproval::gate` checks `resolved_targets`, a small TOCTOU window remains between the check and the file open (no OS-specific `O_NOFOLLOW` open yet).
- **Unix external binary replacement (item 2):** On Unix, keeping the opened file descriptor and comparing `(dev, ino, len, ctime, ctime_nsec)` after spawn *detects* a swap before the first request and stops the child, but does not *prevent* replacement between `open` and `execve` (whereas on Windows `FILE_SHARE_READ` prevents write and delete sharing while held). The post-spawn check catches a replacement that is still in place; swapping and restoring a parent directory before the check keeps the same inode and change time. On Windows, the open handle holds the target file itself, not a symbolic link pointing to it.

**Dropped:**
- Copying verified external binaries into a temporary directory: broke `camcraft-cli mcp` (`list_posts` could not locate sibling posts) and launcher scripts / programs with sibling DLLs.
- Unconditionally expiring active tokenless sessions at 30 minutes: cut off long-running single agents and overrode larger `--mcp-idle-timeout` values.
- Keeping plaintext `token` fallback or dead `hello_line` / `hello_matches`: bypassed server nonce replay protection.

**Cost / Change later:** Self-contained changes in `crates/app/src/mcp/`. `link::FORMAT` remains `1` and both `camcraft` window and `camcraft-cli` ship together; mismatched versions fail the handshake with a token-refused message.
