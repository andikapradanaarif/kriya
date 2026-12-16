use kriya::accounting::{
    CostAuthorization, InputTokenBoundPolicy, InputTokenBoundQualification, RateCard,
};
use kriya::ask::{prepare_live_request, CompletedLiveRequest, PreparedLiveRequest};
use kriya::context::{build_context_snapshot, ContextLimits, ContextSnapshot};
use kriya::openai::{AskProviderOutcome, OpenAiCompatibleConfig, ProviderConfigError};
use serde_json::Value;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

const KEY: &str = "dummy-loopback-key";
const SECRET_MARKER: &str = "synthetic-secret-marker-that-must-not-leak";

struct CapturedRequest {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

struct TestWorkspace {
    _temp: TempDir,
    snapshot: ContextSnapshot,
}

fn snapshot() -> TestWorkspace {
    let temp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(temp.path()).unwrap();
    let source = "fn boundary() -> bool {\r\n    true // Unicode α\r\n}\r\n";
    std::fs::write(root.join("source.rs"), source).unwrap();
    let snapshot = build_context_snapshot(
        &root,
        &[PathBuf::from("source.rs")],
        "Explain the boundary behavior.",
        &ContextLimits::default(),
    )
    .unwrap();
    TestWorkspace {
        _temp: temp,
        snapshot,
    }
}

fn config(address: SocketAddr, max_response_bytes: usize) -> OpenAiCompatibleConfig {
    OpenAiCompatibleConfig::new(
        &format!("http://{address}/v1"),
        "loopback-model",
        KEY,
        Duration::from_secs(2),
        Duration::from_millis(250),
        max_response_bytes,
    )
    .unwrap()
}

fn prepared_loopback_request(
    snapshot: &ContextSnapshot,
    config: OpenAiCompatibleConfig,
) -> PreparedLiveRequest {
    let rates = RateCard {
        input_usd_micros_per_million_tokens: 0,
        cached_input_usd_micros_per_million_tokens: None,
        output_usd_micros_per_million_tokens: 0,
    };
    let authorization = CostAuthorization {
        approved_max_input_tokens: 100_000,
        max_output_tokens: 16,
        max_cost_usd_micros: 100_000,
    };
    prepare_live_request(
        snapshot,
        config,
        &rates,
        authorization,
        InputTokenBoundPolicy::SerializedRequestBytesV1,
        Some(InputTokenBoundQualification::ControlledLoopbackTest),
        &ContextLimits::default(),
    )
    .unwrap()
}

async fn read_one_request(stream: &mut TcpStream) -> CapturedRequest {
    let mut raw = Vec::new();
    let mut chunk = [0_u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut chunk).await.expect("request should read");
        assert!(
            read > 0,
            "connection closed before complete request headers"
        );
        raw.extend_from_slice(&chunk[..read]);
        if let Some(position) = find_subsequence(&raw, b"\r\n\r\n") {
            break position + 4;
        }
        assert!(raw.len() < 128 * 1024, "request headers unexpectedly large");
    };

    let header_text = String::from_utf8(raw[..header_end].to_vec()).unwrap();
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().unwrap();
    let mut request_parts = request_line.split_whitespace();
    let method = request_parts.next().unwrap().to_string();
    let path = request_parts.next().unwrap().to_string();
    let mut headers = HashMap::new();
    let mut content_length = 0_usize;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (name, value) = line.split_once(':').expect("header should contain colon");
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim().to_string();
        if name == "content-length" {
            content_length = value.parse().unwrap();
        }
        headers.insert(name, value);
    }

    let mut body = raw[header_end..].to_vec();
    while body.len() < content_length {
        let read = stream
            .read(&mut chunk)
            .await
            .expect("request body should read");
        assert!(read > 0, "connection closed before complete request body");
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

fn response(status_line: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status_line}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

async fn spawn_response_server(
    status_line: &'static str,
    body: String,
) -> (SocketAddr, Arc<AtomicUsize>, JoinHandle<CapturedRequest>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let observed_count = Arc::clone(&count);
    let task = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        observed_count.fetch_add(1, Ordering::SeqCst);
        let captured = read_one_request(&mut stream).await;
        stream
            .write_all(&response(status_line, &body))
            .await
            .unwrap();
        stream.shutdown().await.unwrap();
        captured
    });
    (address, count, task)
}

fn success_body(answer: &str) -> String {
    format!(
        r#"{{"id":"chatcmpl-loopback","object":"chat.completion","created":1,"model":"loopback-model","choices":[{{"index":0,"message":{{"role":"assistant","content":{},"refusal":null}},"logprobs":null,"finish_reason":"stop"}}],"usage":{{"prompt_tokens":100,"completion_tokens":7,"total_tokens":107,"prompt_tokens_details":{{"cached_tokens":25,"audio_tokens":0}},"completion_tokens_details":{{"reasoning_tokens":2,"audio_tokens":0}}}},"service_tier":"default"}}"#,
        serde_json::to_string(answer).unwrap()
    )
}

async fn invoke_with_body(
    body: String,
    status_line: &'static str,
    max_response_bytes: usize,
) -> (
    CompletedLiveRequest,
    CapturedRequest,
    Arc<AtomicUsize>,
    TestWorkspace,
) {
    let workspace = snapshot();
    let (address, count, server) = spawn_response_server(status_line, body).await;
    let config = config(address, max_response_bytes);
    let prepared = prepared_loopback_request(&workspace.snapshot, config);
    let completed = prepared.dispatch(std::future::pending()).await.unwrap();
    let captured = server.await.unwrap();
    (completed, captured, count, workspace)
}

#[tokio::test]
async fn successful_loopback_request_matches_the_documented_wire_shape() {
    let (completed, captured, count, workspace) =
        invoke_with_body(success_body("Grounded answer."), "200 OK", 16 * 1024).await;

    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::Answer { .. }
    ));
    assert_eq!(
        completed.exchange().outcome.answer(),
        Some("Grounded answer.")
    );
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(completed.exchange().metadata.dispatch_attempts, 1);
    assert_eq!(captured.method, "POST");
    assert_eq!(captured.path, "/v1/chat/completions");
    assert_eq!(
        captured.headers.get("authorization").unwrap(),
        &format!("Bearer {KEY}")
    );
    assert_eq!(
        captured.headers.get("content-type").unwrap(),
        "application/json"
    );

    let outbound: Value = serde_json::from_slice(&captured.body).unwrap();
    assert_eq!(outbound["model"], "loopback-model");
    assert_eq!(outbound["stream"], false);
    assert_eq!(outbound["max_completion_tokens"], 16);
    assert!(outbound.get("tools").is_none());
    assert!(outbound.get("tool_choice").is_none());
    let messages = outbound["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages[0]["content"], workspace.snapshot.instructions());
    assert_eq!(messages[1]["role"], "user");
    let user = messages[1]["content"].as_str().unwrap();
    assert!(user.contains("Question:\nExplain the boundary behavior.\n"));
    assert!(user.contains("source.rs"));
    assert!(user.contains("fn boundary() -> bool {\r\n    true // Unicode α\r\n}\r\n"));

    let usage = completed.exchange().usage.unwrap();
    assert_eq!(usage.prompt_tokens, Some(100));
    assert_eq!(usage.cached_input_tokens, Some(25));
    assert_eq!(usage.completion_tokens, Some(7));
    assert_eq!(usage.reasoning_tokens, Some(2));
    assert_eq!(usage.total_tokens, Some(107));
    assert_eq!(
        completed.exchange().metadata.returned_model.as_deref(),
        Some("loopback-model")
    );
    assert_eq!(
        completed.exchange().metadata.finish_reason.as_deref(),
        Some("stop")
    );
    assert_eq!(
        completed.exchange().metadata.request_bytes,
        captured.body.len()
    );
    assert!(completed.exchange().metadata.response_bytes > 0);
}

#[tokio::test]
async fn admitted_bytes_route_and_cost_policy_remain_paired_through_dispatch() {
    let workspace = snapshot();
    let (address, _, server) = spawn_response_server("200 OK", success_body("paired")).await;
    let route = config(address, 16 * 1024);
    let expected_endpoint = route.endpoint().clone();
    let rates = RateCard {
        input_usd_micros_per_million_tokens: 1_000_000,
        cached_input_usd_micros_per_million_tokens: Some(250_000),
        output_usd_micros_per_million_tokens: 2_000_000,
    };
    let authorization = CostAuthorization {
        approved_max_input_tokens: 100_000,
        max_output_tokens: 16,
        max_cost_usd_micros: 100_000,
    };
    let prepared = prepare_live_request(
        &workspace.snapshot,
        route,
        &rates,
        authorization,
        InputTokenBoundPolicy::SerializedRequestBytesV1,
        Some(InputTokenBoundQualification::ControlledLoopbackTest),
        &ContextLimits::default(),
    )
    .unwrap();
    let admitted_bytes = prepared.serialized_request().bytes().to_vec();
    let reservation = *prepared.cost_policy().reservation();

    let completed = prepared.dispatch(std::future::pending()).await.unwrap();
    let captured = server.await.unwrap();

    assert_eq!(completed.config().endpoint(), &expected_endpoint);
    assert_eq!(completed.config().model(), "loopback-model");
    assert_eq!(
        completed.input_token_bound_qualification(),
        Some(InputTokenBoundQualification::ControlledLoopbackTest)
    );
    assert_eq!(completed.cost_policy().rates(), &rates);
    assert_eq!(completed.cost_policy().reservation(), &reservation);
    assert_eq!(
        completed.exchange().metadata.endpoint,
        expected_endpoint.as_str()
    );
    assert_eq!(captured.body, admitted_bytes);
    assert_eq!(
        completed.exchange().metadata.request_bytes,
        captured.body.len()
    );
}

#[tokio::test]
async fn malformed_json_and_unexpected_schema_are_distinguished() {
    let (malformed, _, _, _) = invoke_with_body("not-json".to_string(), "200 OK", 16 * 1024).await;
    assert!(matches!(
        malformed.exchange().outcome,
        AskProviderOutcome::MalformedResponse { .. }
    ));

    let schema = r#"{"model":"loopback-model","choices":{"not":"an array"}}"#.to_string();
    let (unexpected, _, _, _) = invoke_with_body(schema, "200 OK", 16 * 1024).await;
    assert!(matches!(
        unexpected.exchange().outcome,
        AskProviderOutcome::MalformedResponse { .. }
    ));

    let multiple = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":"a"},"finish_reason":"stop"},{"message":{"role":"assistant","content":"b"},"finish_reason":"stop"}]}"#.to_string();
    let (unsupported, _, _, _) = invoke_with_body(multiple, "200 OK", 16 * 1024).await;
    assert!(matches!(
        unsupported.exchange().outcome,
        AskProviderOutcome::UnsupportedResponseShape { .. }
    ));
}

#[tokio::test]
async fn empty_refusal_truncation_and_tool_call_responses_are_explicit() {
    let empty =
        r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":""},"finish_reason":"stop"}]}"#
            .to_string();
    let (completed, _, _, _) = invoke_with_body(empty, "200 OK", 16 * 1024).await;
    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::EmptyAnswer
    ));

    let refusal = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":null,"refusal":"I cannot answer that."},"finish_reason":"stop"}]}"#.to_string();
    let (completed, _, _, _) = invoke_with_body(refusal, "200 OK", 16 * 1024).await;
    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::Refusal { .. }
    ));

    let truncated = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":"partial"},"finish_reason":"length"}]}"#.to_string();
    let (completed, _, _, _) = invoke_with_body(truncated, "200 OK", 16 * 1024).await;
    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::Truncated { .. }
    ));

    let tool = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":null,"tool_calls":[{"id":"call"}]},"finish_reason":"tool_calls"}]}"#.to_string();
    let (completed, _, _, _) = invoke_with_body(tool, "200 OK", 16 * 1024).await;
    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::UnexpectedToolCall
    ));
}

#[tokio::test]
async fn http_failures_are_typed_and_do_not_echo_provider_bodies_or_credentials() {
    let error_body = format!(r#"{{"error":{{"message":"upstream echo {KEY} {SECRET_MARKER}"}}}}"#);
    let (rate_limited, _, count, _) =
        invoke_with_body(error_body.clone(), "429 Too Many Requests", 16 * 1024).await;
    assert!(matches!(
        rate_limited.exchange().outcome,
        AskProviderOutcome::RateLimited { status: 429 }
    ));
    let rendered = format!("{:?}", rate_limited.exchange().outcome);
    assert!(!rendered.contains(KEY));
    assert!(!rendered.contains(SECRET_MARKER));

    let (server_error, _, _, _) =
        invoke_with_body(error_body, "500 Internal Server Error", 16 * 1024).await;
    assert!(matches!(
        server_error.exchange().outcome,
        AskProviderOutcome::ProviderFailure { status: 500 }
    ));
    let rendered = format!("{:?}", server_error.exchange().outcome);
    assert!(!rendered.contains(KEY));
    assert!(!rendered.contains(SECRET_MARKER));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn redirects_are_rejected_without_a_second_request() {
    let (completed, _, count, _) = invoke_with_body("{}".to_string(), "302 Found", 16 * 1024).await;

    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::RedirectRejected { status: 302 }
    ));
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(completed.exchange().metadata.dispatch_attempts, 1);
}

#[tokio::test]
async fn missing_usage_is_preserved_as_missing() {
    let body = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":"answer"},"finish_reason":"stop"}]}"#.to_string();
    let (completed, _, _, _) = invoke_with_body(body, "200 OK", 16 * 1024).await;

    assert!(completed.exchange().outcome.is_answer());
    assert!(completed.exchange().usage.is_none());
}

#[tokio::test]
async fn oversized_responses_are_bounded() {
    let (completed, _, count, _) =
        invoke_with_body(success_body(&"x".repeat(2048)), "200 OK", 256).await;

    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::OversizedResponse { limit: 256 }
    ));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn timeout_while_awaiting_response_is_terminal_and_single_request() {
    let workspace = snapshot();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let observed_count = Arc::clone(&count);
    let (received_tx, received_rx) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        observed_count.fetch_add(1, Ordering::SeqCst);
        read_one_request(&mut stream).await;
        let _ = received_tx.send(());
        let mut byte = [0_u8; 1];
        let _ = stream.read(&mut byte).await;
    });

    let config = OpenAiCompatibleConfig::new(
        &format!("http://{address}/v1"),
        "loopback-model",
        KEY,
        Duration::from_millis(80),
        Duration::from_millis(30),
        16 * 1024,
    )
    .unwrap();
    let prepared = prepared_loopback_request(&workspace.snapshot, config);
    let completed = prepared.dispatch(std::future::pending()).await.unwrap();

    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::Timeout { .. }
    ));
    assert!(received_rx.await.is_ok());
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(completed.exchange().metadata.dispatch_attempts, 1);
    server.await.unwrap();
}

#[tokio::test]
async fn cancellation_drops_the_inflight_request_and_starts_no_followup() {
    let workspace = snapshot();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let observed_count = Arc::clone(&count);
    let (received_tx, received_rx) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        observed_count.fetch_add(1, Ordering::SeqCst);
        read_one_request(&mut stream).await;
        let _ = received_tx.send(());
        let mut byte = [0_u8; 1];
        let _ = stream.read(&mut byte).await;
    });

    let config = config(address, 16 * 1024);
    let prepared = prepared_loopback_request(&workspace.snapshot, config);
    let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
    let invocation = tokio::spawn(async move {
        prepared
            .dispatch(async move {
                let _ = cancel_rx.await;
            })
            .await
    });

    received_rx.await.unwrap();
    cancel_tx.send(()).unwrap();
    let completed = invocation.await.unwrap().unwrap();

    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::Cancelled
    ));
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(completed.exchange().metadata.dispatch_attempts, 1);
    server.await.unwrap();
}

#[test]
fn provider_route_validation_rejects_credential_or_plain_remote_http_urls() {
    assert!(matches!(
        OpenAiCompatibleConfig::new(
            "http://example.com/v1",
            "model",
            KEY,
            Duration::from_secs(1),
            Duration::from_millis(100),
            1024,
        )
        .unwrap_err(),
        ProviderConfigError::NonLoopbackHttp
    ));
    assert!(matches!(
        OpenAiCompatibleConfig::new(
            "https://user:password@example.com/v1",
            "model",
            KEY,
            Duration::from_secs(1),
            Duration::from_millis(100),
            1024,
        )
        .unwrap_err(),
        ProviderConfigError::UrlContainsCredentialsQueryOrFragment
    ));
    assert!(matches!(
        OpenAiCompatibleConfig::new(
            "https://example.com/v1?token=x",
            "model",
            KEY,
            Duration::from_secs(1),
            Duration::from_millis(100),
            1024,
        )
        .unwrap_err(),
        ProviderConfigError::UrlContainsCredentialsQueryOrFragment
    ));
}

#[tokio::test]
async fn legacy_function_call_is_rejected_even_with_textual_content() {
    let legacy = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":"text beside action","function_call":{"name":"read_file","arguments":"{}"}},"finish_reason":"stop"}]}"#.to_string();
    let (completed, _, _, _) = invoke_with_body(legacy, "200 OK", 16 * 1024).await;

    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::UnexpectedToolCall
    ));

    let null_legacy = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":"ordinary text","function_call":null},"finish_reason":"stop"}]}"#.to_string();
    let (completed, _, _, _) = invoke_with_body(null_legacy, "200 OK", 16 * 1024).await;
    assert!(completed.exchange().outcome.is_answer());

    let mixed_tools = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":"text beside tools","tool_calls":[{"id":"call"}]},"finish_reason":"stop"}]}"#.to_string();
    let (completed, _, _, _) = invoke_with_body(mixed_tools, "200 OK", 16 * 1024).await;
    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::UnexpectedToolCall
    ));

    for finish_reason in ["tool_calls", "function_call"] {
        let finish_only = format!(
            r#"{{"model":"loopback-model","choices":[{{"message":{{"role":"assistant","content":"text beside finish reason"}},"finish_reason":"{finish_reason}"}}]}}"#
        );
        let (completed, _, _, _) = invoke_with_body(finish_only, "200 OK", 16 * 1024).await;
        assert!(
            matches!(
                completed.exchange().outcome,
                AskProviderOutcome::UnexpectedToolCall
            ),
            "finish reason {finish_reason} must be rejected"
        );
    }
}

#[tokio::test]
async fn missing_or_unexpected_returned_model_is_not_accepted_as_requested_model() {
    let mismatched = success_body("identity mismatch").replace(
        r#""model":"loopback-model""#,
        r#""model":"completely-different-model""#,
    );
    let (completed, _, _, _) = invoke_with_body(mismatched, "200 OK", 16 * 1024).await;
    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::UnexpectedModelIdentity {
            ref requested_model,
            ref returned_model
        } if requested_model == "loopback-model" && returned_model == "completely-different-model"
    ));

    let missing = success_body("identity missing").replace(r#""model":"loopback-model","#, "");
    let (completed, _, _, _) = invoke_with_body(missing, "200 OK", 16 * 1024).await;
    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::MissingModelIdentity
    ));

    let exact = success_body("identity exact");
    let (completed, _, _, _) = invoke_with_body(exact, "200 OK", 16 * 1024).await;
    assert!(completed.exchange().outcome.is_answer());
}

fn usage_fragment(prompt_tokens: u64, completion_tokens: u64) -> String {
    format!(
        r#""usage":{{"prompt_tokens":{prompt_tokens},"completion_tokens":{completion_tokens},"total_tokens":{}}}"#,
        prompt_tokens + completion_tokens
    )
}

fn outcome_kind(outcome: &AskProviderOutcome) -> &'static str {
    match outcome {
        AskProviderOutcome::Answer { .. } => "answer",
        AskProviderOutcome::Refusal { .. } => "refusal",
        AskProviderOutcome::Truncated { .. } => "truncated",
        AskProviderOutcome::EmptyAnswer => "empty_answer",
        AskProviderOutcome::UnexpectedToolCall => "unexpected_tool_call",
        AskProviderOutcome::MissingModelIdentity => "missing_model_identity",
        AskProviderOutcome::UnexpectedModelIdentity { .. } => "unexpected_model_identity",
        AskProviderOutcome::MalformedResponse { .. } => "malformed_response",
        AskProviderOutcome::UnsupportedResponseShape { .. } => "unsupported_response_shape",
        AskProviderOutcome::RedirectRejected { .. } => "redirect_rejected",
        AskProviderOutcome::RateLimited { .. } => "rate_limited",
        AskProviderOutcome::AuthenticationFailure { .. } => "authentication_failure",
        AskProviderOutcome::ProviderFailure { .. } => "provider_failure",
        AskProviderOutcome::TransportFailure { .. } => "transport_failure",
        AskProviderOutcome::Timeout { .. } => "timeout",
        AskProviderOutcome::Cancelled => "cancelled",
        AskProviderOutcome::OversizedResponse { .. } => "oversized_response",
    }
}

#[tokio::test]
async fn valid_usage_and_metadata_survive_independent_answer_failures() {
    let usage = usage_fragment(100, 17);
    let cases = [
        (
            "missing message",
            format!(
                r#"{{"id":"chatcmpl-evidence","model":"loopback-model","choices":[{{"finish_reason":"stop"}}],{usage}}}"#
            ),
            "malformed_response",
            Some("stop"),
        ),
        (
            "invalid choices",
            format!(
                r#"{{"id":"chatcmpl-evidence","model":"loopback-model","choices":{{}}, {usage}}}"#
            ),
            "malformed_response",
            None,
        ),
        (
            "malformed response id",
            format!(
                r#"{{"id":42,"model":"loopback-model","choices":[{{"message":{{"role":"assistant","content":"answer"}},"finish_reason":"stop"}}],{usage}}}"#
            ),
            "malformed_response",
            Some("stop"),
        ),
        (
            "invalid finish reason type",
            format!(
                r#"{{"id":"chatcmpl-evidence","model":"loopback-model","choices":[{{"message":{{"role":"assistant","content":"answer"}},"finish_reason":42}}],{usage}}}"#
            ),
            "malformed_response",
            None,
        ),
        (
            "unsupported content",
            format!(
                r#"{{"id":"chatcmpl-evidence","model":"loopback-model","choices":[{{"message":{{"role":"assistant","content":[{{"type":"text","text":"answer"}}]}},"finish_reason":"stop"}}],{usage}}}"#
            ),
            "unsupported_response_shape",
            Some("stop"),
        ),
        (
            "unexpected tool call",
            format!(
                r#"{{"id":"chatcmpl-evidence","model":"loopback-model","choices":[{{"message":{{"role":"assistant","content":"text","tool_calls":[{{"id":"call"}}]}},"finish_reason":"stop"}}],{usage}}}"#
            ),
            "unexpected_tool_call",
            Some("stop"),
        ),
    ];

    for (name, body, expected_kind, expected_finish) in cases {
        let (completed, _, _, _) = invoke_with_body(body, "200 OK", 16 * 1024).await;
        assert_eq!(
            outcome_kind(&completed.exchange().outcome),
            expected_kind,
            "{name}: unexpected outcome"
        );
        let usage = completed
            .exchange()
            .usage
            .unwrap_or_else(|| panic!("{name}: usage evidence was discarded"));
        assert_eq!(usage.prompt_tokens, Some(100), "{name}: prompt evidence");
        assert_eq!(
            usage.completion_tokens,
            Some(17),
            "{name}: completion evidence"
        );
        assert_eq!(
            completed.exchange().metadata.returned_model.as_deref(),
            Some("loopback-model"),
            "{name}: returned model evidence"
        );
        assert_eq!(
            completed.exchange().metadata.finish_reason.as_deref(),
            expected_finish,
            "{name}: finish reason evidence"
        );
    }
}

#[tokio::test]
async fn malformed_usage_details_do_not_discard_valid_top_level_counters() {
    let body = r#"{"model":"loopback-model","choices":[{"message":{"role":"assistant","content":"answer"},"finish_reason":"stop"}],"usage":{"prompt_tokens":100,"completion_tokens":17,"total_tokens":117,"prompt_tokens_details":{"cached_tokens":"malformed"}}}"#.to_string();
    let (completed, _, _, _) = invoke_with_body(body, "200 OK", 16 * 1024).await;

    let usage = completed
        .exchange()
        .usage
        .expect("valid top-level usage counters must survive malformed details");
    assert_eq!(usage.prompt_tokens, Some(100));
    assert_eq!(usage.completion_tokens, Some(17));
    assert_eq!(usage.total_tokens, Some(117));
    assert_eq!(usage.cached_input_tokens, None);
    assert!(usage.contains_malformed_fields);
}

#[tokio::test]
async fn completely_malformed_json_has_no_manufactured_usage_evidence() {
    let (completed, _, _, _) = invoke_with_body("{".to_string(), "200 OK", 16 * 1024).await;

    assert!(matches!(
        completed.exchange().outcome,
        AskProviderOutcome::MalformedResponse { .. }
    ));
    assert!(completed.exchange().usage.is_none());
    assert_eq!(completed.exchange().metadata.returned_model, None);
}
