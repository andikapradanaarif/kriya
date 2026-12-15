# Agent guidance for Kriya

## Purpose and current state

Kriya is an independent Rust coding-agent execution-harness experiment. Its central question is whether a harness can learn the minimum necessary intervention for each model and task while improving through verified personal experience.

The repository is currently documentation-only at M0. There is no Cargo project, production runtime, working agent, model integration, Ganesh client, EpocNote integration, benchmark result, or release. Do not describe proposals as implemented behavior.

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

## Rust requirements when code exists

These commands apply only after a Cargo project exists:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Use the narrowest useful test invocation while iterating, then run the full appropriate suite before review. Add tests for failure and recovery behavior, not only the successful path. Do not claim these checks passed when no Cargo project exists.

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

- No production Rust implementation in M0.
- No Cargo workspace, plugin framework, scripting language, distributed event system, TUI, daemon, or multi-agent orchestrator.
- No automatic Ganesh installation or service management.
- No automatic cross-project memory publication.
- No unrestricted host-shell execution as a convenience fallback.
- No superiority claims before controlled evidence supports them.
