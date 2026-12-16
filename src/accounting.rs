use serde::Serialize;
use std::error::Error;
use std::fmt;

pub const TOKENS_PER_MILLION: u128 = 1_000_000;

/// A small explicit price policy for the one supported request dialect.
/// Amounts are integer micro-USD per one million tokens. The input rate must
/// be an upper bound for every non-cached input class on the approved route;
/// a lower cached-input rate may be recorded separately for observed cached
/// tokens. Cached tokens are a subset of prompt tokens, never an addition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RateCard {
    pub input_usd_micros_per_million_tokens: u64,
    pub cached_input_usd_micros_per_million_tokens: Option<u64>,
    pub output_usd_micros_per_million_tokens: u64,
}

impl RateCard {
    pub fn input_upper_bound_rate(&self) -> u64 {
        self.input_usd_micros_per_million_tokens
            .max(self.cached_input_usd_micros_per_million_tokens.unwrap_or(0))
    }
}

/// Owner-supplied spending and token ceilings for exactly one logical request.
/// The approved input-token ceiling is an authorization ceiling. It is not,
/// by itself, evidence that the assembled request fits within that ceiling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CostAuthorization {
    pub approved_max_input_tokens: u64,
    pub max_output_tokens: u64,
    pub max_cost_usd_micros: u64,
}

/// Spending and output ceilings for a route whose current provider-specific
/// qualification establishes that every applicable text-inference price is
/// zero. There is intentionally no input-token ceiling or fabricated input
/// upper bound in this authorization shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ZeroCostAuthorization {
    pub max_output_tokens: u64,
    pub max_cost_usd_micros: u64,
}

/// The policy used to establish a pre-dispatch input-token upper bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InputTokenBoundPolicy {
    /// The exact serialized JSON request byte count is used as a conservative
    /// token upper bound. This policy is valid only where the owner has
    /// determined that the approved provider/model's total billable input
    /// tokens for the supplied wire content and represented chat framing
    /// cannot exceed the serialized byte count and that the route does not
    /// add hidden billable input tokens.
    SerializedRequestBytesV1,
}

/// The explicitly admitted testing or qualification scope for an input-token
/// bound policy. Serialized-byte bounds are currently admitted only for
/// controlled synthetic loopback tests, never as proof for an arbitrary
/// external provider route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputTokenBoundQualification {
    ControlledLoopbackTest,
}

/// A computed pre-dispatch input-token upper bound and its accounting basis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct InputTokenUpperBound {
    pub policy: InputTokenBoundPolicy,
    pub tokens: u64,
}

impl fmt::Display for InputTokenBoundPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SerializedRequestBytesV1 => write!(f, "serialized-request-bytes-v1"),
        }
    }
}

impl InputTokenUpperBound {
    pub fn serialized_request_bytes_v1(
        serialized_request_bytes: usize,
    ) -> Result<Self, AccountingError> {
        let tokens = u64::try_from(serialized_request_bytes)
            .map_err(|_| AccountingError::ArithmeticOverflow)?;
        Ok(Self {
            policy: InputTokenBoundPolicy::SerializedRequestBytesV1,
            tokens,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CostReservation {
    /// Effective input ceiling used for the reservation. Admission requires
    /// the owner ceiling to be at least the computed upper bound, so this is
    /// the computed pre-dispatch upper bound when such a bound exists. `None`
    /// means no defensible pre-dispatch token bound was available.
    pub input_token_ceiling: Option<u64>,
    pub owner_input_token_ceiling: Option<u64>,
    pub input_token_upper_bound: Option<u64>,
    pub input_token_bound_policy: Option<InputTokenBoundPolicy>,
    pub output_token_ceiling: u64,
    pub input_cost_usd_micros: u64,
    pub output_cost_usd_micros: u64,
    pub total_cost_usd_micros: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountingError {
    ZeroInputTokenCeiling,
    ZeroInputTokenUpperBound,
    InputTokenCeilingBelowUpperBound { ceiling: u64, upper_bound: u64 },
    ZeroOutputTokenCeiling,
    ArithmeticOverflow,
    ReservationExceedsCeiling { reservation: u64, ceiling: u64 },
    NonZeroCostCeilingForZeroPricedRoute { ceiling: u64 },
}

impl fmt::Display for AccountingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroInputTokenCeiling => {
                write!(f, "approved input-token ceiling must be positive")
            }
            Self::ZeroInputTokenUpperBound => {
                write!(f, "computed input-token upper bound must be positive")
            }
            Self::InputTokenCeilingBelowUpperBound {
                ceiling,
                upper_bound,
            } => write!(
                f,
                "approved input-token ceiling is {ceiling}, below the computed input-token upper bound of {upper_bound}"
            ),
            Self::ZeroOutputTokenCeiling => write!(f, "maximum output tokens must be positive"),
            Self::ArithmeticOverflow => write!(
                f,
                "cost arithmetic overflowed; no enforceable spending upper bound is available"
            ),
            Self::ReservationExceedsCeiling { reservation, ceiling } => write!(
                f,
                "maximum possible request cost is {reservation} micro-USD, exceeding the authorized ceiling of {ceiling} micro-USD"
            ),
            Self::NonZeroCostCeilingForZeroPricedRoute { ceiling } => write!(
                f,
                "zero-priced provider admission requires an explicit zero micro-USD spending ceiling, not {ceiling} micro-USD"
            ),
        }
    }
}

impl Error for AccountingError {}

pub fn reserve_request_cost(
    authorization: CostAuthorization,
    input_upper_bound: InputTokenUpperBound,
    rates: &RateCard,
) -> Result<CostReservation, AccountingError> {
    if authorization.approved_max_input_tokens == 0 {
        return Err(AccountingError::ZeroInputTokenCeiling);
    }
    if input_upper_bound.tokens == 0 {
        return Err(AccountingError::ZeroInputTokenUpperBound);
    }
    if authorization.approved_max_input_tokens < input_upper_bound.tokens {
        return Err(AccountingError::InputTokenCeilingBelowUpperBound {
            ceiling: authorization.approved_max_input_tokens,
            upper_bound: input_upper_bound.tokens,
        });
    }
    if authorization.max_output_tokens == 0 {
        return Err(AccountingError::ZeroOutputTokenCeiling);
    }

    let input_cost = ceil_token_cost(input_upper_bound.tokens, rates.input_upper_bound_rate())?;
    let output_cost = ceil_token_cost(
        authorization.max_output_tokens,
        rates.output_usd_micros_per_million_tokens,
    )?;
    let total_cost = input_cost
        .checked_add(output_cost)
        .ok_or(AccountingError::ArithmeticOverflow)?;
    if total_cost > authorization.max_cost_usd_micros {
        return Err(AccountingError::ReservationExceedsCeiling {
            reservation: total_cost,
            ceiling: authorization.max_cost_usd_micros,
        });
    }

    Ok(CostReservation {
        input_token_ceiling: Some(input_upper_bound.tokens),
        owner_input_token_ceiling: Some(authorization.approved_max_input_tokens),
        input_token_upper_bound: Some(input_upper_bound.tokens),
        input_token_bound_policy: Some(input_upper_bound.policy),
        output_token_ceiling: authorization.max_output_tokens,
        input_cost_usd_micros: input_cost,
        output_cost_usd_micros: output_cost,
        total_cost_usd_micros: total_cost,
    })
}

/// Reserve the only cost outcome supported for a verified zero-priced route.
/// The reservation is exactly zero and admission requires the owner to make
/// that zero-spend ceiling explicit. Input resource use remains observable
/// after dispatch, but no unproven pre-dispatch token estimate is invented.
pub fn reserve_zero_priced_request(
    authorization: ZeroCostAuthorization,
) -> Result<CostReservation, AccountingError> {
    if authorization.max_output_tokens == 0 {
        return Err(AccountingError::ZeroOutputTokenCeiling);
    }
    if authorization.max_cost_usd_micros != 0 {
        return Err(AccountingError::NonZeroCostCeilingForZeroPricedRoute {
            ceiling: authorization.max_cost_usd_micros,
        });
    }

    Ok(CostReservation {
        input_token_ceiling: None,
        owner_input_token_ceiling: None,
        input_token_upper_bound: None,
        input_token_bound_policy: None,
        output_token_ceiling: authorization.max_output_tokens,
        input_cost_usd_micros: 0,
        output_cost_usd_micros: 0,
        total_cost_usd_micros: 0,
    })
}

fn ceil_token_cost(tokens: u64, rate: u64) -> Result<u64, AccountingError> {
    ceil_token_cost_numerator(u128::from(tokens), u128::from(rate))
}

fn ceil_token_cost_numerator(tokens: u128, rate: u128) -> Result<u64, AccountingError> {
    let numerator = tokens
        .checked_mul(rate)
        .ok_or(AccountingError::ArithmeticOverflow)?;
    ceil_numerator_cost(numerator)
}

fn ceil_numerator_cost(numerator: u128) -> Result<u64, AccountingError> {
    let rounded = numerator
        .checked_add(TOKENS_PER_MILLION - 1)
        .ok_or(AccountingError::ArithmeticOverflow)?
        / TOKENS_PER_MILLION;
    u64::try_from(rounded).map_err(|_| AccountingError::ArithmeticOverflow)
}

/// Provider-independent usage observations. `None` means missing or unknown;
/// it never means zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct UsageObservation {
    pub prompt_tokens: Option<u64>,
    pub cached_input_tokens: Option<u64>,
    pub cache_write_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
    /// Whether any usage field was present but had a malformed type or shape.
    /// Valid counters remain available for resource enforcement, while this
    /// marker prevents incomplete monetary evidence from being treated as a
    /// trustworthy complete usage report.
    pub contains_malformed_fields: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CostStatus {
    NotApplicable,
    EstimatedUpperBound,
    ZeroPriced,
    UnknownMissingPricing,
    UnknownMissingUsage,
    UnknownIncompleteUsage,
    UnknownInconsistentUsage,
    UnknownArithmeticOverflow,
    UnknownUnsupportedModelIdentity,
    CostControlViolation,
    UnresolvedRemoteUse,
}

/// Independently observed resource-limit violations. Token and spending
/// violations are retained even when another usage measurement is missing or
/// internally inconsistent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResourceViolation {
    InputTokenCeilingExceeded {
        observed_tokens: u64,
        ceiling_tokens: u64,
    },
    InputTokenUpperBoundExceeded {
        observed_tokens: u64,
        upper_bound_tokens: u64,
    },
    OutputTokenCeilingExceeded {
        observed_tokens: u64,
        ceiling_tokens: u64,
    },
    CostReservationExceeded {
        assessed_usd_micros: u64,
        reservation_usd_micros: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceCompliance {
    NotApplicable,
    Compliant,
    Violation,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CostAssessment {
    pub status: CostStatus,
    pub amount_usd_micros: Option<u64>,
    pub resource_compliance: ResourceCompliance,
    pub violations: Vec<ResourceViolation>,
    pub detail: String,
}

impl CostAssessment {
    pub fn not_applicable(detail: impl Into<String>) -> Self {
        Self::new(CostStatus::NotApplicable, None, Vec::new(), detail.into())
    }

    pub fn unresolved_remote_use() -> Self {
        Self::new(
            CostStatus::UnresolvedRemoteUse,
            None,
            Vec::new(),
            "the request may have reached the provider; local cancellation or timeout cannot establish final remote usage or charges".to_string(),
        )
    }

    fn new(
        status: CostStatus,
        amount_usd_micros: Option<u64>,
        violations: Vec<ResourceViolation>,
        detail: String,
    ) -> Self {
        let resource_compliance = if !violations.is_empty() {
            ResourceCompliance::Violation
        } else {
            match status {
                CostStatus::NotApplicable => ResourceCompliance::NotApplicable,
                CostStatus::EstimatedUpperBound | CostStatus::ZeroPriced => {
                    ResourceCompliance::Compliant
                }
                CostStatus::CostControlViolation => ResourceCompliance::Violation,
                CostStatus::UnknownMissingPricing
                | CostStatus::UnknownMissingUsage
                | CostStatus::UnknownIncompleteUsage
                | CostStatus::UnknownInconsistentUsage
                | CostStatus::UnknownArithmeticOverflow
                | CostStatus::UnknownUnsupportedModelIdentity
                | CostStatus::UnresolvedRemoteUse => ResourceCompliance::Unknown,
            }
        };
        Self {
            status,
            amount_usd_micros,
            resource_compliance,
            violations,
            detail,
        }
    }
}

pub fn assess_usage_cost(
    usage: Option<&UsageObservation>,
    rates: Option<&RateCard>,
    reservation: &CostReservation,
) -> CostAssessment {
    assess_usage_cost_inner(usage, rates, reservation, true, false)
}

/// Assess usage for a route that has independently established current
/// zero-priced provider billing semantics. This explicit entry point is what
/// distinguishes provider qualification from a caller merely supplying a zero
/// rate card for an arbitrary route.
pub fn assess_zero_priced_usage_cost(
    usage: Option<&UsageObservation>,
    reservation: &CostReservation,
) -> CostAssessment {
    assess_usage_cost_inner(usage, None, reservation, true, true)
}

pub(crate) fn assess_usage_cost_without_supported_pricing(
    usage: Option<&UsageObservation>,
    reservation: &CostReservation,
) -> CostAssessment {
    assess_usage_cost_inner(usage, None, reservation, false, false)
}

fn assess_usage_cost_inner(
    usage: Option<&UsageObservation>,
    rates: Option<&RateCard>,
    reservation: &CostReservation,
    supported_pricing_identity: bool,
    zero_priced_qualification: bool,
) -> CostAssessment {
    let mut violations = resource_violations(usage, reservation);

    if !supported_pricing_identity {
        return CostAssessment::new(
            CostStatus::UnknownUnsupportedModelIdentity,
            None,
            violations,
            "the returned model identity does not establish that the requested model's pricing policy applies; cost is unknown".to_string(),
        );
    }

    if zero_priced_qualification {
        return zero_priced_assessment(usage, violations);
    }
    let Some(rates) = rates else {
        return CostAssessment::new(
            CostStatus::UnknownMissingPricing,
            None,
            violations,
            "no pricing policy was available for the observed usage".to_string(),
        );
    };

    let Some(usage) = usage else {
        return CostAssessment::new(
            CostStatus::UnknownMissingUsage,
            None,
            violations,
            "the provider response did not include usage information".to_string(),
        );
    };

    let cached_exceeds_prompt = match (usage.cached_input_tokens, usage.prompt_tokens) {
        (Some(cached), Some(prompt)) => cached > prompt,
        (Some(_), None) => true,
        _ => false,
    };
    let cache_write_exceeds_prompt = match (usage.cache_write_tokens, usage.prompt_tokens) {
        (Some(written), Some(prompt)) => written > prompt,
        (Some(_), None) => true,
        _ => false,
    };
    let prompt_subclasses_exceed_prompt = match (
        usage.cached_input_tokens,
        usage.cache_write_tokens,
        usage.prompt_tokens,
    ) {
        (Some(cached), Some(written), Some(prompt)) => cached
            .checked_add(written)
            .map(|subclasses| subclasses > prompt)
            .unwrap_or(true),
        _ => false,
    };
    let reasoning_exceeds_completion = match (usage.reasoning_tokens, usage.completion_tokens) {
        (Some(reasoning), Some(completion)) => reasoning > completion,
        (Some(_), None) => true,
        _ => false,
    };
    let total_inconsistent = match (
        usage.total_tokens,
        usage.prompt_tokens,
        usage.completion_tokens,
    ) {
        (Some(total), Some(prompt), Some(completion)) => prompt
            .checked_add(completion)
            .map(|combined| total != combined)
            .unwrap_or(true),
        _ => false,
    };
    if usage.contains_malformed_fields
        || cached_exceeds_prompt
        || cache_write_exceeds_prompt
        || prompt_subclasses_exceed_prompt
        || reasoning_exceeds_completion
        || total_inconsistent
    {
        return CostAssessment::new(
            CostStatus::UnknownInconsistentUsage,
            None,
            violations,
            "provider usage is malformed or internally inconsistent, so cost is unknown"
                .to_string(),
        );
    }

    let (Some(prompt), Some(completion)) = (usage.prompt_tokens, usage.completion_tokens) else {
        return CostAssessment::new(
            CostStatus::UnknownIncompleteUsage,
            None,
            violations,
            "provider usage omitted prompt or completion token counts".to_string(),
        );
    };

    let input = match combined_input_cost(prompt, usage.cached_input_tokens.unwrap_or(0), rates) {
        Ok(cost) => cost,
        Err(_) => {
            return CostAssessment::new(
                CostStatus::UnknownArithmeticOverflow,
                None,
                violations,
                "cost arithmetic overflowed while assessing input tokens".to_string(),
            )
        }
    };
    let output = match ceil_token_cost(completion, rates.output_usd_micros_per_million_tokens) {
        Ok(cost) => cost,
        Err(_) => {
            return CostAssessment::new(
                CostStatus::UnknownArithmeticOverflow,
                None,
                violations,
                "cost arithmetic overflowed while assessing completion tokens".to_string(),
            )
        }
    };
    let Some(amount) = input.checked_add(output) else {
        return CostAssessment::new(
            CostStatus::UnknownArithmeticOverflow,
            None,
            violations,
            "cost arithmetic overflowed while combining token classes".to_string(),
        );
    };

    if amount > reservation.total_cost_usd_micros {
        violations.push(ResourceViolation::CostReservationExceeded {
            assessed_usd_micros: amount,
            reservation_usd_micros: reservation.total_cost_usd_micros,
        });
        return CostAssessment::new(
            CostStatus::CostControlViolation,
            Some(amount),
            violations,
            "reported usage exceeds the pre-transmission cost reservation; the input-token upper bound or provider accounting is invalid".to_string(),
        );
    }

    CostAssessment::new(
        CostStatus::EstimatedUpperBound,
        Some(amount),
        violations,
        "conservative integer micro-USD upper bound computed from provider-reported usage; cached and reasoning tokens are reported but not charged twice".to_string(),
    )
}

fn usage_is_internally_inconsistent(usage: &UsageObservation) -> bool {
    let cached_exceeds_prompt = match (usage.cached_input_tokens, usage.prompt_tokens) {
        (Some(cached), Some(prompt)) => cached > prompt,
        (Some(_), None) => true,
        _ => false,
    };
    let cache_write_exceeds_prompt = match (usage.cache_write_tokens, usage.prompt_tokens) {
        (Some(written), Some(prompt)) => written > prompt,
        (Some(_), None) => true,
        _ => false,
    };
    let prompt_subclasses_exceed_prompt = match (
        usage.cached_input_tokens,
        usage.cache_write_tokens,
        usage.prompt_tokens,
    ) {
        (Some(cached), Some(written), Some(prompt)) => cached
            .checked_add(written)
            .map(|subclasses| subclasses > prompt)
            .unwrap_or(true),
        _ => false,
    };
    let reasoning_exceeds_completion = match (usage.reasoning_tokens, usage.completion_tokens) {
        (Some(reasoning), Some(completion)) => reasoning > completion,
        (Some(_), None) => true,
        _ => false,
    };
    let total_inconsistent = match (
        usage.total_tokens,
        usage.prompt_tokens,
        usage.completion_tokens,
    ) {
        (Some(total), Some(prompt), Some(completion)) => prompt
            .checked_add(completion)
            .map(|combined| total != combined)
            .unwrap_or(true),
        _ => false,
    };
    cached_exceeds_prompt
        || cache_write_exceeds_prompt
        || prompt_subclasses_exceed_prompt
        || reasoning_exceeds_completion
        || total_inconsistent
}

fn zero_priced_assessment(
    usage: Option<&UsageObservation>,
    violations: Vec<ResourceViolation>,
) -> CostAssessment {
    let usage_evidence = match usage {
        None => "provider usage is missing; resource use remains unknown".to_string(),
        Some(usage) if usage.contains_malformed_fields => {
            "provider usage contains malformed fields; resource evidence is incomplete".to_string()
        }
        Some(usage) if usage_is_internally_inconsistent(usage) => {
            "provider usage is internally inconsistent; resource evidence is incomplete".to_string()
        }
        Some(usage) if usage.prompt_tokens.is_none() || usage.completion_tokens.is_none() => {
            "provider usage omits prompt or completion token counts; resource evidence is incomplete".to_string()
        }
        Some(_) => "provider usage was observed separately from monetary cost".to_string(),
    };
    let resource_compliance = if !violations.is_empty() {
        ResourceCompliance::Violation
    } else if usage.is_some_and(|usage| {
        usage.completion_tokens.is_some()
            && !usage.contains_malformed_fields
            && !usage_is_internally_inconsistent(usage)
    }) {
        ResourceCompliance::Compliant
    } else {
        ResourceCompliance::Unknown
    };
    let mut assessment = CostAssessment::new(
        CostStatus::ZeroPriced,
        Some(0),
        violations,
        format!(
            "all applicable text-inference price dimensions were verified as zero immediately before dispatch, so assessed marginal monetary cost is zero independent of token usage; {usage_evidence}"
        ),
    );
    assessment.resource_compliance = resource_compliance;
    assessment
}

fn resource_violations(
    usage: Option<&UsageObservation>,
    reservation: &CostReservation,
) -> Vec<ResourceViolation> {
    let mut violations = Vec::new();
    let Some(usage) = usage else {
        return violations;
    };

    if let Some(prompt) = usage.prompt_tokens {
        if let Some(owner_ceiling) = reservation.owner_input_token_ceiling {
            if prompt > owner_ceiling {
                violations.push(ResourceViolation::InputTokenCeilingExceeded {
                    observed_tokens: prompt,
                    ceiling_tokens: owner_ceiling,
                });
            }
        }
        if let Some(upper_bound) = reservation.input_token_upper_bound {
            if prompt > upper_bound {
                violations.push(ResourceViolation::InputTokenUpperBoundExceeded {
                    observed_tokens: prompt,
                    upper_bound_tokens: upper_bound,
                });
            }
        }
    }
    if let Some(completion) = usage.completion_tokens {
        if completion > reservation.output_token_ceiling {
            violations.push(ResourceViolation::OutputTokenCeilingExceeded {
                observed_tokens: completion,
                ceiling_tokens: reservation.output_token_ceiling,
            });
        }
    }
    violations
}

/// Price all prompt input at the route's conservative input upper-bound rate,
/// then subtract only the exact cached-token discount. The combined numerator
/// is rounded once so subclass splitting cannot manufacture a cost above the
/// pre-transmission reservation through independent ceil operations.
fn combined_input_cost(prompt: u64, cached: u64, rates: &RateCard) -> Result<u64, AccountingError> {
    let input_rate = u128::from(rates.input_upper_bound_rate());
    let cached_rate = u128::from(
        rates
            .cached_input_usd_micros_per_million_tokens
            .unwrap_or(rates.input_upper_bound_rate()),
    );
    let prompt = u128::from(prompt);
    let cached = u128::from(cached);
    let gross = prompt
        .checked_mul(input_rate)
        .ok_or(AccountingError::ArithmeticOverflow)?;
    let discount_per_token = input_rate
        .checked_sub(cached_rate)
        .ok_or(AccountingError::ArithmeticOverflow)?;
    let discount = cached
        .checked_mul(discount_per_token)
        .ok_or(AccountingError::ArithmeticOverflow)?;
    let numerator = gross
        .checked_sub(discount)
        .ok_or(AccountingError::ArithmeticOverflow)?;
    ceil_numerator_cost(numerator)
}
