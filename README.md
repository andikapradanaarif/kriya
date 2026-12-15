# Kriya

Kriya is an early Rust coding-agent execution-harness prototype for studying a narrow question:

> Can a coding-agent harness learn the minimum necessary amount of intervention for each model and task while improving through verified personal experience?

The product objective is to increase correct, accepted work per unit of money, elapsed time, and human attention. Kriya is not yet a working coding agent. The repository currently contains the M0 architecture/research foundation and the first **offline, simulated execution-kernel prototype**.

## Why a new harness

Existing coding agents bundle many decisions into their prompts, tools, context management, verification, memory, and recovery behavior. That makes it difficult to tell which mechanism helped, which merely cost tokens, and which only helps a particular model. Kriya starts from a small execution kernel and treats discretionary assistance as an experiment that must justify itself under controlled comparison.

The working principle is:

> Research guides engineering decisions, experiments validate behavioral improvements, and real user workflows determine whether those improvements are valuable.

The design emphasizes:

- explicit execution boundaries and user-controlled autonomy;
- one authoritative operational history and a derived, reversible model-facing context;
- independent verification instead of model claims of completion;
- optional persistent memory rather than a mandatory memory subsystem;
- evidence about cost, latency, acceptance, rework, and attention—not only benchmark pass rate;
- retirement of interventions that stop providing measurable value.

## Ecosystem

```mermaid
flowchart LR
    U[User] --> K["Kriya<br/>execution harness"]
    K --> M[Model provider]
    K --> X[Isolated task environment]
    K -. optional local REST .-> G["Ganesh<br/>private persistent memory"]
    R["Repository<br/>shared reviewed decisions"] --> K
    R -. optional future indexing .-> E["EpocNote<br/>optional Markdown indexing"]
    C["Crush<br/>daily driver and baseline"] -. comparative evidence .-> K
```

Ownership is deliberately separated:

- **Kriya** owns execution truth: model interaction, permissions, budgets, cancellation, session state, exact observations, verification obligations, and evaluation telemetry.
- **Ganesh** independently owns private persistent memory: retrieval, evidence, correction, revocation, temporal applicability, and explicit publication. Kriya must work with Ganesh absent, and Ganesh must remain useful without Kriya.
- **The repository** owns shared team decisions. Ordinary Markdown and ADRs remain readable without any product. EpocNote is only a possible later indexing experiment, not an M1 dependency.
- **Crush** remains the daily driver, reference implementation, historical experiment archive, and whole-system comparison baseline. Kriya is not a source port of Crush.

## Current status

Implemented today:

- one stable Rust package and `kriya` binary;
- a headless `demo` command;
- typed task/provider/action/terminal/verification domain values;
- complete-response protocol validation before dispatch;
- a bounded synchronous serial controller;
- a deterministic scripted provider;
- a counting fake executor that treats command strings as inert data;
- an original POSIX-shell range-boundary fixture and strict oracle tests over predefined observations;
- conservative simulated verification that treats later general actions as invalidating earlier check evidence;
- human-readable and schema-versioned JSON demonstration output.

Not implemented:

- live model calls or provider authentication;
- real command execution or workspace mutation;
- containers, isolation, snapshots, or patch extraction;
- durable journals, recovery, cancellation input, or complete budget accounting;
- independent candidate verification;
- Ganesh, EpocNote, persistent memory, learning, benchmarks, or a TUI.

The demo proves controller mechanics only. It does not establish autonomous coding ability, model quality, real verification, or improvement over any existing agent.

## Build and run

Use a stable Rust toolchain. `Cargo.toml` declares Rust 1.85 as the minimum because resolved Windows-specific transitive dependencies declare that requirement; Unix-only dependency metadata is lower. The implementation was developed and verified locally with Rust 1.100.0 on macOS. Cross-platform builds are not yet validated.

```sh
cargo build
cargo run -- --help
cargo run -- demo
cargo run -- demo --json
cargo test
```

Illustrative human output, abbreviated:

```text
Kriya 0.1.0

Mode        Offline simulation
Task        Repair a range-boundary defect

Simulated execution transcript
  1. call-001 — cat range_window.sh
     exit    exit 0
     stdout  449 bytes, simulated: #!/bin/sh
  ...

Status          completed
Terminal reason model_final
Verification    simulated_passed (simulated, not independent)
Model requests  4 scripted
Actions         3 simulated
Live API calls  0
Host commands   0
```

The exact output is derived from controller state rather than hardcoded success. `cargo run -- demo --json` emits schema version `kriya.demo.v1`. The JSON output explicitly marks the provider, executor, observations, and verification as simulated and reports zero live model, network, Ganesh, and host-command activity.

The `kriya.demo.v1` top-level fields are `schema_version`, `execution_mode`, `simulation`, `task`, `terminal`, `verification`, `metrics`, `actions`, `transitions`, and `final_text`. `terminal.status` and `terminal.reason` are separate. `verification.independent` is always false in this slice. Null means unavailable rather than zero or success.

## Development checks

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

## Reading order

1. [VISION.md](VISION.md) — product objective, boundaries, success and stop conditions.
2. [docs/research.md](docs/research.md) — evidence, negative results, and unresolved hypotheses.
3. [docs/architecture.md](docs/architecture.md) — proposed execution contract.
4. [docs/memory-architecture.md](docs/memory-architecture.md) — operational, private, personal, and shared knowledge boundaries.
5. [docs/ganesh-integration.md](docs/ganesh-integration.md) — current Ganesh contract and proposed integration.
6. [docs/evaluation.md](docs/evaluation.md) — falsifiable comparison methodology.
7. [docs/roadmap.md](docs/roadmap.md) — milestone gates and the next implementation slices.
8. [docs/decisions/](docs/decisions/) — proposed architecture decision records.

## Research and evaluation philosophy

Kriya distinguishes mechanical verification, offline development evidence, A/A calibration, controlled A/B evidence, held-out validation, production dogfooding, and causal claims. Passing implementation tests does not prove that a behavioral feature improves outcomes. A discretionary policy must be independently enableable, disableable, versioned, measured, reversible, and eligible for retirement.

The next intended user-facing capability is a small read-only coding-assistance alpha over explicitly selected files with an owner-approved model, bounded requests, enforceable cost controls, sanitized errors, and no shell execution or workspace mutation. Live model use requires separate approval of provider, model, data disclosure, and spending.

## Licensing and provenance

This repository currently contains the GPLv3 license text in [LICENSE](LICENSE). It is unchanged. Distribution, commercialization, dependency review, fixture redistribution, model artifacts, and the public project name remain owner decisions.

Kriya is intended to be an independently authored Rust implementation. Reuse of ideas from Crush, Ganesh, EpocNote, or published research requires explicit provenance. In particular, EpocNote currently has no detected license file, so its source should not be copied or redistributed until the owner clarifies terms.
