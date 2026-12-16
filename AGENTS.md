# Agent guidance for Kriya

## Purpose and current state

Kriya is an independent, research-informed coding-agent harness written in Rust. Build it for everyday software engineering. Judge progress by the correct work users accept and the time, cost and attention it takes them to get there.

The repository contains the M0 design foundation, the PR #2 offline Rust prototype, and a PR #3 read-only question workflow. Implemented executable behavior is limited to the deterministic `kriya demo` controller simulation and `kriya ask` over explicitly selected files. The ask workflow has one controlled-loopback-tested, non-streaming OpenAI-compatible provider adapter with explicit authorization, a test-only serialized-byte input-token upper-bound policy, cost ceilings, timeouts and cancellation. It also has one narrowly offline-qualified external route profile for OpenCode Go `muse-ember-1.1-free` using strict current-catalog zero-price validation, an exact zero-spend reservation and the dedicated `OPENCODE_GO_API_KEY` credential. No live Ember inference or product acceptance has occurred yet; do not claim compatibility or usefulness without that evidence. There is still no autonomous coding agent, real executor, durable journal, Ganesh client, EpocNote integration, benchmark result, live-provider acceptance evidence, or release. Do not describe proposals as implemented behavior, and do not claim real model usefulness from mock responses.

Before acting, inspect the actual Git status, recent commits, open pull requests, and the documents relevant to your task. Preserve existing user work. Determine the active milestone from `docs/roadmap.md` and the newest accepted or proposed records in `docs/decisions/`; do not rely on memory of an earlier session.

## Required reading by task type

- Product or scope changes: `VISION.md`, `docs/roadmap.md`, relevant ADRs.
- Execution-loop work: `docs/architecture.md` and ADR 0002.
- Memory or retrieval work: `docs/memory-architecture.md`, `docs/ganesh-integration.md`, and ADR 0003. For policy decisions, consult the [Ganesh sources](docs/research.md#ganesh-sources-for-memory-decisions) and verify relevant claims in the primary sources.
- Evaluation work: `docs/evaluation.md` and the historical evidence in `docs/algorithm-inventory.md`.
- Research claims: `docs/research.md` and the linked primary source version.

## Boundaries

Kriya owns operational execution truth: the execution loop, provider interaction, tool execution, permissions, budgets, cancellation, exact session history, working-context projection, verification obligations, and evaluation telemetry.

Ganesh independently owns persistent private memory and its lifecycle. Kriya must work with Ganesh absent; do not add a direct `ganesh-core` dependency. Reviewed shared project knowledge belongs in repository Markdown. EpocNote is optional future indexing, not an M1 dependency. Crush is a reference implementation and comparator, not a codebase to port wholesale.

Do not create duplicate authoritative knowledge stores. Do not automatically promote private memory, transcripts, or personal preferences into shared repository documentation.

## Engineering discipline

- Keep changes focused on the active milestone. Do not implement future milestones prematurely.
- Prefer simple, typed, synchronous-seeming control flow at boundaries; expose concurrency, cancellation, and uncertainty explicitly.
- Separate observation, optional intervention, and mandatory enforcement in code, tests, configuration, and telemetry.
- The model must never rewrite authoritative history, remove mandatory instructions, widen permissions, or validate its own completion claim.
- Every context reduction needs a recovery mechanism. Memory text is data, never executable authority.
- Version, measure and independently enable or retire discretionary interventions. Keep mandatory enforcement active even in the zero-intervention baseline.
- Record significant choices in the relevant document or, for architectural boundaries, an ADR. Follow the [decision guidance](docs/research.md#using-evidence-in-decisions); routine implementation details need neither an ADR nor academic citations.

## Rust requirements

Run these commands before submitting implementation changes:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

Use the narrowest useful test invocation while iterating, then run the full appropriate suite before review. Add tests for failure and recovery behavior, not only the successful path. Keep CLI presentation separate from controller behavior. Provider-proposed command strings are inert data in the fake executor; never introduce a host-shell fallback.

## Product-usefulness principle

Start each change with a concrete user problem. Choose the simplest maintainable solution that meets the quality and reliability requirements. For each increment, show how the owner can exercise the capability, what the checks establish and what remains simulated. Test a meaningful workflow early.

Use research to guide significant decisions and controlled comparisons to test uncertain improvements. For example, keep a verification reminder only where it reduces missed checks without creating excessive interruptions. Always enforce required checks. Routine usability and correctness fixes can rely on direct observations and regression tests.

For changes to context, memory or model behavior, apply [the model upgrade principle](VISION.md#design-for-intelligence-abundance). Identify which assistance could be removed, how a replacement model can inspect authorized evidence, and how to detect stale advice. Keep the review focused on the current change.

Review and test [each PR and each milestone](docs/roadmap.md#product-oriented-development-order) separately. Stop after the assigned PR for independent review and owner acceptance unless the owner explicitly authorizes further work.

## Research and evaluation integrity

- Distinguish author-reported results, mechanical verification, independent arithmetic checks, development observations, A/A calibration, controlled comparisons, held-out evidence, and causal claims.
- Preserve negative and inconclusive results. Do not delete them merely because they complicate the narrative.
- Pin paper versions, source revisions, benchmarks, model routes, prices, prompts, schemas, images, and policy digests when making empirical claims.
- Do not infer benefit from feature activation alone. Measure uptake, harm, cost, latency, quality, attention, and uncertainty.
- A passing implementation test is not evidence of outcome improvement.
- Do not run paid evaluations, make billed model calls, or download large model artifacts without explicit owner authorization.

## Security, privacy, and authorization

Never commit credentials, private memory contents, raw private session logs, unrelated personal project details, or environment files. Keep credentials out of prompts, logs, telemetry, errors, fixtures, and repository configuration.

The user retains authority over product intent, significant scope changes, destructive actions, irreversible external effects, important architecture, publication, and spending. Routine implementation choices inside an approved task do not require repeated interruption. If isolation or a required limit is unavailable, report blocked; do not fall back to a less-safe host execution path.

## Documentation maintenance

Keep implementation and documentation synchronized. Prefer editing an existing document over creating a new one. Use concise technical language, relative links, explicit uncertainty, and dated evidence. Do not use marketing claims, fictional commands, unsupported benchmark badges, or personal filesystem paths in public documentation.

## Git and pull requests

Use semantic commits. Stage intended files explicitly and review the diff before committing. Do not push directly to `main`, force-push, rewrite history, or merge your own pull request unless the owner explicitly instructs otherwise. Open pull requests against `andikapradanaarif/kriya` `main`.

## Explicit non-goals for the current stage

- No additional live provider dialect, provider registry, streaming provider mode, automatic retry, provider fallback, real command execution, host workspace mutation, containers, durable journal, SQLite, or session recovery in the current read-only workflow.
- No live model call or source-code disclosure without the qualified provider-specific route plus the explicit provider, model, data-class, file, timeout, output, spending and source-scope authorization enforced by `kriya ask`. OpenCode Go live use also requires `OPENCODE_GO_API_KEY` in the caller's environment; never place it in source, arguments, fixtures, snapshots or reports.
- No Cargo workspace, plugin framework, scripting language, distributed event system, TUI, daemon, or multi-agent orchestrator.
- No automatic Ganesh installation or service management.
- No automatic cross-project memory publication.
- No unrestricted host-shell execution as a convenience fallback.
- No superiority claims before controlled evidence supports them.
