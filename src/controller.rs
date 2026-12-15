use crate::executor::Executor;
use crate::protocol::{
    validate_model_message, ProtocolRejection, ProviderOutcome, ResponseDecision, Task,
    VerificationOutcome, VerificationStatus,
};
use crate::provider::{ConversationTurn, Provider, ProviderRequest};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControllerLimits {
    pub max_provider_requests: u32,
    pub max_actions: u32,
    pub max_action_timeout_ms: u64,
}

impl ControllerLimits {
    pub fn demo() -> Self {
        Self {
            max_provider_requests: 8,
            max_actions: 4,
            max_action_timeout_ms: 5_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunPhase {
    Ready,
    Requesting,
    Deciding,
    Executing,
    Checking,
    Terminal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalStatus {
    Completed,
    Blocked,
    Incomplete,
    Cancelled,
    Exhausted,
    InfrastructureError,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalReason {
    ModelFinal,
    ProviderRefusal,
    ProviderTruncated,
    InvalidProviderResponse,
    MixedFinalAndAction,
    UnsupportedParallelActions,
    DuplicateActionId,
    InvalidAction,
    TranscriptExhausted,
    ProviderFailure,
    ExecutorFailure,
    ExecutorResultMismatch,
    RequestLimitReached,
    ActionLimitReached,
    CheckFailed,
    VerificationUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalOutcome {
    pub status: TerminalStatus,
    pub reason: TerminalReason,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateTransition {
    pub sequence: u32,
    pub from: RunPhase,
    pub to: RunPhase,
    pub cause: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunMetrics {
    pub provider_requests: u32,
    pub validated_actions: u32,
    pub actions_dispatched: u32,
    pub executor_invocations: u32,
    pub action_settlements: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RunReport {
    pub task: Task,
    pub terminal: TerminalOutcome,
    pub verification: VerificationOutcome,
    pub metrics: RunMetrics,
    pub transitions: Vec<StateTransition>,
    pub turns: Vec<ConversationTurn>,
    pub final_text: Option<String>,
}

/// A checking boundary. Implementations may inspect settled simulated turns,
/// but they must not execute commands or trust model prose as proof.
pub trait Verifier {
    fn verify(&self, turns: &[ConversationTurn]) -> VerificationOutcome;
}

/// Used by tests for a task with no declared checks.
pub struct NoDeclaredChecks;

impl Verifier for NoDeclaredChecks {
    fn verify(&self, _turns: &[ConversationTurn]) -> VerificationOutcome {
        VerificationOutcome::unchecked()
    }
}

/// The synchronous serial controller. It is deliberately small: one request,
/// zero or one simulated action, one settlement, then the next request.
pub struct Controller {
    limits: ControllerLimits,
    seen_call_ids: HashSet<String>,
    transitions: Vec<StateTransition>,
    turns: Vec<ConversationTurn>,
    metrics: RunMetrics,
    verification: VerificationOutcome,
    final_text: Option<String>,
}

impl Controller {
    pub fn new(limits: ControllerLimits) -> Self {
        Self {
            limits,
            seen_call_ids: HashSet::new(),
            transitions: Vec::new(),
            turns: Vec::new(),
            metrics: RunMetrics::default(),
            verification: VerificationOutcome::not_run(),
            final_text: None,
        }
    }

    pub fn run<P, E, V>(
        mut self,
        task: &Task,
        provider: &mut P,
        executor: &mut E,
        verifier: &V,
    ) -> RunReport
    where
        P: Provider,
        E: Executor,
        V: Verifier,
    {
        let mut phase = RunPhase::Ready;
        self.transition(&mut phase, RunPhase::Requesting, "task admitted");

        let terminal = loop {
            if self.metrics.provider_requests >= self.limits.max_provider_requests {
                break self.finish(
                    &mut phase,
                    TerminalStatus::Exhausted,
                    TerminalReason::RequestLimitReached,
                    Some(format!(
                        "provider request limit {} was reached",
                        self.limits.max_provider_requests
                    )),
                );
            }

            let request_id = self.metrics.provider_requests + 1;
            let request = ProviderRequest {
                request_id,
                task: task.clone(),
                history: self.turns.clone(),
            };
            let outcome = provider.respond(&request);
            self.metrics.provider_requests += 1;
            self.transition(
                &mut phase,
                RunPhase::Deciding,
                format!("provider response {request_id} received"),
            );

            match outcome {
                ProviderOutcome::Exhausted => {
                    break self.finish(
                        &mut phase,
                        TerminalStatus::Incomplete,
                        TerminalReason::TranscriptExhausted,
                        Some(
                            "scripted provider transcript ended before a final response"
                                .to_string(),
                        ),
                    );
                }
                ProviderOutcome::TransportFailure { message } => {
                    break self.finish(
                        &mut phase,
                        TerminalStatus::InfrastructureError,
                        TerminalReason::ProviderFailure,
                        Some(message),
                    );
                }
                ProviderOutcome::Malformed { detail } => {
                    break self.finish(
                        &mut phase,
                        TerminalStatus::Incomplete,
                        TerminalReason::InvalidProviderResponse,
                        Some(detail),
                    );
                }
                ProviderOutcome::Refusal { reason } => {
                    break self.finish(
                        &mut phase,
                        TerminalStatus::Incomplete,
                        TerminalReason::ProviderRefusal,
                        Some(reason),
                    );
                }
                ProviderOutcome::Truncated { partial_text } => {
                    break self.finish(
                        &mut phase,
                        TerminalStatus::Incomplete,
                        TerminalReason::ProviderTruncated,
                        partial_text.map(|text| format!("partial response length: {}", text.len())),
                    );
                }
                ProviderOutcome::Response(message) => {
                    let decision = validate_model_message(
                        &message,
                        &self.seen_call_ids,
                        self.limits.max_action_timeout_ms,
                    );

                    let decision = match decision {
                        Ok(decision) => decision,
                        Err(rejection) => {
                            let reason = terminal_reason_for_rejection(&rejection);
                            break self.finish(
                                &mut phase,
                                TerminalStatus::Incomplete,
                                reason,
                                Some(rejection.to_string()),
                            );
                        }
                    };

                    match decision {
                        ResponseDecision::Final(text) => {
                            self.final_text = Some(text);
                            self.transition(
                                &mut phase,
                                RunPhase::Checking,
                                "model requested finalization",
                            );
                            self.verification = verifier.verify(&self.turns);
                            let (status, reason, detail) =
                                terminal_decision_for_verification(&self.verification);
                            break self.finish(&mut phase, status, reason, detail);
                        }
                        ResponseDecision::Action(action) => {
                            self.metrics.validated_actions += 1;
                            if self.metrics.actions_dispatched >= self.limits.max_actions {
                                break self.finish(
                                    &mut phase,
                                    TerminalStatus::Exhausted,
                                    TerminalReason::ActionLimitReached,
                                    Some(format!(
                                        "action limit {} was reached before `{}` could be dispatched",
                                        self.limits.max_actions, action.call_id()
                                    )),
                                );
                            }

                            self.seen_call_ids.insert(action.call_id().to_string());
                            self.transition(
                                &mut phase,
                                RunPhase::Executing,
                                format!("action `{}` admitted", action.call_id()),
                            );
                            self.metrics.actions_dispatched += 1;
                            self.metrics.executor_invocations += 1;

                            match executor.execute(&action) {
                                Ok(observation) if observation.call_id == action.call_id() => {
                                    self.metrics.action_settlements += 1;
                                    self.turns.push(ConversationTurn {
                                        action,
                                        observation,
                                    });
                                    self.transition(
                                        &mut phase,
                                        RunPhase::Requesting,
                                        "action settled once",
                                    );
                                }
                                Ok(observation) => {
                                    break self.finish(
                                        &mut phase,
                                        TerminalStatus::InfrastructureError,
                                        TerminalReason::ExecutorResultMismatch,
                                        Some(format!(
                                            "executor returned `{}` for `{}`",
                                            observation.call_id,
                                            action.call_id()
                                        )),
                                    );
                                }
                                Err(error) => {
                                    break self.finish(
                                        &mut phase,
                                        TerminalStatus::InfrastructureError,
                                        TerminalReason::ExecutorFailure,
                                        Some(error.to_string()),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        };

        RunReport {
            task: task.clone(),
            terminal,
            verification: self.verification,
            metrics: self.metrics,
            transitions: self.transitions,
            turns: self.turns,
            final_text: self.final_text,
        }
    }

    fn transition(&mut self, phase: &mut RunPhase, to: RunPhase, cause: impl Into<String>) {
        let sequence = self.transitions.len() as u32 + 1;
        self.transitions.push(StateTransition {
            sequence,
            from: *phase,
            to,
            cause: cause.into(),
        });
        *phase = to;
    }

    fn finish(
        &mut self,
        phase: &mut RunPhase,
        status: TerminalStatus,
        reason: TerminalReason,
        detail: Option<String>,
    ) -> TerminalOutcome {
        self.transition(
            phase,
            RunPhase::Terminal,
            format!("terminal status: {status:?}"),
        );
        TerminalOutcome {
            status,
            reason,
            detail,
        }
    }
}

fn terminal_decision_for_verification(
    verification: &VerificationOutcome,
) -> (TerminalStatus, TerminalReason, Option<String>) {
    match verification.status {
        VerificationStatus::Unchecked | VerificationStatus::SimulatedPassed => {
            (TerminalStatus::Completed, TerminalReason::ModelFinal, None)
        }
        VerificationStatus::SimulatedFailed => (
            TerminalStatus::Incomplete,
            TerminalReason::CheckFailed,
            Some(verification.detail.clone()),
        ),
        VerificationStatus::NotRun => (
            TerminalStatus::Incomplete,
            TerminalReason::VerificationUnavailable,
            Some(verification.detail.clone()),
        ),
    }
}

fn terminal_reason_for_rejection(rejection: &ProtocolRejection) -> TerminalReason {
    match rejection {
        ProtocolRejection::MixedFinalAndAction => TerminalReason::MixedFinalAndAction,
        ProtocolRejection::MultipleActions { .. } => TerminalReason::UnsupportedParallelActions,
        ProtocolRejection::DuplicateCallId(_) => TerminalReason::DuplicateActionId,
        ProtocolRejection::EmptyResponse => TerminalReason::InvalidProviderResponse,
        _ => TerminalReason::InvalidAction,
    }
}
