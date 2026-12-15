use kriya::accounting::{
    assess_usage_cost, reserve_request_cost, AccountingError, CostAssessment, CostAuthorization,
    CostStatus, RateCard, UsageObservation,
};

fn rates() -> RateCard {
    RateCard {
        input_usd_micros_per_million_tokens: 300_000,
        cached_input_usd_micros_per_million_tokens: Some(30_000),
        output_usd_micros_per_million_tokens: 1_200_000,
    }
}

fn authorization() -> CostAuthorization {
    CostAuthorization {
        approved_max_input_tokens: 10_000,
        max_output_tokens: 500,
        max_cost_usd_micros: 10_000,
    }
}

#[test]
fn maximum_reservation_is_computed_by_hand_in_integer_micro_usd() {
    let reservation = reserve_request_cost(authorization(), &rates()).unwrap();

    // 10,000 input tokens at $0.30/M => 3,000 micro-USD.
    // 500 output tokens at $1.20/M => 600 micro-USD.
    assert_eq!(reservation.input_cost_usd_micros, 3_000);
    assert_eq!(reservation.output_cost_usd_micros, 600);
    assert_eq!(reservation.total_cost_usd_micros, 3_600);
}

#[test]
fn maximum_permitted_request_can_equal_the_ceiling() {
    let authorization = CostAuthorization {
        max_cost_usd_micros: 3_600,
        ..authorization()
    };

    let reservation = reserve_request_cost(authorization, &rates()).unwrap();

    assert_eq!(reservation.total_cost_usd_micros, 3_600);
}

#[test]
fn request_exceeding_authorized_cost_is_blocked_before_transmission() {
    let authorization = CostAuthorization {
        max_cost_usd_micros: 3_599,
        ..authorization()
    };

    let error = reserve_request_cost(authorization, &rates()).unwrap_err();

    assert!(matches!(
        error,
        AccountingError::ReservationExceedsCeiling {
            reservation: 3_600,
            ceiling: 3_599
        }
    ));
}

#[test]
fn zero_ceilings_and_arithmetic_overflow_are_not_enforceable() {
    assert!(matches!(
        reserve_request_cost(
            CostAuthorization {
                approved_max_input_tokens: 0,
                ..authorization()
            },
            &rates()
        )
        .unwrap_err(),
        AccountingError::ZeroInputTokenCeiling
    ));
    assert!(matches!(
        reserve_request_cost(
            CostAuthorization {
                approved_max_input_tokens: u64::MAX,
                max_output_tokens: u64::MAX,
                max_cost_usd_micros: u64::MAX,
            },
            &RateCard {
                input_usd_micros_per_million_tokens: u64::MAX,
                cached_input_usd_micros_per_million_tokens: None,
                output_usd_micros_per_million_tokens: u64::MAX,
            }
        )
        .unwrap_err(),
        AccountingError::ArithmeticOverflow | AccountingError::ReservationExceedsCeiling { .. }
    ));
}

#[test]
fn usage_cost_uses_uncached_input_upper_bound_and_does_not_double_count_reasoning() {
    let reservation = reserve_request_cost(authorization(), &rates()).unwrap();
    let usage = UsageObservation {
        prompt_tokens: Some(1_000),
        cached_input_tokens: Some(900),
        cache_write_tokens: Some(0),
        completion_tokens: Some(100),
        reasoning_tokens: Some(80),
        total_tokens: Some(1_100),
    };

    let assessment = assess_usage_cost(Some(&usage), Some(&rates()), &reservation);

    // 100 uncached input at $0.30/M = 30 micro-USD.
    // 900 cached input at $0.03/M = 27 micro-USD.
    // 100 completion at $1.20/M = 120 micro-USD.
    // Cached and reasoning classes are observational subsets, not additions.
    assert_eq!(assessment.status, CostStatus::EstimatedUpperBound);
    assert_eq!(assessment.amount_usd_micros, Some(177));

    let rates_without_cached_price = RateCard {
        cached_input_usd_micros_per_million_tokens: None,
        ..rates()
    };
    let conservative = assess_usage_cost(
        Some(&usage),
        Some(&rates_without_cached_price),
        &reservation,
    );
    assert_eq!(conservative.amount_usd_micros, Some(420));
}

#[test]
fn missing_pricing_missing_usage_and_incomplete_usage_are_unknown_not_zero() {
    let reservation = reserve_request_cost(authorization(), &rates()).unwrap();
    let usage = UsageObservation {
        prompt_tokens: Some(1_000),
        completion_tokens: Some(100),
        ..UsageObservation::default()
    };

    assert_eq!(
        assess_usage_cost(Some(&usage), None, &reservation).status,
        CostStatus::UnknownMissingPricing
    );
    assert_eq!(
        assess_usage_cost(None, Some(&rates()), &reservation).status,
        CostStatus::UnknownMissingUsage
    );

    let incomplete = UsageObservation {
        prompt_tokens: Some(1_000),
        ..UsageObservation::default()
    };
    let assessment = assess_usage_cost(Some(&incomplete), Some(&rates()), &reservation);
    assert_eq!(assessment.status, CostStatus::UnknownIncompleteUsage);
    assert_eq!(assessment.amount_usd_micros, None);
}

#[test]
fn inconsistent_cached_and_reasoning_token_classes_make_cost_unknown() {
    let reservation = reserve_request_cost(authorization(), &rates()).unwrap();
    let usage = UsageObservation {
        prompt_tokens: Some(10),
        cached_input_tokens: Some(11),
        cache_write_tokens: Some(12),
        completion_tokens: Some(5),
        reasoning_tokens: Some(6),
        total_tokens: Some(15),
    };

    let assessment = assess_usage_cost(Some(&usage), Some(&rates()), &reservation);

    assert_eq!(assessment.status, CostStatus::UnknownInconsistentUsage);
    assert_eq!(assessment.amount_usd_micros, None);
}

#[test]
fn inconsistent_total_tokens_make_cost_unknown() {
    let reservation = reserve_request_cost(authorization(), &rates()).unwrap();
    let usage = UsageObservation {
        prompt_tokens: Some(10),
        completion_tokens: Some(5),
        total_tokens: Some(16),
        ..UsageObservation::default()
    };

    let assessment = assess_usage_cost(Some(&usage), Some(&rates()), &reservation);

    assert_eq!(assessment.status, CostStatus::UnknownInconsistentUsage);
}

#[test]
fn usage_beyond_the_reservation_is_a_cost_control_violation() {
    let reservation = reserve_request_cost(authorization(), &rates()).unwrap();
    let usage = UsageObservation {
        prompt_tokens: Some(100_000),
        completion_tokens: Some(1_000),
        ..UsageObservation::default()
    };

    let assessment = assess_usage_cost(Some(&usage), Some(&rates()), &reservation);

    assert_eq!(assessment.status, CostStatus::CostControlViolation);
    assert!(assessment.amount_usd_micros.unwrap() > reservation.total_cost_usd_micros);
}

#[test]
fn cancellation_and_timeout_usage_remains_unresolved() {
    let assessment = CostAssessment::unresolved_remote_use();

    assert_eq!(assessment.status, CostStatus::UnresolvedRemoteUse);
    assert_eq!(assessment.amount_usd_micros, None);
}
