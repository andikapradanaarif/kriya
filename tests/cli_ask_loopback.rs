use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const KEY_ENV: &str = "KRIYA_TEST_LOOPBACK_KEY";
const KEY: &str = "dummy-cli-loopback-key";
const SECRET_MARKER: &str = "synthetic-provider-secret-marker";

struct CapturedRequest {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

struct LoopbackServer {
    address: SocketAddr,
    count: Arc<AtomicUsize>,
    captured: Receiver<CapturedRequest>,
}

fn response(status_line: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status_line}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn start_server(status_line: &'static str, body: String) -> LoopbackServer {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let observed_count = Arc::clone(&count);
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("loopback request should connect");
        observed_count.fetch_add(1, Ordering::SeqCst);
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let captured = read_one_request(&mut stream);
        stream.write_all(&response(status_line, &body)).unwrap();
        stream.flush().unwrap();
        let _ = tx.send(captured);
    });
    LoopbackServer {
        address,
        count,
        captured: rx,
    }
}

fn read_one_request(stream: &mut TcpStream) -> CapturedRequest {
    let mut raw = Vec::new();
    let mut chunk = [0_u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut chunk).expect("request should read");
        assert!(read > 0, "connection closed before request headers");
        raw.extend_from_slice(&chunk[..read]);
        if let Some(position) = find_subsequence(&raw, b"\r\n\r\n") {
            break position + 4;
        }
    };
    let header_text = String::from_utf8(raw[..header_end].to_vec()).unwrap();
    let mut lines = header_text.split("\r\n");
    let mut request_parts = lines.next().unwrap().split_whitespace();
    let method = request_parts.next().unwrap().to_string();
    let path = request_parts.next().unwrap().to_string();
    let mut headers = HashMap::new();
    let mut content_length = 0_usize;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (name, value) = line.split_once(':').unwrap();
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim().to_string();
        if name == "content-length" {
            content_length = value.parse().unwrap();
        }
        headers.insert(name, value);
    }
    let mut body = raw[header_end..].to_vec();
    while body.len() < content_length {
        let read = stream.read(&mut chunk).expect("request body should read");
        assert!(read > 0, "connection closed before request body");
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(content_length);
    CapturedRequest {
        method,
        path,
        headers,
        body,
    }
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn success_body(answer: &str, include_usage: bool) -> String {
    let usage = if include_usage {
        r#","usage":{"prompt_tokens":100,"completion_tokens":7,"total_tokens":107,"prompt_tokens_details":{"cached_tokens":25},"completion_tokens_details":{"reasoning_tokens":2}}"#
    } else {
        ""
    };
    format!(
        r#"{{"id":"chatcmpl-cli","object":"chat.completion","created":1,"model":"loopback-model","choices":[{{"index":0,"message":{{"role":"assistant","content":{},"refusal":null}},"finish_reason":"stop"}}]{usage}}}"#,
        serde_json::to_string(answer).unwrap()
    )
}

fn write_file(root: &Path, logical: &str, bytes: &[u8]) {
    let path = root.join(logical);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

fn canonical(temp: &tempfile::TempDir) -> String {
    fs::canonicalize(temp.path())
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn live_args(root: &str, address: SocketAddr, json: bool) -> Vec<String> {
    let mut args = vec![
        "ask".to_string(),
        "--workspace-root".to_string(),
        root.to_string(),
        "--file".to_string(),
        "src/selected.rs".to_string(),
        "--question".to_string(),
        "Explain the selected function.".to_string(),
        "--authorize-live".to_string(),
        "--approved-data-class".to_string(),
        "owner-selected-source".to_string(),
        "--provider-base-url".to_string(),
        format!("http://{address}/v1"),
        "--model".to_string(),
        "loopback-model".to_string(),
        "--api-key-env".to_string(),
        KEY_ENV.to_string(),
        "--timeout-ms".to_string(),
        "2000".to_string(),
        "--connect-timeout-ms".to_string(),
        "250".to_string(),
        "--max-output-tokens".to_string(),
        "16".to_string(),
        "--approved-max-input-tokens".to_string(),
        "10000".to_string(),
        "--input-token-bound-policy".to_string(),
        "serialized-request-bytes-v1".to_string(),
        "--controlled-loopback-test".to_string(),
        "--max-cost-usd-micros".to_string(),
        "20000".to_string(),
        "--input-price-usd-micros-per-million-tokens".to_string(),
        "1000000".to_string(),
        "--output-price-usd-micros-per-million-tokens".to_string(),
        "1000000".to_string(),
    ];
    if json {
        args.push("--json".to_string());
    }
    args
}

fn run_live(args: &[String]) -> Output {
    let references: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut command = Command::new(env!("CARGO_BIN_EXE_kriya"));
    command
        .args(&references)
        .env(KEY_ENV, KEY)
        .env_remove("OPENAI_API_KEY")
        .env_remove("KRIYA_OPENAI_API_KEY")
        .env_remove("KRIYA_OPENAI_BASE_URL")
        .env_remove("KRIYA_OPENAI_MODEL")
        .env_remove("OPENCODE_GO_API_KEY");
    command.output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn dry_snapshot_id(root: &str) -> String {
    let args = vec![
        "ask".to_string(),
        "--workspace-root".to_string(),
        root.to_string(),
        "--file".to_string(),
        "src/selected.rs".to_string(),
        "--question".to_string(),
        "Explain the selected function.".to_string(),
        "--dry-run".to_string(),
        "--json".to_string(),
    ];
    let output = run_live(&args);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    value["context"]["snapshot_sha256"]
        .as_str()
        .unwrap()
        .to_string()
}

fn workspace() -> (tempfile::TempDir, String) {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(
        Path::new(&root),
        "src/selected.rs",
        b"fn selected() -> bool {\n    true\n}\n",
    );
    write_file(
        Path::new(&root),
        "unselected.env",
        b"UNSELECTED_SECRET=must-never-leave-localhost",
    );
    (temp, root)
}

#[test]
fn successful_cli_loopback_request_is_bounded_sanitized_and_machine_readable() {
    let (_temp, root) = workspace();
    let server = start_server(
        "200 OK",
        success_body("The selected function returns true.", true),
    );
    let snapshot_id = dry_snapshot_id(&root);
    let mut args = live_args(&root, server.address, true);
    args.push("--expect-snapshot".to_string());
    args.push(snapshot_id);

    let output = run_live(&args);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stderr(&output).is_empty());
    let text = stdout(&output);
    assert!(!text.contains(KEY));
    assert!(!text.contains("UNSELECTED_SECRET"));
    assert!(!text.contains("fn selected()"));
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["schema_version"], "kriya.ask.v1");
    assert_eq!(value["mode"], "live");
    assert_eq!(value["status"], "success");
    assert_eq!(value["dispatch_attempts"], 1);
    assert_eq!(value["outcome"]["kind"], "answer");
    assert_eq!(
        value["outcome"]["answer"],
        "The selected function returns true."
    );
    assert_eq!(value["usage"]["prompt_tokens"], 100);
    assert_eq!(value["usage"]["cached_input_tokens"], 25);
    assert_eq!(value["usage"]["completion_tokens"], 7);
    assert_eq!(value["usage"]["reasoning_tokens"], 2);
    assert_eq!(
        value["cost"]["assessment"]["status"],
        "estimated_upper_bound"
    );
    assert_eq!(value["cost"]["assessment"]["amount_usd_micros"], 107);
    assert_eq!(
        value["cost"]["reservation"]["owner_input_token_ceiling"],
        10_000
    );
    assert_eq!(
        value["cost"]["reservation"]["input_token_upper_bound"],
        value["sizes"]["serialized_request_bytes"]
    );
    let serialized_request_bytes = value["sizes"]["serialized_request_bytes"].as_u64().unwrap();
    assert_eq!(
        value["cost"]["reservation"]["total_cost_usd_micros"]
            .as_u64()
            .unwrap(),
        serialized_request_bytes + 16
    );

    let captured = server
        .captured
        .recv_timeout(Duration::from_secs(2))
        .unwrap();
    assert_eq!(server.count.load(Ordering::SeqCst), 1);
    assert_eq!(captured.method, "POST");
    assert_eq!(captured.path, "/v1/chat/completions");
    assert_eq!(
        captured.headers.get("authorization").unwrap(),
        &format!("Bearer {KEY}")
    );
    let outbound: Value = serde_json::from_slice(&captured.body).unwrap();
    assert!(outbound.get("tools").is_none());
    assert_eq!(outbound["stream"], false);
    let user = outbound["messages"][1]["content"].as_str().unwrap();
    assert!(user.contains("Explain the selected function."));
    assert!(user.contains("fn selected() -> bool {\n    true\n}\n"));
    assert!(!user.contains("UNSELECTED_SECRET"));
    assert!(!user.contains("must-never-leave-localhost"));
}

#[test]
fn live_requires_explicit_deadline_output_limit_and_data_class() {
    for flag in [
        "--timeout-ms",
        "--connect-timeout-ms",
        "--max-output-tokens",
        "--approved-data-class",
        "--input-token-bound-policy",
    ] {
        let (_temp, root) = workspace();
        let server = start_server("200 OK", success_body("must not be used", true));
        let mut args = live_args(&root, server.address, true);
        let position = args.iter().position(|arg| arg == flag).unwrap();
        args.drain(position..=position + 1);

        let output = run_live(&args);

        assert!(!output.status.success(), "{flag} unexpectedly accepted");
        assert_eq!(output.status.code(), Some(4));
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(value["error"]["kind"], "missing_provider_configuration");
        assert!(value["error"]["message"].as_str().unwrap().contains(flag));
        assert_eq!(server.count.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn successful_cli_loopback_human_output_reports_usage_and_cost() {
    let (_temp, root) = workspace();
    let server = start_server("200 OK", success_body("Human readable answer.", true));
    let args = live_args(&root, server.address, false);

    let output = run_live(&args);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stderr(&output).is_empty());
    let text = stdout(&output);
    assert!(text.contains("Human readable answer."));
    assert!(text.contains("Provider"));
    assert!(text.contains("Usage"));
    assert!(text.contains("Input tokens       100"));
    assert!(text.contains("Cost"));
    assert!(text.contains("107 micro-USD"));
    assert!(!text.contains(KEY));
    assert!(!text.contains("fn selected()"));
}

#[test]
fn cost_ceiling_excess_blocks_the_request_before_transmission() {
    let (_temp, root) = workspace();
    let server = start_server("200 OK", success_body("must not be used", true));
    let mut args = live_args(&root, server.address, true);
    let ceiling_position = args
        .iter()
        .position(|arg| arg == "--max-cost-usd-micros")
        .unwrap();
    args[ceiling_position + 1] = "1".to_string();

    let output = run_live(&args);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(4));
    assert!(stderr(&output).is_empty());
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["kind"], "cost_ceiling_exceeded");
    assert_eq!(value["dispatch_attempts"], 0);
    thread::sleep(Duration::from_millis(25));
    assert_eq!(server.count.load(Ordering::SeqCst), 0);
}

#[test]
fn provider_error_is_typed_sanitized_and_does_not_echo_secret_bodies() {
    let (_temp, root) = workspace();
    let error_body = format!(
        r#"{{"error":{{"message":"synthetic upstream included {KEY} and {SECRET_MARKER}"}}}}"#
    );
    let server = start_server("429 Too Many Requests", error_body);
    let args = live_args(&root, server.address, true);

    let output = run_live(&args);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).is_empty());
    let text = stdout(&output);
    assert!(!text.contains(KEY));
    assert!(!text.contains(SECRET_MARKER));
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["outcome"]["kind"], "rate_limited");
    assert_eq!(value["outcome"]["status"], 429);
    assert_eq!(value["dispatch_attempts"], 1);
    let _captured = server
        .captured
        .recv_timeout(Duration::from_secs(2))
        .unwrap();
}

#[test]
fn missing_usage_is_null_and_cost_is_unknown_not_zero() {
    let (_temp, root) = workspace();
    let server = start_server("200 OK", success_body("Answer without usage.", false));
    let args = live_args(&root, server.address, true);

    let output = run_live(&args);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(7));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["status"], "accounting_unresolved");
    assert!(value["usage"].is_null());
    assert_eq!(
        value["cost"]["assessment"]["status"],
        "unknown_missing_usage"
    );
    assert!(value["cost"]["assessment"]["amount_usd_micros"].is_null());
}

#[test]
fn rejected_live_selection_produces_zero_provider_requests() {
    let (_temp, root) = workspace();
    let server = start_server("200 OK", success_body("must not be used", true));
    let mut args = live_args(&root, server.address, true);
    let file_position = args
        .iter()
        .position(|arg| arg == "src/selected.rs")
        .unwrap();
    args[file_position] = "missing.rs".to_string();

    let output = run_live(&args);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(3));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["kind"], "missing_file");
    assert_eq!(value["dispatch_attempts"], 0);
    thread::sleep(Duration::from_millis(25));
    assert_eq!(server.count.load(Ordering::SeqCst), 0);
}

#[test]
fn changed_file_invalidates_the_expected_snapshot_before_transmission() {
    let (_temp, root) = workspace();
    let snapshot_id = dry_snapshot_id(&root);
    write_file(
        Path::new(&root),
        "src/selected.rs",
        b"fn selected() -> bool {\n    false // changed after review\n}\n",
    );
    let server = start_server("200 OK", success_body("must not be used", true));
    let mut args = live_args(&root, server.address, true);
    args.push("--expect-snapshot".to_string());
    args.push(snapshot_id);

    let output = run_live(&args);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(3));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["kind"], "snapshot_mismatch");
    assert_eq!(value["dispatch_attempts"], 0);
    thread::sleep(Duration::from_millis(25));
    assert_eq!(server.count.load(Ordering::SeqCst), 0);
}

#[test]
fn input_ceiling_below_assembled_request_bound_blocks_before_transmission() {
    let (_temp, root) = workspace();
    write_file(Path::new(&root), "src/selected.rs", &vec![b'x'; 2_612]);
    let server = start_server("200 OK", usage_body(900, 7));
    let mut args = live_args(&root, server.address, true);
    let position = args
        .iter()
        .position(|arg| arg == "--approved-max-input-tokens")
        .unwrap();
    args[position + 1] = "1".to_string();

    let output = run_live(&args);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(4));
    assert_eq!(server.count.load(Ordering::SeqCst), 0);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["dispatch_attempts"], 0);
    assert_eq!(
        value["error"]["kind"],
        "input_token_ceiling_below_computed_bound"
    );
}

#[test]
fn confirmed_cost_violation_with_textual_answer_is_operational_failure() {
    let (_temp, root) = workspace();
    let expensive_usage = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":"expensive answer"},"finish_reason":"stop"}],"usage":{"prompt_tokens":100,"completion_tokens":20000,"total_tokens":20100}}"#.to_string();
    let server = start_server("200 OK", expensive_usage);
    let args = live_args(&root, server.address, true);

    let output = run_live(&args);

    assert!(
        !output.status.success(),
        "a confirmed cost-control violation must not return operational success"
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["outcome"]["kind"], "answer");
    assert_eq!(value["outcome"]["answer"], "expensive answer");
    assert_eq!(output.status.code(), Some(8));
    assert_eq!(value["status"], "resource_violation");
    assert_eq!(
        value["cost"]["assessment"]["resource_compliance"],
        "violation"
    );
    let violations = value["cost"]["assessment"]["violations"]
        .as_array()
        .unwrap();
    assert!(violations
        .iter()
        .any(|violation| violation["kind"] == "output_token_ceiling_exceeded"));
    assert!(violations
        .iter()
        .any(|violation| violation["kind"] == "cost_reservation_exceeded"));
}

fn usage_body(prompt_tokens: u64, completion_tokens: u64) -> String {
    format!(
        r#"{{"model":"loopback-model","choices":[{{"message":{{"role":"assistant","content":"resource answer"}},"finish_reason":"stop"}}],"usage":{{"prompt_tokens":{prompt_tokens},"completion_tokens":{completion_tokens},"total_tokens":{}}}}}"#,
        prompt_tokens + completion_tokens
    )
}

fn zeroed_price_arguments(args: &mut [String]) {
    for flag in [
        "--input-price-usd-micros-per-million-tokens",
        "--output-price-usd-micros-per-million-tokens",
    ] {
        let position = args.iter().position(|arg| arg == flag).unwrap();
        args[position + 1] = "0".to_string();
    }
}

#[test]
fn input_and_output_violations_are_operational_failures_even_without_cost_excess() {
    for (prompt_tokens, completion_tokens, expected_kind) in [
        (10_001, 1, "input_token_ceiling_exceeded"),
        (100, 17, "output_token_ceiling_exceeded"),
    ] {
        let (_temp, root) = workspace();
        let server = start_server("200 OK", usage_body(prompt_tokens, completion_tokens));
        let mut args = live_args(&root, server.address, true);
        zeroed_price_arguments(&mut args);

        let output = run_live(&args);

        assert!(!output.status.success());
        assert_eq!(output.status.code(), Some(8));
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(value["status"], "resource_violation");
        assert_eq!(value["outcome"]["kind"], "answer");
        assert_eq!(
            value["cost"]["assessment"]["status"],
            "estimated_upper_bound"
        );
        assert_eq!(
            value["cost"]["assessment"]["resource_compliance"],
            "violation"
        );
        let violations = value["cost"]["assessment"]["violations"]
            .as_array()
            .unwrap();
        assert!(violations
            .iter()
            .any(|violation| violation["kind"] == expected_kind));
    }
}

#[test]
fn unexpected_returned_model_is_not_priced_with_requested_model_rates() {
    let (_temp, root) = workspace();
    let mismatched = success_body("wrong model answer", true).replace(
        r#""model":"loopback-model""#,
        r#""model":"completely-different-model""#,
    );
    let server = start_server("200 OK", mismatched);
    let args = live_args(&root, server.address, true);

    let output = run_live(&args);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["status"], "failed");
    assert_eq!(value["outcome"]["kind"], "unexpected_model_identity");
    assert_eq!(value["provider"]["requested_model"], "loopback-model");
    assert_eq!(
        value["provider"]["returned_model"],
        "completely-different-model"
    );
    assert_eq!(
        value["cost"]["assessment"]["status"],
        "unknown_unsupported_model_identity"
    );
    assert!(value["cost"]["assessment"]["amount_usd_micros"].is_null());
}

fn usage_evidence_fragment(prompt_tokens: u64, completion_tokens: u64) -> String {
    format!(
        r#""usage":{{"prompt_tokens":{prompt_tokens},"completion_tokens":{completion_tokens},"total_tokens":{}}}"#,
        prompt_tokens + completion_tokens
    )
}

fn violations(value: &Value) -> &Vec<Value> {
    value["cost"]["assessment"]["violations"]
        .as_array()
        .unwrap()
}

#[test]
fn malformed_or_rejected_answers_retain_usage_and_resource_violations() {
    let usage = usage_evidence_fragment(100, 17);
    let cases = [
        (
            "missing message",
            format!(
                r#"{{"id":"chatcmpl-evidence","model":"loopback-model","choices":[{{"finish_reason":"stop"}}],{usage}}}"#
            ),
            "malformed_response",
        ),
        (
            "invalid choices",
            format!(
                r#"{{"id":"chatcmpl-evidence","model":"loopback-model","choices":{{}}, {usage}}}"#
            ),
            "malformed_response",
        ),
        (
            "malformed response id",
            format!(
                r#"{{"id":42,"model":"loopback-model","choices":[{{"message":{{"role":"assistant","content":"answer"}},"finish_reason":"stop"}}],{usage}}}"#
            ),
            "malformed_response",
        ),
        (
            "invalid finish reason type",
            format!(
                r#"{{"id":"chatcmpl-evidence","model":"loopback-model","choices":[{{"message":{{"role":"assistant","content":"answer"}},"finish_reason":42}}],{usage}}}"#
            ),
            "malformed_response",
        ),
        (
            "unsupported content",
            format!(
                r#"{{"id":"chatcmpl-evidence","model":"loopback-model","choices":[{{"message":{{"role":"assistant","content":[{{"type":"text","text":"answer"}}]}},"finish_reason":"stop"}}],{usage}}}"#
            ),
            "unsupported_response_shape",
        ),
        (
            "unexpected tool call",
            format!(
                r#"{{"id":"chatcmpl-evidence","model":"loopback-model","choices":[{{"message":{{"role":"assistant","content":"text","tool_calls":[{{"id":"call"}}]}},"finish_reason":"stop"}}],{usage}}}"#
            ),
            "unexpected_tool_call",
        ),
        (
            "mismatched returned model",
            format!(
                r#"{{"id":"chatcmpl-evidence","model":"completely-different-model","choices":[{{"message":{{"role":"assistant","content":"answer"}},"finish_reason":"stop"}}],{usage}}}"#
            ),
            "unexpected_model_identity",
        ),
    ];

    for (name, body, expected_outcome) in cases {
        let (_temp, root) = workspace();
        let server = start_server("200 OK", body);
        let args = live_args(&root, server.address, true);

        let output = run_live(&args);

        assert_eq!(
            output.status.code(),
            Some(8),
            "{name}: confirmed output violation must control the exit status"
        );
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(value["status"], "resource_violation", "{name}");
        assert_eq!(value["outcome"]["kind"], expected_outcome, "{name}");
        assert_eq!(
            value["usage"]["completion_tokens"], 17,
            "{name}: completion-token evidence was lost"
        );
        assert_eq!(
            value["usage"]["prompt_tokens"], 100,
            "{name}: prompt-token evidence was lost"
        );
        assert!(
            violations(&value)
                .iter()
                .any(|violation| violation["kind"] == "output_token_ceiling_exceeded"),
            "{name}: output violation was lost"
        );
    }
}

#[test]
fn malformed_answer_retains_excessive_input_evidence() {
    let usage = usage_evidence_fragment(10_001, 1);
    let body = format!(
        r#"{{"id":"chatcmpl-evidence","model":"loopback-model","choices":[{{"finish_reason":"stop"}}],{usage}}}"#
    );
    let (_temp, root) = workspace();
    let server = start_server("200 OK", body);
    let args = live_args(&root, server.address, true);

    let output = run_live(&args);

    assert_eq!(output.status.code(), Some(8));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["status"], "resource_violation");
    assert_eq!(value["outcome"]["kind"], "malformed_response");
    assert_eq!(value["usage"]["prompt_tokens"], 10_001);
    assert!(violations(&value)
        .iter()
        .any(|violation| violation["kind"] == "input_token_ceiling_exceeded"));
}

#[test]
fn malformed_usage_details_preserve_counters_but_make_cost_unknown() {
    let body = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":"answer"},"finish_reason":"stop"}],"usage":{"prompt_tokens":100,"completion_tokens":17,"total_tokens":117,"prompt_tokens_details":{"cached_tokens":"malformed"}}}"#.to_string();
    let (_temp, root) = workspace();
    let server = start_server("200 OK", body);
    let args = live_args(&root, server.address, true);

    let output = run_live(&args);

    assert_eq!(output.status.code(), Some(8));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["status"], "resource_violation");
    assert_eq!(value["usage"]["prompt_tokens"], 100);
    assert_eq!(value["usage"]["completion_tokens"], 17);
    assert_eq!(value["usage"]["contains_malformed_fields"], true);
    assert_eq!(
        value["cost"]["assessment"]["status"],
        "unknown_inconsistent_usage"
    );
    assert!(violations(&value)
        .iter()
        .any(|violation| violation["kind"] == "output_token_ceiling_exceeded"));
}

#[test]
fn inconsistent_usage_details_preserve_counters_and_violations() {
    let body = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":"answer"},"finish_reason":"stop"}],"usage":{"prompt_tokens":100,"completion_tokens":17,"total_tokens":117,"prompt_tokens_details":{"cached_tokens":200}}}"#.to_string();
    let (_temp, root) = workspace();
    let server = start_server("200 OK", body);
    let args = live_args(&root, server.address, true);

    let output = run_live(&args);

    assert_eq!(output.status.code(), Some(8));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["status"], "resource_violation");
    assert_eq!(value["usage"]["prompt_tokens"], 100);
    assert_eq!(value["usage"]["completion_tokens"], 17);
    assert_eq!(value["usage"]["contains_malformed_fields"], false);
    assert_eq!(
        value["cost"]["assessment"]["status"],
        "unknown_inconsistent_usage"
    );
    assert!(violations(&value)
        .iter()
        .any(|violation| violation["kind"] == "output_token_ceiling_exceeded"));
}

#[test]
fn completely_malformed_json_preserves_unknown_accounting_without_evidence() {
    let (_temp, root) = workspace();
    let server = start_server("200 OK", "{".to_string());
    let args = live_args(&root, server.address, true);

    let output = run_live(&args);

    assert_eq!(output.status.code(), Some(1));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["status"], "failed");
    assert_eq!(value["outcome"]["kind"], "malformed_response");
    assert!(value["usage"].is_null());
    assert_eq!(
        value["cost"]["assessment"]["status"],
        "unknown_missing_usage"
    );
    assert!(violations(&value).is_empty());
}

#[test]
fn serialized_byte_policy_requires_explicit_controlled_loopback_admission() {
    let (_temp, root) = workspace();
    let server = start_server("200 OK", success_body("must not be used", true));
    let mut args = live_args(&root, server.address, true);
    let position = args
        .iter()
        .position(|arg| arg == "--controlled-loopback-test")
        .unwrap();
    args.remove(position);

    let output = run_live(&args);

    assert_eq!(output.status.code(), Some(4));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["kind"], "input_token_bound_unavailable");
    assert!(value["error"]["message"]
        .as_str()
        .unwrap()
        .contains("controlled-loopback-test"));
    assert_eq!(value["dispatch_attempts"], 0);
    thread::sleep(Duration::from_millis(25));
    assert_eq!(server.count.load(Ordering::SeqCst), 0);
}

#[test]
fn external_route_is_rejected_before_dispatch_despite_serialized_byte_policy() {
    let (_temp, root) = workspace();
    let server = start_server("200 OK", success_body("must not be used", true));
    let mut args = live_args(&root, server.address, true);
    let position = args
        .iter()
        .position(|arg| arg.starts_with("http://") && arg.ends_with("/v1"))
        .unwrap();
    args[position] = "https://example.com/v1".to_string();

    let output = run_live(&args);

    assert_eq!(output.status.code(), Some(4));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["kind"], "input_token_bound_unavailable");
    let message = value["error"]["message"].as_str().unwrap();
    assert!(message.contains("provider-specific input-token upper bound is unavailable"));
    assert!(message.contains("controlled synthetic loopback tests"));
    assert_eq!(value["dispatch_attempts"], 0);
    thread::sleep(Duration::from_millis(25));
    assert_eq!(server.count.load(Ordering::SeqCst), 0);
}

#[test]
fn malformed_optional_metadata_preserves_usage_without_operational_success() {
    let usage = usage_evidence_fragment(100, 7);
    let body = format!(
        r#"{{"id":42,"model":"loopback-model","choices":[{{"message":{{"role":"assistant","content":"answer"}},"finish_reason":"stop"}}],{usage}}}"#
    );
    let (_temp, root) = workspace();
    let server = start_server("200 OK", body);
    let args = live_args(&root, server.address, true);

    let output = run_live(&args);

    assert_eq!(output.status.code(), Some(1));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["status"], "failed");
    assert_eq!(value["outcome"]["kind"], "malformed_response");
    assert_eq!(value["usage"]["prompt_tokens"], 100);
    assert_eq!(value["usage"]["completion_tokens"], 7);
    assert_eq!(
        value["cost"]["assessment"]["status"],
        "estimated_upper_bound"
    );
    assert!(violations(&value).is_empty());
}

#[test]
fn malformed_model_identity_is_not_priced_with_requested_model_rates() {
    let usage = usage_evidence_fragment(100, 7);
    let body = format!(
        r#"{{"id":"chatcmpl-evidence","model":42,"choices":[{{"message":{{"role":"assistant","content":"answer"}},"finish_reason":"stop"}}],{usage}}}"#
    );
    let (_temp, root) = workspace();
    let server = start_server("200 OK", body);
    let args = live_args(&root, server.address, true);

    let output = run_live(&args);

    assert_eq!(output.status.code(), Some(1));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["status"], "failed");
    assert_eq!(value["outcome"]["kind"], "malformed_response");
    assert!(value["provider"]["returned_model"].is_null());
    assert_eq!(
        value["cost"]["assessment"]["status"],
        "unknown_unsupported_model_identity"
    );
    assert!(value["cost"]["assessment"]["amount_usd_micros"].is_null());
}
