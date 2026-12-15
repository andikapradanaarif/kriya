use kriya::controller::{
    Controller, ControllerLimits, NoDeclaredChecks, RunPhase, RunReport, TerminalReason,
    TerminalStatus, Verifier,
};
use kriya::executor::{CountingFakeExecutor, ExecutionObservation, ExecutorError, ExitStatus};
use kriya::fixture::{
    RangeBoundaryOracle, CHECK_COMMAND, ORIGINAL_OBSERVATION, REFERENCE_OBSERVATION,
};
use kriya::protocol::{
    ModelMessage, ProviderOutcome, RawAction, Task, VerificationOutcome, VerificationStatus,
};
use kriya::provider::ScriptedProvider;
use std::time::{SystemTime, UNIX_EPOCH};

fn task() -> Task {
    Task::new("test-task", "Test task", "exercise controller behavior")
}

fn action(id: &str, command: &str) -> ProviderOutcome {
    ProviderOutcome::Response(ModelMessage::action(RawAction::new(id, command, Some(100))))
}

fn final_response() -> ProviderOutcome {
    ProviderOutcome::Response(ModelMessage::final_text("final response"))
}

fn observation(id: &str, code: i32) -> Result<ExecutionObservation, ExecutorError> {
    Ok(ExecutionObservation::new(
        id,
        ExitStatus::exit(code),
        format!("stdout for {id}\n"),
        format!("stderr for {id}\n"),
    ))
}

fn run_scenario(
    outcomes: Vec<ProviderOutcome>,
    executor_results: Vec<Result<ExecutionObservation, ExecutorError>>,
    limits: ControllerLimits,
) -> (RunReport, ScriptedProvider, CountingFakeExecutor) {
    let mut provider = ScriptedProvider::new(outcomes);
    let mut executor = CountingFakeExecutor::new(executor_results);
    let verifier = NoDeclaredChecks;
    let test_task = task();
    let report = Controller::new(limits).run(&test_task, &mut provider, &mut executor, &verifier);
    (report, provider, executor)
}

fn demo_limits() -> ControllerLimits {
    ControllerLimits {
        max_provider_requests: 8,
        max_actions: 4,
        max_action_timeout_ms: 1_000,
    }
}

fn run_oracle_scenario(
    outcomes: Vec<ProviderOutcome>,
    executor_results: Vec<Result<ExecutionObservation, ExecutorError>>,
) -> RunReport {
    let mut provider = ScriptedProvider::new(outcomes);
    let mut executor = CountingFakeExecutor::new(executor_results);
    let oracle = RangeBoundaryOracle;
    let test_task = task();
    Controller::new(demo_limits()).run(&test_task, &mut provider, &mut executor, &oracle)
}

fn scripted_observation(
    id: &str,
    exit: ExitStatus,
    stdout: &str,
) -> Result<ExecutionObservation, ExecutorError> {
    Ok(ExecutionObservation::new(id, exit, stdout, ""))
}

const IMMEDIATE_FINAL_PATH: &[RunPhase] = &[
    RunPhase::Ready,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Checking,
    RunPhase::Terminal,
];
const SINGLE_ACTION_FINAL_PATH: &[RunPhase] = &[
    RunPhase::Ready,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Executing,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Checking,
    RunPhase::Terminal,
];
const TWO_ACTION_FINAL_PATH: &[RunPhase] = &[
    RunPhase::Ready,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Executing,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Executing,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Checking,
    RunPhase::Terminal,
];
const PROVIDER_ERROR_PATH: &[RunPhase] = &[
    RunPhase::Ready,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Terminal,
];
const ACTION_REJECTED_AFTER_ONE_PATH: &[RunPhase] = &[
    RunPhase::Ready,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Executing,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Terminal,
];
const EXECUTOR_FAILURE_PATH: &[RunPhase] = &[
    RunPhase::Ready,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Executing,
    RunPhase::Terminal,
];
const REQUEST_EXHAUSTION_AFTER_TWO_PATH: &[RunPhase] = &[
    RunPhase::Ready,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Executing,
    RunPhase::Requesting,
    RunPhase::Deciding,
    RunPhase::Executing,
    RunPhase::Requesting,
    RunPhase::Terminal,
];

fn assert_transition_path(report: &RunReport, expected: &[RunPhase]) {
    assert_eq!(expected.first(), Some(&RunPhase::Ready));
    assert_eq!(
        report.transitions.len() + 1,
        expected.len(),
        "transition count should match the expected public path"
    );
    assert_eq!(
        report
            .transitions
            .iter()
            .filter(|transition| transition.to == RunPhase::Terminal)
            .count(),
        1,
        "exactly one terminal transition is permitted"
    );
    assert_eq!(
        report.transitions.last().map(|transition| transition.to),
        Some(RunPhase::Terminal),
        "the terminal transition must be final"
    );

    for (index, transition) in report.transitions.iter().enumerate() {
        assert_eq!(transition.sequence as usize, index + 1);
        assert_eq!(transition.from, expected[index]);
        assert_eq!(transition.to, expected[index + 1]);
    }
}

#[test]
fn successful_scripted_sequence_preserves_order_counts_and_history() {
    let (report, provider, executor) = run_scenario(
        vec![
            action("call-1", "inspect"),
            action("call-2", "repair"),
            final_response(),
        ],
        vec![observation("call-1", 0), observation("call-2", 0)],
        demo_limits(),
    );

    assert_eq!(report.terminal.status, TerminalStatus::Completed);
    assert_eq!(report.terminal.reason, TerminalReason::ModelFinal);
    assert_eq!(report.metrics.provider_requests, 3);
    assert_eq!(report.metrics.validated_actions, 2);
    assert_eq!(report.metrics.actions_dispatched, 2);
    assert_eq!(report.metrics.executor_invocations, 2);
    assert_eq!(report.metrics.action_settlements, 2);
    assert_eq!(provider.request_count(), 3);
    assert_eq!(executor.invocation_count(), 2);
    assert_eq!(executor.invocations()[0].command, "inspect");
    assert_eq!(executor.invocations()[1].command, "repair");
    assert_eq!(provider.requests()[0].history.len(), 0);
    assert_eq!(provider.requests()[1].history.len(), 1);
    assert_eq!(provider.requests()[2].history.len(), 2);
    assert_eq!(report.turns[0].observation.stdout, "stdout for call-1\n");
    assert_eq!(report.turns[0].observation.stderr, "stderr for call-1\n");
    assert_eq!(report.transitions.first().unwrap().sequence, 1);
    assert_eq!(
        report.transitions.last().unwrap().to,
        kriya::controller::RunPhase::Terminal
    );
    assert!(report
        .transitions
        .iter()
        .enumerate()
        .all(|(index, transition)| transition.sequence as usize == index + 1));
    assert_transition_path(&report, TWO_ACTION_FINAL_PATH);
}

#[test]
fn finalization_without_action_is_completed_but_explicitly_unchecked() {
    let (report, provider, executor) =
        run_scenario(vec![final_response()], Vec::new(), demo_limits());

    assert_eq!(report.terminal.status, TerminalStatus::Completed);
    assert_eq!(report.terminal.reason, TerminalReason::ModelFinal);
    assert_eq!(report.verification.status, VerificationStatus::Unchecked);
    assert_eq!(report.metrics.provider_requests, 1);
    assert_eq!(report.metrics.actions_dispatched, 0);
    assert_eq!(provider.request_count(), 1);
    assert_eq!(executor.invocation_count(), 0);
    assert_transition_path(&report, IMMEDIATE_FINAL_PATH);
}

#[test]
fn nonzero_exit_is_an_observation_that_allows_recovery() {
    let (report, _, executor) = run_scenario(
        vec![
            action("call-1", "check"),
            action("call-2", "repair"),
            final_response(),
        ],
        vec![observation("call-1", 17), observation("call-2", 0)],
        demo_limits(),
    );

    assert_eq!(report.terminal.status, TerminalStatus::Completed);
    assert_eq!(report.turns.len(), 2);
    assert_eq!(report.turns[0].observation.exit, ExitStatus::exit(17));
    assert_eq!(report.turns[1].observation.exit, ExitStatus::exit(0));
    assert_eq!(executor.invocation_count(), 2);
}

#[test]
fn invalid_provider_protocol_never_dispatches_the_offending_action() {
    let missing_call_id = ProviderOutcome::Response(ModelMessage::action(RawAction {
        call_id: None,
        command: Some("cat fixture".to_string()),
        timeout_ms: None,
    }));
    let missing_command = ProviderOutcome::Response(ModelMessage::action(RawAction {
        call_id: Some("call-1".to_string()),
        command: None,
        timeout_ms: None,
    }));
    let empty_command = action("call-1", "  ");
    let zero_timeout = ProviderOutcome::Response(ModelMessage::action(RawAction::new(
        "call-1",
        "cat fixture",
        Some(0),
    )));
    let excessive_timeout = ProviderOutcome::Response(ModelMessage::action(RawAction::new(
        "call-1",
        "cat fixture",
        Some(1_001),
    )));
    let mut mixed = ModelMessage::final_text("done");
    mixed
        .actions
        .push(RawAction::new("call-1", "cat fixture", None));
    let parallel = ProviderOutcome::Response(ModelMessage {
        final_text: None,
        actions: vec![
            RawAction::new("call-1", "first", None),
            RawAction::new("call-2", "second", None),
        ],
    });

    let cases = vec![
        (missing_call_id, TerminalReason::InvalidAction),
        (missing_command, TerminalReason::InvalidAction),
        (empty_command, TerminalReason::InvalidAction),
        (zero_timeout, TerminalReason::InvalidAction),
        (excessive_timeout, TerminalReason::InvalidAction),
        (
            ProviderOutcome::Response(mixed),
            TerminalReason::MixedFinalAndAction,
        ),
        (parallel, TerminalReason::UnsupportedParallelActions),
        (
            ProviderOutcome::Malformed {
                detail: "unsupported response shape".to_string(),
            },
            TerminalReason::InvalidProviderResponse,
        ),
    ];

    for (outcome, expected_reason) in cases {
        let (report, provider, executor) = run_scenario(
            vec![outcome],
            vec![observation("call-1", 0), observation("call-2", 0)],
            demo_limits(),
        );
        assert_eq!(report.terminal.status, TerminalStatus::Incomplete);
        assert_eq!(report.terminal.reason, expected_reason);
        assert_eq!(executor.invocation_count(), 0);
        assert_eq!(report.metrics.actions_dispatched, 0);
        assert_eq!(provider.request_count(), 1);
        assert_transition_path(&report, PROVIDER_ERROR_PATH);
    }
}

#[test]
fn duplicate_action_identifier_is_rejected_without_second_dispatch() {
    let (report, _, executor) = run_scenario(
        vec![action("call-1", "first"), action("call-1", "second")],
        vec![observation("call-1", 0)],
        demo_limits(),
    );

    assert_eq!(report.terminal.status, TerminalStatus::Incomplete);
    assert_eq!(report.terminal.reason, TerminalReason::DuplicateActionId);
    assert_eq!(executor.invocation_count(), 1);
    assert_eq!(executor.invocations()[0].command, "first");
    assert_eq!(report.metrics.action_settlements, 1);
    assert_transition_path(&report, ACTION_REJECTED_AFTER_ONE_PATH);
}

#[test]
fn unexpected_transcript_end_is_an_explicit_failure() {
    let (report, provider, executor) = run_scenario(Vec::new(), Vec::new(), demo_limits());

    assert_eq!(report.terminal.status, TerminalStatus::Incomplete);
    assert_eq!(report.terminal.reason, TerminalReason::TranscriptExhausted);
    assert!(report
        .terminal
        .detail
        .as_deref()
        .unwrap_or_default()
        .contains("transcript"));
    assert_eq!(provider.request_count(), 1);
    assert_eq!(executor.invocation_count(), 0);
}

#[test]
fn refusal_and_truncation_are_not_successful_completion() {
    for (outcome, reason) in [
        (
            ProviderOutcome::Refusal {
                reason: "cannot comply".to_string(),
            },
            TerminalReason::ProviderRefusal,
        ),
        (
            ProviderOutcome::Truncated {
                partial_text: Some("partial".to_string()),
            },
            TerminalReason::ProviderTruncated,
        ),
    ] {
        let (report, _, executor) = run_scenario(vec![outcome], Vec::new(), demo_limits());
        assert_eq!(report.terminal.status, TerminalStatus::Incomplete);
        assert_eq!(report.terminal.reason, reason);
        assert_ne!(report.terminal.status, TerminalStatus::Completed);
        assert_eq!(executor.invocation_count(), 0);
    }
}

#[test]
fn provider_transport_failure_is_infrastructure_error() {
    let (report, _, _) = run_scenario(
        vec![ProviderOutcome::TransportFailure {
            message: "simulated transport failure".to_string(),
        }],
        Vec::new(),
        demo_limits(),
    );

    assert_eq!(report.terminal.status, TerminalStatus::InfrastructureError);
    assert_eq!(report.terminal.reason, TerminalReason::ProviderFailure);
}

#[test]
fn request_limit_stops_further_admission() {
    let limits = ControllerLimits {
        max_provider_requests: 2,
        ..demo_limits()
    };
    let (report, provider, executor) = run_scenario(
        vec![
            action("call-1", "first"),
            action("call-2", "second"),
            final_response(),
        ],
        vec![observation("call-1", 0), observation("call-2", 0)],
        limits,
    );

    assert_eq!(report.terminal.status, TerminalStatus::Exhausted);
    assert_eq!(report.terminal.reason, TerminalReason::RequestLimitReached);
    assert_eq!(provider.request_count(), 2);
    assert_eq!(executor.invocation_count(), 2);
    assert_eq!(report.metrics.action_settlements, 2);
    assert_transition_path(&report, REQUEST_EXHAUSTION_AFTER_TWO_PATH);
}

#[test]
fn action_limit_stops_the_next_action_before_dispatch() {
    let limits = ControllerLimits {
        max_actions: 1,
        ..demo_limits()
    };
    let (report, _, executor) = run_scenario(
        vec![action("call-1", "first"), action("call-2", "second")],
        vec![observation("call-1", 0), observation("call-2", 0)],
        limits,
    );

    assert_eq!(report.terminal.status, TerminalStatus::Exhausted);
    assert_eq!(report.terminal.reason, TerminalReason::ActionLimitReached);
    assert_eq!(executor.invocation_count(), 1);
    assert_eq!(executor.invocations()[0].command, "first");
    assert_eq!(report.metrics.actions_dispatched, 1);
    assert_eq!(report.metrics.action_settlements, 1);
    assert_transition_path(&report, ACTION_REJECTED_AFTER_ONE_PATH);
}

#[test]
fn no_provider_request_or_execution_occurs_after_finalization() {
    let (report, provider, executor) = run_scenario(
        vec![final_response(), action("late", "must not run")],
        vec![observation("late", 0)],
        demo_limits(),
    );

    assert_eq!(report.terminal.status, TerminalStatus::Completed);
    assert_eq!(provider.request_count(), 1);
    assert_eq!(executor.invocation_count(), 0);
    assert_eq!(report.metrics.action_settlements, 0);
}

#[test]
fn mismatched_executor_result_is_infrastructure_error_not_a_settlement() {
    let (report, _, executor) = run_scenario(
        vec![action("call-1", "inspect")],
        vec![observation("other-call", 0)],
        demo_limits(),
    );

    assert_eq!(report.terminal.status, TerminalStatus::InfrastructureError);
    assert_eq!(
        report.terminal.reason,
        TerminalReason::ExecutorResultMismatch
    );
    assert_eq!(report.metrics.executor_invocations, 1);
    assert_eq!(report.metrics.action_settlements, 0);
    assert_eq!(executor.invocation_count(), 1);
    assert_transition_path(&report, EXECUTOR_FAILURE_PATH);
}

#[test]
fn executor_script_exhaustion_is_an_infrastructure_error() {
    let (report, _, _) = run_scenario(vec![action("call-1", "inspect")], Vec::new(), demo_limits());

    assert_eq!(report.terminal.status, TerminalStatus::InfrastructureError);
    assert_eq!(report.terminal.reason, TerminalReason::ExecutorFailure);
    assert!(report
        .terminal
        .detail
        .as_deref()
        .unwrap_or_default()
        .contains("script was exhausted"));
    assert_eq!(report.metrics.action_settlements, 0);
    assert_transition_path(&report, EXECUTOR_FAILURE_PATH);
}

#[test]
fn simulated_reference_check_can_complete_but_is_not_independent_acceptance() {
    let mut provider =
        ScriptedProvider::new(vec![action("check-1", CHECK_COMMAND), final_response()]);
    let mut executor = CountingFakeExecutor::new(vec![Ok(ExecutionObservation::new(
        "check-1",
        ExitStatus::exit(0),
        REFERENCE_OBSERVATION,
        "",
    ))]);
    let oracle = RangeBoundaryOracle;
    let test_task = task();

    let report =
        Controller::new(demo_limits()).run(&test_task, &mut provider, &mut executor, &oracle);

    assert_eq!(report.terminal.status, TerminalStatus::Completed);
    assert_eq!(
        report.verification.status,
        VerificationStatus::SimulatedPassed
    );
    assert!(report.verification.detail.contains("not independent"));
    assert_transition_path(&report, SINGLE_ACTION_FINAL_PATH);
}

#[test]
fn failed_required_simulated_check_cannot_produce_verified_success() {
    let mut provider =
        ScriptedProvider::new(vec![action("check-1", CHECK_COMMAND), final_response()]);
    let mut executor = CountingFakeExecutor::new(vec![Ok(ExecutionObservation::new(
        "check-1",
        ExitStatus::exit(1),
        ORIGINAL_OBSERVATION,
        "",
    ))]);
    let oracle = RangeBoundaryOracle;
    let test_task = task();

    let report =
        Controller::new(demo_limits()).run(&test_task, &mut provider, &mut executor, &oracle);

    assert_eq!(report.terminal.status, TerminalStatus::Incomplete);
    assert_eq!(report.terminal.reason, TerminalReason::CheckFailed);
    assert_eq!(
        report.verification.status,
        VerificationStatus::SimulatedFailed
    );
    assert_transition_path(&report, SINGLE_ACTION_FINAL_PATH);
}

#[test]
fn missing_declared_check_observation_fails_the_simulated_verifier() {
    let mut provider =
        ScriptedProvider::new(vec![action("inspect-1", "cat fixture"), final_response()]);
    let mut executor = CountingFakeExecutor::new(vec![observation("inspect-1", 0)]);
    let oracle = RangeBoundaryOracle;
    let test_task = task();

    let report =
        Controller::new(demo_limits()).run(&test_task, &mut provider, &mut executor, &oracle);

    assert_eq!(report.terminal.status, TerminalStatus::Incomplete);
    assert_eq!(report.terminal.reason, TerminalReason::CheckFailed);
    assert!(report.verification.detail.contains("missing"));
}

#[test]
fn provider_command_strings_are_inert_data_and_cannot_create_host_files() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after the Unix epoch")
        .as_nanos();
    let sentinel = std::env::temp_dir().join(format!(
        "kriya-inert-command-{}-{unique}",
        std::process::id()
    ));
    let command = format!("printf sentinel > '{}'", sentinel.display());

    let (report, _, executor) = run_scenario(
        vec![action("host-effect", &command), final_response()],
        vec![observation("host-effect", 0)],
        demo_limits(),
    );

    assert_eq!(report.terminal.status, TerminalStatus::Completed);
    assert_eq!(executor.invocations()[0].command, command);
    assert!(
        !sentinel.exists(),
        "fake executor must not interpret provider command strings"
    );
}

struct NotRunVerifier;

impl Verifier for NotRunVerifier {
    fn verify(&self, _turns: &[kriya::provider::ConversationTurn]) -> VerificationOutcome {
        VerificationOutcome::not_run()
    }
}

#[test]
fn unavailable_verification_cannot_complete_successfully() {
    let mut provider = ScriptedProvider::new(vec![final_response()]);
    let mut executor = CountingFakeExecutor::new(Vec::new());
    let verifier = NotRunVerifier;
    let test_task = task();

    let report =
        Controller::new(demo_limits()).run(&test_task, &mut provider, &mut executor, &verifier);

    assert_eq!(report.verification.status, VerificationStatus::NotRun);
    assert_eq!(report.terminal.status, TerminalStatus::Incomplete);
    assert_eq!(
        report.terminal.reason,
        TerminalReason::VerificationUnavailable
    );
    assert_transition_path(&report, IMMEDIATE_FINAL_PATH);
}

#[test]
fn passing_check_is_invalidated_by_any_later_general_action() {
    for (label, edit_exit) in [
        ("successful edit", ExitStatus::exit(0)),
        ("failed edit", ExitStatus::exit(1)),
        ("timed-out edit", ExitStatus::Timeout { after_ms: 100 }),
    ] {
        let report = run_oracle_scenario(
            vec![
                action("check-1", CHECK_COMMAND),
                action("edit-1", "edit candidate"),
                final_response(),
            ],
            vec![
                scripted_observation("check-1", ExitStatus::exit(0), REFERENCE_OBSERVATION),
                scripted_observation("edit-1", edit_exit, "edit observation\n"),
            ],
        );

        assert_eq!(
            report.terminal.status,
            TerminalStatus::Incomplete,
            "{label} must invalidate the earlier passing check"
        );
        assert_eq!(report.terminal.reason, TerminalReason::CheckFailed);
        assert_eq!(
            report.verification.status,
            VerificationStatus::SimulatedFailed,
            "{label} leaves no current passing check evidence"
        );
        assert_transition_path(&report, TWO_ACTION_FINAL_PATH);
    }
}

#[test]
fn fresh_passing_recheck_restores_simulated_success_after_an_edit() {
    let report = run_oracle_scenario(
        vec![
            action("check-1", CHECK_COMMAND),
            action("edit-1", "edit candidate"),
            action("check-2", CHECK_COMMAND),
            final_response(),
        ],
        vec![
            scripted_observation("check-1", ExitStatus::exit(0), REFERENCE_OBSERVATION),
            scripted_observation("edit-1", ExitStatus::exit(0), "edit observation\n"),
            scripted_observation("check-2", ExitStatus::exit(0), REFERENCE_OBSERVATION),
        ],
    );

    assert_eq!(report.terminal.status, TerminalStatus::Completed);
    assert_eq!(report.terminal.reason, TerminalReason::ModelFinal);
    assert_eq!(
        report.verification.status,
        VerificationStatus::SimulatedPassed
    );
}

#[test]
fn fresh_failing_recheck_prevents_success_after_an_edit() {
    let report = run_oracle_scenario(
        vec![
            action("check-1", CHECK_COMMAND),
            action("edit-1", "edit candidate"),
            action("check-2", CHECK_COMMAND),
            final_response(),
        ],
        vec![
            scripted_observation("check-1", ExitStatus::exit(0), REFERENCE_OBSERVATION),
            scripted_observation("edit-1", ExitStatus::exit(0), "edit observation\n"),
            scripted_observation("check-2", ExitStatus::exit(1), ORIGINAL_OBSERVATION),
        ],
    );

    assert_eq!(report.terminal.status, TerminalStatus::Incomplete);
    assert_eq!(report.terminal.reason, TerminalReason::CheckFailed);
    assert_eq!(
        report.verification.status,
        VerificationStatus::SimulatedFailed
    );
}
