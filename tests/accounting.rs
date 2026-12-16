use kriya::accounting::{
    assess_usage_cost, assess_zero_priced_usage_cost,
    reserve_request_cost as reserve_request_cost_inner, reserve_zero_priced_request,
    AccountingError, CostAssessment, CostAuthorization, CostReservation, CostStatus,
    InputTokenBoundPolicy, InputTokenUpperBound, RateCard, ResourceCompliance, ResourceViolation,
    UsageObservation, ZeroCostAuthorization,
};

fn reserve_request_cost(
    authorization: CostAuthorization,
    rates: &RateCard,
) -> Result<CostReservation, AccountingError> {
    reserve_request_cost_inner(
        authorization,
        InputTokenUpperBound {
            policy: InputTokenBoundPolicy::SerializedRequestBytesV1,
            tokens: authorization.approved_max_input_tokens,
        },
        rates,
    )
}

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
        ..UsageObservation::default()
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
        ..UsageObservation::default()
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

#[test]
fn input_and_output_token_ceilings_are_enforced_independently() {
    let authorization = CostAuthorization {
        approved_max_input_tokens: 1_000,
        max_output_tokens: 100,
        max_cost_usd_micros: 10_000,
    };
    let cheap_rates = RateCard {
        input_usd_micros_per_million_tokens: 1,
        cached_input_usd_micros_per_million_tokens: None,
        output_usd_micros_per_million_tokens: 1,
    };
    let reservation = reserve_request_cost(authorization, &cheap_rates).unwrap();

    let input_excess = UsageObservation {
        prompt_tokens: Some(1_001),
        completion_tokens: Some(5),
        total_tokens: Some(1_006),
        ..UsageObservation::default()
    };
    let input_assessment = assess_usage_cost(Some(&input_excess), Some(&cheap_rates), &reservation);
    assert_eq!(
        input_assessment.resource_compliance,
        ResourceCompliance::Violation
    );
    assert!(input_assessment.violations.iter().any(|violation| matches!(
        violation,
        ResourceViolation::InputTokenCeilingExceeded {
            observed_tokens: 1_001,
            ceiling_tokens: 1_000
        }
    )));
    assert!(input_assessment.violations.iter().any(|violation| matches!(
        violation,
        ResourceViolation::InputTokenUpperBoundExceeded {
            observed_tokens: 1_001,
            upper_bound_tokens: 1_000
        }
    )));

    let output_excess = UsageObservation {
        prompt_tokens: Some(900),
        completion_tokens: Some(101),
        total_tokens: Some(1_001),
        ..UsageObservation::default()
    };
    let output_assessment =
        assess_usage_cost(Some(&output_excess), Some(&cheap_rates), &reservation);
    assert_eq!(
        output_assessment.resource_compliance,
        ResourceCompliance::Violation
    );
    assert!(output_assessment
        .violations
        .iter()
        .any(|violation| matches!(
            violation,
            ResourceViolation::OutputTokenCeilingExceeded {
                observed_tokens: 101,
                ceiling_tokens: 100
            }
        )));
}

#[test]
fn cached_input_rounding_cannot_create_false_cost_control_violation() {
    let authorization = CostAuthorization {
        approved_max_input_tokens: 1_000,
        max_output_tokens: 100,
        max_cost_usd_micros: 600,
    };
    let rounding_rates = RateCard {
        input_usd_micros_per_million_tokens: 500_000,
        cached_input_usd_micros_per_million_tokens: None,
        output_usd_micros_per_million_tokens: 1_000_000,
    };
    let reservation = reserve_request_cost(authorization, &rounding_rates).unwrap();
    assert_eq!(reservation.total_cost_usd_micros, 600);

    let usage = UsageObservation {
        prompt_tokens: Some(1_000),
        cached_input_tokens: Some(1),
        completion_tokens: Some(100),
        total_tokens: Some(1_100),
        ..UsageObservation::default()
    };
    let assessment = assess_usage_cost(Some(&usage), Some(&rounding_rates), &reservation);

    assert_eq!(assessment.status, CostStatus::EstimatedUpperBound);
    assert!(
        assessment.amount_usd_micros.unwrap() <= reservation.total_cost_usd_micros,
        "internally consistent usage within authorized limits must not exceed the reservation solely through subclass rounding"
    );
}

#[test]
fn token_violations_are_preserved_when_usage_is_inconsistent() {
    let authorization = CostAuthorization {
        approved_max_input_tokens: 1_000,
        max_output_tokens: 100,
        max_cost_usd_micros: 10_000,
    };
    let reservation = reserve_request_cost(authorization, &rates()).unwrap();
    let usage = UsageObservation {
        prompt_tokens: Some(1_001),
        cached_input_tokens: Some(2_000),
        completion_tokens: Some(101),
        reasoning_tokens: Some(102),
        total_tokens: Some(1_102),
        ..UsageObservation::default()
    };

    let assessment = assess_usage_cost(Some(&usage), Some(&rates()), &reservation);

    assert_eq!(assessment.status, CostStatus::UnknownInconsistentUsage);
    assert_eq!(assessment.amount_usd_micros, None);
    assert_eq!(
        assessment.resource_compliance,
        ResourceCompliance::Violation
    );
    assert!(assessment.violations.iter().any(|violation| matches!(
        violation,
        ResourceViolation::InputTokenCeilingExceeded { .. }
    )));
    assert!(assessment.violations.iter().any(|violation| matches!(
        violation,
        ResourceViolation::OutputTokenCeilingExceeded { .. }
    )));
}

#[test]
fn combined_input_rounding_invariant_holds_for_enumerated_cached_splits() {
    let input_rate = 500_000;
    let output_rate = 1_000_000;
    for cached_price in [None, Some(500_000), Some(250_000), Some(1)] {
        for cached in [0, 1, 2, 499, 500, 999, 1_000] {
            let authorization = CostAuthorization {
                approved_max_input_tokens: 1_000,
                max_output_tokens: 100,
                max_cost_usd_micros: 1_000,
            };
            let rates = RateCard {
                input_usd_micros_per_million_tokens: input_rate,
                cached_input_usd_micros_per_million_tokens: cached_price,
                output_usd_micros_per_million_tokens: output_rate,
            };
            let reservation = reserve_request_cost(authorization, &rates).unwrap();
            let usage = UsageObservation {
                prompt_tokens: Some(1_000),
                cached_input_tokens: Some(cached),
                completion_tokens: Some(100),
                total_tokens: Some(1_100),
                ..UsageObservation::default()
            };

            let assessment = assess_usage_cost(Some(&usage), Some(&rates), &reservation);

            assert_eq!(
                assessment.status,
                CostStatus::EstimatedUpperBound,
                "cached split {cached} with cached price {cached_price:?} must remain assessable"
            );
            assert!(
                assessment.amount_usd_micros.unwrap() <= reservation.total_cost_usd_micros,
                "cached split {cached} with cached price {cached_price:?} exceeded reservation through rounding"
            );
            assert_eq!(
                assessment.resource_compliance,
                ResourceCompliance::Compliant
            );
        }
    }
}

#[test]
fn assessed_input_cost_matches_hand_computed_fractional_boundaries() {
    let authorization = CostAuthorization {
        approved_max_input_tokens: 1_000,
        max_output_tokens: 100,
        max_cost_usd_micros: 600,
    };
    let rates = RateCard {
        input_usd_micros_per_million_tokens: 500_000,
        cached_input_usd_micros_per_million_tokens: Some(250_000),
        output_usd_micros_per_million_tokens: 1_000_000,
    };
    let reservation = reserve_request_cost(authorization, &rates).unwrap();
    let usage = UsageObservation {
        prompt_tokens: Some(1_000),
        cached_input_tokens: Some(1),
        completion_tokens: Some(100),
        total_tokens: Some(1_100),
        ..UsageObservation::default()
    };

    let assessment = assess_usage_cost(Some(&usage), Some(&rates), &reservation);

    // 999 uncached at 0.5 micro-USD plus 1 cached at 0.25 micro-USD is
    // 499.75 micro-USD, rounded once to 500; output is exactly 100.
    assert_eq!(assessment.amount_usd_micros, Some(600));
    assert_eq!(assessment.status, CostStatus::EstimatedUpperBound);
}

#[test]
fn post_response_cost_arithmetic_overflow_is_explicitly_unknown() {
    let reservation = CostReservation {
        input_token_ceiling: Some(1),
        owner_input_token_ceiling: Some(1),
        input_token_upper_bound: Some(1),
        input_token_bound_policy: Some(InputTokenBoundPolicy::SerializedRequestBytesV1),
        output_token_ceiling: 1,
        input_cost_usd_micros: 0,
        output_cost_usd_micros: 0,
        total_cost_usd_micros: 0,
    };
    let rates = RateCard {
        input_usd_micros_per_million_tokens: u64::MAX,
        cached_input_usd_micros_per_million_tokens: None,
        output_usd_micros_per_million_tokens: u64::MAX,
    };
    let usage = UsageObservation {
        prompt_tokens: Some(u64::MAX),
        completion_tokens: Some(u64::MAX),
        total_tokens: None,
        ..UsageObservation::default()
    };

    let assessment = assess_usage_cost(Some(&usage), Some(&rates), &reservation);

    assert_eq!(assessment.status, CostStatus::UnknownArithmeticOverflow);
    assert_eq!(assessment.amount_usd_micros, None);
    assert!(assessment.violations.iter().any(|violation| matches!(
        violation,
        ResourceViolation::InputTokenCeilingExceeded { .. }
    )));
    assert!(assessment.violations.iter().any(|violation| matches!(
        violation,
        ResourceViolation::OutputTokenCeilingExceeded { .. }
    )));
}

#[test]
fn token_violations_are_preserved_when_paired_usage_is_missing() {
    let authorization = CostAuthorization {
        approved_max_input_tokens: 1_000,
        max_output_tokens: 100,
        max_cost_usd_micros: 10_000,
    };
    let reservation = reserve_request_cost(authorization, &rates()).unwrap();
    let usage = UsageObservation {
        prompt_tokens: Some(1_001),
        completion_tokens: None,
        ..UsageObservation::default()
    };

    let assessment = assess_usage_cost(Some(&usage), Some(&rates()), &reservation);

    assert_eq!(assessment.status, CostStatus::UnknownIncompleteUsage);
    assert_eq!(assessment.amount_usd_micros, None);
    assert_eq!(
        assessment.resource_compliance,
        ResourceCompliance::Violation
    );
    assert!(assessment.violations.iter().any(|violation| matches!(
        violation,
        ResourceViolation::InputTokenCeilingExceeded {
            observed_tokens: 1_001,
            ceiling_tokens: 1_000
        }
    )));
}

fn zero_rates() -> RateCard {
    RateCard {
        input_usd_micros_per_million_tokens: 0,
        cached_input_usd_micros_per_million_tokens: Some(0),
        output_usd_micros_per_million_tokens: 0,
    }
}

#[test]
fn zero_priced_reservation_has_no_fabricated_input_bound() {
    let reservation = reserve_zero_priced_request(ZeroCostAuthorization {
        max_output_tokens: 4_096,
        max_cost_usd_micros: 0,
    })
    .unwrap();

    assert_eq!(reservation.total_cost_usd_micros, 0);
    assert_eq!(reservation.input_cost_usd_micros, 0);
    assert_eq!(reservation.output_cost_usd_micros, 0);
    assert_eq!(reservation.output_token_ceiling, 4_096);
    assert_eq!(reservation.input_token_ceiling, None);
    assert_eq!(reservation.owner_input_token_ceiling, None);
    assert_eq!(reservation.input_token_upper_bound, None);
    assert_eq!(reservation.input_token_bound_policy, None);
}

#[test]
fn zero_priced_reservation_requires_explicit_zero_spending_ceiling() {
    let error = reserve_zero_priced_request(ZeroCostAuthorization {
        max_output_tokens: 4_096,
        max_cost_usd_micros: 1,
    })
    .unwrap_err();

    assert_eq!(
        error,
        AccountingError::NonZeroCostCeilingForZeroPricedRoute { ceiling: 1 }
    );
}

#[test]
fn zero_priced_assessment_is_zero_even_when_usage_is_missing() {
    let reservation = reserve_zero_priced_request(ZeroCostAuthorization {
        max_output_tokens: 4_096,
        max_cost_usd_micros: 0,
    })
    .unwrap();

    let assessment = assess_zero_priced_usage_cost(None, &reservation);

    assert_eq!(assessment.status, CostStatus::ZeroPriced);
    assert_eq!(assessment.amount_usd_micros, Some(0));
    assert_eq!(assessment.resource_compliance, ResourceCompliance::Unknown);
    assert!(assessment.detail.contains("usage is missing"));
    assert!(!assessment.detail.contains("resource use is zero"));
}

#[test]
fn zero_priced_assessment_observes_usage_without_confusing_it_with_cost() {
    let reservation = reserve_zero_priced_request(ZeroCostAuthorization {
        max_output_tokens: 4_096,
        max_cost_usd_micros: 0,
    })
    .unwrap();
    let usage = UsageObservation {
        prompt_tokens: Some(12_000),
        cached_input_tokens: Some(3_000),
        completion_tokens: Some(900),
        reasoning_tokens: Some(400),
        total_tokens: Some(12_900),
        ..UsageObservation::default()
    };

    let assessment = assess_zero_priced_usage_cost(Some(&usage), &reservation);

    assert_eq!(assessment.status, CostStatus::ZeroPriced);
    assert_eq!(assessment.amount_usd_micros, Some(0));
    assert_eq!(
        assessment.resource_compliance,
        ResourceCompliance::Compliant
    );
    assert!(assessment.violations.is_empty());
}

#[test]
fn zero_priced_output_violation_remains_a_resource_violation() {
    let reservation = reserve_zero_priced_request(ZeroCostAuthorization {
        max_output_tokens: 100,
        max_cost_usd_micros: 0,
    })
    .unwrap();
    let usage = UsageObservation {
        prompt_tokens: Some(10),
        completion_tokens: Some(101),
        total_tokens: Some(111),
        ..UsageObservation::default()
    };

    let assessment = assess_zero_priced_usage_cost(Some(&usage), &reservation);

    assert_eq!(assessment.status, CostStatus::ZeroPriced);
    assert_eq!(assessment.amount_usd_micros, Some(0));
    assert_eq!(
        assessment.resource_compliance,
        ResourceCompliance::Violation
    );
    assert!(assessment.violations.iter().any(|violation| matches!(
        violation,
        ResourceViolation::OutputTokenCeilingExceeded {
            observed_tokens: 101,
            ceiling_tokens: 100
        }
    )));
}

#[test]
fn zero_priced_inconsistent_usage_is_not_resource_compliant() {
    let reservation = reserve_zero_priced_request(ZeroCostAuthorization {
        max_output_tokens: 100,
        max_cost_usd_micros: 0,
    })
    .unwrap();
    let usage = UsageObservation {
        prompt_tokens: Some(10),
        cached_input_tokens: Some(11),
        completion_tokens: Some(5),
        total_tokens: Some(15),
        ..UsageObservation::default()
    };

    let assessment = assess_zero_priced_usage_cost(Some(&usage), &reservation);

    assert_eq!(assessment.status, CostStatus::ZeroPriced);
    assert_eq!(assessment.amount_usd_micros, Some(0));
    assert_eq!(assessment.resource_compliance, ResourceCompliance::Unknown);
    assert!(assessment.detail.contains("internally inconsistent"));
}

#[test]
fn caller_supplied_zero_rate_card_alone_is_not_zero_price_qualification() {
    let reservation = reserve_zero_priced_request(ZeroCostAuthorization {
        max_output_tokens: 4_096,
        max_cost_usd_micros: 0,
    })
    .unwrap();

    let assessment = assess_usage_cost(None, Some(&zero_rates()), &reservation);

    assert_eq!(assessment.status, CostStatus::UnknownMissingUsage);
    assert_eq!(assessment.amount_usd_micros, None);
}

#[test]
fn zero_priced_partial_usage_preserves_the_resource_evidence_gap() {
    let reservation = reserve_zero_priced_request(ZeroCostAuthorization {
        max_output_tokens: 4_096,
        max_cost_usd_micros: 0,
    })
    .unwrap();
    let usage = UsageObservation {
        completion_tokens: Some(8),
        ..UsageObservation::default()
    };

    let assessment = assess_zero_priced_usage_cost(Some(&usage), &reservation);

    assert_eq!(assessment.status, CostStatus::ZeroPriced);
    assert_eq!(assessment.amount_usd_micros, Some(0));
    assert_eq!(assessment.resource_compliance, ResourceCompliance::Unknown);
    assert!(assessment.detail.contains("omits prompt or completion"));
}
