# Review gates and implementation roadmap

**Current state** · M0 design under review. This repository has documentation, a license, and no Rust implementation. No runner, model integration, evaluation result or release exists. Later milestones are proposals with explicit reconsideration points, not commitments. Crush remains the daily driver and comparator; Ganesh remains independently useful.

## Milestone overview

| Milestone | Objective | Proposed exit criteria | Reconsider or stop when |
|---|---|---|---|
| M0 — research and architecture | Establish boundaries, evidence and evaluation protocol | This documentation is reviewable; research versions and key historical arithmetic checked; ADRs explicitly proposed | Owner rejects the independent-harness bet, isolation boundary or evaluation cost |
| M1 — minimal execution kernel | Produce one independently checkable offline fixture result with memory absent | Scripted provider; isolated controlled fixture; exact event journal; bounded budgets and cancellation; frozen-candidate checks; reviewable change set; memory-off operation proven | No trustworthy isolation backend, incorrect journal recovery, oracle accepts wrong patches, or host fallback seems necessary |
| M2 — durable sessions and reversible working context | Resume explicitly and let the model manage attention without rewriting history | Byte-exact restoration, intact call/result pairs, stale-handle rejection, protected constraints, interruption recovery, changed-checkout invalidation and controlled pressure comparison | Restoration is unreliable, prefix/cache cost exceeds savings, or quality loss exceeds the predeclared margin |
| M3 — optional Ganesh integration | Use an existing local service through a narrow typed REST client | Memory-off makes zero requests; narrow credential verified; search/citation contract tests pass; correction, revocation, outage and scope tests pass; paired benefit with harm controls | Credential breadth cannot be established, retrieval harms unrelated tasks, or benefit does not exceed ordinary memory-off operation |
| M4 — capability-conditioned assistance | Test one intervention selected from observed failures | Trigger opportunities measured first; one intervention compared at equal capability and spend; quality, cost, attention and false-block guardrails pass | Too few opportunities, additional calls explain the gain, or already-successful tasks regress |
| M5 — verified learning | Promote a small number of reviewed, evidence-backed lessons | Improvement on future unseen tasks versus frozen memory and simple summaries; correction, revocation, temporal leakage and recurrence measurements pass | Opportunities do not recur, simple summaries match the benefit, or new harms appear |
| M6 — controlled policy evolution | Change one policy under human review | Matched-budget replication on independent held-out tasks; rejected revisions and costs retained; rollback demonstrated | Selection noise dominates, revisions do not transfer, or rollback is unreliable |
| M7 — productization | Daily-use hardening, distribution and additional providers | Repeated benefit under dogfooding, installation and service lifecycle tests, dependency/license review, owner-approved distribution terms | Licensing, maintenance, security or evaluation cost outweighs measured value |

For M3–M6 memory decisions, consult the [Ganesh sources and proposed comparisons](research.md#ganesh-sources-for-memory-decisions) alongside the evidence matrix.

## M1 target

From a clean, approved fixture directory, a headless CLI produces a reviewable change set, check verdict, usage report and private trace without Ganesh. Start with scripted responses. A future live run needs separate authorization, data-class approval and a spending limit. The first offline demonstration proves the plumbing. It does not establish autonomous coding ability.

Proposed first task is a small, original POSIX-shell fixture with an off-by-one error at a range boundary. Include a passing unrelated check and a trusted external boundary check that fails on the initial tree. The scripted provider inspects, edits, runs a check and returns a final response. This keeps the first oracle independent of a Rust toolchain inside the disposable image. Add a small compiled-language fixture only after the simpler end-to-end path works. Neither fixture uses Crush or Ganesh fixture bytes.

### Work packages in dependency order

| ID and objective | Depends on | Expected behavior and acceptance | Verification | Explicit non-goal and principal risk |
|---|---|---|---|---|
| 1. Define the task and independent oracle | Design review | Pin original POSIX-shell fixture, allowed regular files, output, limits and expected boundary cases outside the candidate | Test the oracle twice on fixed observations for original, decoy and reference; only reference passes. Defer real execution to packages 4–5 | No shell invocation. Canned observations test scoring, not candidate correctness |
| 2. Run a scripted conversation | 1 | One Cargo package, headless run command, typed reply, fake executor, descriptive context, bounded action and final. Reject malformed, mixed, duplicate and parallel calls before effects | Offline transcript tests with a counting fake and exact terminal reasons | No hosted API. A permissive parser can silently execute prose |
| 3. Persist events and meter | 2 | Versioned append-only journal, durable intent before dispatch, at most one settlement per attempt and one terminal per run. Surface interrupted prefixes, spend, deadlines and missing usage | Inject clock, storage failure and process interruption at each boundary. Replay yields identical durable state and zero calls. Price known usage by hand | No interactive resume. Ambiguous dispatch and double-counted cache reads |
| 4. Execute one isolated operation | 1–3 and approved backend | Preloaded image, disposable copy, bounded stdout/stderr and resources, no host fallback. Return only supported changes and evidence. Cancel the environment and descendants | Integration test on a disposable fixture, denied capability, absent runtime, timeout, output overflow, cancellation and cleanup. Assert unchanged host input | No general host checkout, package installation or network. Backend support may vary |
| 5. Bind checks to the returned candidate | 3–4 | Run trusted checks on the final snapshot. A later edit, failed command that wrote files, missing result or changed check definition invalidates old evidence. Reconstructed patch matches graded bytes | End-to-end scripted repair against the real isolated fixture, stale-pass negative control, failed required check, unchecked final and blocked approval | No automatic repair, LSP or language-specific test inference. Build artifacts can pollute snapshots |
| 6. Add one provider dialect | 2–5 | Explicit adapter config, wire settings and usage, one bounded action per request, no hidden retries or model fallback. Secret-free errors. Disabled memory makes zero requests | Loopback mock for success, malformed response, timeout, cancellation, truncation, refusal, missing cost and rate limits. Assert sanitized outbound contract | No second live dialect or streaming. Provider compatibility and price ambiguity |
| 7. Validate the external comparison | 3, 5–6 | Export versioned trial summary and provenance, synthetic Harbor records and separate run identity. Detect wrong model, missing fields, duplicate IDs and no-op treatment | In disposable evaluator output compare foreign ingest to hand-checked expected rows. Run both fixtures twice and compare reconstructed state | No Go rewrite or frozen edits. Foreign telemetry can silently lose usage |
| 8. Establish a memory-off baseline | 7, owner-approved model disclosure, protocol and spend | Freeze new pilot, check wire and mechanism parity, run authorized real tasks then A/A at agreed size. Report quality, cost, attention and attainable precision | Independent scoring, reconcile every scheduled cell, retain all attempts and uncertainty. Stop at the ceiling | No product superiority claim or memory arm. Weak power or route drift may preclude A/B |

Work packages 1–5 are the M1 kernel. Work packages 6–8 are evaluation-readiness work after the kernel: useful, but not required to prove the offline execution contract. Keep that separation explicit so the first milestone does not expand into a benchmark program. A memory-off baseline is required before behavioral or comparative claims, not before calling the offline kernel complete.

For implementation changes require `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. Require the isolated integration test from package 4 onward. `cargo build --release` is required before a PR claims distributable behavior. M1 closes when the offline fixture, journal, isolation, cancellation, candidate extraction and frozen-candidate checks pass their acceptance criteria. A fake-only pass cannot close the isolated execution milestone.

### Proposed review slices

Treat this sequence as a proposal and subdivide further if a diff becomes hard to review:

1. **PR #2 — bootstrap and scripted loop.** Packages 1–2 only: one Rust package, headless command, original fixture and oracle controls, domain types, explicit controller states, scripted provider and counting fake executor. Assert deterministic transitions, call counts and terminal reasons. Reject malformed, mixed, duplicate and parallel calls before dispatching the offending reply. No subprocess for task actions or grading, live provider, container, durable journal or external integration. A simulated pass is not independent acceptance.
2. **PR #3 — journal, budgets and cancellation.** Work package 3: append-only operational events, artifact references, replay, injected crash cases, deadline and budget accounting. Acceptance: no model or executor call occurs during replay, and unsettled effects are explicit.
3. **PR #4 — isolated executor and snapshots.** Work package 4: backend probing, disposable fixture execution, resource limits, cancellation, cleanup and change-set extraction. Acceptance: integration succeeds on an approved runtime or is honestly blocked; host input is unchanged.
4. **PR #5 — verification and end-to-end offline fixture.** Work package 5: frozen-candidate checks, negative controls and the first complete scripted repair. Acceptance: reference patch passes, original and decoy fail, stale evidence is rejected.
5. **PR #6 — first compatible hosted provider (post-kernel).** Work package 6 only after owner approval of route, data class and spend. Acceptance: loopback contract tests pass before any live call; live use is separately authorized.
6. **PR #7 — external evaluation adapter and baseline preparation (post-kernel).** Work package 7: synthetic export and comparison validation. Acceptance: wrong model, missing usage, duplicate keys and no-op treatments are detected. Paid evaluation remains prohibited until separately approved.

The first review slice should remain small enough to throw away. A fake-only pass cannot close the isolated execution milestone. If the container runtime is missing, record the integration test as blocked. Do not install or start services automatically.

## Later increments

- **M2** adds explicit resume and validated mechanical fold, restore and inspect operations. Compare controller cost under pressure, including cache effects. Test ordinary short tasks as controls.
- **M3** adds one existing Ganesh service, one trusted binding, search and citation opening, then host brief and consented capture as separate arms. Test scope, correction, refusal and outage before outcome evaluation.
- **M4** selects one optional monitor from actual failures. Observe trigger frequency first. Do not add a general advisor framework.
- **M5** captures one reviewed correction with evidence and applicability. Compare against frozen memory and simple summaries on future work.
- **M6** permits one human-reviewed policy revision. Preserve rejected candidates and require rollback.
- **M7** considers daily use, packaging, installation and additional providers only after repeated measured benefit.

A failed memory experiment can stop M3 expansion while leaving a useful standalone harness. A weak affordable-model result should trigger a targeted interface comparison before adding a second discretionary system. Halt expansion if the evaluator cannot separate real improvement from noise at a sustainable budget.

## Optional EpocNote experiment after M2

Test [shared project decisions](memory-architecture.md#optional-shared-project-decisions) independently of Ganesh. Give a fresh checkout the same reviewed Markdown in both arms. Compare ordinary repository search with EpocNote lookup by affected path. Measure whether a new contributor or agent preserves the decision, how much explanation the reviewer repeats and whether a superseded note misleads them. Add dedicated integration only if it improves on ordinary search. EpocNote remains outside the M1 dependency graph, and no document migration is authorized. Its missing license must be resolved before copying or redistributing implementation source.

## Decisions for the owner

- **Before PR #2** review the original fixture and fake-only boundary. Approve the disposable Linux backend on macOS and patch-only output before PR #4, and the first provider dialect before PR #6. Neither decision blocks the scripted loop.
- **Before live evaluation** select an approved route, model and data class, spending ceiling, maximum tolerated quality loss, minimum saving and attention limits. Crush's prior approvals do not carry over.
- **Before durable capture** choose allowed projects, acceptance authority, raw-session retention, permitted remote disclosures and treatment of public material.
- **Before distribution** resolve the existing GPLv3 file, intended commercial or hosted uses, ownership, dependencies, fixtures, model permissions, EpocNote licensing and public name. See [ADR 0001](decisions/0001-independent-repository.md).

Defer a TUI, plugins, agents coordinating other agents, global plans, semantic indexing, a memory installer and autonomous policy proposals. Reject an embedded second knowledge engine, irreversible transcript rewriting, unrestricted execution and automatic cross-project promotion.
