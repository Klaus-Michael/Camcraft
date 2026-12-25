//! Time limits and closure notices for one live MCP or UI-link session
//! (#567, #3873, #8343).

use std::time::Duration;

use crate::clock::Instant;

/// Time limits for one accepted client session.
#[derive(Clone, Copy, Debug)]
pub(super) struct SessionLimits {
    /// How long an authenticated/live client may stay quiet before drop.
    /// Zero disables idle expiry (and session age expiry).
    pub idle: Duration,
    /// How long an unauthenticated UI-link client may take to send hello.
    /// Zero never disables this deadline.
    pub hello: Duration,
    /// Base maximum age for a tokenless live session when another client waits.
    /// The effective limit is never shorter than `idle` (#8343).
    pub max_session: Duration,
}

impl SessionLimits {
    /// Effective cap for a tokenless live session: disabled when either
    /// `idle` or `max_session` is zero, and never shorter than the user's
    /// configured `idle` window (#8343).
    pub(super) fn effective_max_session(self) -> Duration {
        if self.idle.is_zero() || self.max_session.is_zero() {
            Duration::ZERO
        } else {
            self.max_session.max(self.idle)
        }
    }

    /// The session age once a tokenless live session has reached its
    /// effective maximum lifetime; `None` otherwise.
    pub(super) fn expired_age(self, tokenless: bool, started: Instant) -> Option<Duration> {
        if !tokenless {
            return None;
        }
        let cap = self.effective_max_session();
        if cap.is_zero() {
            return None;
        }
        let age = started.elapsed();
        (age >= cap).then_some(age)
    }

    /// How long the next read may block, or why the client must be dropped.
    pub(super) fn read_wait(self, gating: bool, active: Instant, poll: Duration) -> ReadWait {
        // Zero disables only the authenticated/live idle window, never hello.
        if !gating && self.idle.is_zero() {
            return ReadWait::Wait(poll);
        }
        let deadline = if gating { self.hello } else { self.idle };
        let quiet = active.elapsed();
        match deadline.checked_sub(quiet).filter(|d| !d.is_zero()) {
            Some(left) => ReadWait::Wait(left.min(poll).max(Duration::from_millis(1))),
            None if gating => ReadWait::HelloRefused,
            None => ReadWait::Idle(quiet),
        }
    }
}

/// Decision for the next read timeout on a session socket.
pub(super) enum ReadWait {
    Wait(Duration),
    HelloRefused,
    Idle(Duration),
}

pub(super) fn idle_notice(quiet: Duration) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","method":"notifications/message","params":{{"level":"warning","logger":"camcraft","data":"idle for {}s with no complete message - the connection is closed"}}}}"#,
        quiet.as_secs()
    )
}

pub(super) fn expired_notice(age: Duration) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","method":"notifications/message","params":{{"level":"warning","logger":"camcraft","data":"session reached {}s limit while another client waited - the connection is closed"}}}}"#,
        age.as_secs()
    )
}
