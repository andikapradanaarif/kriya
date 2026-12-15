use crate::executor::ExecutionObservation;
use crate::protocol::{ProviderOutcome, Task, ValidatedAction};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// One settled simulated execution turn visible to a future provider request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationTurn {
    pub action: ValidatedAction,
    pub observation: ExecutionObservation,
}

/// The small context snapshot passed across the provider boundary in this
/// offline slice. It contains no credentials or host process handles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderRequest {
    pub request_id: u32,
    pub task: Task,
    pub history: Vec<ConversationTurn>,
}

pub trait Provider {
    fn respond(&mut self, request: &ProviderRequest) -> ProviderOutcome;
}

/// A deterministic provider double. It consumes a predefined transcript and
/// records the exact requests it received. It performs no network access.
pub struct ScriptedProvider {
    outcomes: VecDeque<ProviderOutcome>,
    requests: Vec<ProviderRequest>,
}

impl ScriptedProvider {
    pub fn new(outcomes: Vec<ProviderOutcome>) -> Self {
        Self {
            outcomes: outcomes.into(),
            requests: Vec::new(),
        }
    }

    pub fn requests(&self) -> &[ProviderRequest] {
        &self.requests
    }

    pub fn request_count(&self) -> usize {
        self.requests.len()
    }
}

impl Provider for ScriptedProvider {
    fn respond(&mut self, request: &ProviderRequest) -> ProviderOutcome {
        self.requests.push(request.clone());
        self.outcomes
            .pop_front()
            .unwrap_or(ProviderOutcome::Exhausted)
    }
}
