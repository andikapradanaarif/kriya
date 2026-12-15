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
/// The approved input-token ceiling is part of the authorization because this
/// crate does not ship a model-specific tokenizer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CostAuthorization {
    pub approved_max_input_tokens: u64,
    pub max_output_tokens: u64,
    pub max_cost_usd_micros: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CostReservation {
    pub input_token_ceiling: u64,
    pub output_token_ceiling: u64,
    pub input_cost_usd_micros: u64,
    pub output_cost_usd_micros: u64,
    pub total_cost_usd_micros: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountingError {
    ZeroInputTokenCeiling,
    ZeroOutputTokenCeiling,
    ArithmeticOverflow,
    ReservationExceedsCeiling { reservation: u64, ceiling: u64 },
}

impl fmt::Display for AccountingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroInputTokenCeiling => {
                write!(f, "approved input-token ceiling must be positive")
            }
            Self::ZeroOutputTokenCeiling => write!(f, "maximum output tokens must be positive"),
            Self::ArithmeticOverflow => write!(
                f,
                "cost arithmetic overflowed; no enforceable spending upper bound is available"
            ),
            Self::ReservationExceedsCeiling { reservation, ceiling } => write!(
                f,
                "maximum possible request cost is {reservation} micro-USD, exceeding the authorized ceiling of {ceiling} micro-USD"
            ),
        }
    }
}

impl Error for AccountingError {}

pub fn reserve_request_cost(
    authorization: CostAuthorization,
    rates: &RateCard,
) -> Result<CostReservation, AccountingError> {
    if authorization.approved_max_input_tokens == 0 {
        return Err(AccountingError::ZeroInputTokenCeiling);
    }
    if authorization.max_output_tokens == 0 {
        return Err(AccountingError::ZeroOutputTokenCeiling);
    }

    let input_cost = ceil_token_cost(
        authorization.approved_max_input_tokens,
        rates.input_upper_bound_rate(),
    )?;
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
        input_token_ceiling: authorization.approved_max_input_tokens,
        output_token_ceiling: authorization.max_output_tokens,
        input_cost_usd_micros: input_cost,
        output_cost_usd_micros: output_cost,
        total_cost_usd_micros: total_cost,
    })
}

fn ceil_token_cost(tokens: u64, rate: u64) -> Result<u64, AccountingError> {
    let numerator = u128::from(tokens)
        .checked_mul(u128::from(rate))
        .ok_or(AccountingError::ArithmeticOverflow)?;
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CostStatus {
    NotApplicable,
    EstimatedUpperBound,
    UnknownMissingPricing,
    UnknownMissingUsage,
    UnknownIncompleteUsage,
    UnknownInconsistentUsage,
    CostControlViolation,
    UnresolvedRemoteUse,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CostAssessment {
    pub status: CostStatus,
    pub amount_usd_micros: Option<u64>,
    pub detail: String,
}

impl CostAssessment {
    pub fn not_applicable(detail: impl Into<String>) -> Self {
        Self {
            status: CostStatus::NotApplicable,
            amount_usd_micros: None,
            detail: detail.into(),
        }
    }

    pub fn unresolved_remote_use() -> Self {
        Self {
            status: CostStatus::UnresolvedRemoteUse,
            amount_usd_micros: None,
            detail: "the request may have reached the provider; local cancellation or timeout cannot establish final remote usage or charges".to_string(),
        }
    }
}

pub fn assess_usage_cost(
    usage: Option<&UsageObservation>,
    rates: Option<&RateCard>,
    reservation: &CostReservation,
) -> CostAssessment {
    let Some(rates) = rates else {
        return CostAssessment {
            status: CostStatus::UnknownMissingPricing,
            amount_usd_micros: None,
            detail: "no pricing policy was available for the observed usage".to_string(),
        };
    };
    let Some(usage) = usage else {
        return CostAssessment {
            status: CostStatus::UnknownMissingUsage,
            amount_usd_micros: None,
            detail: "the provider response did not include usage information".to_string(),
        };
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
        (Some(total), Some(prompt), Some(completion)) => total != prompt.saturating_add(completion),
        _ => false,
    };
    if cached_exceeds_prompt
        || cache_write_exceeds_prompt
        || reasoning_exceeds_completion
        || total_inconsistent
    {
        return CostAssessment {
            status: CostStatus::UnknownInconsistentUsage,
            amount_usd_micros: None,
            detail: "provider usage token classes are inconsistent, so cost is unknown".to_string(),
        };
    }

    let (Some(prompt), Some(completion)) = (usage.prompt_tokens, usage.completion_tokens) else {
        return CostAssessment {
            status: CostStatus::UnknownIncompleteUsage,
            amount_usd_micros: None,
            detail: "provider usage omitted prompt or completion token counts".to_string(),
        };
    };

    let cached = usage.cached_input_tokens.unwrap_or(0);
    let uncached = prompt.saturating_sub(cached);
    let input_rate = rates.input_upper_bound_rate();
    let cached_rate = rates
        .cached_input_usd_micros_per_million_tokens
        .unwrap_or(input_rate);
    let uncached_input = match ceil_token_cost(uncached, input_rate) {
        Ok(cost) => cost,
        Err(_) => {
            return CostAssessment {
                status: CostStatus::UnknownIncompleteUsage,
                amount_usd_micros: None,
                detail: "cost arithmetic overflowed while assessing uncached input tokens"
                    .to_string(),
            }
        }
    };
    let cached_input = match ceil_token_cost(cached, cached_rate) {
        Ok(cost) => cost,
        Err(_) => {
            return CostAssessment {
                status: CostStatus::UnknownIncompleteUsage,
                amount_usd_micros: None,
                detail: "cost arithmetic overflowed while assessing cached input tokens"
                    .to_string(),
            }
        }
    };
    let Some(input) = uncached_input.checked_add(cached_input) else {
        return CostAssessment {
            status: CostStatus::UnknownIncompleteUsage,
            amount_usd_micros: None,
            detail: "cost arithmetic overflowed while combining input token classes".to_string(),
        };
    };
    let output = match ceil_token_cost(completion, rates.output_usd_micros_per_million_tokens) {
        Ok(cost) => cost,
        Err(_) => {
            return CostAssessment {
                status: CostStatus::UnknownIncompleteUsage,
                amount_usd_micros: None,
                detail: "cost arithmetic overflowed while assessing completion tokens".to_string(),
            }
        }
    };
    let Some(amount) = input.checked_add(output) else {
        return CostAssessment {
            status: CostStatus::UnknownIncompleteUsage,
            amount_usd_micros: None,
            detail: "cost arithmetic overflowed while combining token classes".to_string(),
        };
    };

    if amount > reservation.total_cost_usd_micros {
        return CostAssessment {
            status: CostStatus::CostControlViolation,
            amount_usd_micros: Some(amount),
            detail: "reported usage exceeds the pre-transmission cost reservation; the approved input-token bound or provider accounting is invalid".to_string(),
        };
    }

    CostAssessment {
        status: CostStatus::EstimatedUpperBound,
        amount_usd_micros: Some(amount),
        detail: "conservative integer micro-USD upper bound computed from provider-reported usage; cached and reasoning tokens are reported but not charged twice".to_string(),
    }
}
