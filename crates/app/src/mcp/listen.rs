//! The live transport (#183): a loopback-only TCP listener carrying the
//! same newline-delimited JSON-RPC `camcraft-cli mcp` speaks on stdio,
//! handing each line to the owning (UI) thread over a channel and
//! writing that thread's answer back to the client.
//! The same loop serves the UI link (#3751, [`Inbox::link`]): a local
//! socket whose first line must carry the token of its discovery file.
//! Provenance: our own std::net + std::sync::mpsc code; framing is the
//! MCP stdio transport (modelcontextprotocol.io, 2025-06-18). Clean-room.
//! The thread moves text: one client at a time; dropped clients or closed
//! channels never panic. Dropping [`Inbox`] stops and joins the thread.
//!
//! **Only JSON-RPC speaks** (#474): any non-JSON line closes the
//! connection before reaching the app. Reads are bounded to [`MAX_LINE`]
//! ([`MAX_HELLO_LINE`] before hello, #3873) and writes time out.
//! **An idle client lets go** (#567, #3873): a client idle for
//! [`IDLE_TIMEOUT`] by default ([`HELLO_TIMEOUT`] before hello) is dropped
//! so the next client can be served. A zero idle window disables only idle expiry.

use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use super::link::{self, Registration};
#[path = "listen_limits.rs"]
mod limits;
use limits::SessionLimits;
#[path = "listen_session.rs"]
mod session;
use session::{serve_client, End, SessionArgs};
use super::wire::{Listener, Stream};

/// How often a blocked wait looks at the stop flag: the bound on how
/// long dropping an [`Inbox`] can take.
const POLL: Duration = Duration::from_millis(50);

/// A line longer than this is refused and its client dropped - a client
/// that never sends a newline must not grow the app's memory forever.
const MAX_LINE: usize = 16 * 1024 * 1024;

/// A line longer than this before the UI link hello is refused (#3873).
const MAX_HELLO_LINE: usize = 4 * 1024;

/// How long a write to a client may block before the client is dropped -
/// a client that stops reading must not hold the listener.
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

/// The most one read takes off the socket before the idle deadline is
/// looked at again.
const CHUNK: usize = 8 * 1024;

/// How long a client may go without sending a complete line before it
/// is dropped so the next one can be served (#567).
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// How long an unauthenticated client may hold the UI link before
/// sending a valid hello line (#3873).
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

/// Base maximum lifetime of a tokenless live port session before yielding to
/// another waiting client (#8343). Never shorter than the configured idle window.
pub const MAX_SESSION: Duration = Duration::from_secs(30 * 60);

/// Whether a wire line may be handed to the app: JSON-RPC is always an
/// object or a batch array. An HTTP request line or header is neither.
#[must_use]
pub(crate) fn is_json_rpc_line(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .find(|b| !b.is_ascii_whitespace())
        .is_none_or(|b| *b == b'{' || *b == b'[')
}

/// The waker the listener calls after queueing a request, so an idle
/// GUI loop draws (and drains) a frame. Any thread may call it.
pub type Wake = Box<dyn Fn() + Send + 'static>;

/// One wire line from the client, waiting for the owning thread.
pub struct Request {
    line: String,
    reply: Sender<Option<String>>,
}

impl Request {
    /// An in-process request and the receiver its answer arrives on -
    /// what the listener makes per line, and what a test or an embedder
    /// hands an [`Inbox::channel`] directly.
    #[must_use]
    pub fn pair(line: impl Into<String>) -> (Self, Receiver<Option<String>>) {
        let (reply, rx) = mpsc::channel();
        (Self { line: line.into(), reply }, rx)
    }

    #[must_use]
    pub fn line(&self) -> &str {
        &self.line
    }

    /// Send the answer back (`None` for a notification). A client that
    /// went away meanwhile is logged, not an error for the caller.
    pub fn answer(self, reply: Option<String>) {
        if self.reply.send(reply).is_err() {
            tracing::info!("mcp: the client left before its answer was ready");
        }
    }
}

/// The owning thread's end: requests to answer, and (when listening on
/// a socket) the listener thread it stops and joins on drop.
pub struct Inbox {
    rx: Receiver<Request>,
    addr: Option<SocketAddr>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// The UI link's discovery file (#3751); removed after the thread ends.
    link: Option<Registration>,
}

impl Inbox {
    /// Listen on 127.0.0.1:`port` (0 picks a free port; [`Inbox::addr`]
    /// says which). Loopback only by construction: no other interface
    /// is ever bound.
    ///
    /// # Errors
    /// The bind (port in use, no permission) or the thread spawn failed.
    pub fn listen(port: u16, wake: Wake) -> std::io::Result<Self> {
        Self::listen_with_idle(port, wake, IDLE_TIMEOUT)
    }

    /// [`Inbox::listen`] with its own idle window: a client sending no
    /// complete line for `idle` is dropped (a window shorter than the
    /// poll step is read as the poll step). Zero disables idle expiry.
    /// Tests use a short window.
    ///
    /// # Errors
    /// The bind (port in use, no permission) or the thread spawn failed.
    pub fn listen_with_idle(port: u16, wake: Wake, idle: Duration) -> std::io::Result<Self> {
        let idle = if idle.is_zero() { idle } else { idle.max(POLL) };
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("camcraft-mcp".into())
            .spawn(move || {
                let limits = SessionLimits { idle, hello: HELLO_TIMEOUT, max_session: MAX_SESSION };
                let args = SessionArgs { tx: &tx, stop: &flag, wake: &wake, token: None, limits };
                accept_loop(&Listener::Tcp(listener), &args);
            })?;
        if idle.is_zero() {
            tracing::info!("mcp: listening on {addr} (idle expiry disabled)");
        } else {
            tracing::info!("mcp: listening on {addr} (an idle client is dropped after {}s)", idle.as_secs());
        }
        Ok(Self { rx, addr: Some(addr), stop, thread: Some(thread), link: None })
    }

    /// Open the UI link (#3751) in the link folder `dir`: a local socket
    /// for `camcraft-cli --ui`, found through a discovery file and gated
    /// by its token. The file goes when the inbox drops.
    ///
    /// # Errors
    /// The folder, the bind, the file or the thread spawn failed.
    pub fn link(dir: &Path, wake: Wake) -> std::io::Result<Self> {
        Self::link_with_timeouts(dir, wake, IDLE_TIMEOUT, HELLO_TIMEOUT)
    }

    /// [`Inbox::link`] with custom deadlines (#3873: tests use a short one).
    pub fn link_with_timeouts(dir: &Path, wake: Wake, idle: Duration, hello_timeout: Duration) -> std::io::Result<Self> {
        let (listener, registration, token) = link::open(dir)?;
        listener.set_nonblocking(true)?;
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("camcraft-ui-link".into())
            .spawn(move || {
                let limits = SessionLimits { idle, hello: hello_timeout, max_session: MAX_SESSION };
                let args = SessionArgs { tx: &tx, stop: &flag, wake: &wake, token: Some(&token), limits };
                accept_loop(&listener, &args);
            })?;
        tracing::info!("ui link: {} {} (camcraft-cli --ui)", registration.entry().transport, registration.entry().address);
        Ok(Self { rx, addr: None, stop, thread: Some(thread), link: Some(registration) })
    }

    /// The UI link's discovery entry, when this inbox is one.
    #[must_use]
    pub fn link_entry(&self) -> Option<&link::Entry> {
        self.link.as_ref().map(Registration::entry)
    }

    /// Keep the discovery file's project current (`--window <project>`);
    /// a no-op unless this inbox is a UI link and the project changed.
    pub fn note_project(&mut self, project: Option<&Path>) {
        if let Some(registration) = self.link.as_mut() {
            registration.note_project(project);
        }
    }

    /// An inbox with no socket: requests arrive through the returned
    /// sender. The in-process door the UI tests drive.
    #[must_use]
    pub fn channel() -> (Sender<Request>, Self) {
        let (tx, rx) = mpsc::channel();
        (tx, Self { rx, addr: None, stop: Arc::new(AtomicBool::new(false)), thread: None, link: None })
    }

    /// The next waiting request, never blocking.
    #[must_use]
    pub fn next(&self) -> Option<Request> {
        // Empty and disconnected alike: nothing to answer this frame.
        self.rx.try_recv().ok()
    }

    /// The bound address, when listening on a socket.
    #[must_use]
    pub fn addr(&self) -> Option<SocketAddr> {
        self.addr
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::warn!("mcp: the listener thread ended abnormally");
        }
    }
}

fn accept_loop(listener: &Listener, args: &SessionArgs<'_>) {
    let mut waiting: Option<(Stream, String)> = None;
    while !args.stop.load(Ordering::Relaxed) {
        let accepted = match waiting.take() {
            Some(next) => Ok(next),
            None => listener.accept(),
        };
        match accepted {
            Ok((stream, peer)) => match serve_client(stream, args, Some(listener), &mut waiting) {
                Ok(End::Closed) => tracing::info!("mcp: client {peer} left"),
                Ok(End::Idle(after)) => tracing::warn!("mcp: client {peer} dropped: idle ({:.1}s)", after.as_secs_f64()),
                Ok(End::Expired(after)) => tracing::warn!("mcp: client {peer} dropped: max session ({:.1}s)", after.as_secs_f64()),
                Ok(End::Refused) => tracing::warn!("mcp: client {peer} refused: no valid UI link token"),
                Err(e) => tracing::warn!("mcp: client {peer} dropped: {e}"),
            },
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(POLL),
            Err(e) => {
                tracing::warn!("mcp: accept failed: {e}");
                std::thread::sleep(POLL);
            }
        }
    }
}

#[cfg(test)] #[path = "listen_tests.rs"] mod tests;
