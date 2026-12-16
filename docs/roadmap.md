# Review gates and implementation roadmap

Kriya is a research-informed software product. Each milestone should make an engineering task easier to complete or establish a specific reliability requirement for that task. Review usability, correctness and maintainability in every increment.

**Current state** · M1 is in progress. The CLI can simulate a repair and preview explicitly selected context. PR #3 verified the provider workflow against synthetic loopback responses. The first OpenCode Go route is offline-qualified but has no live compatibility or acceptance evidence yet. Isolated execution, durable sessions and independently verified patches remain unavailable. Crush remains the daily driver and comparator. Ganesh remains independent and optional.

**Next goal** · Let an engineer ask a question about selected files and check the answer against the source. Qualify one provider and run the [first product acceptance exercise](#proposed-first-product-acceptance-exercise) with owner approval. Record whether the answer helped the engineer make a decision and how much correction it required.

## Milestone overview

| Milestone | Objective | Proposed exit criteria | Reconsider or stop when |
|---|---|---|---|
| M0 — research and architecture | Establish boundaries, evidence and evaluation protocol | Documentation is reviewable; research versions and key historical arithmetic checked; ADRs explicitly proposed | Owner rejects the independent-harness bet, isolation boundary or evaluation cost |
| M1 — minimal execution kernel | Produce one independently checkable offline fixture result with memory absent | Scripted provider; isolated controlled fixture; exact event journal; bounded budgets and cancellation; frozen-candidate checks; reviewable change set; memory-off operation proven | No trustworthy isolation backend, incorrect journal recovery, oracle accepts wrong patches, or host fallback seems necessary |
| M2 — durable sessions and reversible working context | Resume explicitly and let the model manage attention without rewriting history | Byte-exact restoration, intact call/result pairs, stale-handle rejection, protected constraints, interruption recovery, changed-checkout invalidation and controlled pressure comparison | Restoration is unreliable, prefix/cache cost exceeds savings, or quality loss exceeds the predeclared margin |
| M3 — optional Ganesh integration | Use an existing local service through a narrow typed REST client | Memory-off makes zero requests; narrow credential verified; search/citation contract tests pass; correction, revocation, outage and scope tests pass; paired benefit with harm controls | Credential breadth cannot be established, retrieval harms unrelated tasks, or benefit does not exceed ordinary memory-off operation |
| M4 — capability-conditioned assistance | Test one intervention selected from observed failures | Trigger opportunities measured first; one intervention compared at equal capability and spend; quality, cost, attention and false-block guardrails pass | Too few opportunities, additional calls explain the gain, or already-successful tasks regress |
| M5 — verified learning | Promote a small number of reviewed, evidence-backed lessons | Improvement on future unseen tasks versus frozen memory and simple summaries; correction, revocation, temporal leakage and recurrence measurements pass | Opportunities do not recur, simple summaries match the benefit, or new harms appear |
| M6 — controlled policy evolution | Change one policy under human review | Matched-budget replication on independent held-out tasks; rejected revisions and costs retained; rollback demonstrated | Selection noise dominates, revisions do not transfer, or rollback is unreliable |
| M7 — productization | Daily-use hardening, distribution and additional providers | Repeated benefit under dogfooding, installation and service lifecycle tests, dependency/license review, owner-approved distribution terms | Licensing, maintenance, security or evaluation cost outweighs measured value |

For M3–M6 memory decisions, consult the [Ganesh sources and proposed comparisons](research.md#ganesh-sources-for-memory-decisions) alongside the evidence matrix.

## Product-oriented development order

**For each PR**, demonstrate one capability, give the owner a repeatable check and state what remains simulated. Independently review the diff and test a failure case. Recheck corrections at the new head before recommending a merge. Leave acceptance to the owner.

**At each milestone**, test the integrated workflow against its exit criteria. For M1, a scripted demo can pass while isolated execution and independent verification remain unproven. Record any remaining gap before declaring the milestone complete. When models change, revisit [the relevant comparisons](research.md#questions-for-model-upgrades) before carrying optional assistance forward.

The original kernel-first ordering remains necessary for real execution authority. However, a read-only question-answering alpha can safely appear before isolation because it has no shell execution or workspace mutation. PR #3 implements that product-learning slice; it is not evidence that the execution kernel is complete. It still requires explicit provider/model approval, source-data disclosure approval, bounded requests, enforceable cost ceilings, timeout behavior, credential hygiene, sanitized errors, and accurate usage reporting before live use. If a strict cost ceiling cannot be enforced, the route is blocked rather than allowed to run uncapped. Loopback compatibility is not live-product acceptance.

## M1 target

From a clean, approved fixture directory, a headless CLI produces a reviewable change set, check verdict, usage report and private trace without Ganesh. Start with scripted responses. A future live run needs separate authorization, data-class approval and a spending limit. The first offline demonstration proves the plumbing. It does not establish autonomous coding ability.

The first task is a small, original POSIX-shell fixture with an off-by-one error at a range boundary. It includes a passing unrelated control and trusted expected boundary observations outside the candidate file tree. Real isolated execution and frozen-candidate grading remain later work. Neither this fixture nor future fixtures use Crush or Ganesh fixture bytes.

### Work packages in dependency order

| ID and objective | Depends on | Expected behavior and acceptance | Verification | Explicit non-goal and principal risk |
|---|---|---|---|---|
| 1. Define the task and independent oracle | Design review | Pin original POSIX-shell fixture, allowed regular files, output, limits and expected boundary cases outside the candidate | Test the oracle twice on fixed observations for original, decoy and reference; only reference passes. Defer real execution to packages 4–5 | No shell invocation. Canned observations test scoring, not candidate correctness |
| 2. Run a scripted conversation | 1 | One Cargo package, headless run command, typed reply, fake executor, descriptive context, bounded action and final. Reject malformed, mixed, duplicate and parallel calls before effects | Offline transcript tests with a counting fake and exact terminal reasons | No hosted API. A permissive parser can silently execute prose |
| 3. Persist events and meter | 2 | Versioned append-only journal, durable intent before dispatch, at most one settlement per attempt and one terminal per run. Surface interrupted prefixes, spend, deadlines and missing usage | Inject clock, storage failure and process interruption at each boundary. Replay yields identical durable state and zero calls. Price known usage by hand | No interactive resume. Ambiguous dispatch and double-counted cache reads |
| 4. Execute one isolated operation | 1–3 and approved backend | Preloaded image, disposable copy, bounded stdout/stderr and resources, no host fallback. Return only supported changes and evidence. Cancel the environment and descendants | Integration test on a disposable fixture, denied capability, absent runtime, timeout, output overflow, cancellation and cleanup. Assert unchanged host input | No general host checkout, package installation or network. Backend support may vary |
| 5. Bind checks to the returned candidate | 3–4 | Run trusted checks on the final snapshot. A later edit, failed command that wrote files, missing result or changed check definition invalidates old evidence. Reconstructed patch matches graded bytes | End-to-end scripted repair against the real isolated fixture, stale-pass negative control, failed required check, unchecked final and blocked approval | No automatic repair, LSP or language-specific test inference. Build artifacts can pollute snapshots |
| 6. Add bounded provider interaction | 2; owner-approved route/data class/spend before live use | One compatible provider dialect, explicit settings, bounded requests, timeout, no hidden retry/model fallback, secret-free errors and accurate usage. The read-only alpha sends only explicitly selected files and cannot execute or mutate | Loopback mock for success, malformed response, timeout, cancellation, truncation, refusal, missing cost and rate limits. Assert sanitized outbound contract and zero workspace effects | No second live dialect, streaming, shell execution or unreviewed source disclosure. Provider compatibility and price ambiguity |
| 7. Validate the external comparison | 3, 5–6 | Export versioned trial summary and provenance, synthetic Harbor records and separate run identity. Detect wrong model, missing fields, duplicate IDs and no-op treatment | In disposable evaluator output compare foreign ingest to hand-checked expected rows. Run both fixtures twice and compare reconstructed state | No Go rewrite or frozen edits. Foreign telemetry can silently lose usage |
| 8. Establish a memory-off baseline | 7, owner-approved model disclosure, protocol and spend | Freeze new pilot, check wire and mechanism parity, run authorized real tasks then A/A at agreed size. Report quality, cost, attention and attainable precision | Independent scoring, reconcile every scheduled cell, retain all attempts and uncertainty. Stop at the ceiling | No product superiority claim or memory arm. Weak power or route drift may preclude A/B |

Work packages 1–5 close the M1 execution kernel. Package 6 has begun as the PR #3 read-only product alpha because it grants no execution authority; it does not close M1 and must not bypass the journal, isolation, or verification requirements for real coding. The implemented alpha has controlled-loopback evidence plus an offline-qualified OpenCode Go route; live Ember compatibility and product acceptance remain open. Packages 7–8 are evaluation-readiness work. A memory-off baseline is required before behavioral or comparative claims, not before calling the offline kernel complete.

For implementation changes require `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. Require the isolated integration test from package 4 onward. `cargo build --locked --release` is required before a PR claims distributable behavior. M1 closes when the offline fixture, journal, isolation, cancellation, candidate extraction and frozen-candidate checks pass their acceptance criteria. A fake-only pass cannot close the isolated execution milestone.

### Proposed review slices

Treat this sequence as a proposal and subdivide further if a diff becomes hard to review:

1. **PR #2 — bootstrap and scripted loop.** Packages 1–2: one Rust package, headless command, original fixture and oracle controls, domain types, explicit controller states, scripted provider and counting fake executor. Assert deterministic transitions, call counts and terminal reasons. Reject malformed, mixed, duplicate and parallel calls before dispatching the offending reply. No subprocess for task actions or grading, live provider, container, durable journal or external integration. A simulated pass is not independent acceptance.
2. **PR #3 — read-only assistant provider mechanics.** Package 6 limited to explicitly selected source files and a user-provided coding question. One explicitly configured compatible provider dialect, bounded requests, timeout/cancellation behavior, usage reporting and sanitized errors. No shell execution, workspace mutation, memory, durable journal claim or benchmark. Mechanical acceptance: controlled loopback tests prove disclosure bounds, error sanitation, timeout/cancellation behavior and cost controls. Externally hosted live use is blocked until the provider-qualification slice below establishes defensible accounting; mock answers are not evidence of usefulness.
3. **PR #4 — operational reliability.** Package 3: append-only operational events, artifact references, replay, injected crash cases, deadline and budget accounting. Acceptance: no provider or executor call occurs during replay, and unsettled effects are explicit.
4. **PR #5 — isolated executor and snapshots.** Package 4: backend probing, disposable fixture execution, resource limits, cancellation, cleanup and change-set extraction. Acceptance: integration succeeds on an approved runtime or is honestly blocked; host input is unchanged.
5. **PR #6 — first real coding task.** Package 5 plus the already validated provider dialect: model-driven execution, reviewable patch output and frozen-candidate verification. Acceptance: reference patch passes, original and decoy fail, stale evidence is rejected, and no host fallback exists.
6. **PR #7 — personal use and usability improvements.** Run real owner-approved project tasks, diagnose failures, improve CLI errors and measure acceptance, revision, review time, interventions, duration and cost. Acceptance: the first personal-use evidence review is complete; it is product discovery, not statistical superiority evidence.
7. **PR #8 — first optional Ganesh experiment.** Revisit the timing against [ADR 0003](decisions/0003-ganesh-service-boundary.md), which proposes reversible working context first. Use an existing local service with a verified narrow project binding, explicit retrieval, citation opening, exposure observations and a memory-off comparison. Check that memory-off makes zero service calls and verify credential scope independently. Report task outcomes and regressions separately from those mechanical checks.

### PR #3.1 — Provider qualification and first live acceptance

This is a logical planning label, not a guaranteed GitHub pull-request number. Its objective is to enable one genuinely usable, explicitly authorized read-only provider route with defensible token and spending accounting. It should be small and independently reviewed. Do not treat it as approval for a second provider dialect or a general provider framework.

Current implementation status: the owner-selected OpenCode Go `muse-ember-1.1-free` route now has narrow runtime catalog qualification, zero-spend reservation, exact route/model binding, offline protocol-preparation tests and a simplified `--provider opencode-go` CLI profile. No live inference or product acceptance has occurred yet because the dedicated `OPENCODE_GO_API_KEY` credential was unavailable in the implementation environment; the request count remains zero. Do not close this package until the smoke test and bounded owner-authorized question sequence have been completed or explicitly re-decided.

Investigate the following strategies in order of applicability to the actual approved provider:

1. trusted provider-enforced input and spending limits;
2. a model-specific tokenizer with verified provider message framing and conservative additional overhead;
3. another demonstrably defensible provider-specific input bound;
4. separately authorized genuinely flat-rate or local inference configurations whose billing semantics are established.

Do not assume that all OpenAI-compatible providers share tokenization, message framing, cache accounting or charging rules. A tokenizer must not become a mandatory dependency for every model or operating mode without justification.

The qualification evidence should establish:

- exact provider route and model identity;
- request and response protocol compatibility;
- tokenization and message-framing assumptions, or an explicit reason they are unnecessary for monetary admission;
- applicable pricing dimensions and price versions;
- context-window and output-token limits;
- a defensible pre-dispatch spending reservation;
- comparisons between predicted and observed token usage;
- handling of accounting discrepancies;
- unknown and unresolved charging behavior;
- explicit owner-authorized disclosure and spending;
- real usefulness for selected engineering questions.

A finite set of observed token-count comparisons can validate behavior on those inputs; it cannot by itself prove a universal upper-bound guarantee. The execution-journal work remains subsequent to this provider-qualification and product-learning step, while the execution-kernel milestone requirements remain unchanged.

### Proposed first product acceptance exercise

After PR #3.1 qualifies one route, and only with explicit owner authorization for disclosure and spend, ask Kriya five small engineering questions about its own source:

1. explain controller termination behavior;
2. identify when verification evidence becomes stale;
3. explain resource reservation and cached-token arithmetic;
4. review a small proposed implementation change;
5. answer a question for which the supplied evidence is insufficient.

For each answer record technical correctness, specific source-grounded evidence, missing evidence, fabricated or unsupported claims, usefulness to the owner, human correction required, input/output usage, latency, estimated cost, and whether the answer helped complete an actual engineering decision. This lightweight exercise is initial product acceptance evidence, not statistical superiority evidence or general model evaluation. Do not build an evaluation framework for it.

A fake-only pass cannot close the isolated execution milestone. If the container runtime is missing, record the integration test as blocked. Do not install or start services automatically.

## Product usefulness and future validation

The intended early product outcomes are:

- **First read-only alpha:** the owner can select source files and receive useful coding assistance from one approved model.
- **First coding alpha:** the owner can submit a real project task and receive a reviewable candidate patch with trustworthy verification evidence.
- **First personal-use evaluation:** evaluate ten genuine development tasks across owner-approved repositories.

For those ten tasks record task completion, independent correctness where available, user acceptance, manual revision required, active review time, model cost, total duration, human interventions, and whether the owner would delegate a similar task again.

Provisional product-discovery targets:

- at least seven useful outcomes from ten tasks;
- at least five accepted without substantial rewriting;
- at least six tasks the owner would voluntarily delegate again;
- zero unauthorized side effects;
- zero fabricated verification claims.

These are provisional product-discovery targets. They do not establish statistical superiority. The formal [evaluation methodology](evaluation.md) remains necessary for comparative and causal claims. Do not execute the personal-use evaluation as part of PR #2 or PR #3.

## Later increments

- **M2** adds explicit resume and validated mechanical fold, restore and inspect operations. Compare controller cost under pressure, including cache effects. Test ordinary short tasks as controls.
- **M3** adds one existing Ganesh service, one trusted binding, search and citation opening, then host brief and consented capture as separate arms. Test scope, correction, refusal and outage before outcome evaluation.
- **M4** selects one optional monitor from actual failures. Observe trigger frequency first. Do not add a general advisor framework.
- **M5** captures one reviewed correction with evidence and applicability. Compare against frozen memory and simple summaries on future work.
- **M6** permits one human-reviewed policy revision. Preserve rejected candidates and require rollback.
- **M7** considers daily use, packaging, installation and additional providers only after repeated measured benefit.

Use inconclusive or negative results to narrow the work. Pause adoption of an optional feature when the evaluator cannot distinguish improvement from noise at a sustainable cost. A failed memory comparison can stop M3 expansion while leaving a useful standalone harness. A weak affordable-model result should trigger a targeted interface comparison before adding more assistance.

## Optional EpocNote experiment after M2

Test [shared project decisions](memory-architecture.md#optional-shared-project-decisions) independently of Ganesh. Give a fresh checkout the same reviewed Markdown in both arms. Compare ordinary repository search with EpocNote lookup by affected path. Measure whether a new contributor or agent preserves the decision, how much explanation the reviewer repeats and whether a superseded note misleads them. Add dedicated integration only if it improves on ordinary search. EpocNote remains outside the M1 dependency graph, and no document migration is authorized. Its missing license must be resolved before copying or redistributing implementation source.

## Decisions for the owner

- **Before PR #3.1 and first live use** approve or reject the first provider route, exact model, API compatibility, accounting-qualification strategy, data-disclosure class, request ceiling, input/output limits, pricing inputs, cost ceiling, timeout/cancellation requirements and exact source files that may be sent. After the five-question owner acceptance exercise, review whether the read-only alpha is useful enough to justify continued provider work before the execution kernel closes.
- **Before PR #5** approve the disposable Linux backend on macOS and patch-only output. Neither decision blocks the scripted loop or read-only alpha.
- **Before live evaluation** select an approved route, model and data class, spending ceiling, maximum tolerated quality loss, minimum saving and attention limits. Crush's prior approvals do not carry over.
- **Before durable capture** choose allowed projects, acceptance authority, raw-session retention, permitted remote disclosures and treatment of public material.
- **Before distribution** resolve the existing GPLv3 file, intended commercial or hosted uses, ownership, dependencies, fixtures, model permissions, EpocNote licensing and public name. See [ADR 0001](decisions/0001-independent-repository.md).

Defer a TUI, plugins, agents coordinating other agents, global plans, semantic indexing, a memory installer and autonomous policy proposals. Reject an embedded second knowledge engine, irreversible transcript rewriting, unrestricted execution and automatic cross-project promotion.
