use kriya::protocol::{
    validate_model_message, ModelMessage, ProtocolRejection, RawAction, ResponseDecision,
};
use std::collections::HashSet;

fn no_prior_ids() -> HashSet<String> {
    HashSet::new()
}

#[test]
fn valid_single_action_is_accepted() {
    let message = ModelMessage::action(RawAction::new("call-1", "cat fixture", Some(25)));

    let decision = validate_model_message(&message, &no_prior_ids(), 100).unwrap();

    let ResponseDecision::Action(action) = decision else {
        panic!("valid action response should produce an action decision");
    };
    assert_eq!(action.call_id(), "call-1");
    assert_eq!(action.command(), "cat fixture");
    assert_eq!(action.timeout_ms(), Some(25));
}

#[test]
fn valid_final_is_accepted_without_action() {
    let message = ModelMessage::final_text("done");

    let decision = validate_model_message(&message, &no_prior_ids(), 100).unwrap();

    assert_eq!(decision, ResponseDecision::Final("done".to_string()));
}

#[test]
fn mixed_final_and_action_is_rejected_atomically() {
    let mut message = ModelMessage::final_text("done");
    message
        .actions
        .push(RawAction::new("call-1", "cat fixture", None));

    let error = validate_model_message(&message, &no_prior_ids(), 100).unwrap_err();

    assert_eq!(error, ProtocolRejection::MixedFinalAndAction);
}

#[test]
fn parallel_actions_are_rejected_before_individual_dispatch() {
    let message = ModelMessage {
        final_text: None,
        actions: vec![
            RawAction::new("call-1", "first", None),
            RawAction::new("call-2", "second", None),
        ],
    };

    let error = validate_model_message(&message, &no_prior_ids(), 100).unwrap_err();

    assert_eq!(error, ProtocolRejection::MultipleActions { count: 2 });
}

#[test]
fn missing_and_empty_call_ids_are_rejected() {
    let missing = ModelMessage::action(RawAction {
        call_id: None,
        command: Some("cat fixture".to_string()),
        timeout_ms: None,
    });
    let empty = ModelMessage::action(RawAction::new("  ", "cat fixture", None));

    assert_eq!(
        validate_model_message(&missing, &no_prior_ids(), 100).unwrap_err(),
        ProtocolRejection::MissingCallId
    );
    assert_eq!(
        validate_model_message(&empty, &no_prior_ids(), 100).unwrap_err(),
        ProtocolRejection::EmptyCallId
    );
}

#[test]
fn duplicate_call_id_is_rejected() {
    let mut prior = HashSet::new();
    prior.insert("call-1".to_string());
    let message = ModelMessage::action(RawAction::new("call-1", "cat fixture", None));

    let error = validate_model_message(&message, &prior, 100).unwrap_err();

    assert_eq!(
        error,
        ProtocolRejection::DuplicateCallId("call-1".to_string())
    );
}

#[test]
fn missing_empty_and_nul_commands_are_rejected() {
    let missing = ModelMessage::action(RawAction {
        call_id: Some("call-1".to_string()),
        command: None,
        timeout_ms: None,
    });
    let empty = ModelMessage::action(RawAction::new("call-1", " \n\t ", None));
    let nul = ModelMessage::action(RawAction::new("call-1", "bad\0command", None));

    assert_eq!(
        validate_model_message(&missing, &no_prior_ids(), 100).unwrap_err(),
        ProtocolRejection::MissingCommand
    );
    assert_eq!(
        validate_model_message(&empty, &no_prior_ids(), 100).unwrap_err(),
        ProtocolRejection::EmptyCommand
    );
    assert!(matches!(
        validate_model_message(&nul, &no_prior_ids(), 100).unwrap_err(),
        ProtocolRejection::InvalidCommand(_)
    ));
}

#[test]
fn invalid_timeouts_are_rejected() {
    let zero = ModelMessage::action(RawAction::new("call-1", "cat fixture", Some(0)));
    let too_large = ModelMessage::action(RawAction::new("call-1", "cat fixture", Some(101)));

    assert_eq!(
        validate_model_message(&zero, &no_prior_ids(), 100).unwrap_err(),
        ProtocolRejection::InvalidTimeoutZero
    );
    assert_eq!(
        validate_model_message(&too_large, &no_prior_ids(), 100).unwrap_err(),
        ProtocolRejection::TimeoutExceedsLimit {
            requested: 101,
            limit: 100,
        }
    );
}

#[test]
fn empty_response_and_empty_final_are_rejected() {
    let empty = ModelMessage {
        final_text: None,
        actions: Vec::new(),
    };
    let empty_final = ModelMessage::final_text("  ");

    assert_eq!(
        validate_model_message(&empty, &no_prior_ids(), 100).unwrap_err(),
        ProtocolRejection::EmptyResponse
    );
    assert_eq!(
        validate_model_message(&empty_final, &no_prior_ids(), 100).unwrap_err(),
        ProtocolRejection::EmptyResponse
    );
}
