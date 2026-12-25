//! An opt-in stdio client for an external MCP server (#3812): handshake,
//! `tools/list` and `tools/call`, each under a time limit and a cancel flag.
//! Provenance: the public MCP specification, revision 2025-06-18 (Lifecycle,
//! Transports, Cancellation, Ping, Tools) over JSON-RPC 2.0; no MCP SDK.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::external_child::ServerProcess;
#[path = "external_trust.rs"]
mod external_trust;
pub use external_trust::Reach;
use super::external_tools::{self, ExternalTool};
use super::METHOD_NOT_FOUND;
use crate::prefs::ExternalMcpServer;

/// The one protocol revision this client speaks.
pub const PROTOCOL: &str = "2025-06-18";
/// How often a wait looks at the cancel flag.
const POLL: Duration = Duration::from_millis(25);
/// The most `tools/list` pages that one listing reads.
const MAX_PAGES: usize = 32;
/// The most tools that one server may list.
const MAX_TOOLS: usize = 1024;

/// The limits of one session.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub handshake: Duration,
    /// Each request after the handshake.
    pub call: Duration,
    /// How long the child may take to end after its input closes.
    pub shutdown: Duration,
    /// The longest line that the server may send, in bytes.
    pub max_line: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            handshake: Duration::from_secs(10),
            call: Duration::from_secs(60),
            shutdown: Duration::from_millis(500),
            max_line: super::MAX_LINE_BYTES,
        }
    }
}

/// Why a request has no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClientError {
    #[error("the external MCP server '{0}' is not enabled")]
    Disabled(String),
    /// The caller asked for something that is never sent.
    #[error("{0}")]
    Refused(String),
    /// The session has ended. A new `connect` is the way back.
    #[error("the external MCP server is closed: {0}")]
    Closed(String),
    /// The answer breaks the protocol; the session goes on.
    #[error("the external MCP server sent a bad answer: {0}")]
    BadAnswer(String),
    #[error("the external MCP server did not answer {0} in time")]
    Timeout(&'static str),
    #[error("{0} was cancelled")]
    Cancelled(&'static str),
    #[error("the external MCP server refused: {message} ({code})")]
    Rpc { code: i64, message: String },
}

/// A `tools/list` result: the tools on offer, and a note for each refused.
#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    pub tools: Vec<ExternalTool>,
    pub refused: Vec<String>,
}

/// One session with one server. Dropping it stops the server.
pub struct ExternalClient {
    server_id: String,
    process: Option<ServerProcess>,
    /// Open handle guard on the verified executable (#8343); dropped after `process` ends.
    _program: Option<external_trust::VerifiedProgram>,
    /// Why `process` is gone.
    ended: String,
    limits: Limits,
    last_id: u64,
    tools: Vec<ExternalTool>,
    /// The entry's switches, checked again before each request (#5179).
    allow_cloud_data: bool,
    allow_read_only_auto: bool,
}

impl ExternalClient {
    /// Start an enabled server and shake hands. It starts only when `reach`
    /// permits it and its program is the file the person trusted. On an
    /// error the child is stopped before this returns.
    pub fn connect(
        server: &ExternalMcpServer,
        reach: &Reach,
        limits: Limits,
        cancel: &AtomicBool,
    ) -> Result<Self, ClientError> {
        server.check().map_err(ClientError::Refused)?;
        if !server.enabled {
            return Err(ClientError::Disabled(server.id.clone()));
        }
        external_trust::admit_turn(server.allow_cloud_data, reach).map_err(ClientError::Refused)?;
        let trusted = external_trust::resolve_trusted(server).map_err(ClientError::Refused)?;
        let program = trusted.path().to_str().ok_or_else(|| ClientError::Refused(format!(
            "the program of '{}' has a path that is not UTF-8", server.id
        )))?;
        let process = ServerProcess::spawn(program, &server.args, &server.pass_env, limits.max_line, limits.shutdown)
            .map_err(ClientError::Closed)?;
        // Confirm the path still resolves to the hashed file before sending any request (#8343).
        if let Err(why) = trusted.verify_unchanged() {
            drop(process);
            return Err(ClientError::Refused(why));
        }
        let mut client = Self {
            server_id: server.id.clone(),
            process: Some(process),
            _program: Some(trusted),
            ended: String::new(),
            limits,
            last_id: 0,
            tools: Vec::new(),
            allow_cloud_data: server.allow_cloud_data,
            allow_read_only_auto: server.allow_read_only_auto,
        };
        let hello = client.request(
            "initialize",
            json!({
                "protocolVersion": PROTOCOL,
                "capabilities": {},
                "clientInfo": { "name": "camcraft", "version": env!("CARGO_PKG_VERSION") },
            }),
            limits.handshake,
            cancel,
        )?;
        if hello["protocolVersion"].as_str() != Some(PROTOCOL) {
            return Err(client.close(format!("it does not speak MCP {PROTOCOL}")));
        }
        if !hello["capabilities"]["tools"].is_object() {
            return Err(client.close("it offers no tools".into()));
        }
        client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))?;
        Ok(client)
    }

    /// The time limit of each request from now on.
    pub fn set_call_limit(&mut self, limit: Duration) {
        self.limits.call = limit;
    }

    /// Every page of `tools/list`, under the namespaced names, when `reach`
    /// permits this server.
    pub fn list_tools(&mut self, reach: &Reach, cancel: &AtomicBool) -> Result<Listing, ClientError> {
        external_trust::admit_turn(self.allow_cloud_data, reach).map_err(ClientError::Refused)?;
        let mut rows = Vec::new();
        let mut params = json!({});
        for _ in 0..MAX_PAGES {
            let mut page = self.request("tools/list", params, self.limits.call, cancel)?;
            let Value::Array(more) = page["tools"].take() else {
                return Err(ClientError::BadAnswer("tools/list has no list of tools".into()));
            };
            rows.extend(more);
            if rows.len() > MAX_TOOLS {
                return Err(ClientError::BadAnswer(format!("it lists more than {MAX_TOOLS} tools")));
            }
            match page["nextCursor"].as_str() {
                Some(cursor) => params = json!({ "cursor": cursor }),
                None => {
                    let (tools, refused) =
                        external_tools::from_list(&self.server_id, &rows).map_err(ClientError::Refused)?;
                    self.tools.clone_from(&tools);
                    return Ok(Listing { tools, refused });
                }
            }
        }
        Err(ClientError::BadAnswer(format!("its tool list has more than {MAX_PAGES} pages")))
    }

    /// Whether the person must say yes before `full_name` runs: always,
    /// unless the entry lets read-only tools run and the server marks this
    /// tool read-only. That mark is the server's own claim. An unknown name
    /// asks.
    #[must_use]
    pub fn asks_first(&self, full_name: &str) -> bool {
        let known = self.tools.iter().find(|t| t.full_name() == full_name);
        !(self.allow_read_only_auto && known.is_some_and(ExternalTool::read_only))
    }

    /// Call a tool of the last [`Self::list_tools`] by its full name, when
    /// `reach` permits this server and, where [`Self::asks_first`], the
    /// person said yes (`asked`). The answer is the MCP result as it came,
    /// with its `isError`: data for the caller, never a change of the project.
    pub fn call_tool(
        &mut self,
        full_name: &str,
        arguments: &Value,
        reach: &Reach,
        asked: bool,
        cancel: &AtomicBool,
    ) -> Result<Value, ClientError> {
        external_trust::admit_turn(self.allow_cloud_data, reach).map_err(ClientError::Refused)?;
        let needs_yes = self.asks_first(full_name);
        let Some(tool) = self.tools.iter().find(|t| t.full_name() == full_name) else {
            return Err(ClientError::Refused(format!("unknown external tool '{full_name}'")));
        };
        if needs_yes && !asked {
            return Err(ClientError::Refused(format!("{full_name} runs only after the person says yes")));
        }
        if !arguments.is_object() {
            return Err(ClientError::Refused(format!("{full_name}.arguments must be an object")));
        }
        let params = json!({ "name": tool.remote_name(), "arguments": arguments });
        let result = self.request("tools/call", params, self.limits.call, cancel)?;
        if result["content"].is_array() {
            Ok(result)
        } else {
            Err(ClientError::BadAnswer("tools/call has no content".into()))
        }
    }

    /// Send one request and wait for its answer. An answer to an earlier
    /// request, late or repeated, is dropped.
    fn request(&mut self, method: &'static str, params: Value, limit: Duration, cancel: &AtomicBool) -> Result<Value, ClientError> {
        let started = Instant::now();
        if cancel.load(Ordering::Relaxed) {
            return Err(ClientError::Cancelled(method));
        }
        self.last_id = self.last_id.saturating_add(1);
        let id = json!(self.last_id);
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        loop {
            let left = limit.saturating_sub(started.elapsed());
            let stopped = if cancel.load(Ordering::Relaxed) {
                Some((ClientError::Cancelled(method), "cancelled"))
            } else if left.is_zero() {
                Some((ClientError::Timeout(method), "timed out"))
            } else {
                None
            };
            if let Some((error, reason)) = stopped {
                self.abandon(method, &id, reason);
                return Err(error);
            }
            let received = match &self.process {
                Some(process) => process.receive(left.min(POLL)),
                None => return Err(ClientError::Closed(self.ended.clone())),
            };
            let mut message = match received {
                Ok(Some(message)) => message,
                Ok(None) => continue,
                Err(why) => return Err(self.close(why)),
            };
            if message["jsonrpc"] != "2.0" {
                return Err(self.close("it sent a message that is not JSON-RPC 2.0".into()));
            }
            if message.get("method").is_some() {
                self.answer(&message)?;
            } else if message["id"] == id {
                return match (message.get("error").is_some(), message["result"].take()) {
                    (true, _) => Err(ClientError::Rpc {
                        code: message["error"]["code"].as_i64().unwrap_or_default(),
                        message: message["error"]["message"].as_str().unwrap_or_default().to_owned(),
                    }),
                    (false, result @ Value::Object(_)) => Ok(result),
                    (false, _) => Err(ClientError::BadAnswer(format!("{method} has no result"))),
                };
            }
        }
    }

    /// Tell the server that nobody waits for `id`. The protocol does not
    /// permit that for `initialize`: that session ends.
    fn abandon(&mut self, method: &str, id: &Value, reason: &str) {
        if method == "initialize" {
            self.close(format!("initialize {reason}"));
            return;
        }
        let note = json!({ "jsonrpc": "2.0", "method": "notifications/cancelled",
            "params": { "requestId": id, "reason": reason } });
        // A send that fails ends the session; the caller has its error.
        let _ = self.send(&note);
    }

    /// A message that the server starts: a ping gets its answer, any other
    /// request is refused, and a notification needs nothing.
    fn answer(&mut self, message: &Value) -> Result<(), ClientError> {
        let Some(id) = message.get("id") else {
            return Ok(());
        };
        let reply = if message["method"] == "ping" {
            json!({ "jsonrpc": "2.0", "id": id, "result": {} })
        } else {
            super::rpc_error(id.clone(), METHOD_NOT_FOUND, "this client offers no methods")
        };
        self.send(&reply)
    }

    fn send(&mut self, message: &Value) -> Result<(), ClientError> {
        let sent = match &self.process {
            Some(process) => process.send(message),
            None => return Err(ClientError::Closed(self.ended.clone())),
        };
        sent.map_err(|why| self.close(why))
    }

    /// End the session: the child is stopped here and its program handle released.
    fn close(&mut self, why: String) -> ClientError {
        self.process = None;
        self._program = None;
        tracing::warn!("mcp: external server '{}' closed: {why}", self.server_id);
        self.ended.clone_from(&why);
        ClientError::Closed(why)
    }
}
