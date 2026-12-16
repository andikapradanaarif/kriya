use kriya::accounting::{
    AccountingError, CostAuthorization, InputTokenBoundPolicy, InputTokenBoundQualification,
    RateCard,
};
use kriya::ask::{prepare_live_request, AskFailure};
use kriya::context::{build_context_snapshot, ContextLimits};
use kriya::openai::OpenAiCompatibleConfig;
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

fn make_snapshot() -> (tempfile::TempDir, kriya::context::ContextSnapshot) {
    let temp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(temp.path()).unwrap();
    std::fs::write(
        root.join("source.rs"),
        "fn evidence() -> bool {\n    true\n}\n",
    )
    .unwrap();
    let snapshot = build_context_snapshot(
        &root,
        &[PathBuf::from("source.rs")],
        "Explain the evidence.",
        &ContextLimits::default(),
    )
    .unwrap();
    (temp, snapshot)
}

fn config(base_url: &str) -> OpenAiCompatibleConfig {
    OpenAiCompatibleConfig::new(
        base_url,
        "loopback-model",
        "dummy-key",
        Duration::from_secs(1),
        Duration::from_millis(100),
        16 * 1024,
    )
    .unwrap()
}

fn rates() -> RateCard {
    RateCard {
        input_usd_micros_per_million_tokens: 1_000_000,
        cached_input_usd_micros_per_million_tokens: None,
        output_usd_micros_per_million_tokens: 1_000_000,
    }
}

fn authorization(max_output_tokens: u64, max_cost_usd_micros: u64) -> CostAuthorization {
    CostAuthorization {
        approved_max_input_tokens: 10_000,
        max_output_tokens,
        max_cost_usd_micros,
    }
}

#[test]
fn prepared_operation_binds_route_cost_policy_and_hides_credentials_in_debug() {
    let (_temp, snapshot) = make_snapshot();
    let rate_card = rates();
    let prepared = prepare_live_request(
        &snapshot,
        config("http://127.0.0.1:9/v1"),
        &rate_card,
        authorization(16, 1_000_000),
        InputTokenBoundPolicy::SerializedRequestBytesV1,
        Some(InputTokenBoundQualification::ControlledLoopbackTest),
        &ContextLimits::default(),
    )
    .unwrap();

    assert_eq!(
        prepared.config().endpoint().as_str(),
        "http://127.0.0.1:9/v1/chat/completions"
    );
    assert_eq!(prepared.config().model(), "loopback-model");
    assert_eq!(
        prepared.input_token_bound_qualification(),
        Some(InputTokenBoundQualification::ControlledLoopbackTest)
    );
    assert_eq!(*prepared.cost_policy().rates(), rate_card);
    assert_eq!(
        prepared.cost_policy().reservation().output_token_ceiling,
        16
    );
    assert!(!prepared.serialized_request().is_empty());

    let debug = format!("{prepared:?}");
    assert!(!debug.contains("dummy-key"));
    assert!(!debug.contains("fn evidence()"));
}

#[test]
fn authorization_is_the_single_source_for_serialized_and_reserved_output_limits() {
    for authorized_output in [16, 4_096] {
        let (_temp, snapshot) = make_snapshot();
        let rate_card = rates();
        let prepared = prepare_live_request(
            &snapshot,
            config("http://127.0.0.1:9/v1"),
            &rate_card,
            authorization(authorized_output, 1_000_000),
            InputTokenBoundPolicy::SerializedRequestBytesV1,
            Some(InputTokenBoundQualification::ControlledLoopbackTest),
            &ContextLimits::default(),
        )
        .unwrap();

        let body: Value = serde_json::from_slice(prepared.serialized_request().bytes()).unwrap();
        assert_eq!(body["max_completion_tokens"], authorized_output);
        assert_eq!(
            prepared.cost_policy().reservation().output_token_ceiling,
            authorized_output
        );
        assert_eq!(*prepared.cost_policy().rates(), rate_card);
    }
}

#[test]
fn zero_output_authorization_fails_before_a_request_is_returned() {
    let (_temp, snapshot) = make_snapshot();
    let result = prepare_live_request(
        &snapshot,
        config("http://127.0.0.1:9/v1"),
        &rates(),
        authorization(0, 1_000_000),
        InputTokenBoundPolicy::SerializedRequestBytesV1,
        Some(InputTokenBoundQualification::ControlledLoopbackTest),
        &ContextLimits::default(),
    );

    assert!(matches!(
        result,
        Err(AskFailure::Accounting(
            AccountingError::ZeroOutputTokenCeiling
        ))
    ));
}

#[test]
fn spending_ceiling_is_compared_with_the_exact_calculated_reservation() {
    let (_temp, snapshot) = make_snapshot();
    let prepared = prepare_live_request(
        &snapshot,
        config("http://127.0.0.1:9/v1"),
        &rates(),
        authorization(16, 1_000_000),
        InputTokenBoundPolicy::SerializedRequestBytesV1,
        Some(InputTokenBoundQualification::ControlledLoopbackTest),
        &ContextLimits::default(),
    )
    .unwrap();
    let exact_reservation = prepared.cost_policy().reservation().total_cost_usd_micros;
    assert!(exact_reservation > 0);

    let (_temp, snapshot) = make_snapshot();
    let exact = prepare_live_request(
        &snapshot,
        config("http://127.0.0.1:9/v1"),
        &rates(),
        authorization(16, exact_reservation),
        InputTokenBoundPolicy::SerializedRequestBytesV1,
        Some(InputTokenBoundQualification::ControlledLoopbackTest),
        &ContextLimits::default(),
    );
    assert!(exact.is_ok(), "the exact authorized boundary must pass");

    let (_temp, snapshot) = make_snapshot();
    let below = prepare_live_request(
        &snapshot,
        config("http://127.0.0.1:9/v1"),
        &rates(),
        authorization(16, exact_reservation - 1),
        InputTokenBoundPolicy::SerializedRequestBytesV1,
        Some(InputTokenBoundQualification::ControlledLoopbackTest),
        &ContextLimits::default(),
    );
    assert!(matches!(
        below,
        Err(AskFailure::Accounting(
            AccountingError::ReservationExceedsCeiling { .. }
        ))
    ));
}

#[test]
fn unqualified_external_route_cannot_use_serialized_bytes_as_live_token_bound() {
    let (_temp, snapshot) = make_snapshot();
    let result = prepare_live_request(
        &snapshot,
        config("https://example.com/v1"),
        &rates(),
        authorization(16, 2_000),
        InputTokenBoundPolicy::SerializedRequestBytesV1,
        None,
        &ContextLimits::default(),
    );

    assert!(
        matches!(result, Err(AskFailure::InputTokenBoundUnavailable { .. })),
        "an unqualified external route must not be admitted by serialized bytes alone"
    );
}

#[test]
fn external_route_rejects_serialized_bytes_even_with_test_claims_or_larger_authorization() {
    for (qualification, max_cost) in [
        (None, 2_000),
        (None, u64::MAX),
        (
            Some(InputTokenBoundQualification::ControlledLoopbackTest),
            u64::MAX,
        ),
    ] {
        let (_temp, snapshot) = make_snapshot();
        let mut authorized = authorization(16, max_cost);
        authorized.approved_max_input_tokens = u64::MAX;
        let result = prepare_live_request(
            &snapshot,
            config("https://example.com/v1"),
            &rates(),
            authorized,
            InputTokenBoundPolicy::SerializedRequestBytesV1,
            qualification,
            &ContextLimits::default(),
        );

        assert!(
            matches!(result, Err(AskFailure::InputTokenBoundUnavailable { .. })),
            "qualification {qualification:?} and ceiling {max_cost} incorrectly admitted external use"
        );
    }
}

#[test]
fn loopback_route_requires_explicit_controlled_test_qualification() {
    let (_temp, snapshot) = make_snapshot();
    let result = prepare_live_request(
        &snapshot,
        config("http://127.0.0.1:9/v1"),
        &rates(),
        authorization(16, 2_000),
        InputTokenBoundPolicy::SerializedRequestBytesV1,
        None,
        &ContextLimits::default(),
    );

    assert!(matches!(
        result,
        Err(AskFailure::InputTokenBoundUnavailable { .. })
    ));
}
