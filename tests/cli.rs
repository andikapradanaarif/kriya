use serde_json::Value;
use std::process::{Command, Output};

fn kriya(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kriya"))
        .args(args)
        .env_remove("OPENAI_API_KEY")
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("GANESH_API_KEY")
        .output()
        .expect("kriya test binary should execute")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be UTF-8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr should be UTF-8")
}

#[test]
fn help_describes_the_offline_demo() {
    let output = kriya(&["--help"]);

    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("demo"));
    assert!(text.contains("offline"));
    assert!(text.contains("does not call a model"));
}

#[test]
fn version_uses_the_package_version() {
    let output = kriya(&["--version"]);

    assert!(output.status.success());
    assert_eq!(stdout(&output).trim(), "kriya 0.1.0");
}

#[test]
fn demo_is_successful_and_clearly_identified_as_simulation() {
    let output = kriya(&["demo"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("Mode        Offline simulation"));
    assert!(text.contains("Controller path ready → requesting"));
    assert!(text.contains("→ checking → terminal"));
    assert!(text.contains("Status          completed"));
    assert!(text.contains("Verification    simulated_passed"));
    assert!(text.contains("Model requests  4 scripted"));
    assert!(text.contains("Actions         3 simulated"));
    assert!(text.contains("Live API calls  0"));
    assert!(text.contains("Host commands   0"));
}

#[test]
fn json_output_is_machine_readable_and_contains_simulation_markers() {
    let output = kriya(&["demo", "--json"]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let value: Value =
        serde_json::from_slice(&output.stdout).expect("stdout must be one JSON value");
    assert_eq!(value["schema_version"], "kriya.demo.v1");
    assert_eq!(value["execution_mode"], "offline_simulation");
    assert_eq!(value["simulation"]["scripted_provider"], true);
    assert_eq!(value["simulation"]["fake_executor"], true);
    assert_eq!(value["simulation"]["independent_verification"], false);
    assert_eq!(value["simulation"]["live_model_requests"], 0);
    assert_eq!(value["simulation"]["host_commands_executed"], 0);
    assert_eq!(value["simulation"]["network_requests"], 0);
    assert_eq!(value["simulation"]["ganesh_requests"], 0);
    assert_eq!(value["terminal"]["status"], "completed");
    assert_eq!(value["terminal"]["reason"], "model_final");
    assert_eq!(value["verification"]["status"], "simulated_passed");
    assert_eq!(value["verification"]["independent"], false);
    assert_eq!(value["metrics"]["scripted_provider_requests"], 4);
    assert_eq!(value["metrics"]["simulated_actions_dispatched"], 3);
    assert!(value["actions"].as_array().unwrap().len() == 3);
    assert!(value["transitions"].as_array().unwrap().len() >= 4);
}

#[test]
fn demo_output_is_deterministic() {
    let human_a = kriya(&["demo"]);
    let human_b = kriya(&["demo"]);
    let json_a = kriya(&["demo", "--json"]);
    let json_b = kriya(&["demo", "--json"]);

    assert_eq!(human_a.stdout, human_b.stdout);
    assert_eq!(human_a.stderr, human_b.stderr);
    assert_eq!(json_a.stdout, json_b.stdout);
    assert_eq!(json_a.stderr, json_b.stderr);
}

#[test]
fn invalid_arguments_have_a_nonzero_exit_and_no_demo_stdout() {
    let output = kriya(&["demo", "--definitely-invalid"]);

    assert!(!output.status.success());
    assert!(stdout(&output).is_empty());
    assert!(stderr(&output).contains("unexpected argument"));
}

#[test]
fn json_stdout_has_no_diagnostic_prose() {
    let output = kriya(&["demo", "--json"]);

    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.starts_with("{\n"));
    assert!(text.trim_end().ends_with('}'));
    assert!(!text.contains("Simulated execution transcript"));
}
