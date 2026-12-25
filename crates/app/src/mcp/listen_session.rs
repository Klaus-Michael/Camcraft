//! Per-client session loop and JSON-RPC line forwarding for `listen.rs`
//! (#183, #474, #567, #3873, #4252, #8343).

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender};
use std::time::Duration;

use crate::clock::Instant;

use super::limits::{self, ReadWait, SessionLimits};
use super::link;
use super::{is_json_rpc_line, Listener, Request, Stream, Wake, CHUNK, MAX_HELLO_LINE, MAX_LINE, POLL, WRITE_TIMEOUT};

/// How a served client's session ended, for the listener's log line.
#[derive(Debug)]
pub(super) enum End {
    /// It hung up, was refused, or the app is stopping.
    Closed,
    /// It sent no complete line for the idle window.
    Idle(Duration),
    /// A tokenless live session reached its maximum lifetime while another client waited (#8343).
    Expired(Duration),
    /// Its first line was not the UI link's hello with the token (#3751).
    Refused,
}

pub(super) struct SessionArgs<'a> {
    pub tx: &'a Sender<Request>,
    pub stop: &'a AtomicBool,
    pub wake: &'a Wake,
    pub token: Option<&'a str>,
    pub limits: SessionLimits,
}

/// One client until it hangs up, the app stops, or idle/hello expires (#567, #3873).
/// The end is sent explicitly: on Windows a child process can inherit the
/// socket, and a drop alone leaves the connection open (#4252).
pub(super) fn serve_client(
    mut stream: Stream,
    args: &SessionArgs<'_>,
    listener: Option<&Listener>,
    waiting: &mut Option<(Stream, String)>,
) -> std::io::Result<End> {
    let end = serve_session(&mut stream, args, listener, waiting);
    let _ = stream.shutdown_write();
    end
}

fn serve_session(
    stream: &mut Stream,
    args: &SessionArgs<'_>,
    listener: Option<&Listener>,
    waiting: &mut Option<(Stream, String)>,
) -> std::io::Result<End> {
    let mut gate = args.token;
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut writer = stream.try_clone()?;
    // #8343: emit a fresh server challenge nonce so client proofs cannot be replayed.
    let challenge = if gate.is_some() {
        let nonce = link::new_nonce();
        let _ = writeln!(writer, "{}", link::challenge_line(&nonce)).and_then(|()| writer.flush());
        Some(nonce)
    } else {
        None
    };
    let mut buf = Vec::new();
    let mut chunk = [0_u8; CHUNK];
    let started = Instant::now();
    let mut active = started;
    loop {
        if args.stop.load(Ordering::Relaxed) {
            return Ok(End::Closed);
        }
        let cap = if gate.is_some() { MAX_HELLO_LINE } else { MAX_LINE };
        // End an old tokenless session only when another client waits (#8343).
        if let Some(age) = args.limits.expired_age(args.token.is_none(), started)
            && let Some(listener) = listener
            && waiting.is_none()
        {
            match listener.accept() {
                // Ignore a queued client that already closed before accept() returned (#8343).
                Ok((Stream::Tcp(s), _)) if s.set_nonblocking(true).is_ok() && matches!(s.peek(&mut [0_u8; 1]), Ok(0)) => {}
                Ok(next) => {
                    *waiting = Some(next);
                    let _ = writeln!(writer, "{}", limits::expired_notice(age)).and_then(|()| writer.flush());
                    return Ok(End::Expired(age));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => tracing::warn!("mcp: accept while checking waiting client failed: {e}"),
            }
        }
        let left = match args.limits.read_wait(gate.is_some(), active, POLL) {
            ReadWait::Wait(d) => d,
            ReadWait::HelloRefused => {
                let _ = writeln!(writer, "{}", link::HELLO_REFUSED).and_then(|()| writer.flush());
                return Ok(End::Refused);
            }
            ReadWait::Idle(quiet) => {
                // Best effort: the write times out, and the client goes either way.
                let _ = writeln!(writer, "{}", limits::idle_notice(quiet)).and_then(|()| writer.flush());
                return Ok(End::Idle(quiet));
            }
        };
        stream.set_read_timeout(Some(left))?;
        // Bounded as it reads: never more than one byte past the cap.
        let room = (cap + 1).saturating_sub(buf.len()).clamp(1, CHUNK);
        let got = match chunk.get_mut(..room).map(|c| stream.read(c)) {
            Some(Ok(n)) => n,
            Some(Err(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Some(Err(e)) => return Err(e),
            None => 0,
        };
        if got == 0 {
            // End of input: a last unterminated line still counts, as
            // it does on stdio.
            if !buf.is_empty() && gate.is_none() {
                let line = std::mem::take(&mut buf);
                forward(&line, args.tx, &mut writer, args.stop, args.wake)?;
            }
            return Ok(End::Closed);
        }
        buf.extend_from_slice(chunk.get(..got).unwrap_or_default());
        // Every complete line in what arrived, in order.
        while let Some(nl) = buf.iter().position(|b| *b == b'\n') {
            let rest = buf.split_off(nl.saturating_add(1));
            let line = std::mem::replace(&mut buf, rest);
            if let Some(want) = gate.take() {
                let server_nonce = challenge.as_deref().unwrap_or("");
                let Some(proof) = link::hello_matches_challenge(&line, want, server_nonce) else {
                    let _ = writeln!(writer, "{}", link::HELLO_REFUSED).and_then(|()| writer.flush());
                    return Ok(End::Refused);
                };
                writeln!(writer, "{}", link::hello_ok(&proof))?;
                writer.flush()?;
                active = Instant::now();
                continue;
            }
            if !forward(&line, args.tx, &mut writer, args.stop, args.wake)? {
                return Ok(End::Closed);
            }
            active = Instant::now();
        }
        if buf.len() > cap {
            if gate.is_some() {
                let _ = writeln!(writer, "{}", link::HELLO_REFUSED).and_then(|()| writer.flush());
                return Ok(End::Refused);
            }
            let refusal = r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"message too long - the connection is closed"}}"#;
            writeln!(writer, "{refusal}")?;
            writer.flush()?;
            return Ok(End::Closed);
        }
    }
}

/// Hand one line to the owning thread and write its answer. `Ok(false)`
/// when the session cannot go on (the app is stopping or gone, or the
/// client is not speaking JSON-RPC).
fn forward(bytes: &[u8], tx: &Sender<Request>, writer: &mut Stream, stop: &AtomicBool, wake: &Wake) -> std::io::Result<bool> {
    if !is_json_rpc_line(bytes) {
        tracing::warn!("mcp: a client sent a line that is not JSON-RPC (an HTTP request?) - connection closed");
        let refusal = r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"not a JSON-RPC message - the connection is closed"}}"#;
        let _ = writeln!(writer, "{refusal}").and_then(|()| writer.flush());
        return Ok(false);
    }
    let line = String::from_utf8_lossy(bytes).into_owned();
    if line.trim().is_empty() {
        return Ok(true);
    }
    let (request, answer) = Request::pair(line);
    if tx.send(request).is_err() {
        tracing::info!("mcp: the app closed its end; ending the session");
        return Ok(false);
    }
    wake();
    loop {
        match answer.recv_timeout(POLL) {
            Ok(Some(reply)) => {
                writeln!(writer, "{reply}")?;
                writer.flush()?;
                return Ok(true);
            }
            Ok(None) => return Ok(true),
            Err(RecvTimeoutError::Timeout) if stop.load(Ordering::Relaxed) => return Ok(false),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                tracing::warn!("mcp: a request was dropped unanswered");
                return Ok(true);
            }
        }
    }
}
