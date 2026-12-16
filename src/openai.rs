use crate::accounting::UsageObservation;
use crate::context::ContextSnapshot;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, USER_AGENT};
use reqwest::{Client, StatusCode, Url};
use serde::Serialize;
use serde_json::Value;
use std::error::Error;
use std::fmt;
use std::future::Future;
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const OPENAI_CHAT_COMPLETIONS_DIALECT: &str = "openai_chat_completions_nonstreaming";

/// Configuration for one explicit OpenAI-compatible chat-completions route.
/// The API key is stored privately and is never included in `Debug` output.
pub struct OpenAiCompatibleConfig {
    endpoint: Url,
    model: String,
    api_key: String,
    timeout: Duration,
    connect_timeout: Duration,
    max_response_bytes: usize,
    user_agent: Option<String>,
    opencode_session: Option<String>,
}

impl fmt::Debug for OpenAiCompatibleConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAiCompatibleConfig")
            .field("endpoint", &self.endpoint)
            .field("model", &self.model)
            .field("api_key", &"<redacted>")
            .field("timeout", &self.timeout)
            .field("connect_timeout", &self.connect_timeout)
            .field("max_response_bytes", &self.max_response_bytes)
            .field("user_agent", &self.user_agent)
            .field(
                "opencode_session",
                &self.opencode_session.as_ref().map(|_| "<present>"),
            )
            .finish()
    }
}

impl OpenAiCompatibleConfig {
    pub fn new(
        base_url: &str,
        model: impl Into<String>,
        api_key: impl Into<String>,
        timeout: Duration,
        connect_timeout: Duration,
        max_response_bytes: usize,
    ) -> Result<Self, ProviderConfigError> {
        let endpoint = chat_completions_endpoint(base_url)?;
        let model = model.into();
        if model.trim().is_empty() || model.chars().any(char::is_control) {
            return Err(ProviderConfigError::InvalidModel);
        }
        let api_key = api_key.into();
        if api_key.is_empty() || api_key.chars().any(char::is_control) {
            return Err(ProviderConfigError::MissingOrInvalidApiKey);
        }
        if timeout.is_zero() {
            return Err(ProviderConfigError::ZeroTimeout);
        }
        if connect_timeout.is_zero() || connect_timeout > timeout {
            return Err(ProviderConfigError::InvalidConnectTimeout);
        }
        if max_response_bytes == 0 {
            return Err(ProviderConfigError::ZeroResponseByteLimit);
        }

        Ok(Self {
            endpoint,
            model,
            api_key,
            timeout,
            connect_timeout,
            max_response_bytes,
            user_agent: None,
            opencode_session: None,
        })
    }

    /// Attach the client identification required by OpenCode Go for one
    /// one-shot conversation. This is crate-internal so generic loopback
    /// configuration cannot accidentally gain provider-specific authority.
    pub(crate) fn identify_as_opencode_go(&mut self, session_id: String) {
        self.user_agent = Some(crate::opencode_go::kriya_user_agent());
        self.opencode_session = Some(session_id);
    }

    pub fn endpoint(&self) -> &Url {
        &self.endpoint
    }

    /// Whether the configured host is loopback. This is only a transport
    /// boundary check; it is not evidence that the service is synthetic or
    /// free, so callers must still explicitly admit controlled test use.
    pub fn endpoint_is_loopback(&self) -> bool {
        is_loopback_host(&self.endpoint)
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    pub fn connect_timeout(&self) -> Duration {
        self.connect_timeout
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderConfigError {
    InvalidBaseUrl,
    UnsupportedScheme,
    NonLoopbackHttp,
    UrlContainsCredentialsQueryOrFragment,
    InvalidModel,
    MissingOrInvalidApiKey,
    ZeroTimeout,
    InvalidConnectTimeout,
    ZeroResponseByteLimit,
}

impl ProviderConfigError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::InvalidBaseUrl => "invalid_base_url",
            Self::UnsupportedScheme => "unsupported_scheme",
            Self::NonLoopbackHttp => "non_loopback_http",
            Self::UrlContainsCredentialsQueryOrFragment => {
                "url_contains_credentials_query_or_fragment"
            }
            Self::InvalidModel => "invalid_model",
            Self::MissingOrInvalidApiKey => "missing_or_invalid_api_key",
            Self::ZeroTimeout => "zero_timeout",
            Self::InvalidConnectTimeout => "invalid_connect_timeout",
            Self::ZeroResponseByteLimit => "zero_response_byte_limit",
        }
    }
}

impl fmt::Display for ProviderConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBaseUrl => write!(f, "provider base URL is invalid"),
            Self::UnsupportedScheme => write!(f, "provider base URL must use HTTPS, or HTTP only for loopback testing"),
            Self::NonLoopbackHttp => write!(
                f,
                "plain HTTP is allowed only for loopback provider routes because it would expose credentials and source context"
            ),
            Self::UrlContainsCredentialsQueryOrFragment => write!(
                f,
                "provider base URL must not contain credentials, a query string, or a fragment"
            ),
            Self::InvalidModel => write!(f, "model identifier must be nonempty and contain no control characters"),
            Self::MissingOrInvalidApiKey => write!(f, "API key is missing or contains unsupported control characters"),
            Self::ZeroTimeout => write!(f, "total request timeout must be positive"),
            Self::InvalidConnectTimeout => write!(
                f,
                "connection timeout must be positive and no longer than the total request timeout"
            ),
            Self::ZeroResponseByteLimit => write!(f, "maximum response bytes must be positive"),
        }
    }
}

impl Error for ProviderConfigError {}

fn chat_completions_endpoint(base_url: &str) -> Result<Url, ProviderConfigError> {
    let url = Url::parse(base_url).map_err(|_| ProviderConfigError::InvalidBaseUrl)?;
    if url.scheme() != "https" && url.scheme() != "http" {
        return Err(ProviderConfigError::UnsupportedScheme);
    }
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(ProviderConfigError::UrlContainsCredentialsQueryOrFragment);
    }
    if url.scheme() == "http" && !is_loopback_host(&url) {
        return Err(ProviderConfigError::NonLoopbackHttp);
    }

    let mut endpoint = url.as_str().trim_end_matches('/').to_string();
    endpoint.push_str("/chat/completions");
    Url::parse(&endpoint).map_err(|_| ProviderConfigError::InvalidBaseUrl)
}

fn is_loopback_host(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    host.parse::<IpAddr>()
        .map(|ip| ip.is_loopback())
        .unwrap_or(false)
}

/// Render the exact lossless file evidence into the single user message used
/// by this small dialect. The markers and byte counts are metadata; file bytes
/// themselves are copied without rewriting, truncation, summarization, or
/// encoding conversion.
pub fn render_user_content(snapshot: &ContextSnapshot) -> String {
    let mut output = String::new();
    output.push_str("Question:\n");
    output.push_str(snapshot.question());
    output.push_str("\n\nThe following file contents are exact UTF-8 source bytes supplied for this question. Marker lines and metadata are not file content.\n");

    for (index, file) in snapshot.files().iter().enumerate() {
        output.push_str(&format!(
            "\n--- BEGIN FILE {}: {} ({} bytes, sha256 {}) ---\n",
            index + 1,
            file.logical_path(),
            file.byte_count(),
            file.sha256()
        ));
        output.push_str(file.content());
        output.push_str(&format!(
            "\n--- END FILE {}: {} ---\n",
            index + 1,
            file.logical_path()
        ));
    }
    output
}

pub struct SerializedChatCompletionRequest {
    body: Vec<u8>,
    user_content_bytes: usize,
}

impl SerializedChatCompletionRequest {
    pub fn bytes(&self) -> &[u8] {
        &self.body
    }

    pub fn len(&self) -> usize {
        self.body.len()
    }

    pub fn is_empty(&self) -> bool {
        self.body.is_empty()
    }

    pub fn user_content_bytes(&self) -> usize {
        self.user_content_bytes
    }
}

#[derive(Serialize)]
struct ChatCompletionRequest<'a> {
    model: &'a str,
    messages: [ChatMessage<'a>; 2],
    max_completion_tokens: u64,
    stream: bool,
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'static str,
    content: &'a str,
}

/// Serialize one non-streaming chat-completion request. No tool schema,
/// sampling override, retry directive, memory lookup, or provider-specific
/// extension is included.
pub(crate) fn serialize_chat_completion_request(
    snapshot: &ContextSnapshot,
    model: &str,
    max_completion_tokens: u64,
) -> Result<SerializedChatCompletionRequest, serde_json::Error> {
    let user_content = render_user_content(snapshot);
    let user_content_bytes = user_content.len();
    let request = ChatCompletionRequest {
        model,
        messages: [
            ChatMessage {
                role: "system",
                content: snapshot.instructions(),
            },
            ChatMessage {
                role: "user",
                content: &user_content,
            },
        ],
        max_completion_tokens,
        stream: false,
    };
    let body = serde_json::to_vec(&request)?;
    Ok(SerializedChatCompletionRequest {
        body,
        user_content_bytes,
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProviderExchangeMetadata {
    pub dialect: String,
    pub endpoint: String,
    pub requested_model: String,
    pub returned_model: Option<String>,
    pub response_id: Option<String>,
    pub finish_reason: Option<String>,
    pub request_bytes: usize,
    pub response_bytes: usize,
    pub dispatch_attempts: usize,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AskProviderOutcome {
    Answer {
        answer: String,
    },
    Refusal {
        refusal: String,
    },
    Truncated {
        partial_answer: String,
    },
    EmptyAnswer,
    UnexpectedToolCall,
    MissingModelIdentity,
    UnexpectedModelIdentity {
        requested_model: String,
        returned_model: String,
    },
    MalformedResponse {
        detail: String,
    },
    UnsupportedResponseShape {
        detail: String,
    },
    RedirectRejected {
        status: u16,
    },
    RateLimited {
        status: u16,
    },
    AuthenticationFailure {
        status: u16,
    },
    ProviderFailure {
        status: u16,
    },
    TransportFailure {
        detail: String,
    },
    Timeout {
        after_ms: u64,
    },
    Cancelled,
    OversizedResponse {
        limit: usize,
    },
}

impl AskProviderOutcome {
    pub fn answer(&self) -> Option<&str> {
        match self {
            Self::Answer { answer } => Some(answer),
            _ => None,
        }
    }

    pub fn is_answer(&self) -> bool {
        matches!(self, Self::Answer { .. })
    }

    pub fn unresolved_remote_use(&self) -> bool {
        matches!(self, Self::Timeout { .. } | Self::Cancelled)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProviderExchange {
    pub metadata: ProviderExchangeMetadata,
    pub usage: Option<UsageObservation>,
    pub outcome: AskProviderOutcome,
}

/// Dispatch exactly one serialized request. Redirects and retries are disabled.
/// Dropping the in-flight future on cancellation is the transport cancellation
/// mechanism; no second request is started afterwards. This crate-internal
/// transport primitive is reachable publicly only through an owned prepared
/// operation, which binds the approved configuration to the serialized bytes.
pub(crate) async fn invoke_openai_chat_completion(
    config: &OpenAiCompatibleConfig,
    request: SerializedChatCompletionRequest,
    cancellation: impl Future<Output = ()>,
) -> ProviderExchange {
    let started = Instant::now();
    let request_bytes = request.len();
    let dispatch_attempts = Arc::new(AtomicUsize::new(0));
    let observed_requests = Arc::clone(&dispatch_attempts);

    let outcome_and_response = async move {
        let client = match Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .no_proxy()
            .connect_timeout(config.connect_timeout)
            .build()
        {
            Ok(client) => client,
            Err(_) => {
                return (
                    AskProviderOutcome::TransportFailure {
                        detail: "HTTP client initialization failed".to_string(),
                    },
                    None,
                    0,
                    None,
                    None,
                    None,
                )
            }
        };

        let mut http_request = client
            .post(config.endpoint.clone())
            .header(CONTENT_TYPE, "application/json")
            .header(AUTHORIZATION, format!("Bearer {}", config.api_key))
            .body(request.body);
        if let Some(user_agent) = &config.user_agent {
            http_request = http_request.header(USER_AGENT, user_agent);
        }
        if let Some(session) = &config.opencode_session {
            http_request = http_request.header("x-opencode-session", session);
        }
        observed_requests.fetch_add(1, Ordering::SeqCst);
        let response = http_request.send().await;
        let mut response = match response {
            Ok(response) => response,
            Err(error) => {
                let outcome = if error.is_timeout() {
                    AskProviderOutcome::Timeout {
                        after_ms: started.elapsed().as_millis() as u64,
                    }
                } else {
                    AskProviderOutcome::TransportFailure {
                        detail: classify_transport_error(&error).to_string(),
                    }
                };
                return (outcome, None, 0, None, None, None);
            }
        };

        let status = response.status().as_u16();
        let mut body = Vec::new();
        if response
            .content_length()
            .is_some_and(|length| length > config.max_response_bytes as u64)
        {
            return (
                AskProviderOutcome::OversizedResponse {
                    limit: config.max_response_bytes,
                },
                None,
                0,
                None,
                None,
                None,
            );
        }

        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if body.len().saturating_add(chunk.len()) > config.max_response_bytes {
                        return (
                            AskProviderOutcome::OversizedResponse {
                                limit: config.max_response_bytes,
                            },
                            None,
                            0,
                            None,
                            None,
                            None,
                        );
                    }
                    body.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(_) => {
                    return (
                        AskProviderOutcome::TransportFailure {
                            detail: "response body could not be read".to_string(),
                        },
                        None,
                        0,
                        None,
                        None,
                        None,
                    )
                }
            }
        }

        if status_redirection(status) {
            return (
                AskProviderOutcome::RedirectRejected { status },
                None,
                body.len(),
                None,
                None,
                None,
            );
        }
        if status == StatusCode::UNAUTHORIZED.as_u16() || status == StatusCode::FORBIDDEN.as_u16() {
            return (
                AskProviderOutcome::AuthenticationFailure { status },
                None,
                body.len(),
                None,
                None,
                None,
            );
        }
        if status == StatusCode::TOO_MANY_REQUESTS.as_u16() {
            return (
                AskProviderOutcome::RateLimited { status },
                None,
                body.len(),
                None,
                None,
                None,
            );
        }
        if !(200..=299).contains(&status) {
            return (
                AskProviderOutcome::ProviderFailure { status },
                None,
                body.len(),
                None,
                None,
                None,
            );
        }

        match parse_success_body(&body, config.model()) {
            Ok(parsed) => (
                parsed.outcome,
                parsed.usage,
                body.len(),
                parsed.model,
                parsed.response_id,
                parsed.finish_reason,
            ),
            Err(outcome) => (outcome, None, body.len(), None, None, None),
        }
    };

    let with_deadline = tokio::time::timeout(config.timeout, outcome_and_response);
    let (outcome, usage, response_bytes, model, response_id, finish_reason) = tokio::select! {
        () = cancellation => {
            (AskProviderOutcome::Cancelled, None, 0, None, None, None)
        }
        result = with_deadline => {
            match result {
                Ok(values) => values,
                Err(_) => (AskProviderOutcome::Timeout { after_ms: started.elapsed().as_millis() as u64 }, None, 0, None, None, None),
            }
        }
    };

    ProviderExchange {
        metadata: ProviderExchangeMetadata {
            dialect: OPENAI_CHAT_COMPLETIONS_DIALECT.to_string(),
            endpoint: config.endpoint.to_string(),
            requested_model: config.model.clone(),
            returned_model: model,
            response_id,
            finish_reason,
            request_bytes,
            response_bytes,
            dispatch_attempts: dispatch_attempts.load(Ordering::SeqCst),
            duration_ms: started.elapsed().as_millis() as u64,
        },
        usage,
        outcome,
    }
}

fn classify_transport_error(error: &reqwest::Error) -> &'static str {
    if error.is_connect() {
        "connection failed"
    } else if error.is_request() {
        "request construction failed"
    } else if error.is_body() || error.is_decode() {
        "response body transfer failed"
    } else {
        "transport failure"
    }
}

fn status_redirection(status: u16) -> bool {
    (300..=399).contains(&status)
}

struct ParsedSuccess {
    outcome: AskProviderOutcome,
    usage: Option<UsageObservation>,
    model: Option<String>,
    response_id: Option<String>,
    finish_reason: Option<String>,
}

struct AnswerInterpretation {
    outcome: AskProviderOutcome,
    finish_reason: Option<String>,
}

fn parse_success_body(
    body: &[u8],
    requested_model: &str,
) -> Result<ParsedSuccess, AskProviderOutcome> {
    let value: Value =
        serde_json::from_slice(body).map_err(|_| AskProviderOutcome::MalformedResponse {
            detail: "response body is not valid JSON".to_string(),
        })?;
    let object = value
        .as_object()
        .ok_or_else(|| AskProviderOutcome::MalformedResponse {
            detail: "response JSON is not an object".to_string(),
        })?;

    let mut malformed_metadata = None;
    let model = match optional_string_field(&value, "model") {
        Ok(model) => model,
        Err(detail) => {
            malformed_metadata = Some(detail);
            None
        }
    };
    let response_id = match optional_string_field(&value, "id") {
        Ok(response_id) => response_id,
        Err(detail) => {
            if malformed_metadata.is_none() {
                malformed_metadata = Some(detail);
            }
            None
        }
    };
    let usage = match object.get("usage") {
        None | Some(Value::Null) => None,
        Some(raw_usage) => Some(parse_usage(raw_usage)),
    };

    // Interpret answer-shaped evidence independently from metadata and usage.
    // Even when model identity takes precedence as the typed outcome, finish
    // metadata remains available for diagnostics instead of being discarded.
    let answer = interpret_answer(object);

    let outcome = match model.as_deref() {
        None if malformed_metadata.is_none() => AskProviderOutcome::MissingModelIdentity,
        Some(returned_model) if returned_model != requested_model => {
            AskProviderOutcome::UnexpectedModelIdentity {
                requested_model: requested_model.to_string(),
                returned_model: returned_model.to_string(),
            }
        }
        _ => match malformed_metadata {
            Some(detail) => AskProviderOutcome::MalformedResponse { detail },
            None => answer.outcome,
        },
    };

    Ok(ParsedSuccess {
        outcome,
        usage,
        model,
        response_id,
        finish_reason: answer.finish_reason,
    })
}

fn interpret_answer(object: &serde_json::Map<String, Value>) -> AnswerInterpretation {
    let Some(choices) = object.get("choices").and_then(Value::as_array) else {
        return malformed_answer("response does not contain a choices array", None);
    };
    if choices.is_empty() {
        return AnswerInterpretation {
            outcome: AskProviderOutcome::EmptyAnswer,
            finish_reason: None,
        };
    }
    if choices.len() != 1 {
        return AnswerInterpretation {
            outcome: AskProviderOutcome::UnsupportedResponseShape {
                detail: "response contains multiple choices".to_string(),
            },
            finish_reason: None,
        };
    }

    let Some(choice) = choices[0].as_object() else {
        return malformed_answer("response choice is not an object", None);
    };
    let finish_reason = match choice.get("finish_reason") {
        None | Some(Value::Null) => None,
        Some(Value::String(reason)) => Some(reason.clone()),
        Some(_) => {
            return malformed_answer("finish reason is not a string", None);
        }
    };
    let Some(message) = choice.get("message").and_then(Value::as_object) else {
        return malformed_answer(
            "response choice does not contain a message object",
            finish_reason,
        );
    };
    if message.get("role").and_then(Value::as_str) != Some("assistant") {
        return AnswerInterpretation {
            outcome: AskProviderOutcome::UnsupportedResponseShape {
                detail: "response message role is not assistant".to_string(),
            },
            finish_reason,
        };
    }

    let has_tool_call = message
        .get("tool_calls")
        .is_some_and(|value| !value.is_null())
        || message
            .get("function_call")
            .is_some_and(|value| !value.is_null())
        || finish_reason.as_deref() == Some("tool_calls")
        || finish_reason.as_deref() == Some("function_call");
    if has_tool_call {
        return AnswerInterpretation {
            outcome: AskProviderOutcome::UnexpectedToolCall,
            finish_reason,
        };
    }

    let refusal = match message.get("refusal") {
        None | Some(Value::Null) => None,
        Some(Value::String(refusal)) if !refusal.trim().is_empty() => Some(refusal.clone()),
        Some(Value::String(_)) => None,
        Some(_) => {
            return AnswerInterpretation {
                outcome: AskProviderOutcome::UnsupportedResponseShape {
                    detail: "response refusal is not a string".to_string(),
                },
                finish_reason,
            }
        }
    };
    if let Some(refusal) = refusal {
        return AnswerInterpretation {
            outcome: AskProviderOutcome::Refusal { refusal },
            finish_reason,
        };
    }

    let content = match message.get("content") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(content)) => content.clone(),
        Some(_) => {
            return AnswerInterpretation {
                outcome: AskProviderOutcome::UnsupportedResponseShape {
                    detail: "assistant content is not a plain string".to_string(),
                },
                finish_reason,
            }
        }
    };

    let outcome = match finish_reason.as_deref() {
        Some("stop") => {
            if content.trim().is_empty() {
                AskProviderOutcome::EmptyAnswer
            } else {
                AskProviderOutcome::Answer { answer: content }
            }
        }
        Some("length") => AskProviderOutcome::Truncated {
            partial_answer: content,
        },
        Some("content_filter") => AskProviderOutcome::Refusal {
            refusal: "provider content filter refused the request".to_string(),
        },
        Some(_) => AskProviderOutcome::UnsupportedResponseShape {
            detail: "response finish reason is unsupported".to_string(),
        },
        None => {
            if content.trim().is_empty() {
                AskProviderOutcome::EmptyAnswer
            } else {
                AskProviderOutcome::UnsupportedResponseShape {
                    detail: "response finish reason is missing".to_string(),
                }
            }
        }
    };

    AnswerInterpretation {
        outcome,
        finish_reason,
    }
}

fn malformed_answer(detail: &str, finish_reason: Option<String>) -> AnswerInterpretation {
    AnswerInterpretation {
        outcome: AskProviderOutcome::MalformedResponse {
            detail: detail.to_string(),
        },
        finish_reason,
    }
}

fn optional_string_field(value: &Value, field: &str) -> Result<Option<String>, String> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(format!("response field `{field}` is not a string")),
    }
}

fn parse_usage(value: &Value) -> UsageObservation {
    let mut contains_malformed_fields = false;
    let Some(object) = value.as_object() else {
        return UsageObservation {
            contains_malformed_fields: true,
            ..UsageObservation::default()
        };
    };

    let prompt_tokens =
        optional_u64_evidence(object, "prompt_tokens", &mut contains_malformed_fields);
    let cached_input_tokens = usage_detail_u64(
        object,
        "prompt_tokens_details",
        "cached_tokens",
        &mut contains_malformed_fields,
    );
    let cache_write_tokens = usage_detail_u64(
        object,
        "prompt_tokens_details",
        "cache_write_tokens",
        &mut contains_malformed_fields,
    );
    let completion_tokens =
        optional_u64_evidence(object, "completion_tokens", &mut contains_malformed_fields);
    let reasoning_tokens = usage_detail_u64(
        object,
        "completion_tokens_details",
        "reasoning_tokens",
        &mut contains_malformed_fields,
    );
    let total_tokens =
        optional_u64_evidence(object, "total_tokens", &mut contains_malformed_fields);

    UsageObservation {
        prompt_tokens,
        cached_input_tokens,
        cache_write_tokens,
        completion_tokens,
        reasoning_tokens,
        total_tokens,
        contains_malformed_fields,
    }
}

fn usage_detail_u64(
    object: &serde_json::Map<String, Value>,
    object_field: &str,
    counter_field: &str,
    contains_malformed_fields: &mut bool,
) -> Option<u64> {
    match object.get(object_field) {
        None | Some(Value::Null) => None,
        Some(Value::Object(details)) => {
            optional_u64_evidence(details, counter_field, contains_malformed_fields)
        }
        Some(_) => {
            *contains_malformed_fields = true;
            None
        }
    }
}

fn optional_u64_evidence(
    object: &serde_json::Map<String, Value>,
    field: &str,
    contains_malformed_fields: &mut bool,
) -> Option<u64> {
    match object.get(field) {
        None | Some(Value::Null) => None,
        Some(Value::Number(number)) => match number.as_u64() {
            Some(value) => Some(value),
            None => {
                *contains_malformed_fields = true;
                None
            }
        },
        Some(_) => {
            *contains_malformed_fields = true;
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{build_context_snapshot, ContextLimits};
    use std::path::PathBuf;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn opencode_go_identification_headers_are_bound_to_transport() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut raw = Vec::new();
            let mut chunk = [0_u8; 4096];
            let header_end = loop {
                let read = stream.read(&mut chunk).await.unwrap();
                assert!(read > 0);
                raw.extend_from_slice(&chunk[..read]);
                if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
                    break position + 4;
                }
            };
            let headers = String::from_utf8(raw[..header_end].to_vec()).unwrap();
            let content_length = headers
                .split("\r\n")
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|value| value.trim().parse::<usize>().ok())
                })
                .unwrap();
            while raw.len() < header_end + content_length {
                let read = stream.read(&mut chunk).await.unwrap();
                assert!(read > 0);
                raw.extend_from_slice(&chunk[..read]);
            }
            let body = br#"{"id":"chatcmpl-test","model":"loopback-model","choices":[{"message":{"role":"assistant","content":"ok"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1,"total_tokens":2}}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                String::from_utf8_lossy(body)
            );
            stream.write_all(response.as_bytes()).await.unwrap();
            (headers, raw[header_end..].to_vec())
        });

        let temp = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(temp.path()).unwrap();
        std::fs::write(root.join("source.rs"), "fn answer() -> u8 { 42 }\n").unwrap();
        let snapshot = build_context_snapshot(
            &root,
            &[PathBuf::from("source.rs")],
            "What does answer return?",
            &ContextLimits::default(),
        )
        .unwrap();
        let mut config = OpenAiCompatibleConfig::new(
            &format!("http://{address}/v1"),
            "loopback-model",
            "dummy-opencode-key",
            Duration::from_secs(2),
            Duration::from_millis(250),
            16_384,
        )
        .unwrap();
        config.identify_as_opencode_go("ses_kriya_test".to_string());
        let serialized =
            serialize_chat_completion_request(&snapshot, "loopback-model", 16).unwrap();

        let exchange =
            invoke_openai_chat_completion(&config, serialized, std::future::pending()).await;
        let (headers, body) = server.await.unwrap();

        assert!(headers.to_ascii_lowercase().contains("user-agent: kriya/"));
        assert!(headers
            .to_ascii_lowercase()
            .contains("x-opencode-session: ses_kriya_test"));
        assert!(headers
            .to_ascii_lowercase()
            .contains("authorization: bearer dummy-opencode-key"));
        let request_json: Value = serde_json::from_slice(&body).unwrap();
        assert!(request_json.get("tools").is_none());
        assert_eq!(request_json["stream"], false);
        assert!(exchange.outcome.is_answer());
    }
}
