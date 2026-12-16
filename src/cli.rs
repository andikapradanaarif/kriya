use crate::accounting::{
    AccountingError, CostAuthorization, InputTokenBoundPolicy, InputTokenBoundQualification,
    RateCard, ZeroCostAuthorization,
};
use crate::ask::{
    dry_run_report, failure_report, live_report, live_size_report, measure_request_sizes,
    operational_exit_code, prepare_live_request, prepare_zero_priced_live_request,
    render_ask_human, AskFailure, AskMode, AskReport,
};
use crate::context::{
    build_context_snapshot, validate_snapshot_identity, ContextLimits, ContextPreview,
};
use crate::controller::TerminalStatus;
use crate::demo::{run_demo, DemoReport};
use crate::executor::ExitStatus;
use crate::openai::OpenAiCompatibleConfig;
use crate::opencode_go::{
    fetch_current_zero_price_qualification, OPENCODE_GO_API_KEY_ENV, OPENCODE_GO_BASE_URL,
    OPENCODE_GO_DEFAULT_CONNECT_TIMEOUT_MS, OPENCODE_GO_DEFAULT_MAX_OUTPUT_TOKENS,
    OPENCODE_GO_DEFAULT_TIMEOUT_MS, OPENCODE_GO_MAX_CONNECT_TIMEOUT_MS,
    OPENCODE_GO_MAX_OUTPUT_TOKENS, OPENCODE_GO_MAX_TIMEOUT_MS, OPENCODE_GO_MODEL,
    OPENCODE_GO_PROVIDER,
};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::env;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

#[derive(Debug, Parser)]
#[command(
    name = "kriya",
    version,
    about = "Kriya execution-harness prototype",
    long_about = "Kriya is an early Rust execution-harness prototype. The demo does not call a model, execute host commands, or verify a real candidate. The ask command provides a bounded read-only assistance workflow over explicitly selected files."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run the deterministic offline controller demonstration.
    Demo(DemoArgs),
    /// Ask one read-only coding question over explicitly selected files.
    Ask(Box<AskArgs>),
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum InputTokenBoundPolicyArg {
    /// Use the exact serialized JSON request byte count as a conservative input-token upper bound.
    SerializedRequestBytesV1,
}

impl From<InputTokenBoundPolicyArg> for InputTokenBoundPolicy {
    fn from(policy: InputTokenBoundPolicyArg) -> Self {
        match policy {
            InputTokenBoundPolicyArg::SerializedRequestBytesV1 => {
                InputTokenBoundPolicy::SerializedRequestBytesV1
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum ProviderArg {
    /// OpenCode Go's currently qualified zero-priced Muse Ember route.
    OpencodeGo,
}

#[derive(Debug, Args)]
struct DemoArgs {
    /// Emit stable machine-readable JSON instead of human-readable text.
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Args)]
struct AskArgs {
    /// Coding question to answer.
    #[arg(long)]
    question: String,

    /// Explicit source file to disclose; repeat for each file.
    #[arg(long = "file", required = true)]
    files: Vec<PathBuf>,

    /// Approved workspace root. Relative selections stay below this directory.
    #[arg(long, default_value = ".")]
    workspace_root: PathBuf,

    /// Preview the captured context without provider configuration or network access.
    #[arg(long)]
    dry_run: bool,

    /// Emit stable machine-readable JSON instead of human-readable text.
    #[arg(long)]
    json: bool,

    /// Require the captured context snapshot to match a lowercase SHA-256 digest.
    #[arg(long)]
    expect_snapshot: Option<String>,

    /// Explicitly authorize one live provider request with the supplied limits.
    #[arg(long)]
    authorize_live: bool,

    /// Owner-approved data class for the selected files, required for live use.
    #[arg(long)]
    approved_data_class: Option<String>,

    /// Qualified provider profile. `opencode-go` is the only external live route.
    #[arg(long, value_enum)]
    provider: Option<ProviderArg>,

    /// OpenAI-compatible base URL whose path precedes /chat/completions.
    /// If omitted in live mode, KRIYA_OPENAI_BASE_URL is inspected.
    #[arg(long)]
    provider_base_url: Option<String>,

    /// Explicit model identifier. In live mode KRIYA_OPENAI_MODEL is inspected if omitted.
    #[arg(long)]
    model: Option<String>,

    /// Name of the environment variable containing the API key.
    #[arg(long)]
    api_key_env: Option<String>,

    /// Total monotonic request deadline in milliseconds; required for live use.
    #[arg(long)]
    timeout_ms: Option<u64>,

    /// Connection timeout in milliseconds; required for live use.
    #[arg(long)]
    connect_timeout_ms: Option<u64>,

    /// Maximum completion tokens requested from the provider; required for live use.
    #[arg(long)]
    max_output_tokens: Option<u64>,

    /// Owner-approved upper bound for input tokens on this model and route.
    #[arg(long)]
    approved_max_input_tokens: Option<u64>,

    /// Owner-attested policy used to establish a pre-dispatch input-token upper bound.
    /// serialized-request-bytes-v1 uses exact serialized request bytes and is admitted only for controlled loopback tests.
    #[arg(long, value_enum)]
    input_token_bound_policy: Option<InputTokenBoundPolicyArg>,

    /// Explicitly admit the serialized-byte input bound for a controlled synthetic loopback provider test.
    /// This is not a provider qualification override and is rejected for non-loopback routes.
    #[arg(long)]
    controlled_loopback_test: bool,

    /// Maximum authorized spend in integer micro-USD.
    #[arg(long)]
    max_cost_usd_micros: Option<u64>,

    /// Input price in integer micro-USD per one million tokens.
    #[arg(long)]
    input_price_usd_micros_per_million_tokens: Option<u64>,

    /// Cached-input price in integer micro-USD per one million tokens.
    #[arg(long)]
    cached_input_price_usd_micros_per_million_tokens: Option<u64>,

    /// Output price in integer micro-USD per one million tokens.
    #[arg(long)]
    output_price_usd_micros_per_million_tokens: Option<u64>,

    /// Override the maximum number of explicitly selected files.
    #[arg(long)]
    max_files: Option<usize>,

    /// Override the maximum bytes admitted per file.
    #[arg(long)]
    max_file_bytes: Option<u64>,

    /// Override the maximum aggregate source bytes.
    #[arg(long)]
    max_aggregate_source_bytes: Option<u64>,

    /// Override the maximum question bytes.
    #[arg(long)]
    max_question_bytes: Option<usize>,

    /// Override the maximum serialized provider request bytes.
    #[arg(long)]
    max_serialized_request_bytes: Option<usize>,

    /// Override the maximum provider response bytes.
    #[arg(long)]
    max_response_bytes: Option<usize>,
}

pub fn run() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::Demo(args) => run_demo_command(args),
        Commands::Ask(args) => run_ask_command(*args),
    }
}

fn run_demo_command(args: DemoArgs) -> ExitCode {
    let report = DemoReport::from(run_demo());

    if args.json {
        match serde_json::to_string_pretty(&report) {
            Ok(json) => println!("{json}"),
            Err(error) => {
                eprintln!("failed to serialize demo report: {error}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        print!("{}", render_human(&report));
    }

    if report.terminal.status == TerminalStatus::Completed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn run_ask_command(args: AskArgs) -> ExitCode {
    let limits = context_limits(&args);
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("failed to initialize bounded async transport runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(prepare_ask(&args, &limits)) {
        Ok(AskPlan::Dry(report)) => print_ask_report(&report, args.json, ExitCode::SUCCESS),
        Ok(AskPlan::Live(plan)) => {
            let LiveAskPlan {
                preview,
                sizes,
                limits,
                prepared,
                approved_data_class,
            } = *plan;
            let completed = runtime.block_on(async {
                prepared
                    .dispatch(async {
                        let _ = tokio::signal::ctrl_c().await;
                    })
                    .await
            });
            match completed {
                Ok(completed) => {
                    let report =
                        live_report(preview, sizes, limits, completed, &approved_data_class);
                    let exit = ExitCode::from(operational_exit_code(report.status));
                    print_ask_report(&report, args.json, exit)
                }
                Err(failure) => {
                    let exit = input_failure_exit_code(&failure);
                    if args.json {
                        let report = failure_report(AskMode::Live, limits, &failure);
                        print_ask_report(&report, true, exit)
                    } else {
                        eprintln!("kriya ask: {failure}");
                        exit
                    }
                }
            }
        }
        Err(failure) => {
            let mode = if args.dry_run {
                AskMode::DryRun
            } else {
                AskMode::Live
            };
            let exit = input_failure_exit_code(&failure);
            if args.json {
                let report = failure_report(mode, limits, &failure);
                print_ask_report(&report, true, exit)
            } else {
                eprintln!("kriya ask: {failure}");
                exit
            }
        }
    }
}

struct LiveAskPlan {
    preview: ContextPreview,
    sizes: crate::ask::AskSizeReport,
    limits: ContextLimits,
    prepared: crate::ask::PreparedLiveRequest,
    approved_data_class: String,
}

enum AskPlan {
    Dry(Box<AskReport>),
    Live(Box<LiveAskPlan>),
}

async fn prepare_ask(args: &AskArgs, limits: &ContextLimits) -> Result<AskPlan, AskFailure> {
    if args.dry_run && args.authorize_live {
        return Err(AskFailure::ConflictingModeFlags);
    }

    if args.provider == Some(ProviderArg::OpencodeGo) {
        opencode_go_model(args)?;
    }

    let snapshot =
        build_context_snapshot(&args.workspace_root, &args.files, &args.question, limits)?;
    validate_snapshot_identity(&snapshot, args.expect_snapshot.as_deref())?;
    let preview = ContextPreview::from_snapshot(&snapshot);

    if args.dry_run {
        if args.provider == Some(ProviderArg::OpencodeGo) {
            bounded_provider_value(
                args.max_output_tokens,
                OPENCODE_GO_DEFAULT_MAX_OUTPUT_TOKENS,
                OPENCODE_GO_MAX_OUTPUT_TOKENS,
                "--max-output-tokens",
            )?;
        }
        let sizes = measure_request_sizes(
            &snapshot,
            args.model.as_deref(),
            args.max_output_tokens
                .unwrap_or(if args.provider == Some(ProviderArg::OpencodeGo) {
                    OPENCODE_GO_DEFAULT_MAX_OUTPUT_TOKENS
                } else {
                    2_048
                }),
            limits,
        )?;
        return Ok(AskPlan::Dry(Box::new(dry_run_report(
            preview,
            sizes,
            limits.clone(),
        ))));
    }

    if !args.authorize_live {
        return Err(AskFailure::LiveAuthorizationRequired);
    }

    let approved_data_class = args
        .approved_data_class
        .clone()
        .filter(|value| !value.trim().is_empty())
        .ok_or(AskFailure::MissingProviderConfiguration {
            setting: "--approved-data-class",
        })?;

    if args.provider == Some(ProviderArg::OpencodeGo) {
        return prepare_opencode_go_ask(args, limits, &snapshot, preview, approved_data_class)
            .await;
    }

    prepare_manual_ask(args, limits, &snapshot, preview, approved_data_class)
}

fn prepare_manual_ask(
    args: &AskArgs,
    limits: &ContextLimits,
    snapshot: &crate::context::ContextSnapshot,
    preview: ContextPreview,
    approved_data_class: String,
) -> Result<AskPlan, AskFailure> {
    let base_url = live_setting(
        args.provider_base_url.clone(),
        "KRIYA_OPENAI_BASE_URL",
        "--provider-base-url or KRIYA_OPENAI_BASE_URL",
    )?;
    let model = live_setting(
        args.model.clone(),
        "KRIYA_OPENAI_MODEL",
        "--model or KRIYA_OPENAI_MODEL",
    )?;
    let api_key_env = args
        .api_key_env
        .as_deref()
        .unwrap_or("KRIYA_OPENAI_API_KEY");
    let api_key = env::var(api_key_env).map_err(|_| AskFailure::MissingProviderConfiguration {
        setting: "API key environment variable",
    })?;
    let approved_max_input_tokens = required_live_value(
        args.approved_max_input_tokens,
        "--approved-max-input-tokens",
    )?;
    let input_bound_policy = args
        .input_token_bound_policy
        .map(InputTokenBoundPolicy::from)
        .ok_or(AskFailure::MissingProviderConfiguration {
            setting: "--input-token-bound-policy",
        })?;
    let max_cost_usd_micros =
        required_live_value(args.max_cost_usd_micros, "--max-cost-usd-micros")?;
    let input_price = required_live_value(
        args.input_price_usd_micros_per_million_tokens,
        "--input-price-usd-micros-per-million-tokens",
    )?;
    let output_price = required_live_value(
        args.output_price_usd_micros_per_million_tokens,
        "--output-price-usd-micros-per-million-tokens",
    )?;
    let timeout_ms = required_live_value(args.timeout_ms, "--timeout-ms")?;
    let connect_timeout_ms = required_live_value(args.connect_timeout_ms, "--connect-timeout-ms")?;
    let max_output_tokens = required_live_value(args.max_output_tokens, "--max-output-tokens")?;

    let config = OpenAiCompatibleConfig::new(
        &base_url,
        model,
        api_key,
        Duration::from_millis(timeout_ms),
        Duration::from_millis(connect_timeout_ms),
        limits.max_response_bytes,
    )?;
    let rates = RateCard {
        input_usd_micros_per_million_tokens: input_price,
        cached_input_usd_micros_per_million_tokens: args
            .cached_input_price_usd_micros_per_million_tokens,
        output_usd_micros_per_million_tokens: output_price,
    };
    let authorization = CostAuthorization {
        approved_max_input_tokens,
        max_output_tokens,
        max_cost_usd_micros,
    };
    let prepared = prepare_live_request(
        snapshot,
        config,
        &rates,
        authorization,
        input_bound_policy,
        args.controlled_loopback_test
            .then_some(InputTokenBoundQualification::ControlledLoopbackTest),
        limits,
    )?;
    let sizes = live_size_report(
        prepared.serialized_request(),
        snapshot,
        prepared.config().model(),
    );

    Ok(AskPlan::Live(Box::new(LiveAskPlan {
        preview,
        sizes,
        limits: limits.clone(),
        prepared,
        approved_data_class,
    })))
}

async fn prepare_opencode_go_ask(
    args: &AskArgs,
    limits: &ContextLimits,
    snapshot: &crate::context::ContextSnapshot,
    preview: ContextPreview,
    approved_data_class: String,
) -> Result<AskPlan, AskFailure> {
    let model = opencode_go_model(args)?;
    let api_key = env::var(OPENCODE_GO_API_KEY_ENV).map_err(|_| {
        AskFailure::MissingProviderConfiguration {
            setting: OPENCODE_GO_API_KEY_ENV,
        }
    })?;
    let max_cost_usd_micros =
        required_live_value(args.max_cost_usd_micros, "--max-cost-usd-micros")?;
    if max_cost_usd_micros != 0 {
        return Err(AskFailure::Accounting(
            AccountingError::NonZeroCostCeilingForZeroPricedRoute {
                ceiling: max_cost_usd_micros,
            },
        ));
    }
    let timeout_ms = bounded_provider_value(
        args.timeout_ms,
        OPENCODE_GO_DEFAULT_TIMEOUT_MS,
        OPENCODE_GO_MAX_TIMEOUT_MS,
        "--timeout-ms",
    )?;
    let connect_timeout_ms = bounded_provider_value(
        args.connect_timeout_ms,
        OPENCODE_GO_DEFAULT_CONNECT_TIMEOUT_MS,
        OPENCODE_GO_MAX_CONNECT_TIMEOUT_MS,
        "--connect-timeout-ms",
    )?;
    let max_output_tokens = bounded_provider_value(
        args.max_output_tokens,
        OPENCODE_GO_DEFAULT_MAX_OUTPUT_TOKENS,
        OPENCODE_GO_MAX_OUTPUT_TOKENS,
        "--max-output-tokens",
    )?;

    let config = OpenAiCompatibleConfig::new(
        OPENCODE_GO_BASE_URL,
        model,
        api_key,
        Duration::from_millis(timeout_ms),
        Duration::from_millis(connect_timeout_ms),
        limits.max_response_bytes,
    )?;
    let qualification = fetch_current_zero_price_qualification().await?;
    let prepared = prepare_zero_priced_live_request(
        snapshot,
        config,
        qualification,
        ZeroCostAuthorization {
            max_output_tokens,
            max_cost_usd_micros,
        },
        limits,
    )?;
    let sizes = live_size_report(
        prepared.serialized_request(),
        snapshot,
        prepared.config().model(),
    );

    Ok(AskPlan::Live(Box::new(LiveAskPlan {
        preview,
        sizes,
        limits: limits.clone(),
        prepared,
        approved_data_class,
    })))
}

fn opencode_go_model(args: &AskArgs) -> Result<String, AskFailure> {
    reject_provider_conflicts(args)?;
    let model = args
        .model
        .clone()
        .filter(|value| !value.trim().is_empty())
        .ok_or(AskFailure::MissingProviderConfiguration { setting: "--model" })?;
    if model != OPENCODE_GO_MODEL {
        return Err(AskFailure::UnsupportedProviderModel {
            provider: OPENCODE_GO_PROVIDER,
            model,
        });
    }
    Ok(model)
}

fn reject_provider_conflicts(args: &AskArgs) -> Result<(), AskFailure> {
    let mut conflicts = Vec::new();
    if args.provider_base_url.is_some() {
        conflicts.push("--provider-base-url");
    }
    if args.api_key_env.is_some() {
        conflicts.push("--api-key-env");
    }
    if args.approved_max_input_tokens.is_some() {
        conflicts.push("--approved-max-input-tokens");
    }
    if args.input_token_bound_policy.is_some() {
        conflicts.push("--input-token-bound-policy");
    }
    if args.controlled_loopback_test {
        conflicts.push("--controlled-loopback-test");
    }
    if args.input_price_usd_micros_per_million_tokens.is_some() {
        conflicts.push("--input-price-usd-micros-per-million-tokens");
    }
    if args
        .cached_input_price_usd_micros_per_million_tokens
        .is_some()
    {
        conflicts.push("--cached-input-price-usd-micros-per-million-tokens");
    }
    if args.output_price_usd_micros_per_million_tokens.is_some() {
        conflicts.push("--output-price-usd-micros-per-million-tokens");
    }
    if conflicts.is_empty() {
        Ok(())
    } else {
        Err(AskFailure::ConflictingProviderConfiguration {
            detail: format!(
                "{} cannot be combined with `--provider opencode-go`; the qualified profile owns route, credential variable, pricing, and input-token policy",
                conflicts.join(", ")
            ),
        })
    }
}

fn bounded_provider_value(
    value: Option<u64>,
    default: u64,
    maximum: u64,
    setting: &'static str,
) -> Result<u64, AskFailure> {
    let actual = value.unwrap_or(default);
    if actual > maximum {
        Err(AskFailure::ProviderProfileLimitExceeded {
            setting,
            limit: maximum,
            actual,
        })
    } else {
        Ok(actual)
    }
}

fn live_setting(
    argument: Option<String>,
    environment_name: &'static str,
    setting: &'static str,
) -> Result<String, AskFailure> {
    argument
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            env::var(environment_name)
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
        .ok_or(AskFailure::MissingProviderConfiguration { setting })
}

fn required_live_value(value: Option<u64>, setting: &'static str) -> Result<u64, AskFailure> {
    value.ok_or(AskFailure::MissingProviderConfiguration { setting })
}

fn context_limits(args: &AskArgs) -> ContextLimits {
    let mut limits = ContextLimits::default();
    if let Some(value) = args.max_files {
        limits.max_files = value;
    }
    if let Some(value) = args.max_file_bytes {
        limits.max_file_bytes = value;
    }
    if let Some(value) = args.max_aggregate_source_bytes {
        limits.max_aggregate_source_bytes = value;
    }
    if let Some(value) = args.max_question_bytes {
        limits.max_question_bytes = value;
    }
    if let Some(value) = args.max_serialized_request_bytes {
        limits.max_serialized_request_bytes = value;
    }
    if let Some(value) = args.max_response_bytes {
        limits.max_response_bytes = value;
    }
    limits
}

fn print_ask_report(report: &AskReport, json: bool, exit: ExitCode) -> ExitCode {
    if json {
        match serde_json::to_string_pretty(report) {
            Ok(serialized) => println!("{serialized}"),
            Err(error) => {
                eprintln!("failed to serialize ask report: {error}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        print!("{}", render_ask_human(report));
    }
    exit
}

fn input_failure_exit_code(failure: &AskFailure) -> ExitCode {
    match failure {
        AskFailure::Context(_) => ExitCode::from(3),
        AskFailure::ConflictingModeFlags
        | AskFailure::LiveAuthorizationRequired
        | AskFailure::MissingProviderConfiguration { .. }
        | AskFailure::ConflictingProviderConfiguration { .. }
        | AskFailure::UnsupportedProviderModel { .. }
        | AskFailure::ProviderProfileLimitExceeded { .. }
        | AskFailure::OpenCodeGoQualification(_)
        | AskFailure::ProviderConfig(_)
        | AskFailure::Accounting(_)
        | AskFailure::SerializedRequestTooLarge { .. }
        | AskFailure::InputTokenCeilingBelowComputedBound { .. }
        | AskFailure::InputTokenBoundUnavailable { .. } => ExitCode::from(4),
        AskFailure::RequestSerialization { .. } => ExitCode::FAILURE,
    }
}

pub fn render_human(report: &DemoReport) -> String {
    let mut output = String::new();
    write_line(&mut output, format!("Kriya {}", env!("CARGO_PKG_VERSION")));
    write_line(&mut output, String::new());
    write_line(&mut output, "Mode        Offline simulation".to_string());
    write_line(&mut output, format!("Task        {}", report.task.title));
    write_line(&mut output, String::new());
    write_line(&mut output, "Simulated execution transcript".to_string());

    if report.actions.is_empty() {
        write_line(&mut output, "  (no actions were dispatched)".to_string());
    }

    for (index, turn) in report.actions.iter().enumerate() {
        write_line(
            &mut output,
            format!(
                "  {}. {} — {}",
                index + 1,
                turn.action.call_id(),
                compact(turn.action.command())
            ),
        );
        write_line(
            &mut output,
            format!("     exit    {}", describe_exit(&turn.observation.exit)),
        );
        write_line(
            &mut output,
            format!(
                "     stdout  {} bytes, simulated: {}",
                turn.observation.stdout.len(),
                compact(&turn.observation.stdout)
            ),
        );
        if !turn.observation.stderr.is_empty() {
            write_line(
                &mut output,
                format!(
                    "     stderr  {} bytes, simulated: {}",
                    turn.observation.stderr.len(),
                    compact(&turn.observation.stderr)
                ),
            );
        }
    }

    write_line(&mut output, String::new());
    write_line(
        &mut output,
        format!("Controller path {}", transition_path(report)),
    );
    write_line(&mut output, String::new());
    write_line(
        &mut output,
        format!("Status          {}", snake_debug(report.terminal.status)),
    );
    write_line(
        &mut output,
        format!("Terminal reason {}", snake_debug(report.terminal.reason)),
    );
    if let Some(detail) = &report.terminal.detail {
        write_line(&mut output, format!("Terminal detail {detail}"));
    }
    write_line(
        &mut output,
        format!(
            "Verification    {} (simulated, not independent)",
            snake_debug(report.verification.status)
        ),
    );
    if let Some(final_text) = &report.final_text {
        write_line(
            &mut output,
            format!("Final response  {}", compact(final_text)),
        );
    }
    write_line(
        &mut output,
        format!(
            "Model requests  {} scripted",
            report.metrics.scripted_provider_requests
        ),
    );
    write_line(
        &mut output,
        format!(
            "Actions         {} simulated",
            report.metrics.simulated_actions_dispatched
        ),
    );
    write_line(
        &mut output,
        format!("Live API calls  {}", report.simulation.live_model_requests),
    );
    write_line(
        &mut output,
        format!(
            "Host commands   {}",
            report.simulation.host_commands_executed
        ),
    );
    output
}

fn write_line(output: &mut String, line: String) {
    // Writing to a String is infallible; fmt::Write is still the simplest way
    // to assemble the human report without repeated allocation.
    let _ = writeln!(output, "{line}");
}

fn compact(text: &str) -> String {
    let Some(first_line) = text.lines().next() else {
        return "<empty>".to_string();
    };
    if first_line.is_empty() {
        return "<empty>".to_string();
    }

    const LIMIT: usize = 72;
    let mut compacted: String = first_line.chars().take(LIMIT).collect();
    if first_line.chars().count() > LIMIT {
        compacted.push('…');
    }
    compacted
}

fn transition_path(report: &DemoReport) -> String {
    let mut path = Vec::new();
    if let Some(first) = report.transitions.first() {
        path.push(snake_debug(first.from));
        path.extend(
            report
                .transitions
                .iter()
                .map(|transition| snake_debug(transition.to)),
        );
    }
    path.join(" → ")
}

fn snake_debug(value: impl std::fmt::Debug) -> String {
    let debug = format!("{value:?}");
    let mut snake = String::new();
    for (index, character) in debug.chars().enumerate() {
        if character.is_uppercase() {
            if index != 0 {
                snake.push('_');
            }
            snake.push(character.to_ascii_lowercase());
        } else {
            snake.push(character);
        }
    }
    snake
}

fn describe_exit(exit: &ExitStatus) -> String {
    match exit {
        ExitStatus::Exit { code } => format!("exit {code}"),
        ExitStatus::Timeout { after_ms } => format!("timeout after {after_ms} ms"),
    }
}
