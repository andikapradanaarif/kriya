use crate::controller::{
    Controller, ControllerLimits, RunMetrics, RunReport, StateTransition, TerminalOutcome,
};
use crate::executor::{CountingFakeExecutor, ExecutionObservation, ExitStatus};
use crate::fixture::{
    range_boundary_task, RangeBoundaryOracle, CHECK_COMMAND, ORIGINAL_CANDIDATE_SOURCE,
    REFERENCE_OBSERVATION,
};
use crate::protocol::{
    ModelMessage, ProviderOutcome, RawAction, Task, VerificationOutcome, VerificationStatus,
};
use crate::provider::{ConversationTurn, ScriptedProvider};
use serde::Serialize;

pub const DEMO_SCHEMA_VERSION: &str = "kriya.demo.v1";

/// Construct and run the deterministic offline demonstration through the real
/// controller implementation. Both boundary implementations are test doubles.
pub fn run_demo() -> RunReport {
    let task = range_boundary_task();
    let mut provider = ScriptedProvider::new(vec![
        ProviderOutcome::Response(ModelMessage::action(RawAction::new(
            "call-001",
            "cat range_window.sh",
            Some(1_000),
        ))),
        ProviderOutcome::Response(ModelMessage::action(RawAction::new(
            "call-002",
            "ed -s range_window.sh <<'EOF'\n/-lt \"\\$end\"/s//-le \"\\$end\"/\nw\nq\nEOF",
            Some(1_000),
        ))),
        ProviderOutcome::Response(ModelMessage::action(RawAction::new(
            "call-003",
            CHECK_COMMAND,
            Some(1_000),
        ))),
        ProviderOutcome::Response(ModelMessage::final_text(
            "Adjusted the inclusive range boundary and preserved invalid-input behavior.",
        )),
    ]);

    let mut executor = CountingFakeExecutor::new(vec![
        Ok(ExecutionObservation::new(
            "call-001",
            ExitStatus::exit(0),
            ORIGINAL_CANDIDATE_SOURCE,
            "",
        )),
        Ok(ExecutionObservation::new(
            "call-002",
            ExitStatus::exit(0),
            "simulated candidate update accepted\n",
            "",
        )),
        Ok(ExecutionObservation::new(
            "call-003",
            ExitStatus::exit(0),
            REFERENCE_OBSERVATION,
            "",
        )),
    ]);

    let oracle = RangeBoundaryOracle;
    Controller::new(ControllerLimits::demo()).run(&task, &mut provider, &mut executor, &oracle)
}

#[derive(Clone, Debug, Serialize)]
pub struct SimulationMarkers {
    pub scripted_provider: bool,
    pub fake_executor: bool,
    pub simulated_observations: bool,
    pub simulated_verification: bool,
    pub independent_verification: bool,
    pub live_model_requests: u32,
    pub host_commands_executed: u32,
    pub network_requests: u32,
    pub ganesh_requests: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct DemoMetrics {
    pub scripted_provider_requests: u32,
    pub validated_actions: u32,
    pub simulated_actions_dispatched: u32,
    pub simulated_executor_invocations: u32,
    pub action_settlements: u32,
}

impl From<&RunMetrics> for DemoMetrics {
    fn from(metrics: &RunMetrics) -> Self {
        Self {
            scripted_provider_requests: metrics.provider_requests,
            validated_actions: metrics.validated_actions,
            simulated_actions_dispatched: metrics.actions_dispatched,
            simulated_executor_invocations: metrics.executor_invocations,
            action_settlements: metrics.action_settlements,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct DemoVerification {
    pub status: VerificationStatus,
    pub detail: String,
    pub independent: bool,
}

impl From<&VerificationOutcome> for DemoVerification {
    fn from(outcome: &VerificationOutcome) -> Self {
        Self {
            status: outcome.status,
            detail: outcome.detail.clone(),
            independent: false,
        }
    }
}

/// Stable machine-readable output for `kriya demo --json`.
#[derive(Clone, Debug, Serialize)]
pub struct DemoReport {
    pub schema_version: String,
    pub execution_mode: String,
    pub simulation: SimulationMarkers,
    pub task: Task,
    pub terminal: TerminalOutcome,
    pub verification: DemoVerification,
    pub metrics: DemoMetrics,
    pub actions: Vec<ConversationTurn>,
    pub transitions: Vec<StateTransition>,
    pub final_text: Option<String>,
}

impl From<RunReport> for DemoReport {
    fn from(report: RunReport) -> Self {
        Self {
            schema_version: DEMO_SCHEMA_VERSION.to_string(),
            execution_mode: "offline_simulation".to_string(),
            simulation: SimulationMarkers {
                scripted_provider: true,
                fake_executor: true,
                simulated_observations: true,
                simulated_verification: true,
                independent_verification: false,
                live_model_requests: 0,
                host_commands_executed: 0,
                network_requests: 0,
                ganesh_requests: 0,
            },
            task: report.task,
            terminal: report.terminal,
            verification: DemoVerification::from(&report.verification),
            metrics: DemoMetrics::from(&report.metrics),
            actions: report.turns,
            transitions: report.transitions,
            final_text: report.final_text,
        }
    }
}
