mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use common::{MockReply, MockServer};
use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_systemone-mcp");

/// Minimal MCP stdio client: newline-delimited JSON-RPC over the child process pipes.
struct McpProcess {
    child: Child,
    stdin: Option<ChildStdin>,
    responses: mpsc::Receiver<String>,
    stderr: Arc<Mutex<String>>,
}

impl McpProcess {
    fn spawn(envs: &[(&str, &str)]) -> Self {
        let mut cmd = Command::new(BIN);
        cmd.env_remove("SYSTEMONE_BASE_URL")
            .env_remove("SYSTEMONE_API_KEY")
            .env_remove("SYSTEMONE_MODEL");
        for (key, value) in envs {
            cmd.env(key, value);
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().expect("spawn systemone-mcp");

        let stdin = child.stdin.take().expect("child stdin");
        let stdout = child.stdout.take().expect("child stdout");
        let stderr = child.stderr.take().expect("child stderr");

        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(line) if !line.trim().is_empty() => {
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
        });

        let stderr_buf = Arc::new(Mutex::new(String::new()));
        let stderr_sink = Arc::clone(&stderr_buf);
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                let mut buf = stderr_sink.lock().unwrap();
                buf.push_str(&line);
                buf.push('\n');
            }
        });

        Self {
            child,
            stdin: Some(stdin),
            responses: rx,
            stderr: stderr_buf,
        }
    }

    fn send(&mut self, message: &Value) {
        let stdin = self.stdin.as_mut().expect("stdin still open");
        writeln!(stdin, "{message}").expect("write JSON-RPC line");
        stdin.flush().expect("flush stdin");
    }

    fn recv(&self) -> Value {
        let line = self
            .responses
            .recv_timeout(Duration::from_secs(15))
            .expect("timed out waiting for server response");
        serde_json::from_str(&line)
            .unwrap_or_else(|err| panic!("server wrote non-JSON to stdout: {err}: {line}"))
    }

    fn request(&mut self, message: Value) -> Value {
        self.send(&message);
        self.recv()
    }

    /// Perform the `initialize` + `notifications/initialized` handshake.
    fn initialize(&mut self) -> Value {
        let response = self.request(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "systemone-mcp-tests", "version": env!("CARGO_PKG_VERSION") }
            }
        }));
        self.send(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }));
        response
    }

    fn call_tool(&mut self, id: u64, name: &str, arguments: Value) -> Value {
        self.request(json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        }))
    }

    fn stderr(&self) -> String {
        self.stderr.lock().unwrap().clone()
    }

    fn wait_for_stderr_contains(&self, needle: &str) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if self.stderr().contains(needle) {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    fn close_stdin(&mut self) {
        self.stdin.take();
    }

    fn wait_for_exit(&mut self, timeout: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = self.child.try_wait().expect("try_wait") {
                return Some(status);
            }
            if Instant::now() >= deadline {
                return None;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for McpProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn initialize_reports_identity_and_lists_both_tools() {
    let mut server = McpProcess::spawn(&[]);
    let init = server.initialize();

    assert_eq!(init["id"], 1);
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "systemone-mcp");
    assert_eq!(
        init["result"]["serverInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );
    assert!(init["result"]["capabilities"]["tools"].is_object());

    let list = server.request(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
        "params": {}
    }));
    let tools = list["result"]["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["systemone_evaluate", "systemone_list_models"]);

    assert_eq!(
        tools[0]["description"],
        "Answer typed choice/score/noul questions with a System One model (jev/nimble/kev/tev/laya)."
    );
    assert_eq!(
        tools[1]["description"],
        "List available System One models on the configured backend."
    );

    let evaluate_schema = &tools[0]["inputSchema"];
    assert_eq!(evaluate_schema["type"], "object");
    assert_eq!(evaluate_schema["required"], json!(["state", "questions"]));
    let properties = &evaluate_schema["properties"];
    for field in ["model", "state", "questions", "images", "keep_alive"] {
        assert!(
            properties.get(field).is_some(),
            "evaluate schema missing `{field}`: {evaluate_schema}"
        );
    }
    assert_eq!(properties["model"]["minLength"], 1);
    assert_eq!(properties["questions"]["minProperties"], 1);
    assert_eq!(properties["questions"]["maxProperties"], 64);

    let list_schema = &tools[1]["inputSchema"];
    assert_eq!(list_schema["type"], "object");
    assert!(list_schema.get("properties").is_none());

    // No stray output on stdout polluted the JSON-RPC stream.
    assert_eq!(server.stderr(), "");
}

#[test]
fn evaluate_tool_round_trips_through_the_backend() {
    let backend = MockServer::start(MockReply::json(
        200,
        json!({
            "model": "tev",
            "answers": {
                "color": { "type": "choice", "choice": "red" },
                "refund": { "type": "noul", "noul": 0.9 }
            },
            "usage": { "input_tokens": 12, "output_tokens": 3 }
        })
        .to_string(),
    ));

    let mut server = McpProcess::spawn(&[
        ("SYSTEMONE_BASE_URL", &backend.base_url),
        ("SYSTEMONE_MODEL", "tev"),
    ]);
    server.initialize();

    let response = server.call_tool(
        2,
        "systemone_evaluate",
        json!({
            "state": "Our checkout has returned 500 errors since 9am.",
            "questions": {
                "color": {
                    "type": "choice",
                    "instructions": "Pick one",
                    "criteria": { "red": "warm", "blue": "cool" }
                },
                "refund": {
                    "type": "noul",
                    "instructions": "Is a refund requested?"
                }
            }
        }),
    );

    assert_eq!(response["id"], 2);
    assert!(
        response.get("error").is_none(),
        "unexpected error: {response}"
    );
    let result = &response["result"];
    assert_ne!(result["isError"], true);
    assert_eq!(result["content"][0]["type"], "text");
    let text = result["content"][0]["text"].as_str().expect("text content");
    let parsed: Value = serde_json::from_str(text).expect("tool text is JSON");
    assert_eq!(
        parsed["answers"]["color"],
        json!({ "type": "choice", "choice": "red" })
    );
    assert_eq!(parsed["answers"]["refund"]["noul"], 0.9);
    assert_eq!(parsed["usage"]["input_tokens"], 12);

    let captured = backend.captured();
    assert_eq!(captured.method, "POST");
    assert_eq!(captured.path, "/v1/systemone");
    let body = captured.json();
    assert_eq!(body["model"], "tev");
    assert_eq!(
        body["state"],
        "Our checkout has returned 500 errors since 9am."
    );
    assert_eq!(body["questions"]["refund"]["type"], "noul");
}

#[test]
fn list_models_tool_calls_the_backend_with_auth() {
    let backend = MockServer::start(MockReply::json(
        200,
        json!({ "models": [{ "name": "nimble", "description": "fast" }] }).to_string(),
    ));

    let mut server = McpProcess::spawn(&[
        ("SYSTEMONE_BASE_URL", &backend.base_url),
        ("SYSTEMONE_API_KEY", "test-key"),
    ]);
    server.initialize();

    let response = server.call_tool(2, "systemone_list_models", json!({}));
    assert!(
        response.get("error").is_none(),
        "unexpected error: {response}"
    );
    let result = &response["result"];
    assert_ne!(result["isError"], true);
    let text = result["content"][0]["text"].as_str().unwrap();
    let parsed: Value = serde_json::from_str(text).unwrap();
    assert_eq!(parsed["models"][0]["name"], "nimble");

    let captured = backend.captured();
    assert_eq!(captured.method, "GET");
    assert_eq!(captured.path, "/v1/models");
    assert_eq!(captured.header("authorization"), Some("Bearer test-key"));
}

#[test]
fn http_errors_are_returned_as_tool_errors() {
    let backend = MockServer::start(
        MockReply::json(429, r#"{"error":"rate limited"}"#).with_header("retry-after", "30"),
    );
    let mut server = McpProcess::spawn(&[("SYSTEMONE_BASE_URL", &backend.base_url)]);
    server.initialize();

    let response = server.call_tool(
        2,
        "systemone_evaluate",
        json!({
            "state": "hi",
            "questions": { "q1": { "type": "noul", "instructions": "yes?" } }
        }),
    );
    assert!(
        response.get("error").is_none(),
        "unexpected error: {response}"
    );
    let result = &response["result"];
    assert_eq!(result["isError"], true);
    assert_eq!(
        result["content"][0]["text"],
        r#"Error: SystemOne HTTP 429: {"error":"rate limited"} (retry-after: 30)"#
    );
    backend.captured();

    // list_models on a 404 also becomes a tool error.
    let backend = MockServer::start(MockReply::json(404, r#"{"error":"not found"}"#));
    let mut server = McpProcess::spawn(&[("SYSTEMONE_BASE_URL", &backend.base_url)]);
    server.initialize();
    let response = server.call_tool(2, "systemone_list_models", json!({}));
    let result = &response["result"];
    assert_eq!(result["isError"], true);
    assert_eq!(
        result["content"][0]["text"],
        r#"Error: SystemOne HTTP 404: {"error":"not found"}"#
    );
    backend.captured();
}

#[test]
fn invalid_arguments_are_rejected_as_tool_errors() {
    let mut server = McpProcess::spawn(&[("SYSTEMONE_BASE_URL", "http://127.0.0.1:1")]);
    server.initialize();

    // Empty questions: rejected by semantic validation before any HTTP call.
    let response = server.call_tool(
        2,
        "systemone_evaluate",
        json!({ "state": "x", "questions": {} }),
    );
    assert_eq!(response["id"], 2);
    assert!(
        response.get("error").is_none(),
        "unexpected error: {response}"
    );
    assert_eq!(response["result"]["isError"], true);
    assert_eq!(
        response["result"]["content"][0]["text"],
        "Error: questions must have 1-64 entries"
    );

    // Choice question with only one option.
    let response = server.call_tool(
        3,
        "systemone_evaluate",
        json!({
            "state": "x",
            "questions": {
                "q": { "type": "choice", "instructions": "pick", "criteria": { "only": "one" } }
            }
        }),
    );
    assert_eq!(response["result"]["isError"], true);
    assert_eq!(
        response["result"]["content"][0]["text"],
        "Error: choice criteria must have 2-255 options"
    );

    // Wrong shape (missing required field) is also a tool error, from rmcp's deserializer.
    let response = server.call_tool(4, "systemone_evaluate", json!({ "state": "x" }));
    assert_eq!(response["result"]["isError"], true);
    assert!(
        response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .contains("missing field `questions`"),
        "unexpected error: {response}"
    );

    // Unknown tool name is a protocol error.
    let response = server.call_tool(5, "does_not_exist", json!({}));
    assert!(
        response.get("error").is_some(),
        "expected error: {response}"
    );
}

#[test]
fn startup_fails_fast_on_invalid_base_url() {
    let output = Command::new(BIN)
        .env_remove("SYSTEMONE_API_KEY")
        .env_remove("SYSTEMONE_MODEL")
        .env("SYSTEMONE_BASE_URL", "ftp://example.com")
        .stdin(Stdio::null())
        .output()
        .expect("run systemone-mcp");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(
            "SYSTEMONE_BASE_URL must start with http:// or https://, got: ftp://example.com"
        ),
        "unexpected stderr: {stderr}"
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn startup_warns_on_typesafe_cloud_without_api_key_and_keeps_stdout_clean() {
    let mut server = McpProcess::spawn(&[("SYSTEMONE_BASE_URL", "https://api.typesafe.ai")]);
    let init = server.initialize();
    assert_eq!(init["result"]["serverInfo"]["name"], "systemone-mcp");
    assert!(
        server.wait_for_stderr_contains(
            "Warning: SYSTEMONE_BASE_URL points to TypeSafe cloud (typesafe.ai) but SYSTEMONE_API_KEY is not set."
        ),
        "missing warning; stderr: {}",
        server.stderr()
    );
    // stdout only carried valid JSON-RPC (recv parsed it).
}

#[test]
fn exits_cleanly_when_client_closes_stdin() {
    let mut server = McpProcess::spawn(&[]);
    server.initialize();
    server.close_stdin();
    let status = server
        .wait_for_exit(Duration::from_secs(10))
        .expect("server should exit after stdin EOF");
    assert!(status.success(), "unexpected exit status: {status:?}");
}
