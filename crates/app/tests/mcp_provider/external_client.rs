//! #3812: the stdio client against our own `camcraft-cli mcp` and against a
//! stand-in server that misbehaves. Offline; no test reads a clock.

use camcraft_app::mcp::external_client::{ClientError, ExternalClient, Limits, Reach};
use camcraft_app::prefs::ExternalMcpServer;
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

static GO: AtomicBool = AtomicBool::new(false);

/// A local model, a chat that may write and reach the network: the turn
/// in which an external server may run (#5179).
const LOCAL: Reach = Reach { cloud_model: false, offline_only: false, read_only: false };

/// Long limits: what must be answered is, on a slow machine too.
fn patient() -> Limits {
    Limits { handshake: Duration::from_secs(60), call: Duration::from_secs(60), ..Limits::default() }
}

/// The SHA-256 of a program file, as the person would trust it.
fn trusted(program: &str) -> Option<String> {
    std::fs::read(program).ok().map(|data| camcraft_geometry::solidcraft::sha256_hex(&data))
}

/// An enabled entry whose program the person trusted (#5179).
fn server(command: &str, args: &[&str]) -> ExternalMcpServer {
    ExternalMcpServer {
        id: "solidcraft".into(),
        command: command.into(),
        args: args.iter().map(|a| (*a).to_owned()).collect(),
        enabled: true,
        trusted_hash: trusted(command),
        ..ExternalMcpServer::default()
    }
}

/// `camcraft-cli` is a binary of this package, so cargo built it.
#[test]
fn a_real_stdio_server_answers_handshake_list_and_call() {
    let real = server(env!("CARGO_BIN_EXE_camcraft-cli"), &["mcp"]);
    let mut client = ExternalClient::connect(&real, &LOCAL, patient(), &GO).expect("handshake");
    let listing = client.list_tools(&LOCAL, &GO).expect("tools/list");
    assert!(listing.refused.is_empty(), "{:?}", listing.refused);
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    let expected = camcraft_app::mcp::Server::new()
        .handle(&request)
        .expect("headless tools/list response");
    let expected = expected["result"]["tools"].as_array().expect("headless tools");
    assert_eq!(listing.tools.len(), expected.len());
    assert!(
        listing.tools.iter().any(|tool| tool.full_name() == "solidcraft__simulate_gcode"),
        "the stdio server lists the headless simulation tool"
    );
    let job = client.call_tool("solidcraft__get_job", &json!({}), &LOCAL, true, &GO).expect("tools/call");
    assert_eq!(job["isError"], false, "{job}");
    // Built-in posts live beside `camcraft-cli`, so running from the original path finds them (#8343).
    let posts = client.call_tool("solidcraft__list_posts", &json!({}), &LOCAL, true, &GO).expect("list_posts");
    assert_eq!(posts["isError"], false, "{posts}");
    let builtins = posts["structuredContent"]["builtin"].as_array().expect("builtin posts");
    assert!(!builtins.is_empty(), "expected built-in posts: {posts}");
    for row in builtins {
        assert!(row.get("problem").is_none(), "post problem when run via ExternalClient: {row}");
    }
    // A refusal of the tool is an answer, not an error of the session.
    let refused = client.call_tool("solidcraft__generate", &json!({"name":"no such"}), &LOCAL, true, &GO).expect("an answer");
    assert_eq!(refused["isError"], true, "{refused}");
    for (name, args) in [("get_job", json!({})), ("solidcraft__none", json!({})), ("solidcraft__get_job", json!([]))] {
        assert!(matches!(client.call_tool(name, &args, &LOCAL, true, &GO), Err(ClientError::Refused(_))), "{name}");
    }
}

#[test]
fn a_program_that_is_missing_is_an_error() {
    let mut missing = server("camcraft-no-such-program", &[]);
    missing.trusted_hash = Some("0".repeat(64));
    // #5179: a program that is not there has no hash to match, so it is
    // refused before anything starts.
    assert!(matches!(ExternalClient::connect(&missing, &LOCAL, patient(), &GO), Err(ClientError::Refused(_))));
}

// #5179: the switches of an entry and the reach of each chat turn.
#[cfg(unix)]
#[path = "external_safety.rs"]
mod external_safety;

#[cfg(unix)]
mod stub {
    use super::*;
    use serde_json::Value;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::atomic::Ordering;

    /// A folder for one test's stand-in, removed at the end.
    pub(super) struct Bench(PathBuf);

    impl Bench {
        pub(super) fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("camcraft_mcp_client_{tag}_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("folder");
            Self(dir)
        }

        pub(super) fn server(&self, mode: &str) -> ExternalMcpServer {
            let stub = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stubs/mcp_stub.sh");
            server("/bin/sh", &[&stub.to_string_lossy(), mode, &self.0.to_string_lossy()])
        }

        pub(super) fn listed(&self, mode: &str, limits: Limits) -> ExternalClient {
            let mut client = ExternalClient::connect(&self.server(mode), &LOCAL, limits, &GO).expect("handshake");
            client.list_tools(&LOCAL, &GO).expect("tools/list");
            client
        }

        /// The stand-in started: it wrote its process id.
        pub(super) fn started(&self) -> bool {
            self.0.join("pid").exists()
        }

        pub(super) fn read(&self, name: &str) -> String {
            std::fs::read_to_string(self.0.join(name)).unwrap_or_default()
        }

        /// The stand-in's process is gone and collected.
        fn gone(&self) -> bool {
            let pid = self.read("pid");
            assert!(!pid.trim().is_empty(), "the stand-in started");
            !Command::new("kill").args(["-0", pid.trim()]).output().expect("kill -0").status.success()
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn echo(client: &mut ExternalClient, cancel: &AtomicBool) -> Result<String, ClientError> {
        let answer = client.call_tool("solidcraft__echo", &json!({}), &LOCAL, true, cancel)?;
        Ok(answer["content"][0]["text"].as_str().unwrap_or_default().to_owned())
    }

    /// Wait for the stand-in to have read `word`, then set the flag.
    fn cancel_after(bench: &Bench, word: &str, cancel: &AtomicBool) {
        for _ in 0..3000 {
            if bench.read("seen").contains(word) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        cancel.store(true, Ordering::Relaxed);
    }

    #[test]
    fn a_disabled_server_is_never_started() {
        let bench = Bench::new("disabled");
        let off = ExternalMcpServer { enabled: false, ..bench.server("ok") };
        assert!(matches!(ExternalClient::connect(&off, &LOCAL, patient(), &GO), Err(ClientError::Disabled(_))));
        let mut secret = bench.server("ok");
        secret.args.push("--token=HUSH".into());
        let Err(ClientError::Refused(why)) = ExternalClient::connect(&secret, &LOCAL, patient(), &GO) else {
            panic!("a command line with a secret is refused");
        };
        assert!(!why.contains("HUSH"), "{why}");
        assert!(!bench.0.join("pid").exists(), "nothing ran");
    }

    #[test]
    fn handshake_list_pages_and_call() {
        let bench = Bench::new("ok");
        let mut client = ExternalClient::connect(&bench.server("ok"), &LOCAL, patient(), &GO).expect("handshake");
        let listing = client.list_tools(&LOCAL, &GO).expect("tools/list");
        let names: Vec<_> = listing.tools.iter().map(|t| t.full_name()).collect();
        assert_eq!(names, ["solidcraft__echo", "solidcraft__undo"], "two pages, under the prefix");
        assert_eq!(listing.refused.len(), 1, "{:?}", listing.refused);
        assert_eq!(echo(&mut client, &GO).as_deref(), Ok("fresh"));
        let seen: Vec<Value> =
            bench.read("seen").lines().map(|l| serde_json::from_str(l).expect("one JSON message on each line")).collect();
        let methods: Vec<_> = seen.iter().filter_map(|m| m["method"].as_str()).collect();
        assert_eq!(methods, ["initialize", "notifications/initialized", "tools/list", "tools/list", "tools/call"]);
        assert_eq!(seen[0]["params"]["protocolVersion"], "2025-06-18");
        assert!(seen.iter().all(|m| m["jsonrpc"] == "2.0"));
        let reply = |id: &str| seen.iter().find(|m| m["id"] == id).unwrap_or_else(|| panic!("a reply to {id}"));
        assert_eq!(reply("ask-1")["result"], json!({}), "a ping is answered");
        assert_eq!(reply("ask-2")["error"]["code"], -32601, "any other request is refused");
        assert_eq!(seen.last().expect("a call")["params"], json!({"name":"echo","arguments":{}}), "the server's own name");
        drop(client);
        assert!(bench.gone());
    }

    #[test]
    fn a_wrong_protocol_version_is_refused() {
        let bench = Bench::new("version");
        let Err(ClientError::Closed(why)) = ExternalClient::connect(&bench.server("oldversion"), &LOCAL, patient(), &GO) else {
            panic!("an older revision is refused");
        };
        assert!(why.contains("2025-06-18"), "{why}");
        assert!(bench.gone());
    }

    #[test]
    fn a_cancelled_handshake_stops_the_child_and_sends_no_cancel() {
        let bench = Bench::new("mute");
        let cancel = AtomicBool::new(false);
        let end = std::thread::scope(|scope| {
            scope.spawn(|| cancel_after(&bench, "initialize", &cancel));
            ExternalClient::connect(&bench.server("mute"), &LOCAL, patient(), &cancel).err()
        });
        assert_eq!(end, Some(ClientError::Cancelled("initialize")));
        assert!(bench.gone());
        assert_eq!(bench.read("seen").lines().count(), 1, "initialize only: {}", bench.read("seen"));
    }

    #[test]
    fn a_timed_out_call_leaves_the_session_usable() {
        let bench = Bench::new("timeout");
        let mut client = bench.listed("hang", patient());
        client.set_call_limit(Duration::from_millis(50));
        assert_eq!(echo(&mut client, &GO), Err(ClientError::Timeout("tools/call")));
        client.set_call_limit(Duration::from_secs(60));
        // The stand-in now sends the late answer first: it is not taken.
        assert_eq!(echo(&mut client, &GO).as_deref(), Ok("fresh"));
        assert!(bench.read("seen").contains("notifications/cancelled"), "{}", bench.read("seen"));
    }

    #[test]
    fn a_cancelled_call_returns_and_tells_the_server() {
        let bench = Bench::new("cancel");
        let mut client = bench.listed("hang", patient());
        let cancel = AtomicBool::new(false);
        let end = std::thread::scope(|scope| {
            scope.spawn(|| cancel_after(&bench, "tools/call", &cancel));
            echo(&mut client, &cancel)
        });
        assert_eq!(end, Err(ClientError::Cancelled("tools/call")));
        assert_eq!(echo(&mut client, &GO).as_deref(), Ok("fresh"));
        let seen = bench.read("seen");
        let note = seen.lines().find(|l| l.contains("notifications/cancelled")).expect("the server was told");
        let call = seen.lines().find(|l| l.contains("tools/call")).expect("the call");
        let parse = |l: &str| serde_json::from_str::<Value>(l).expect("json");
        assert_eq!(parse(note)["params"]["requestId"], parse(call)["id"]);
    }

    #[test]
    fn a_crashed_child_is_an_error_and_reconnects() {
        let bench = Bench::new("crash");
        let mut client = bench.listed("crash", patient());
        assert!(matches!(echo(&mut client, &GO), Err(ClientError::Closed(_))));
        assert!(bench.gone());
        assert!(matches!(echo(&mut client, &GO), Err(ClientError::Closed(_))), "it stays closed");
        let mut again = bench.listed("ok", patient());
        assert_eq!(echo(&mut again, &GO).as_deref(), Ok("fresh"));
    }

    #[test]
    fn an_endless_line_is_refused() {
        let bench = Bench::new("flood");
        let mut client = bench.listed("flood", Limits { max_line: 100_000, ..patient() });
        let Err(ClientError::Closed(why)) = echo(&mut client, &GO) else { panic!("an endless line is refused") };
        assert!(why.contains("longer than 100000"), "{why}");
        assert!(bench.gone());
    }

    #[test]
    fn a_non_json_line_closes_the_session() {
        let bench = Bench::new("noise");
        let mut client = bench.listed("noise", patient());
        let Err(ClientError::Closed(why)) = echo(&mut client, &GO) else { panic!("noise is refused") };
        assert!(why.contains("not a JSON-RPC message"), "{why}");
        assert!(bench.gone());
    }

    #[test]
    fn drop_stops_a_child_that_ignores_eof() {
        let bench = Bench::new("stay");
        let client = bench.listed("stay", patient());
        assert!(!bench.gone(), "it runs before the drop");
        drop(client);
        assert!(bench.gone(), "it was killed and collected");
    }

    /// The test runs itself again with provider keys and other secrets in
    /// the environment: setting a variable of a threaded process is not
    /// safe. Only the few passed names and those that the entry names
    /// (`passEnv`) reach the child; no list of secret names is complete.
    #[test]
    fn secrets_of_the_environment_do_not_reach_the_child() {
        const NAME: &str = "external_client::stub::secrets_of_the_environment_do_not_reach_the_child";
        const MARK: &str = "CAMCRAFT_TEST_MCP_CHILD";
        if std::env::var_os(MARK).is_none() {
            let mut again = Command::new(std::env::current_exe().expect("this test"));
            again.args([NAME, "--exact"]).env(MARK, "kept");
            let secrets = [
                "ANTHROPIC_API_KEY",
                "OPENAI_API_KEY",
                "GEMINI_API_KEY",
                "gh_token",
                "DB_PASSWORD",
                "SSH_AUTH_SOCK",
                "NPM_CONFIG__AUTH",
                "REGISTRY_AUTH",
                "SITE_COOKIE",
                "GITHUB_PAT",
                "APP_SESSION",
                "CAMCRAFT_TEST_MCP_UNNAMED",
            ];
            for name in secrets {
                again.env(name, "HUSH");
            }
            let out = again.output().expect("run again");
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            assert!(out.status.success() && text.contains("1 passed"), "{text}");
            return;
        }
        let bench = Bench::new("env");
        // Through the file's form: the entry names MARK in `passEnv`.
        let mut entry = serde_json::to_value(bench.server("ok")).expect("entry");
        entry["passEnv"] = json!([MARK]);
        let named: ExternalMcpServer = serde_json::from_value(entry).expect("entry");
        let mut client = ExternalClient::connect(&named, &LOCAL, patient(), &GO).expect("handshake");
        client.list_tools(&LOCAL, &GO).expect("tools/list");
        drop(client);
        let env = bench.read("env");
        assert!(env.contains(&format!("{MARK}=kept")), "a variable that the entry names is passed on");
        assert!(env.lines().any(|l| l.starts_with("PATH=")), "PATH is passed on: {env}");
        assert!(!env.contains("HUSH"), "{env}");
    }
}
