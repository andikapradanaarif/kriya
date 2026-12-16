use crate::accounting::{
    assess_usage_cost, assess_usage_cost_without_supported_pricing, reserve_request_cost,
    AccountingError, CostAssessment, CostAuthorization, CostReservation, CostStatus,
    InputTokenBoundPolicy, InputTokenBoundQualification, InputTokenUpperBound, RateCard,
    ResourceCompliance, UsageObservation,
};
use crate::context::{ContextError, ContextLimits, ContextPreview, ContextSnapshot};
use crate::openai::{
    invoke_openai_chat_completion, serialize_chat_completion_request, AskProviderOutcome,
    OpenAiCompatibleConfig, ProviderExchange, ProviderExchangeMetadata,
    SerializedChatCompletionRequest, OPENAI_CHAT_COMPLETIONS_DIALECT,
};
use serde::Serialize;
use std::error::Error;
use std::fmt;
use std::fmt::Write as _;
use std::future::Future;

pub const ASK_SCHEMA_VERSION: &str = "kriya.ask.v1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskFailure {
    Context(ContextError),
    ConflictingModeFlags,
    LiveAuthorizationRequired,
    MissingProviderConfiguration {
        setting: &'static str,
    },
    ProviderConfig(crate::openai::ProviderConfigError),
    Accounting(AccountingError),
    RequestSerialization {
        detail: String,
    },
    SerializedRequestTooLarge {
        limit: usize,
        actual: usize,
    },
    InputTokenCeilingBelowComputedBound {
        approved_tokens: u64,
        computed_bound_tokens: u64,
        policy: InputTokenBoundPolicy,
    },
    InputTokenBoundUnavailable {
        policy: InputTokenBoundPolicy,
        loopback_route: bool,
        controlled_loopback_test: bool,
    },
}

impl AskFailure {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Context(error) => error.kind(),
            Self::ConflictingModeFlags => "conflicting_mode_flags",
            Self::LiveAuthorizationRequired => "live_authorization_required",
            Self::MissingProviderConfiguration { .. } => "missing_provider_configuration",
            Self::ProviderConfig(error) => error.kind(),
            Self::Accounting(error) => match error {
                AccountingError::ZeroInputTokenCeiling => "zero_input_token_ceiling",
                AccountingError::ZeroInputTokenUpperBound => "zero_input_token_upper_bound",
                AccountingError::InputTokenCeilingBelowUpperBound { .. } => {
                    "input_token_ceiling_below_computed_bound"
                }
                AccountingError::ZeroOutputTokenCeiling => "zero_output_token_ceiling",
                AccountingError::ArithmeticOverflow => "cost_arithmetic_overflow",
                AccountingError::ReservationExceedsCeiling { .. } => "cost_ceiling_exceeded",
            },
            Self::RequestSerialization { .. } => "request_serialization_failed",
            Self::SerializedRequestTooLarge { .. } => "serialized_request_too_large",
            Self::InputTokenCeilingBelowComputedBound { .. } => {
                "input_token_ceiling_below_computed_bound"
            }
            Self::InputTokenBoundUnavailable { .. } => "input_token_bound_unavailable",
        }
    }

    pub fn input(&self) -> Option<String> {
        match self {
            Self::Context(error) => error.input(),
            _ => None,
        }
    }
}

impl fmt::Display for AskFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Context(error) => write!(f, "{error}"),
            Self::ConflictingModeFlags => write!(
                f,
                "--dry-run and --authorize-live select contradictory modes; choose one explicitly"
            ),
            Self::LiveAuthorizationRequired => write!(
                f,
                "live provider use requires --authorize-live; use --dry-run for an offline context preview"
            ),
            Self::MissingProviderConfiguration { setting } => {
                write!(f, "live provider configuration is missing: {setting}")
            }
            Self::ProviderConfig(error) => write!(f, "{error}"),
            Self::Accounting(error) => write!(f, "{error}"),
            Self::RequestSerialization { detail } => {
                write!(f, "provider request could not be serialized: {detail}")
            }
            Self::SerializedRequestTooLarge { limit, actual } => write!(
                f,
                "serialized provider request is {actual} bytes, exceeding the {limit}-byte limit; no request was sent"
            ),
            Self::InputTokenCeilingBelowComputedBound {
                approved_tokens,
                computed_bound_tokens,
                policy,
            } => write!(
                f,
                "approved input-token ceiling is {approved_tokens}, below the computed {computed_bound_tokens}-token upper bound established by policy {policy}; no billed request was sent"
            ),
            Self::InputTokenBoundUnavailable {
                policy,
                loopback_route,
                controlled_loopback_test,
            } => {
                if *loopback_route && !controlled_loopback_test {
                    write!(
                        f,
                        "policy {policy} requires explicit controlled-loopback-test admission; a loopback address alone is not evidence that the service is synthetic or free; no provider request was sent"
                    )
                } else {
                    write!(
                        f,
                        "a provider-specific input-token upper bound is unavailable for this external route; policy {policy} is qualified only for controlled synthetic loopback tests; no provider request was sent"
                    )
                }
            }
        }
    }
}

impl Error for AskFailure {}

impl From<ContextError> for AskFailure {
    fn from(error: ContextError) -> Self {
        Self::Context(error)
    }
}

impl From<AccountingError> for AskFailure {
    fn from(error: AccountingError) -> Self {
        Self::Accounting(error)
    }
}

impl From<crate::openai::ProviderConfigError> for AskFailure {
    fn from(error: crate::openai::ProviderConfigError) -> Self {
        Self::ProviderConfig(error)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AskMode {
    DryRun,
    Live,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AskStatus {
    Preview,
    Success,
    Failed,
    Timeout,
    Cancelled,
    AccountingUnresolved,
    ResourceViolation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SafetyReport {
    pub tool_execution: bool,
    pub workspace_mutation: bool,
    pub automatic_repository_discovery: bool,
    pub automatic_memory_retrieval: bool,
    pub shell_execution: bool,
}

impl SafetyReport {
    fn read_only() -> Self {
        Self {
            tool_execution: false,
            workspace_mutation: false,
            automatic_repository_discovery: false,
            automatic_memory_retrieval: false,
            shell_execution: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AskSizeReport {
    pub question_bytes: usize,
    pub source_bytes: u64,
    pub rendered_user_content_bytes: usize,
    pub serialized_request_bytes: Option<usize>,
    pub serialized_request_bytes_with_empty_model: usize,
    pub estimated_input_tokens: Option<u64>,
    pub input_token_counting: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CostReport {
    pub pricing_policy_version: String,
    pub rate_card: Option<RateCard>,
    pub reservation: Option<CostReservation>,
    pub assessment: CostAssessment,
    pub input_token_ceiling_basis: String,
    pub currency_unit: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProviderReport {
    pub dialect: String,
    pub endpoint: String,
    pub requested_model: String,
    pub returned_model: Option<String>,
    pub response_id: Option<String>,
    pub finish_reason: Option<String>,
    pub request_bytes: usize,
    pub response_bytes: usize,
    pub dispatch_attempts: usize,
    pub network_request_counting: String,
    pub duration_ms: u64,
    pub timeout_ms: u64,
    pub connect_timeout_ms: u64,
    pub max_output_tokens: u64,
    pub stream: bool,
    pub tools_included: bool,
    pub approved_data_class: String,
}

impl ProviderReport {
    fn new(
        metadata: &ProviderExchangeMetadata,
        config: &OpenAiCompatibleConfig,
        approved_data_class: &str,
        max_output_tokens: u64,
    ) -> Self {
        Self {
            dialect: metadata.dialect.clone(),
            endpoint: metadata.endpoint.clone(),
            requested_model: metadata.requested_model.clone(),
            returned_model: metadata.returned_model.clone(),
            response_id: metadata.response_id.clone(),
            finish_reason: metadata.finish_reason.clone(),
            request_bytes: metadata.request_bytes,
            response_bytes: metadata.response_bytes,
            dispatch_attempts: metadata.dispatch_attempts,
            network_request_counting: "logical application-level dispatch attempts are counted; actual network-layer request completion cannot always be measured locally, and reqwest never-retry policy prevents client-initiated retry requests".to_string(),
            duration_ms: metadata.duration_ms,
            timeout_ms: config.timeout().as_millis() as u64,
            connect_timeout_ms: config.connect_timeout().as_millis() as u64,
            max_output_tokens,
            stream: false,
            tools_included: false,
            approved_data_class: approved_data_class.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AskErrorReport {
    pub kind: String,
    pub message: String,
    pub input: Option<String>,
}

/// The stable machine-readable report for `kriya ask --json`. Null means
/// unavailable or inapplicable, never zero or success.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AskReport {
    pub schema_version: String,
    pub mode: AskMode,
    pub status: AskStatus,
    pub context: Option<ContextPreview>,
    pub sizes: Option<AskSizeReport>,
    pub limits: ContextLimits,
    pub safety: SafetyReport,
    pub dispatch_attempts: usize,
    pub provider: Option<ProviderReport>,
    pub outcome: Option<AskProviderOutcome>,
    pub usage: Option<UsageObservation>,
    pub cost: CostReport,
    pub error: Option<AskErrorReport>,
}

/// One admitted provider operation whose configuration, serialized bytes and
/// cost policy remain bound together. Fields are private so public callers
/// cannot replace the approved route or reuse the operation after dispatch.
///
/// The replacement-configuration transport pattern is intentionally unavailable
/// to external consumers:
///
/// ```compile_fail
/// use kriya::ask::PreparedLiveRequest;
/// use kriya::openai::OpenAiCompatibleConfig;
///
/// async fn replace_route(
///     prepared: PreparedLiveRequest,
///     replacement: OpenAiCompatibleConfig,
/// ) {
///     prepared
///         .dispatch(replacement, std::future::pending())
///         .await;
/// }
/// ```
pub struct PreparedLiveRequest {
    config: OpenAiCompatibleConfig,
    serialized: SerializedChatCompletionRequest,
    cost_policy: LiveCostPolicy,
    input_bound_qualification: Option<InputTokenBoundQualification>,
}

impl fmt::Debug for PreparedLiveRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedLiveRequest")
            .field("endpoint", self.config.endpoint())
            .field("model", &self.config.model())
            .field("request_bytes", &self.serialized.len())
            .field("input_bound_qualification", &self.input_bound_qualification)
            .field(
                "reservation_total_usd_micros",
                &self.cost_policy.reservation.total_cost_usd_micros,
            )
            .finish_non_exhaustive()
    }
}

impl PreparedLiveRequest {
    pub fn config(&self) -> &OpenAiCompatibleConfig {
        &self.config
    }

    pub fn serialized_request(&self) -> &SerializedChatCompletionRequest {
        &self.serialized
    }

    pub fn cost_policy(&self) -> &LiveCostPolicy {
        &self.cost_policy
    }

    pub fn input_token_bound_qualification(&self) -> Option<InputTokenBoundQualification> {
        self.input_bound_qualification
    }

    /// Dispatch this admitted operation exactly once. Consumption prevents
    /// accidental duplicate application-level dispatch and keeps the provider
    /// exchange paired with the same configuration and cost policy.
    pub async fn dispatch(self, cancellation: impl Future<Output = ()>) -> CompletedLiveRequest {
        let Self {
            config,
            serialized,
            cost_policy,
            input_bound_qualification,
        } = self;
        let exchange = invoke_openai_chat_completion(&config, serialized, cancellation).await;
        CompletedLiveRequest {
            config,
            cost_policy,
            input_bound_qualification,
            exchange,
        }
    }
}

/// The provider exchange produced by the exact operation established during
/// admission. It is intentionally not independently constructible.
pub struct CompletedLiveRequest {
    config: OpenAiCompatibleConfig,
    cost_policy: LiveCostPolicy,
    input_bound_qualification: Option<InputTokenBoundQualification>,
    exchange: ProviderExchange,
}

impl CompletedLiveRequest {
    pub fn config(&self) -> &OpenAiCompatibleConfig {
        &self.config
    }

    pub fn cost_policy(&self) -> &LiveCostPolicy {
        &self.cost_policy
    }

    pub fn input_token_bound_qualification(&self) -> Option<InputTokenBoundQualification> {
        self.input_bound_qualification
    }

    pub fn exchange(&self) -> &ProviderExchange {
        &self.exchange
    }
}

/// Prepare one authorized live request and bind its route configuration,
/// serialized bytes and coupled cost policy into one dispatchable operation.
///
/// The authorized output-token ceiling is the single source for the serialized
/// `max_completion_tokens` field and reservation. Input-bound qualification is
/// validated before a dispatchable request is returned; the serialized-byte
/// policy is currently admitted only for explicit controlled loopback tests.
pub fn prepare_live_request(
    snapshot: &ContextSnapshot,
    config: OpenAiCompatibleConfig,
    rates: &RateCard,
    authorization: CostAuthorization,
    input_bound_policy: InputTokenBoundPolicy,
    input_bound_qualification: Option<InputTokenBoundQualification>,
    limits: &ContextLimits,
) -> Result<PreparedLiveRequest, AskFailure> {
    let serialized = serialize_chat_completion_request(
        snapshot,
        config.model(),
        authorization.max_output_tokens,
    )
    .map_err(|error| AskFailure::RequestSerialization {
        detail: error.to_string(),
    })?;
    if serialized.len() > limits.max_serialized_request_bytes {
        return Err(AskFailure::SerializedRequestTooLarge {
            limit: limits.max_serialized_request_bytes,
            actual: serialized.len(),
        });
    }

    match input_bound_policy {
        InputTokenBoundPolicy::SerializedRequestBytesV1 => {
            let controlled_loopback_test = matches!(
                input_bound_qualification,
                Some(InputTokenBoundQualification::ControlledLoopbackTest)
            );
            if !(config.endpoint_is_loopback() && controlled_loopback_test) {
                return Err(AskFailure::InputTokenBoundUnavailable {
                    policy: input_bound_policy,
                    loopback_route: config.endpoint_is_loopback(),
                    controlled_loopback_test,
                });
            }
        }
    }

    let input_upper_bound = match input_bound_policy {
        InputTokenBoundPolicy::SerializedRequestBytesV1 => {
            InputTokenUpperBound::serialized_request_bytes_v1(serialized.len())?
        }
    };
    if authorization.approved_max_input_tokens < input_upper_bound.tokens {
        return Err(AskFailure::InputTokenCeilingBelowComputedBound {
            approved_tokens: authorization.approved_max_input_tokens,
            computed_bound_tokens: input_upper_bound.tokens,
            policy: input_upper_bound.policy,
        });
    }
    let reservation = reserve_request_cost(authorization, input_upper_bound, rates)?;
    Ok(PreparedLiveRequest {
        config,
        serialized,
        cost_policy: LiveCostPolicy {
            rates: rates.clone(),
            reservation,
        },
        input_bound_qualification,
    })
}

pub fn measure_request_sizes(
    snapshot: &ContextSnapshot,
    model: Option<&str>,
    max_output_tokens: u64,
    limits: &ContextLimits,
) -> Result<AskSizeReport, AskFailure> {
    let empty_model =
        serialize_chat_completion_request(snapshot, "", max_output_tokens).map_err(|error| {
            AskFailure::RequestSerialization {
                detail: error.to_string(),
            }
        })?;
    if empty_model.len() > limits.max_serialized_request_bytes {
        return Err(AskFailure::SerializedRequestTooLarge {
            limit: limits.max_serialized_request_bytes,
            actual: empty_model.len(),
        });
    }

    let exact = match model {
        Some(model) if !model.is_empty() => {
            let serialized = serialize_chat_completion_request(snapshot, model, max_output_tokens)
                .map_err(|error| AskFailure::RequestSerialization {
                    detail: error.to_string(),
                })?;
            if serialized.len() > limits.max_serialized_request_bytes {
                return Err(AskFailure::SerializedRequestTooLarge {
                    limit: limits.max_serialized_request_bytes,
                    actual: serialized.len(),
                });
            }
            Some(serialized.len())
        }
        _ => None,
    };

    Ok(AskSizeReport {
        question_bytes: snapshot.question().len(),
        source_bytes: snapshot.source_bytes(),
        rendered_user_content_bytes: empty_model.user_content_bytes(),
        serialized_request_bytes: exact,
        serialized_request_bytes_with_empty_model: empty_model.len(),
        estimated_input_tokens: None,
        input_token_counting: "unavailable: no approved model-specific tokenizer is bundled"
            .to_string(),
    })
}

pub fn live_size_report(
    serialized: &SerializedChatCompletionRequest,
    snapshot: &ContextSnapshot,
    model: &str,
) -> AskSizeReport {
    AskSizeReport {
        question_bytes: snapshot.question().len(),
        source_bytes: snapshot.source_bytes(),
        rendered_user_content_bytes: serialized.user_content_bytes(),
        serialized_request_bytes: Some(serialized.len()),
        serialized_request_bytes_with_empty_model: serialized.len()
            - serde_json::to_string(model).map_or(2, |encoded| encoded.len())
            + 2,
        estimated_input_tokens: None,
        input_token_counting: "unavailable: no approved model-specific tokenizer is bundled"
            .to_string(),
    }
}

pub fn dry_run_report(
    preview: ContextPreview,
    sizes: AskSizeReport,
    limits: ContextLimits,
) -> AskReport {
    AskReport {
        schema_version: ASK_SCHEMA_VERSION.to_string(),
        mode: AskMode::DryRun,
        status: AskStatus::Preview,
        context: Some(preview),
        sizes: Some(sizes),
        limits,
        safety: SafetyReport::read_only(),
        dispatch_attempts: 0,
        provider: None,
        outcome: None,
        usage: None,
        cost: CostReport {
            pricing_policy_version: "kriya.cli-rate-card.v1".to_string(),
            rate_card: None,
            reservation: None,
            assessment: CostAssessment::not_applicable(
                "dry run performs no provider request and reserves no spend",
            ),
            input_token_ceiling_basis: "not applicable offline".to_string(),
            currency_unit: "micro_usd".to_string(),
        },
        error: None,
    }
}

pub struct LiveCostPolicy {
    rates: RateCard,
    reservation: CostReservation,
}

impl LiveCostPolicy {
    pub fn rates(&self) -> &RateCard {
        &self.rates
    }

    pub fn reservation(&self) -> &CostReservation {
        &self.reservation
    }
}

pub fn live_report(
    preview: ContextPreview,
    sizes: AskSizeReport,
    limits: ContextLimits,
    completed: CompletedLiveRequest,
    approved_data_class: &str,
) -> AskReport {
    let CompletedLiveRequest {
        config,
        cost_policy,
        exchange,
        ..
    } = completed;
    let LiveCostPolicy { rates, reservation } = cost_policy;
    let max_output_tokens = reservation.output_token_ceiling;
    let assessment = cost_assessment_for_exchange(&exchange, &rates, &reservation);
    let status = final_operational_status(&exchange.outcome, &assessment);
    let usage = exchange.usage;
    let outcome = exchange.outcome;
    let provider = ProviderReport::new(
        &exchange.metadata,
        &config,
        approved_data_class,
        max_output_tokens,
    );
    let dispatch_attempts = provider.dispatch_attempts;

    AskReport {
        schema_version: ASK_SCHEMA_VERSION.to_string(),
        mode: AskMode::Live,
        status,
        context: Some(preview),
        sizes: Some(sizes),
        limits,
        safety: SafetyReport::read_only(),
        dispatch_attempts,
        provider: Some(provider),
        outcome: Some(outcome),
        usage,
        cost: CostReport {
            pricing_policy_version: "kriya.cli-rate-card.v1".to_string(),
            rate_card: Some(rates),
            reservation: Some(reservation),
            assessment,
            input_token_ceiling_basis:
                "exact serialized request bytes were used as the pre-dispatch input-token upper bound solely under explicit controlled synthetic loopback-test admission; this is not provider-qualified tokenizer or billing evidence for external use"
                    .to_string(),
            currency_unit: "micro_usd".to_string(),
        },
        error: None,
    }
}

fn cost_assessment_for_exchange(
    exchange: &ProviderExchange,
    rates: &RateCard,
    reservation: &CostReservation,
) -> CostAssessment {
    if exchange.metadata.dispatch_attempts == 0 {
        return CostAssessment::not_applicable("no provider request was dispatched");
    }
    if matches!(
        exchange.outcome,
        AskProviderOutcome::Timeout { .. }
            | AskProviderOutcome::Cancelled
            | AskProviderOutcome::TransportFailure { .. }
    ) {
        return CostAssessment::unresolved_remote_use();
    }
    let requested_model_supports_pricing = exchange.metadata.returned_model.as_deref()
        == Some(exchange.metadata.requested_model.as_str());
    if exchange.usage.is_some() && !requested_model_supports_pricing {
        return assess_usage_cost_without_supported_pricing(exchange.usage.as_ref(), reservation);
    }
    assess_usage_cost(exchange.usage.as_ref(), Some(rates), reservation)
}

fn final_operational_status(
    outcome: &AskProviderOutcome,
    assessment: &CostAssessment,
) -> AskStatus {
    if assessment.resource_compliance == ResourceCompliance::Violation {
        return AskStatus::ResourceViolation;
    }
    match outcome {
        AskProviderOutcome::Answer { .. } => match assessment.status {
            CostStatus::EstimatedUpperBound => AskStatus::Success,
            CostStatus::UnknownMissingPricing
            | CostStatus::UnknownMissingUsage
            | CostStatus::UnknownIncompleteUsage
            | CostStatus::UnknownInconsistentUsage
            | CostStatus::UnknownArithmeticOverflow
            | CostStatus::UnknownUnsupportedModelIdentity
            | CostStatus::UnresolvedRemoteUse => AskStatus::AccountingUnresolved,
            CostStatus::CostControlViolation => AskStatus::ResourceViolation,
            CostStatus::NotApplicable => AskStatus::Failed,
        },
        AskProviderOutcome::Timeout { .. } => AskStatus::Timeout,
        AskProviderOutcome::Cancelled => AskStatus::Cancelled,
        AskProviderOutcome::Refusal { .. }
        | AskProviderOutcome::Truncated { .. }
        | AskProviderOutcome::EmptyAnswer
        | AskProviderOutcome::UnexpectedToolCall
        | AskProviderOutcome::MissingModelIdentity
        | AskProviderOutcome::UnexpectedModelIdentity { .. }
        | AskProviderOutcome::MalformedResponse { .. }
        | AskProviderOutcome::UnsupportedResponseShape { .. }
        | AskProviderOutcome::RedirectRejected { .. }
        | AskProviderOutcome::RateLimited { .. }
        | AskProviderOutcome::AuthenticationFailure { .. }
        | AskProviderOutcome::ProviderFailure { .. }
        | AskProviderOutcome::TransportFailure { .. }
        | AskProviderOutcome::OversizedResponse { .. } => AskStatus::Failed,
    }
}

pub fn operational_exit_code(status: AskStatus) -> u8 {
    match status {
        AskStatus::Preview | AskStatus::Success => 0,
        AskStatus::Failed => 1,
        AskStatus::Timeout => 5,
        AskStatus::Cancelled => 6,
        AskStatus::AccountingUnresolved => 7,
        AskStatus::ResourceViolation => 8,
    }
}

pub fn failure_report(mode: AskMode, limits: ContextLimits, failure: &AskFailure) -> AskReport {
    AskReport {
        schema_version: ASK_SCHEMA_VERSION.to_string(),
        mode,
        status: AskStatus::Failed,
        context: None,
        sizes: None,
        limits,
        safety: SafetyReport::read_only(),
        dispatch_attempts: 0,
        provider: None,
        outcome: None,
        usage: None,
        cost: CostReport {
            pricing_policy_version: "kriya.cli-rate-card.v1".to_string(),
            rate_card: None,
            reservation: None,
            assessment: CostAssessment::not_applicable(
                "validation failed before any provider request",
            ),
            input_token_ceiling_basis: "not established".to_string(),
            currency_unit: "micro_usd".to_string(),
        },
        error: Some(AskErrorReport {
            kind: failure.kind().to_string(),
            message: failure.to_string(),
            input: failure.input(),
        }),
    }
}

pub fn render_ask_human(report: &AskReport) -> String {
    match report.mode {
        AskMode::DryRun => render_dry_run_human(report),
        AskMode::Live => render_live_human(report),
    }
}

fn render_dry_run_human(report: &AskReport) -> String {
    let mut output = String::new();
    write_line(&mut output, "Kriya — Read-only assistance");
    write_line(&mut output, "");
    write_line(&mut output, "Mode                      Dry run");
    write_line(&mut output, "");

    if let Some(context) = &report.context {
        write_line(&mut output, "Question");
        write_indented(&mut output, &context.question);
        write_line(&mut output, "");
        write_line(&mut output, "Selected context");
        for file in &context.files {
            write_line(
                &mut output,
                format!(
                    "  {:<32} {:>12} bytes  sha256 {}",
                    file.logical_path,
                    grouped(file.byte_count),
                    file.sha256
                ),
            );
        }
        write_line(&mut output, "");
        write_line(
            &mut output,
            format!("Files                     {}", context.file_count),
        );
        write_line(
            &mut output,
            format!(
                "Source bytes                {}",
                grouped(context.source_bytes)
            ),
        );
        write_line(
            &mut output,
            format!(
                "Question bytes              {}",
                grouped(context.question_bytes as u64)
            ),
        );
        write_line(
            &mut output,
            format!("Snapshot sha256             {}", context.snapshot_sha256),
        );
    }

    if let Some(sizes) = &report.sizes {
        write_line(
            &mut output,
            format!(
                "Rendered context bytes      {}",
                grouped(sizes.rendered_user_content_bytes as u64)
            ),
        );
        match sizes.serialized_request_bytes {
            Some(bytes) => write_line(
                &mut output,
                format!("Serialized request bytes    {}", grouped(bytes as u64)),
            ),
            None => write_line(
                &mut output,
                "Serialized request bytes    unavailable without a model identifier",
            ),
        }
        write_line(
            &mut output,
            format!(
                "Request framing bytes       {} (with empty model value)",
                grouped(sizes.serialized_request_bytes_with_empty_model as u64)
            ),
        );
        write_line(
            &mut output,
            "Input tokens                unknown (no model-specific tokenizer bundled)",
        );
    }

    write_line(&mut output, "Context transformation      none");
    write_line(&mut output, "Tool execution              disabled");
    write_line(&mut output, "Workspace mutation          disabled");
    write_line(&mut output, "Automatic retrieval         disabled");
    write_line(
        &mut output,
        format!("Dispatch attempts             {}", report.dispatch_attempts),
    );
    output
}

fn render_live_human(report: &AskReport) -> String {
    let mut output = String::new();
    write_line(&mut output, "Kriya — Read-only assistance");
    write_line(
        &mut output,
        format!(
            "Operational status          {}",
            operational_status_name(report.status)
        ),
    );
    write_line(&mut output, "");

    match &report.outcome {
        Some(AskProviderOutcome::Answer { answer }) => {
            write_line(&mut output, "Answer");
            write_line(&mut output, "");
            write_line(&mut output, answer.clone());
        }
        Some(AskProviderOutcome::Refusal { refusal }) => {
            write_line(&mut output, "Provider refusal");
            write_line(&mut output, "");
            write_line(&mut output, refusal.clone());
        }
        Some(AskProviderOutcome::Truncated { partial_answer }) => {
            write_line(&mut output, "Truncated provider answer");
            write_line(&mut output, "");
            write_line(&mut output, partial_answer.clone());
        }
        Some(outcome) => {
            write_line(&mut output, "Provider request failed");
            write_line(
                &mut output,
                format!("  {}", describe_outcome_failure(outcome)),
            );
        }
        None => write_line(&mut output, "Provider request failed before dispatch"),
    }

    if let Some(provider) = &report.provider {
        write_line(&mut output, "");
        write_line(&mut output, "Provider");
        write_line(
            &mut output,
            format!("  Dialect          {}", provider.dialect),
        );
        write_line(
            &mut output,
            format!("  Endpoint         {}", provider.endpoint),
        );
        write_line(
            &mut output,
            format!("  Requested model  {}", provider.requested_model),
        );
        write_line(
            &mut output,
            format!(
                "  Returned model   {}",
                provider.returned_model.as_deref().unwrap_or("unknown")
            ),
        );
        write_line(
            &mut output,
            format!(
                "  Finish reason    {}",
                provider.finish_reason.as_deref().unwrap_or("unknown")
            ),
        );
        write_line(
            &mut output,
            format!("  Duration         {} ms", provider.duration_ms),
        );
        write_line(
            &mut output,
            format!("  Dispatch attempts {}", provider.dispatch_attempts),
        );
    }

    write_line(&mut output, "");
    write_line(&mut output, "Usage");
    if let Some(usage) = &report.usage {
        write_usage_line(&mut output, "  Input tokens", usage.prompt_tokens);
        write_usage_line(&mut output, "  Cached input", usage.cached_input_tokens);
        write_usage_line(&mut output, "  Cache write", usage.cache_write_tokens);
        write_usage_line(&mut output, "  Output tokens", usage.completion_tokens);
        write_usage_line(&mut output, "  Reasoning", usage.reasoning_tokens);
        write_usage_line(&mut output, "  Total tokens", usage.total_tokens);
    } else {
        write_line(&mut output, "  unavailable from provider");
    }

    write_line(&mut output, "");
    write_line(&mut output, "Cost");
    if let Some(reservation) = &report.cost.reservation {
        write_line(
            &mut output,
            format!(
                "  Maximum reservation {}",
                format_micro_usd(reservation.total_cost_usd_micros)
            ),
        );
        write_line(
            &mut output,
            format!(
                "  Input token ceiling  {} computed upper bound (owner ceiling {})",
                reservation.input_token_upper_bound, reservation.owner_input_token_ceiling
            ),
        );
        write_line(
            &mut output,
            format!(
                "  Output token ceiling {}",
                reservation.output_token_ceiling
            ),
        );
    }
    for violation in &report.cost.assessment.violations {
        write_line(
            &mut output,
            format!("  Violation            {}", describe_violation(violation)),
        );
    }
    write_line(
        &mut output,
        format!(
            "  Assessment           {}",
            describe_cost(&report.cost.assessment)
        ),
    );
    output
}

fn operational_status_name(status: AskStatus) -> &'static str {
    match status {
        AskStatus::Preview => "preview",
        AskStatus::Success => "success",
        AskStatus::Failed => "failed",
        AskStatus::Timeout => "timeout",
        AskStatus::Cancelled => "cancelled",
        AskStatus::AccountingUnresolved => "accounting_unresolved",
        AskStatus::ResourceViolation => "resource_violation",
    }
}

fn describe_violation(violation: &crate::accounting::ResourceViolation) -> String {
    match violation {
        crate::accounting::ResourceViolation::InputTokenCeilingExceeded {
            observed_tokens,
            ceiling_tokens,
        } => format!("input tokens {observed_tokens} exceeded owner ceiling {ceiling_tokens}"),
        crate::accounting::ResourceViolation::InputTokenUpperBoundExceeded {
            observed_tokens,
            upper_bound_tokens,
        } => format!(
            "input tokens {observed_tokens} exceeded pre-dispatch upper bound {upper_bound_tokens}"
        ),
        crate::accounting::ResourceViolation::OutputTokenCeilingExceeded {
            observed_tokens,
            ceiling_tokens,
        } => format!("output tokens {observed_tokens} exceeded ceiling {ceiling_tokens}"),
        crate::accounting::ResourceViolation::CostReservationExceeded {
            assessed_usd_micros,
            reservation_usd_micros,
        } => format!(
            "assessed cost {} exceeded reservation {}",
            format_micro_usd(*assessed_usd_micros),
            format_micro_usd(*reservation_usd_micros)
        ),
    }
}

fn write_usage_line(output: &mut String, label: &str, value: Option<u64>) {
    match value {
        Some(value) => write_line(output, format!("{label:<20} {value}")),
        None => write_line(output, format!("{label:<20} unknown")),
    }
}

fn describe_cost(cost: &CostAssessment) -> String {
    let status = match cost.status {
        CostStatus::NotApplicable => "not applicable",
        CostStatus::EstimatedUpperBound => "estimated upper bound",
        CostStatus::UnknownMissingPricing => "unknown: missing pricing",
        CostStatus::UnknownMissingUsage => "unknown: missing usage",
        CostStatus::UnknownIncompleteUsage => "unknown: incomplete usage",
        CostStatus::UnknownInconsistentUsage => "unknown: inconsistent usage",
        CostStatus::UnknownArithmeticOverflow => "unknown: arithmetic overflow",
        CostStatus::UnknownUnsupportedModelIdentity => "unknown: unsupported model identity",
        CostStatus::CostControlViolation => "cost-control violation",
        CostStatus::UnresolvedRemoteUse => "unresolved remote use",
    };
    match cost.amount_usd_micros {
        Some(amount) => format!("{}: {} — {}", status, format_micro_usd(amount), cost.detail),
        None => format!("{}: {}", status, cost.detail),
    }
}

fn describe_outcome_failure(outcome: &AskProviderOutcome) -> String {
    match outcome {
        AskProviderOutcome::EmptyAnswer => "provider returned an empty answer".to_string(),
        AskProviderOutcome::UnexpectedToolCall => {
            "provider requested a tool or function call; action execution is disabled".to_string()
        }
        AskProviderOutcome::MissingModelIdentity => {
            "provider response omitted the returned model identity".to_string()
        }
        AskProviderOutcome::UnexpectedModelIdentity {
            requested_model,
            returned_model,
        } => format!(
            "provider returned model `{returned_model}` for requested model `{requested_model}`; exact identity is required"
        ),
        AskProviderOutcome::MalformedResponse { detail }
        | AskProviderOutcome::UnsupportedResponseShape { detail }
        | AskProviderOutcome::TransportFailure { detail } => detail.clone(),
        AskProviderOutcome::RedirectRejected { status } => {
            format!("provider attempted redirect with HTTP status {status}; redirects are disabled")
        }
        AskProviderOutcome::RateLimited { status } => {
            format!("provider rate limited the request with HTTP status {status}")
        }
        AskProviderOutcome::AuthenticationFailure { status } => {
            format!("provider authentication failed with HTTP status {status}")
        }
        AskProviderOutcome::ProviderFailure { status } => {
            format!("provider returned HTTP status {status}")
        }
        AskProviderOutcome::Timeout { after_ms } => {
            format!("request timed out after approximately {after_ms} ms")
        }
        AskProviderOutcome::Cancelled => "request was cancelled locally".to_string(),
        AskProviderOutcome::OversizedResponse { limit } => {
            format!("provider response exceeded the {limit}-byte response limit")
        }
        AskProviderOutcome::Answer { .. }
        | AskProviderOutcome::Refusal { .. }
        | AskProviderOutcome::Truncated { .. } => "provider outcome was not successful".to_string(),
    }
}

fn write_indented(output: &mut String, text: &str) {
    for line in text.lines() {
        write_line(output, format!("  {line}"));
    }
}

fn write_line(output: &mut String, line: impl AsRef<str>) {
    let _ = writeln!(output, "{}", line.as_ref());
}

fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut output = String::new();
    for (index, character) in digits.chars().enumerate() {
        if index != 0 && (digits.len() - index) % 3 == 0 {
            output.push(',');
        }
        output.push(character);
    }
    output
}

fn format_micro_usd(value: u64) -> String {
    format!(
        "{} micro-USD (${}.{:06})",
        grouped(value),
        value / 1_000_000,
        value % 1_000_000
    )
}

pub fn dialect() -> &'static str {
    OPENAI_CHAT_COMPLETIONS_DIALECT
}
