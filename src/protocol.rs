use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::error::Error;
use std::fmt;

/// A bounded unit of work admitted by the controller.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub description: String,
}

impl Task {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: description.into(),
        }
    }
}

/// An unvalidated action as supplied by a provider or test transcript.
///
/// Fields are optional because wire decoding and protocol validation are
/// separate steps. Validation is responsible for rejecting missing data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawAction {
    pub call_id: Option<String>,
    pub command: Option<String>,
    pub timeout_ms: Option<u64>,
}

impl RawAction {
    pub fn new(
        call_id: impl Into<String>,
        command: impl Into<String>,
        timeout_ms: Option<u64>,
    ) -> Self {
        Self {
            call_id: Some(call_id.into()),
            command: Some(command.into()),
            timeout_ms,
        }
    }
}

/// An unvalidated model message. A valid message is exactly one action or
/// exactly one final response, never both and never more than one action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelMessage {
    pub final_text: Option<String>,
    pub actions: Vec<RawAction>,
}

impl ModelMessage {
    pub fn action(action: RawAction) -> Self {
        Self {
            final_text: None,
            actions: vec![action],
        }
    }

    pub fn final_text(text: impl Into<String>) -> Self {
        Self {
            final_text: Some(text.into()),
            actions: Vec::new(),
        }
    }
}

/// Everything the scripted provider can return to the controller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderOutcome {
    Response(ModelMessage),
    Refusal { reason: String },
    Truncated { partial_text: Option<String> },
    Malformed { detail: String },
    TransportFailure { message: String },
    Exhausted,
}

/// An action after complete protocol validation. Its command remains inert
/// data until a future isolated executor interprets it under explicit policy.
/// Construction is restricted so deserialization or external callers cannot
/// bypass validation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ValidatedAction {
    call_id: String,
    command: String,
    timeout_ms: Option<u64>,
}

impl ValidatedAction {
    pub fn call_id(&self) -> &str {
        &self.call_id
    }

    pub fn command(&self) -> &str {
        &self.command
    }

    pub fn timeout_ms(&self) -> Option<u64> {
        self.timeout_ms
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResponseDecision {
    Action(ValidatedAction),
    Final(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProtocolRejection {
    EmptyResponse,
    MixedFinalAndAction,
    MultipleActions { count: usize },
    MissingCallId,
    EmptyCallId,
    DuplicateCallId(String),
    MissingCommand,
    EmptyCommand,
    InvalidCommand(String),
    InvalidTimeoutZero,
    TimeoutExceedsLimit { requested: u64, limit: u64 },
}

impl fmt::Display for ProtocolRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyResponse => write!(f, "response contains neither an action nor final text"),
            Self::MixedFinalAndAction => {
                write!(f, "response mixes final text with an action request")
            }
            Self::MultipleActions { count } => {
                write!(f, "response requests {count} simultaneous actions")
            }
            Self::MissingCallId => write!(f, "action is missing its call identifier"),
            Self::EmptyCallId => write!(f, "action call identifier is empty"),
            Self::DuplicateCallId(call_id) => {
                write!(f, "action call identifier `{call_id}` was already used")
            }
            Self::MissingCommand => write!(f, "action is missing its command"),
            Self::EmptyCommand => write!(f, "action command is empty"),
            Self::InvalidCommand(reason) => write!(f, "action command is invalid: {reason}"),
            Self::InvalidTimeoutZero => write!(f, "action timeout must be positive"),
            Self::TimeoutExceedsLimit { requested, limit } => write!(
                f,
                "action timeout {requested} ms exceeds the configured limit of {limit} ms"
            ),
        }
    }
}

impl Error for ProtocolRejection {}

/// Validate a complete model message before the controller may dispatch
/// anything from it. The caller supplies call identifiers already used in the
/// run and the maximum timeout currently available to one action.
pub fn validate_model_message(
    message: &ModelMessage,
    prior_call_ids: &HashSet<String>,
    max_timeout_ms: u64,
) -> Result<ResponseDecision, ProtocolRejection> {
    if message.final_text.is_some() && !message.actions.is_empty() {
        return Err(ProtocolRejection::MixedFinalAndAction);
    }

    if message.actions.len() > 1 {
        return Err(ProtocolRejection::MultipleActions {
            count: message.actions.len(),
        });
    }

    if let Some(raw_action) = message.actions.first() {
        let call_id = raw_action
            .call_id
            .as_ref()
            .ok_or(ProtocolRejection::MissingCallId)?;
        if call_id.trim().is_empty() {
            return Err(ProtocolRejection::EmptyCallId);
        }
        if prior_call_ids.contains(call_id) {
            return Err(ProtocolRejection::DuplicateCallId(call_id.clone()));
        }

        let command = raw_action
            .command
            .as_ref()
            .ok_or(ProtocolRejection::MissingCommand)?;
        if command.trim().is_empty() {
            return Err(ProtocolRejection::EmptyCommand);
        }
        if command.contains('\0') {
            return Err(ProtocolRejection::InvalidCommand(
                "NUL bytes are not supported".to_string(),
            ));
        }

        if let Some(timeout_ms) = raw_action.timeout_ms {
            if timeout_ms == 0 {
                return Err(ProtocolRejection::InvalidTimeoutZero);
            }
            if timeout_ms > max_timeout_ms {
                return Err(ProtocolRejection::TimeoutExceedsLimit {
                    requested: timeout_ms,
                    limit: max_timeout_ms,
                });
            }
        }

        return Ok(ResponseDecision::Action(ValidatedAction {
            call_id: call_id.clone(),
            command: command.clone(),
            timeout_ms: raw_action.timeout_ms,
        }));
    }

    let final_text = message
        .final_text
        .as_ref()
        .ok_or(ProtocolRejection::EmptyResponse)?;
    if final_text.trim().is_empty() {
        return Err(ProtocolRejection::EmptyResponse);
    }

    Ok(ResponseDecision::Final(final_text.clone()))
}

/// Verification evidence in this PR is simulated. `Unchecked` means no
/// verification obligation was declared; `NotRun` means required verification
/// has not run or no checking verdict is available.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Unchecked,
    NotRun,
    SimulatedPassed,
    SimulatedFailed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationOutcome {
    pub status: VerificationStatus,
    pub detail: String,
}

impl VerificationOutcome {
    pub fn not_run() -> Self {
        Self {
            status: VerificationStatus::NotRun,
            detail: "required verification has not run".to_string(),
        }
    }

    pub fn unchecked() -> Self {
        Self {
            status: VerificationStatus::Unchecked,
            detail: "no checks were declared".to_string(),
        }
    }

    pub fn simulated_passed(detail: impl Into<String>) -> Self {
        Self {
            status: VerificationStatus::SimulatedPassed,
            detail: detail.into(),
        }
    }

    pub fn simulated_failed(detail: impl Into<String>) -> Self {
        Self {
            status: VerificationStatus::SimulatedFailed,
            detail: detail.into(),
        }
    }
}
