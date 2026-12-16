use crate::accounting::RateCard;
use reqwest::header::USER_AGENT;
use reqwest::{Client, StatusCode};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const OPENCODE_GO_PROVIDER: &str = "opencode-go";
pub const OPENCODE_GO_MODEL: &str = "muse-ember-1.1-free";
const OPENCODE_GO_MODEL_NAME: &str = "Muse Ember 1.1 Free";
const OPENCODE_GO_CANONICAL_ID: &str = "meta/muse-ember-1.1";
pub const OPENCODE_GO_BASE_URL: &str = "https://opencode.ai/inference/go/openai/v1";
pub const OPENCODE_GO_CHAT_COMPLETIONS_ENDPOINT: &str =
    "https://opencode.ai/inference/go/openai/v1/chat/completions";
pub const OPENCODE_GO_CATALOG_URL: &str = "https://opencode.ai/inference/go/v1/models";
pub const OPENCODE_GO_API_KEY_ENV: &str = "OPENCODE_GO_API_KEY";
pub const OPENCODE_GO_DEFAULT_MAX_OUTPUT_TOKENS: u64 = 4_096;
pub const OPENCODE_GO_MAX_OUTPUT_TOKENS: u64 = 4_096;
pub const OPENCODE_GO_DEFAULT_TIMEOUT_MS: u64 = 120_000;
pub const OPENCODE_GO_MAX_TIMEOUT_MS: u64 = 120_000;
pub const OPENCODE_GO_DEFAULT_CONNECT_TIMEOUT_MS: u64 = 10_000;
pub const OPENCODE_GO_MAX_CONNECT_TIMEOUT_MS: u64 = 10_000;

const MAX_CATALOG_BYTES: usize = 1024 * 1024;
const CATALOG_TIMEOUT: Duration = Duration::from_secs(10);
const CATALOG_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
pub const OPENCODE_GO_QUALIFICATION_MAX_AGE_MS: u64 = 60_000;

/// Evidence that the exact OpenCode Go/Muse Ember route currently advertises
/// zero text-inference prices. Values are private because the evidence is
/// meaningful only when derived from the bounded catalog retrieval/validation
/// path and while fresh.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenCodeGoZeroPriceQualification {
    rates: RateCard,
    catalog_sha256: String,
    retrieved_at_unix_ms: u64,
    context_limit_tokens: u64,
    output_limit_tokens: u64,
    recommended_api: String,
    limited_regions: bool,
    training_on_data: bool,
}

impl OpenCodeGoZeroPriceQualification {
    pub(crate) fn rates(&self) -> &RateCard {
        &self.rates
    }

    pub fn catalog_sha256(&self) -> &str {
        &self.catalog_sha256
    }

    pub fn retrieved_at_unix_ms(&self) -> u64 {
        self.retrieved_at_unix_ms
    }

    pub fn context_limit_tokens(&self) -> u64 {
        self.context_limit_tokens
    }

    pub fn output_limit_tokens(&self) -> u64 {
        self.output_limit_tokens
    }

    pub fn recommended_api(&self) -> &str {
        &self.recommended_api
    }

    pub fn limited_regions(&self) -> bool {
        self.limited_regions
    }

    pub fn training_on_data(&self) -> bool {
        self.training_on_data
    }

    pub(crate) fn ensure_fresh(&self) -> Result<(), OpenCodeGoQualificationError> {
        let now = unix_time_ms()?;
        self.ensure_fresh_at(now)
    }

    fn ensure_fresh_at(&self, now_unix_ms: u64) -> Result<(), OpenCodeGoQualificationError> {
        if now_unix_ms < self.retrieved_at_unix_ms {
            return Err(OpenCodeGoQualificationError::CatalogFreshnessUnavailable);
        }
        let age_ms = now_unix_ms - self.retrieved_at_unix_ms;
        if age_ms > OPENCODE_GO_QUALIFICATION_MAX_AGE_MS {
            return Err(OpenCodeGoQualificationError::StaleCatalog {
                age_ms,
                max_age_ms: OPENCODE_GO_QUALIFICATION_MAX_AGE_MS,
            });
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn set_retrieved_at_unix_ms_for_tests(&mut self, retrieved_at_unix_ms: u64) {
        self.retrieved_at_unix_ms = retrieved_at_unix_ms;
    }

    pub fn report(&self) -> OpenCodeGoQualificationReport {
        OpenCodeGoQualificationReport {
            provider: OPENCODE_GO_PROVIDER.to_string(),
            model: OPENCODE_GO_MODEL.to_string(),
            endpoint: OPENCODE_GO_CHAT_COMPLETIONS_ENDPOINT.to_string(),
            catalog_url: OPENCODE_GO_CATALOG_URL.to_string(),
            catalog_sha256: self.catalog_sha256.clone(),
            catalog_retrieved_at_unix_ms: self.retrieved_at_unix_ms,
            catalog_max_age_ms: OPENCODE_GO_QUALIFICATION_MAX_AGE_MS,
            context_limit_tokens: self.context_limit_tokens,
            provider_output_limit_tokens: self.output_limit_tokens,
            application_output_limit_tokens: OPENCODE_GO_MAX_OUTPUT_TOKENS,
            native_api: self.recommended_api.clone(),
            chat_completions_translation: "OpenCode documents Chat Completions translation for Go text models; exact Ember compatibility requires live smoke evidence".to_string(),
            input_price_usd_micros_per_million_tokens: 0,
            cached_input_price_usd_micros_per_million_tokens: 0,
            output_price_usd_micros_per_million_tokens: 0,
            pricing_evidence: "current public catalog exact text input, cached-read and output prices are numeric zero".to_string(),
            pricing_guarantee: "catalog validation is fail-closed evidence, not a transactional billing guarantee; provider-side pricing drift after retrieval or undocumented balance fallback cannot be excluded locally".to_string(),
            documentation_observed_on: "2026-12-16".to_string(),
            server_side_usage_limits: "OpenCode documentation describes free-model request limits; exact current daily/quota state is not exposed in the public catalog and a quota rejection must be preserved as a failed request".to_string(),
            account_balance_fallback: "OpenCode Go documents a workspace Use balance fallback after usage limits; Kriya cannot inspect or change that setting, so the owner must ensure it is disabled before live zero-spend use".to_string(),
            training_on_data: self.training_on_data,
            documented_data_retention_days: 30,
            limited_regions: self.limited_regions,
            user_agent: kriya_user_agent(),
            session_header: "x-opencode-session present; derived from the reviewed one-shot context snapshot digest".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OpenCodeGoQualificationReport {
    pub provider: String,
    pub model: String,
    pub endpoint: String,
    pub catalog_url: String,
    pub catalog_sha256: String,
    pub catalog_retrieved_at_unix_ms: u64,
    pub catalog_max_age_ms: u64,
    pub context_limit_tokens: u64,
    pub provider_output_limit_tokens: u64,
    pub application_output_limit_tokens: u64,
    pub native_api: String,
    pub chat_completions_translation: String,
    pub input_price_usd_micros_per_million_tokens: u64,
    pub cached_input_price_usd_micros_per_million_tokens: u64,
    pub output_price_usd_micros_per_million_tokens: u64,
    pub pricing_evidence: String,
    pub pricing_guarantee: String,
    pub documentation_observed_on: String,
    pub server_side_usage_limits: String,
    pub account_balance_fallback: String,
    pub training_on_data: bool,
    pub documented_data_retention_days: u64,
    pub limited_regions: bool,
    pub user_agent: String,
    pub session_header: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenCodeGoQualificationError {
    CatalogTransport { detail: &'static str },
    CatalogTimeout,
    CatalogRedirect { status: u16 },
    CatalogHttpStatus { status: u16 },
    CatalogTooLarge { limit: usize },
    CatalogMalformed { detail: String },
    MissingModel { model: String },
    DuplicateModel { model: String },
    MissingPricingEvidence { dimension: String },
    PositivePrice { dimension: String },
    UnsupportedPricingDimension { path: String },
    UnsupportedModelMetadata { detail: String },
    CatalogFreshnessUnavailable,
    StaleCatalog { age_ms: u64, max_age_ms: u64 },
}

impl OpenCodeGoQualificationError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::CatalogTransport { .. } => "opencode_go_catalog_transport_failure",
            Self::CatalogTimeout => "opencode_go_catalog_timeout",
            Self::CatalogRedirect { .. } => "opencode_go_catalog_redirect_rejected",
            Self::CatalogHttpStatus { .. } => "opencode_go_catalog_http_failure",
            Self::CatalogTooLarge { .. } => "opencode_go_catalog_too_large",
            Self::CatalogMalformed { .. } => "opencode_go_catalog_malformed",
            Self::MissingModel { .. } => "opencode_go_model_missing",
            Self::DuplicateModel { .. } => "opencode_go_model_duplicated",
            Self::MissingPricingEvidence { .. } => "opencode_go_missing_pricing_evidence",
            Self::PositivePrice { .. } => "opencode_go_positive_price",
            Self::UnsupportedPricingDimension { .. } => "opencode_go_unsupported_pricing_dimension",
            Self::UnsupportedModelMetadata { .. } => "opencode_go_unsupported_model_metadata",
            Self::CatalogFreshnessUnavailable => "opencode_go_catalog_freshness_unavailable",
            Self::StaleCatalog { .. } => "opencode_go_stale_catalog",
        }
    }
}

impl fmt::Display for OpenCodeGoQualificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CatalogTransport { detail } => {
                write!(f, "OpenCode Go catalog retrieval failed: {detail}")
            }
            Self::CatalogTimeout => write!(f, "OpenCode Go catalog retrieval timed out"),
            Self::CatalogRedirect { status } => write!(
                f,
                "OpenCode Go catalog returned redirect status {status}; redirects are not followed"
            ),
            Self::CatalogHttpStatus { status } => {
                write!(f, "OpenCode Go catalog returned HTTP status {status}")
            }
            Self::CatalogTooLarge { limit } => write!(
                f,
                "OpenCode Go catalog exceeded the {limit}-byte response limit"
            ),
            Self::CatalogMalformed { detail } => {
                write!(f, "OpenCode Go catalog is malformed: {detail}")
            }
            Self::MissingModel { model } => write!(
                f,
                "OpenCode Go catalog does not contain the exact approved model `{model}`"
            ),
            Self::DuplicateModel { model } => write!(
                f,
                "OpenCode Go catalog contains duplicate entries for approved model `{model}`"
            ),
            Self::MissingPricingEvidence { dimension } => write!(
                f,
                "OpenCode Go catalog omits required zero-pricing evidence for {dimension}"
            ),
            Self::PositivePrice { dimension } => write!(
                f,
                "OpenCode Go catalog reports a nonzero price for {dimension}; zero-spend use is refused"
            ),
            Self::UnsupportedPricingDimension { path } => write!(
                f,
                "OpenCode Go catalog contains unsupported pricing dimension or structure at {path}"
            ),
            Self::UnsupportedModelMetadata { detail } => {
                write!(f, "OpenCode Go model metadata is unsupported: {detail}")
            }
            Self::CatalogFreshnessUnavailable => {
                write!(f, "OpenCode Go catalog freshness cannot be established")
            }
            Self::StaleCatalog { age_ms, max_age_ms } => write!(
                f,
                "OpenCode Go catalog qualification is {age_ms} ms old, exceeding the {max_age_ms} ms freshness bound"
            ),
        }
    }
}

impl Error for OpenCodeGoQualificationError {}

/// Retrieve the public OpenCode Go catalog without credentials and validate
/// the exact Muse Ember free route. This is not an inference request and never
/// includes an API key. The returned opaque evidence must be used promptly;
/// preparation rejects it once the freshness bound has elapsed.
pub async fn fetch_current_zero_price_qualification(
) -> Result<OpenCodeGoZeroPriceQualification, OpenCodeGoQualificationError> {
    let body = fetch_catalog_body(OPENCODE_GO_CATALOG_URL).await?;
    let retrieved_at_unix_ms = unix_time_ms()?;
    validate_catalog(&body, retrieved_at_unix_ms)
}

async fn fetch_catalog_body(url: &str) -> Result<Vec<u8>, OpenCodeGoQualificationError> {
    let retrieval = async {
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .no_proxy()
            .connect_timeout(CATALOG_CONNECT_TIMEOUT)
            .build()
            .map_err(|_| OpenCodeGoQualificationError::CatalogTransport {
                detail: "HTTP client initialization failed",
            })?;
        let mut response = client
            .get(url)
            .header(USER_AGENT, kriya_user_agent())
            .send()
            .await
            .map_err(|error| OpenCodeGoQualificationError::CatalogTransport {
                detail: if error.is_connect() {
                    "connection failed"
                } else if error.is_timeout() {
                    "connection timed out"
                } else {
                    "request failed"
                },
            })?;
        let status = response.status().as_u16();
        if (300..=399).contains(&status) {
            return Err(OpenCodeGoQualificationError::CatalogRedirect { status });
        }
        if status != StatusCode::OK.as_u16() {
            return Err(OpenCodeGoQualificationError::CatalogHttpStatus { status });
        }
        if response
            .content_length()
            .is_some_and(|length| length > MAX_CATALOG_BYTES as u64)
        {
            return Err(OpenCodeGoQualificationError::CatalogTooLarge {
                limit: MAX_CATALOG_BYTES,
            });
        }

        let mut body = Vec::new();
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if body.len().saturating_add(chunk.len()) > MAX_CATALOG_BYTES {
                        return Err(OpenCodeGoQualificationError::CatalogTooLarge {
                            limit: MAX_CATALOG_BYTES,
                        });
                    }
                    body.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(_) => {
                    return Err(OpenCodeGoQualificationError::CatalogTransport {
                        detail: "response body could not be read",
                    })
                }
            }
        }
        Ok(body)
    };

    match tokio::time::timeout(CATALOG_TIMEOUT, retrieval).await {
        Ok(result) => result,
        Err(_) => Err(OpenCodeGoQualificationError::CatalogTimeout),
    }
}

pub(crate) fn validate_catalog(
    body: &[u8],
    retrieved_at_unix_ms: u64,
) -> Result<OpenCodeGoZeroPriceQualification, OpenCodeGoQualificationError> {
    let value: Value = serde_json::from_slice(body).map_err(|_| {
        OpenCodeGoQualificationError::CatalogMalformed {
            detail: "body is not valid JSON".to_string(),
        }
    })?;
    let root = value
        .as_object()
        .ok_or_else(|| OpenCodeGoQualificationError::CatalogMalformed {
            detail: "top-level value is not an object".to_string(),
        })?;
    let data = root.get("data").and_then(Value::as_array).ok_or_else(|| {
        OpenCodeGoQualificationError::CatalogMalformed {
            detail: "top-level `data` is not an array".to_string(),
        }
    })?;
    let mut matches = data
        .iter()
        .filter(|entry| entry.get("id").and_then(Value::as_str) == Some(OPENCODE_GO_MODEL));
    let Some(model) = matches.next() else {
        return Err(OpenCodeGoQualificationError::MissingModel {
            model: OPENCODE_GO_MODEL.to_string(),
        });
    };
    if matches.next().is_some() {
        return Err(OpenCodeGoQualificationError::DuplicateModel {
            model: OPENCODE_GO_MODEL.to_string(),
        });
    }
    if !model.is_object() {
        return Err(OpenCodeGoQualificationError::CatalogMalformed {
            detail: "matching model entry is not an object".to_string(),
        });
    }

    validate_model_metadata(model)?;
    validate_zero_text_prices(model)?;

    let context_limit_tokens = required_u64(model, &["limit", "context"])?;
    let output_limit_tokens = required_u64(model, &["limit", "output"])?;
    if context_limit_tokens == 0 || output_limit_tokens == 0 {
        return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
            detail: "context and output limits must be positive".to_string(),
        });
    }
    if output_limit_tokens < OPENCODE_GO_MAX_OUTPUT_TOKENS {
        return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
            detail: format!(
                "provider output limit {output_limit_tokens} is below Kriya's {OPENCODE_GO_MAX_OUTPUT_TOKENS}-token application ceiling"
            ),
        });
    }
    let recommended_api = required_string(model, &["recommended_api"])?.to_string();
    let native_base_url = required_string(model, &["api", "responses", "base_url"])?;
    if native_base_url != OPENCODE_GO_BASE_URL {
        return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
            detail: format!(
                "catalog native API base URL `{native_base_url}` does not match the approved Go base URL"
            ),
        });
    }
    if let Some(chat_api) = model.get("api").and_then(|api| api.get("chat-completions")) {
        let chat_base_url = chat_api
            .get("base_url")
            .and_then(Value::as_str)
            .ok_or_else(|| OpenCodeGoQualificationError::CatalogMalformed {
                detail: "`api.chat-completions.base_url` is not a string".to_string(),
            })?;
        if chat_base_url != OPENCODE_GO_BASE_URL {
            return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
                detail: "catalog Chat Completions base URL does not match the approved Go base URL"
                    .to_string(),
            });
        }
    }
    let limited_regions = required_bool(model, &["go", "limited_regions"])?;
    let training_on_data = required_bool(model, &["go", "training"])?;
    if training_on_data {
        return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
            detail: "catalog indicates prompts and completions may be used for training"
                .to_string(),
        });
    }

    let mut digest = Sha256::new();
    digest.update(body);
    Ok(OpenCodeGoZeroPriceQualification {
        rates: RateCard {
            input_usd_micros_per_million_tokens: 0,
            cached_input_usd_micros_per_million_tokens: Some(0),
            output_usd_micros_per_million_tokens: 0,
        },
        catalog_sha256: format!("{:x}", digest.finalize()),
        retrieved_at_unix_ms,
        context_limit_tokens,
        output_limit_tokens,
        recommended_api,
        limited_regions,
        training_on_data,
    })
}

fn validate_model_metadata(model: &Value) -> Result<(), OpenCodeGoQualificationError> {
    if required_string(model, &["type"])? != "chat" {
        return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
            detail: "model type is not `chat`".to_string(),
        });
    }
    if required_string(model, &["name"])? != OPENCODE_GO_MODEL_NAME {
        return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
            detail: format!("model display name is not `{OPENCODE_GO_MODEL_NAME}`"),
        });
    }
    if required_string(model, &["canonical_id"])? != OPENCODE_GO_CANONICAL_ID {
        return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
            detail: format!("model canonical ID is not `{OPENCODE_GO_CANONICAL_ID}`"),
        });
    }
    if required_string(model, &["recommended_api"])? != "responses" {
        return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
            detail: "model no longer advertises the reviewed native Responses API metadata"
                .to_string(),
        });
    }
    if !nested_value(model, &["go", "monthly_usage"])?.is_null() {
        return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
            detail: "monthly-usage metadata appeared; free-route account behavior requires requalification".to_string(),
        });
    }
    if required_bool(model, &["go", "zdr"])? {
        return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
            detail: "zero-data-retention metadata changed from the reviewed non-ZDR route"
                .to_string(),
        });
    }
    let text_input = model
        .get("modalities")
        .and_then(|modalities| modalities.get("input"))
        .and_then(Value::as_array)
        .is_some_and(|inputs| inputs.iter().any(|value| value.as_str() == Some("text")));
    let text_output = model
        .get("modalities")
        .and_then(|modalities| modalities.get("output"))
        .and_then(Value::as_array)
        .is_some_and(|outputs| outputs.iter().any(|value| value.as_str() == Some("text")));
    if !text_input || !text_output {
        return Err(OpenCodeGoQualificationError::UnsupportedModelMetadata {
            detail: "text input and output modalities are required".to_string(),
        });
    }
    Ok(())
}

fn validate_zero_text_prices(model: &Value) -> Result<(), OpenCodeGoQualificationError> {
    let cost = required_object(model, &["cost"])?;
    require_exact_keys(cost, &["text"], "cost")?;
    let text = required_object(model, &["cost", "text"])?;
    require_exact_keys(text, &["input", "output"], "cost.text")?;
    let input = required_object(model, &["cost", "text", "input"])?;
    require_exact_keys(input, &["price", "cache"], "cost.text.input")?;
    validate_zero_price(input, "price", "text input")?;
    let cache = required_object(model, &["cost", "text", "input", "cache"])?;
    require_exact_keys(cache, &["read"], "cost.text.input.cache")?;
    validate_zero_price(cache, "read", "cached text input read")?;
    let output = required_object(model, &["cost", "text", "output"])?;
    require_exact_keys(output, &["price"], "cost.text.output")?;
    validate_zero_price(output, "price", "text output")?;
    Ok(())
}

fn validate_zero_price(
    object: &serde_json::Map<String, Value>,
    field: &str,
    dimension: &str,
) -> Result<(), OpenCodeGoQualificationError> {
    let Some(value) = object.get(field) else {
        return Err(OpenCodeGoQualificationError::MissingPricingEvidence {
            dimension: dimension.to_string(),
        });
    };
    let Some(price) = value.as_f64() else {
        return Err(OpenCodeGoQualificationError::CatalogMalformed {
            detail: format!("price for {dimension} is not numeric"),
        });
    };
    if price == 0.0 {
        Ok(())
    } else if price > 0.0 {
        Err(OpenCodeGoQualificationError::PositivePrice {
            dimension: dimension.to_string(),
        })
    } else {
        Err(OpenCodeGoQualificationError::CatalogMalformed {
            detail: format!("price for {dimension} is negative"),
        })
    }
}

fn require_exact_keys(
    object: &serde_json::Map<String, Value>,
    allowed: &[&str],
    path: &str,
) -> Result<(), OpenCodeGoQualificationError> {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(OpenCodeGoQualificationError::UnsupportedPricingDimension {
                path: format!("{path}.{key}"),
            });
        }
    }
    for key in allowed {
        if !object.contains_key(*key) {
            return Err(OpenCodeGoQualificationError::MissingPricingEvidence {
                dimension: format!("{path}.{key}"),
            });
        }
    }
    Ok(())
}

fn required_object<'a>(
    value: &'a Value,
    path: &[&str],
) -> Result<&'a serde_json::Map<String, Value>, OpenCodeGoQualificationError> {
    nested_value(value, path)?.as_object().ok_or_else(|| {
        OpenCodeGoQualificationError::CatalogMalformed {
            detail: format!("`{}` is not an object", path.join(".")),
        }
    })
}

fn required_u64(value: &Value, path: &[&str]) -> Result<u64, OpenCodeGoQualificationError> {
    nested_value(value, path)?.as_u64().ok_or_else(|| {
        OpenCodeGoQualificationError::CatalogMalformed {
            detail: format!("`{}` is not an unsigned integer", path.join(".")),
        }
    })
}

fn required_string<'a>(
    value: &'a Value,
    path: &[&str],
) -> Result<&'a str, OpenCodeGoQualificationError> {
    nested_value(value, path)?.as_str().ok_or_else(|| {
        OpenCodeGoQualificationError::CatalogMalformed {
            detail: format!("`{}` is not a string", path.join(".")),
        }
    })
}

fn required_bool(value: &Value, path: &[&str]) -> Result<bool, OpenCodeGoQualificationError> {
    nested_value(value, path)?.as_bool().ok_or_else(|| {
        OpenCodeGoQualificationError::CatalogMalformed {
            detail: format!("`{}` is not a boolean", path.join(".")),
        }
    })
}

fn nested_value<'a>(
    value: &'a Value,
    path: &[&str],
) -> Result<&'a Value, OpenCodeGoQualificationError> {
    let mut current = value;
    for segment in path {
        let Some(next) = current.get(*segment) else {
            return Err(OpenCodeGoQualificationError::CatalogMalformed {
                detail: format!("missing `{}`", path.join(".")),
            });
        };
        current = next;
    }
    Ok(current)
}

fn unix_time_ms() -> Result<u64, OpenCodeGoQualificationError> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| OpenCodeGoQualificationError::CatalogFreshnessUnavailable)?;
    u64::try_from(duration.as_millis())
        .map_err(|_| OpenCodeGoQualificationError::CatalogFreshnessUnavailable)
}

pub(crate) fn kriya_user_agent() -> String {
    format!("kriya/{}", env!("CARGO_PKG_VERSION"))
}

pub(crate) fn session_id_for_snapshot(snapshot_sha256: &str) -> String {
    let suffix: String = snapshot_sha256.chars().take(32).collect();
    format!("ses_kriya_{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn valid_model() -> Value {
        json!({
            "id": OPENCODE_GO_MODEL,
            "object": "model",
            "type": "chat",
            "name": "Muse Ember 1.1 Free",
            "canonical_id": "meta/muse-ember-1.1",
            "modalities": {
                "input": ["text"],
                "output": ["text"]
            },
            "limit": {
                "context": 1_048_576,
                "output": 270_000
            },
            "cost": {
                "text": {
                    "input": {
                        "price": 0,
                        "cache": {
                            "read": 0
                        }
                    },
                    "output": {
                        "price": 0
                    }
                }
            },
            "api": {
                "responses": {
                    "base_url": OPENCODE_GO_BASE_URL
                }
            },
            "recommended_api": "responses",
            "go": {
                "monthly_usage": null,
                "training": false,
                "zdr": false,
                "limited_regions": true
            }
        })
    }

    fn catalog(models: Vec<Value>) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "object": "list",
            "data": models
        }))
        .unwrap()
    }

    fn validate(
        models: Vec<Value>,
    ) -> Result<OpenCodeGoZeroPriceQualification, OpenCodeGoQualificationError> {
        validate_catalog(&catalog(models), 1_000_000)
    }

    #[test]
    fn exact_zero_priced_model_qualifies() {
        let qualification = validate(vec![valid_model()]).unwrap();

        assert_eq!(qualification.rates().input_usd_micros_per_million_tokens, 0);
        assert_eq!(
            qualification
                .rates()
                .cached_input_usd_micros_per_million_tokens,
            Some(0)
        );
        assert_eq!(
            qualification.rates().output_usd_micros_per_million_tokens,
            0
        );
        assert_eq!(qualification.context_limit_tokens(), 1_048_576);
        assert_eq!(qualification.output_limit_tokens(), 270_000);
        assert_eq!(qualification.recommended_api(), "responses");
        assert!(qualification.limited_regions());
        assert!(!qualification.training_on_data());
        assert_eq!(qualification.catalog_sha256().len(), 64);
    }

    #[test]
    fn missing_or_removed_model_fails_closed() {
        let error = validate(vec![json!({"id":"another-model"})]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_model_missing");

        let error = validate(vec![]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_model_missing");
    }

    #[test]
    fn duplicate_model_fails_closed() {
        let error = validate(vec![valid_model(), valid_model()]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_model_duplicated");
    }

    #[test]
    fn positive_input_output_and_cached_prices_fail_closed() {
        for (pointer, dimension) in [
            ("/cost/text/input/price", "text input"),
            ("/cost/text/output/price", "text output"),
            ("/cost/text/input/cache/read", "cached text input read"),
        ] {
            let mut model = valid_model();
            *model.pointer_mut(pointer).unwrap() = json!(1);
            let error = validate(vec![model]).unwrap_err();
            assert_eq!(error.kind(), "opencode_go_positive_price");
            assert!(error.to_string().contains(dimension));
        }
    }

    #[test]
    fn missing_required_pricing_evidence_fails_closed() {
        let mut model = valid_model();
        model
            .pointer_mut("/cost/text/input")
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove("price");
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_missing_pricing_evidence");

        let mut model = valid_model();
        model
            .pointer_mut("/cost/text/input/cache")
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove("read");
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_missing_pricing_evidence");
    }

    #[test]
    fn unsupported_additional_pricing_dimensions_fail_closed() {
        let mut model = valid_model();
        model
            .pointer_mut("/cost")
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("multipliers".to_string(), json!([]));
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_unsupported_pricing_dimension");

        let mut model = valid_model();
        model
            .pointer_mut("/cost/text/input/cache")
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("write".to_string(), json!(0));
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_unsupported_pricing_dimension");
    }

    #[test]
    fn malformed_catalogs_fail_closed() {
        let error = validate_catalog(b"{", 1_000_000).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_catalog_malformed");

        let error = validate_catalog(br#"{"data":{}}"#, 1_000_000).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_catalog_malformed");

        let mut model = valid_model();
        *model.pointer_mut("/cost/text/input/price").unwrap() = json!("0");
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_catalog_malformed");
    }

    #[test]
    fn metadata_drift_fails_closed() {
        let mut model = valid_model();
        *model.pointer_mut("/go/training").unwrap() = json!(true);
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_unsupported_model_metadata");

        let mut model = valid_model();
        *model.pointer_mut("/limit/output").unwrap() = json!(4_095);
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_unsupported_model_metadata");

        let mut model = valid_model();
        *model.pointer_mut("/api/responses/base_url").unwrap() = json!("https://example.com/v1");
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_unsupported_model_metadata");

        let mut model = valid_model();
        *model.pointer_mut("/canonical_id").unwrap() = json!("meta/muse-ember-1.1-contributor");
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_unsupported_model_metadata");

        let mut model = valid_model();
        *model.pointer_mut("/name").unwrap() = json!("Muse Ember Contributor");
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_unsupported_model_metadata");

        let mut model = valid_model();
        *model.pointer_mut("/recommended_api").unwrap() = json!("chat-completions");
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_unsupported_model_metadata");

        let mut model = valid_model();
        *model.pointer_mut("/go/monthly_usage").unwrap() = json!({"limit": 1});
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_unsupported_model_metadata");

        let mut model = valid_model();
        *model.pointer_mut("/go/zdr").unwrap() = json!(true);
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_unsupported_model_metadata");

        let mut model = valid_model();
        model
            .pointer_mut("/modalities/output")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .clear();
        let error = validate(vec![model]).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_unsupported_model_metadata");
    }

    #[test]
    fn stale_qualification_evidence_fails_closed() {
        let qualification = validate(vec![valid_model()]).unwrap();

        qualification
            .ensure_fresh_at(1_000_000 + OPENCODE_GO_QUALIFICATION_MAX_AGE_MS)
            .unwrap();
        let error = qualification
            .ensure_fresh_at(1_000_000 + OPENCODE_GO_QUALIFICATION_MAX_AGE_MS + 1)
            .unwrap_err();
        assert_eq!(error.kind(), "opencode_go_stale_catalog");
        let error = qualification.ensure_fresh_at(999_999).unwrap_err();
        assert_eq!(error.kind(), "opencode_go_catalog_freshness_unavailable");
    }

    #[test]
    fn session_identifier_is_stable_and_snapshot_derived() {
        let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert_eq!(
            session_id_for_snapshot(digest),
            "ses_kriya_0123456789abcdef0123456789abcdef"
        );
    }

    fn spawn_single_response(response: &'static str) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0_u8; 4096];
            let _ = stream.read(&mut buffer).unwrap();
            let _ = stream.write_all(response.as_bytes());
        });
        (format!("http://{address}/models"), handle)
    }

    #[tokio::test]
    async fn catalog_redirect_is_rejected_without_following() {
        let (url, handle) = spawn_single_response(
            "HTTP/1.1 302 Found\r\nLocation: https://example.com/models\r\nContent-Length: 0\r\n\r\n",
        );

        let error = fetch_catalog_body(&url).await.unwrap_err();
        assert_eq!(error.kind(), "opencode_go_catalog_redirect_rejected");
        handle.join().unwrap();
    }

    #[tokio::test]
    async fn catalog_http_failure_is_typed() {
        let (url, handle) =
            spawn_single_response("HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n");

        let error = fetch_catalog_body(&url).await.unwrap_err();
        assert_eq!(error.kind(), "opencode_go_catalog_http_failure");
        handle.join().unwrap();
    }

    #[tokio::test]
    async fn catalog_body_limit_is_enforced() {
        let body = "x".repeat(MAX_CATALOG_BYTES + 1);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0_u8; 4096];
            let _ = stream.read(&mut buffer).unwrap();
            let _ = stream.write_all(response.as_bytes());
        });

        let error = fetch_catalog_body(&format!("http://{address}/models"))
            .await
            .unwrap_err();
        assert_eq!(error.kind(), "opencode_go_catalog_too_large");
        drop(handle);
    }
}
