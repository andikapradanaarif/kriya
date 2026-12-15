use crate::protocol::ValidatedAction;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::error::Error;
use std::fmt;

/// Exit information in a simulated observation. It is data supplied by the
/// test double, not evidence that a host command ran.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExitStatus {
    Exit { code: i32 },
    Timeout { after_ms: u64 },
}

impl ExitStatus {
    pub fn exit(code: i32) -> Self {
        Self::Exit { code }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionObservation {
    pub call_id: String,
    pub exit: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

impl ExecutionObservation {
    pub fn new(
        call_id: impl Into<String>,
        exit: ExitStatus,
        stdout: impl Into<String>,
        stderr: impl Into<String>,
    ) -> Self {
        Self {
            call_id: call_id.into(),
            exit,
            stdout: stdout.into(),
            stderr: stderr.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutorError {
    message: String,
}

impl ExecutorError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for ExecutorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for ExecutorError {}

pub trait Executor {
    fn execute(&mut self, action: &ValidatedAction) -> Result<ExecutionObservation, ExecutorError>;
}

/// A record proving which inert command data reached the executor boundary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutorInvocation {
    pub call_id: String,
    pub command: String,
    pub timeout_ms: Option<u64>,
}

/// A deterministic executor double. It never spawns a process, evaluates a
/// command string, reads model-selected files, or mutates the workspace.
pub struct CountingFakeExecutor {
    scripted_results: VecDeque<Result<ExecutionObservation, ExecutorError>>,
    invocations: Vec<ExecutorInvocation>,
}

impl CountingFakeExecutor {
    pub fn new(scripted_results: Vec<Result<ExecutionObservation, ExecutorError>>) -> Self {
        Self {
            scripted_results: scripted_results.into(),
            invocations: Vec::new(),
        }
    }

    pub fn invocations(&self) -> &[ExecutorInvocation] {
        &self.invocations
    }

    pub fn invocation_count(&self) -> usize {
        self.invocations.len()
    }
}

impl Executor for CountingFakeExecutor {
    fn execute(&mut self, action: &ValidatedAction) -> Result<ExecutionObservation, ExecutorError> {
        self.invocations.push(ExecutorInvocation {
            call_id: action.call_id().to_string(),
            command: action.command().to_string(),
            timeout_ms: action.timeout_ms(),
        });

        self.scripted_results.pop_front().unwrap_or_else(|| {
            Err(ExecutorError::new(
                "counting fake executor script was exhausted",
            ))
        })
    }
}
