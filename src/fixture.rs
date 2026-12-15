use crate::controller::Verifier;
use crate::executor::{ExecutionObservation, ExitStatus};
use crate::protocol::{Task, VerificationOutcome};
use crate::provider::ConversationTurn;
use std::collections::HashMap;

pub const CHECK_COMMAND: &str = "./run-checks range_window.sh";
pub const ORIGINAL_CANDIDATE_SOURCE: &str =
    include_str!("../eval/fixtures/range_boundary/candidate/range_window.sh");
pub const ORIGINAL_OBSERVATION: &str =
    include_str!("../eval/fixtures/range_boundary/oracle/original_observation.txt");
pub const REFERENCE_OBSERVATION: &str =
    include_str!("../eval/fixtures/range_boundary/oracle/reference_observation.txt");
pub const DECOY_OBSERVATION: &str =
    include_str!("../eval/fixtures/range_boundary/oracle/decoy_observation.txt");
pub const MALFORMED_OBSERVATION: &str =
    include_str!("../eval/fixtures/range_boundary/oracle/malformed_observation.txt");
pub const MISSING_OBSERVATION: &str =
    include_str!("../eval/fixtures/range_boundary/oracle/missing_observation.txt");

const EXPECTED_CASES: &[(&str, &str)] = &[
    ("inclusive_range", "3,4,5,6"),
    ("singleton_boundary", "4"),
    ("empty_range", ""),
    ("invalid_arguments_control", "exit=2"),
];

pub fn range_boundary_task() -> Task {
    Task::new(
        "range-boundary-offline-demo",
        "Repair a range-boundary defect",
        "Repair range_window.sh so an inclusive nonnegative-integer range includes both boundaries, preserves empty reversed ranges, and keeps invalid-argument handling unchanged.",
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseEvaluation {
    pub name: String,
    pub expected_payload: String,
    pub observed_status: Option<String>,
    pub observed_payload: Option<String>,
    pub passed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OracleReport {
    pub passed: bool,
    pub reasons: Vec<String>,
    pub cases: Vec<CaseEvaluation>,
}

/// Trusted scoring logic for the controlled range fixture. It evaluates a
/// strict behavioral observation format. It never reads or executes candidate
/// source text.
pub struct RangeBoundaryOracle;

impl RangeBoundaryOracle {
    pub fn evaluate_observation(&self, observation: &ExecutionObservation) -> OracleReport {
        self.evaluate_text(&observation.exit, &observation.stdout)
    }

    pub fn evaluate_text(&self, exit: &ExitStatus, stdout: &str) -> OracleReport {
        let mut reasons = Vec::new();
        let mut observed: HashMap<String, (String, String)> = HashMap::new();

        for (line_index, line) in stdout.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let line_number = line_index + 1;
            let fields: Vec<&str> = line.split('|').collect();
            if fields.len() != 4 || fields[0] != "RESULT" {
                reasons.push(format!(
                    "line {line_number} is outside the RESULT|case|status|payload grammar"
                ));
                continue;
            }

            let case = fields[1].to_string();
            let status = fields[2].to_string();
            let payload = fields[3].to_string();
            if status != "pass" && status != "fail" {
                reasons.push(format!(
                    "line {line_number} has unsupported case status `{status}`"
                ));
                continue;
            }
            if !EXPECTED_CASES
                .iter()
                .any(|(expected_case, _)| expected_case == &case)
            {
                reasons.push(format!("line {line_number} reports unknown case `{case}`"));
                continue;
            }
            if observed.contains_key(&case) {
                reasons.push(format!("case `{case}` is reported more than once"));
                continue;
            }
            observed.insert(case, (status, payload));
        }

        match exit {
            ExitStatus::Exit { code: 0 } => {}
            ExitStatus::Exit { code } => {
                reasons.push(format!("simulated checker exited with status {code}"));
            }
            ExitStatus::Timeout { after_ms } => {
                reasons.push(format!("simulated checker timed out after {after_ms} ms"));
            }
        }

        let mut cases = Vec::new();
        for (name, expected_payload) in EXPECTED_CASES {
            let result = observed.get(*name);
            let observed_status = result.map(|(status, _)| status.clone());
            let observed_payload = result.map(|(_, payload)| payload.clone());
            let mut case_passed = true;

            match (&observed_status, &observed_payload) {
                (None, _) => {
                    reasons.push(format!("required case `{name}` is missing"));
                    case_passed = false;
                }
                (Some(status), Some(payload)) => {
                    if status != "pass" {
                        reasons.push(format!("case `{name}` was reported as failed"));
                        case_passed = false;
                    }
                    if payload != expected_payload {
                        reasons.push(format!(
                            "case `{name}` payload `{payload}` did not match expected `{expected_payload}`"
                        ));
                        case_passed = false;
                    }
                }
                (Some(_), None) => {
                    reasons.push(format!("case `{name}` is malformed"));
                    case_passed = false;
                }
            }

            cases.push(CaseEvaluation {
                name: (*name).to_string(),
                expected_payload: (*expected_payload).to_string(),
                observed_status,
                observed_payload,
                passed: case_passed,
            });
        }

        OracleReport {
            passed: reasons.is_empty(),
            reasons,
            cases,
        }
    }
}

impl Verifier for RangeBoundaryOracle {
    fn verify(&self, turns: &[ConversationTurn]) -> VerificationOutcome {
        let Some(turn) = turns.last() else {
            return VerificationOutcome::simulated_failed(
                "declared range-boundary check observation is missing",
            );
        };
        if turn.action.command() != CHECK_COMMAND {
            return VerificationOutcome::simulated_failed(
                "current declared range-boundary check observation is missing; later general actions invalidate earlier check evidence",
            );
        }

        let report = self.evaluate_observation(&turn.observation);
        if report.passed {
            VerificationOutcome::simulated_passed(
                "simulated range-boundary observations passed all declared cases; this is not independent execution evidence",
            )
        } else {
            VerificationOutcome::simulated_failed(format!(
                "simulated range-boundary oracle failed: {}",
                report.reasons.join("; ")
            ))
        }
    }
}
