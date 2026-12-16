use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn kriya(args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kriya"));
    command
        .args(args)
        .env_remove("OPENAI_API_KEY")
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("GANESH_API_KEY")
        .env_remove("KRIYA_OPENAI_API_KEY")
        .env_remove("KRIYA_OPENAI_BASE_URL")
        .env_remove("KRIYA_OPENAI_MODEL")
        .env_remove("OPENCODE_GO_API_KEY")
        .env_remove("KRIYA_TEST_LOOPBACK_KEY");
    command.output().expect("kriya test binary should execute")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be UTF-8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr should be UTF-8")
}

fn write_file(root: &Path, logical: &str, bytes: &[u8]) {
    let path = root.join(logical);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

fn canonical(temp: &tempfile::TempDir) -> String {
    fs::canonicalize(temp.path())
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn help_describes_the_offline_demo() {
    let output = kriya(&["--help"]);

    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("demo"));
    assert!(text.contains("ask"));
    assert!(text.contains("offline"));
    assert!(text.contains("does not call a model"));
}

#[test]
fn ask_help_describes_the_read_only_workflow() {
    let output = kriya(&["ask", "--help"]);

    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("--file"));
    assert!(text.contains("--question"));
    assert!(text.contains("--dry-run"));
    assert!(text.contains("--authorize-live"));
    assert!(text.contains("--approved-max-input-tokens"));
    assert!(text.contains("--input-token-bound-policy"));
    assert!(text.contains("--controlled-loopback-test"));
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

#[test]
fn ask_requires_a_question_and_at_least_one_file() {
    let missing_question = kriya(&["ask", "--file", "src/lib.rs", "--dry-run"]);
    assert!(!missing_question.status.success());
    assert!(stdout(&missing_question).is_empty());
    assert!(stderr(&missing_question).contains("--question"));

    let missing_file = kriya(&["ask", "--question", "q", "--dry-run"]);
    assert!(!missing_file.status.success());
    assert!(stdout(&missing_file).is_empty());
    assert!(stderr(&missing_file).contains("--file"));
}

#[test]
fn ask_dry_run_previews_context_without_credentials_or_network() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "src/a.rs", b"private selected source\n");
    write_file(
        Path::new(&root),
        "unselected.txt",
        b"unselected secret marker\n",
    );

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "src/a.rs",
        "--question",
        "What does this file do?",
        "--dry-run",
    ]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stderr(&output).is_empty());
    let text = stdout(&output);
    assert!(text.contains("Mode                      Dry run"));
    assert!(text.contains("src/a.rs"));
    assert!(text.contains("Dispatch attempts             0"));
    assert!(text.contains("Tool execution              disabled"));
    assert!(text.contains("Workspace mutation          disabled"));
    assert!(text.contains("Input tokens                unknown"));
    assert!(!text.contains("private selected source"));
    assert!(!text.contains("unselected secret marker"));
}

#[test]
fn ask_dry_run_json_is_one_machine_readable_value_and_omits_file_contents() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "a.txt", b"selected private contents");

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "a.txt",
        "--question",
        "q",
        "--dry-run",
        "--json",
    ]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(stderr(&output).is_empty());
    let text = stdout(&output);
    let value: Value = serde_json::from_str(&text).expect("stdout must be one JSON value");
    assert_eq!(value["schema_version"], "kriya.ask.v1");
    assert_eq!(value["mode"], "dry_run");
    assert_eq!(value["status"], "preview");
    assert_eq!(value["dispatch_attempts"], 0);
    assert_eq!(value["context"]["transformation"], "none");
    assert_eq!(value["context"]["file_count"], 1);
    assert_eq!(value["safety"]["tool_execution"], false);
    assert_eq!(value["safety"]["workspace_mutation"], false);
    assert!(value["sizes"]["estimated_input_tokens"].is_null());
    assert!(!text.contains("selected private contents"));
}

#[test]
fn ask_dry_run_output_is_deterministic() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "a.txt", b"stable");
    let args = [
        "ask",
        "--workspace-root",
        root.as_str(),
        "--file",
        "a.txt",
        "--question",
        "q",
        "--dry-run",
        "--json",
    ];

    let first = kriya(&args);
    let second = kriya(&args);

    assert_eq!(first.stdout, second.stdout);
    assert_eq!(first.stderr, second.stderr);
}

#[test]
fn unsupported_selection_fails_before_any_transmission() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "missing.txt",
        "--question",
        "q",
        "--dry-run",
    ]);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(3));
    assert!(stdout(&output).is_empty());
    let diagnostic = stderr(&output);
    assert!(diagnostic.contains("does not exist"));
}

#[test]
fn json_validation_failure_is_structured_and_has_no_dispatch_attempts() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "missing.txt",
        "--question",
        "q",
        "--dry-run",
        "--json",
    ]);

    assert!(!output.status.success());
    assert!(stderr(&output).is_empty());
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["status"], "failed");
    assert_eq!(value["error"]["kind"], "missing_file");
    assert_eq!(value["dispatch_attempts"], 0);
    assert_eq!(value["cost"]["assessment"]["status"], "not_applicable");
}

#[test]
fn live_mode_requires_explicit_authorization() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "a.txt", b"a");

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "a.txt",
        "--question",
        "q",
    ]);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(4));
    assert!(stderr(&output).contains("--authorize-live"));
}

#[test]
fn authorized_live_mode_reports_missing_provider_configuration_before_dispatch() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "a.txt", b"a");

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "a.txt",
        "--question",
        "q",
        "--authorize-live",
        "--json",
    ]);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(4));
    assert!(stderr(&output).is_empty());
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["kind"], "missing_provider_configuration");
    assert_eq!(value["dispatch_attempts"], 0);
}

#[test]
fn conflicting_dry_run_and_live_authorization_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "a.txt", b"a");

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "a.txt",
        "--question",
        "q",
        "--dry-run",
        "--authorize-live",
    ]);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(4));
    assert!(stderr(&output).contains("contradictory"));
}

#[test]
fn snapshot_mismatch_prevents_transmission() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "a.txt", b"a");

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "a.txt",
        "--question",
        "q",
        "--dry-run",
        "--expect-snapshot",
        "0000000000000000000000000000000000000000000000000000000000000000",
        "--json",
    ]);

    assert!(!output.status.success());
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["kind"], "snapshot_mismatch");
    assert_eq!(value["dispatch_attempts"], 0);
}

#[test]
fn serialized_request_size_limit_is_enforced_offline() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "a.txt", b"a");

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "a.txt",
        "--question",
        "q",
        "--dry-run",
        "--max-serialized-request-bytes",
        "10",
        "--json",
    ]);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(4));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["kind"], "serialized_request_too_large");
    assert_eq!(value["dispatch_attempts"], 0);
}

#[test]
fn opencode_go_dry_run_is_offline_and_uses_the_qualified_model_identity() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "src/a.rs", b"fn answer() -> u8 { 42 }\n");

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "src/a.rs",
        "--question",
        "What does answer return?",
        "--provider",
        "opencode-go",
        "--model",
        "muse-ember-1.1-free",
        "--dry-run",
        "--json",
    ]);

    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["mode"], "dry_run");
    assert_eq!(value["status"], "preview");
    assert_eq!(value["dispatch_attempts"], 0);
    assert!(value["provider"].is_null());
    assert!(value["provider_qualification"].is_null());
    assert!(value["sizes"]["serialized_request_bytes"].is_number());
    assert!(value["sizes"]["estimated_input_tokens"].is_null());
}

#[test]
fn opencode_go_live_requires_the_dedicated_credential_before_any_provider_call() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "src/a.rs", b"fn answer() -> u8 { 42 }\n");

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "src/a.rs",
        "--question",
        "What does answer return?",
        "--authorize-live",
        "--approved-data-class",
        "public-kriya-source",
        "--provider",
        "opencode-go",
        "--model",
        "muse-ember-1.1-free",
        "--max-cost-usd-micros",
        "0",
        "--json",
    ]);

    assert_eq!(output.status.code(), Some(4));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["kind"], "missing_provider_configuration");
    assert!(value["error"]["message"]
        .as_str()
        .unwrap()
        .contains("OPENCODE_GO_API_KEY"));
    assert_eq!(value["dispatch_attempts"], 0);
}

#[test]
fn opencode_go_rejects_model_substitution_before_credential_or_catalog_use() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "src/a.rs", b"fn answer() -> u8 { 42 }\n");

    let output = kriya(&[
        "ask",
        "--workspace-root",
        &root,
        "--file",
        "src/a.rs",
        "--question",
        "What does answer return?",
        "--authorize-live",
        "--approved-data-class",
        "public-kriya-source",
        "--provider",
        "opencode-go",
        "--model",
        "muse-ember-1.1-contributor",
        "--max-cost-usd-micros",
        "0",
        "--json",
    ]);

    assert_eq!(output.status.code(), Some(4));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["kind"], "unsupported_provider_model");
    assert_eq!(value["dispatch_attempts"], 0);
}

#[test]
fn opencode_go_rejects_manual_pricing_and_loopback_overrides() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(&temp);
    write_file(Path::new(&root), "src/a.rs", b"fn answer() -> u8 { 42 }\n");

    for extra in [
        vec!["--input-price-usd-micros-per-million-tokens", "0"],
        vec!["--controlled-loopback-test", ""],
        vec!["--api-key-env", "OPENCODE_GO_API_KEY"],
    ] {
        let mut args = vec![
            "ask",
            "--workspace-root",
            &root,
            "--file",
            "src/a.rs",
            "--question",
            "What does answer return?",
            "--authorize-live",
            "--approved-data-class",
            "public-kriya-source",
            "--provider",
            "opencode-go",
            "--model",
            "muse-ember-1.1-free",
            "--max-cost-usd-micros",
            "0",
            "--json",
        ];
        args.extend(extra.iter().filter(|value| !value.is_empty()).copied());
        let output = kriya(&args);

        assert_eq!(output.status.code(), Some(4));
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(value["error"]["kind"], "conflicting_provider_configuration");
        assert_eq!(value["dispatch_attempts"], 0);
    }
}
