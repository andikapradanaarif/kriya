use kriya::executor::{ExecutionObservation, ExitStatus};
use kriya::fixture::{
    RangeBoundaryOracle, DECOY_OBSERVATION, MALFORMED_OBSERVATION, MISSING_OBSERVATION,
    ORIGINAL_OBSERVATION, REFERENCE_OBSERVATION,
};

fn observation(stdout: &str, code: i32) -> ExecutionObservation {
    ExecutionObservation::new("check-1", ExitStatus::exit(code), stdout, "")
}

#[test]
fn reference_observation_passes_all_declared_cases() {
    let report = RangeBoundaryOracle.evaluate_observation(&observation(REFERENCE_OBSERVATION, 0));

    assert!(report.passed, "unexpected failures: {:?}", report.reasons);
    assert!(report.cases.iter().all(|case| case.passed));
    assert!(report
        .cases
        .iter()
        .any(|case| case.name == "invalid_arguments_control" && case.passed));
}

#[test]
fn original_negative_control_fails_upper_boundaries() {
    let report = RangeBoundaryOracle.evaluate_observation(&observation(ORIGINAL_OBSERVATION, 1));

    assert!(!report.passed);
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("inclusive_range")));
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("singleton_boundary")));
}

#[test]
fn decoy_observation_fails_lower_boundaries() {
    let report = RangeBoundaryOracle.evaluate_observation(&observation(DECOY_OBSERVATION, 1));

    assert!(!report.passed);
    assert!(report
        .cases
        .iter()
        .any(|case| case.name == "inclusive_range" && !case.passed));
    assert!(report
        .cases
        .iter()
        .any(|case| case.name == "invalid_arguments_control" && case.passed));
}

#[test]
fn missing_required_cases_fail() {
    let report = RangeBoundaryOracle.evaluate_observation(&observation(MISSING_OBSERVATION, 0));

    assert!(!report.passed);
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("singleton_boundary") && reason.contains("missing")));
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("empty_range") && reason.contains("missing")));
}

#[test]
fn malformed_observation_fails() {
    let report = RangeBoundaryOracle.evaluate_observation(&observation(MALFORMED_OBSERVATION, 0));

    assert!(!report.passed);
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("grammar")));
}

#[test]
fn incorrect_control_payload_fails_even_when_range_cases_pass() {
    let stdout = concat!(
        "RESULT|inclusive_range|pass|3,4,5,6\n",
        "RESULT|singleton_boundary|pass|4\n",
        "RESULT|empty_range|pass|\n",
        "RESULT|invalid_arguments_control|pass|exit=0\n",
    );

    let report = RangeBoundaryOracle.evaluate_observation(&observation(stdout, 0));

    assert!(!report.passed);
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("invalid_arguments_control")));
}

#[test]
fn successful_case_payloads_do_not_override_nonzero_checker_exit() {
    let report = RangeBoundaryOracle.evaluate_observation(&observation(REFERENCE_OBSERVATION, 1));

    assert!(!report.passed);
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("exited with status 1")));
}

#[test]
fn timeout_is_not_a_passing_observation() {
    let observation = ExecutionObservation::new(
        "check-1",
        ExitStatus::Timeout { after_ms: 10 },
        REFERENCE_OBSERVATION,
        "",
    );

    let report = RangeBoundaryOracle.evaluate_observation(&observation);

    assert!(!report.passed);
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("timed out")));
}

#[test]
fn duplicate_unknown_and_wrongly_marked_cases_fail() {
    let duplicate = concat!(
        "RESULT|inclusive_range|pass|3,4,5,6\n",
        "RESULT|inclusive_range|pass|3,4,5,6\n",
        "RESULT|singleton_boundary|pass|4\n",
        "RESULT|empty_range|pass|\n",
        "RESULT|invalid_arguments_control|pass|exit=2\n",
    );
    let unknown = concat!(
        "RESULT|unexpected|pass|\n",
        "RESULT|inclusive_range|pass|3,4,5,6\n",
        "RESULT|singleton_boundary|pass|4\n",
        "RESULT|empty_range|pass|\n",
        "RESULT|invalid_arguments_control|pass|exit=2\n",
    );
    let wrong_payload = concat!(
        "RESULT|inclusive_range|pass|3,4,5\n",
        "RESULT|singleton_boundary|pass|4\n",
        "RESULT|empty_range|pass|\n",
        "RESULT|invalid_arguments_control|pass|exit=2\n",
    );

    for stdout in [duplicate, unknown, wrong_payload] {
        assert!(
            !RangeBoundaryOracle
                .evaluate_observation(&observation(stdout, 0))
                .passed
        );
    }
}
