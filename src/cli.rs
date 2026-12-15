use crate::controller::TerminalStatus;
use crate::demo::{run_demo, DemoReport};
use crate::executor::ExitStatus;
use clap::{Args, Parser, Subcommand};
use std::fmt::Write as _;
use std::process::ExitCode;

#[derive(Debug, Parser)]
#[command(
    name = "kriya",
    version,
    about = "Kriya offline execution-kernel prototype",
    long_about = "Kriya is an early Rust execution-harness prototype. The only implemented command is a deterministic offline simulation; it does not call a model, execute host commands, or verify a real candidate."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run the deterministic offline controller demonstration.
    Demo(DemoArgs),
}

#[derive(Debug, Args)]
struct DemoArgs {
    /// Emit stable machine-readable JSON instead of human-readable text.
    #[arg(long)]
    json: bool,
}

pub fn run() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::Demo(args) => run_demo_command(args),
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
