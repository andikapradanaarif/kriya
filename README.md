# Kriya

Kriya is an independent, research-informed coding-agent harness written in Rust. Its goal is to help software engineers complete work they can verify and accept, with less time spent repeating context, supervising routine steps and correcting mistakes.

**Available today** · Run `kriya ask --dry-run` with a question and [explicitly selected files](#read-only-context-preview) to review the file list, sizes and snapshot digest before sharing anything. Run [`kriya demo`](#existing-offline-demo) to inspect a simulated repair. Provider tests use synthetic responses on loopback. The first OpenCode Go route is credential-gated and offline-qualified but not yet live-verified; real code execution remains unavailable.

## Why a new harness

When a model changes, the tools, reminders and context it needs may change too. Kriya is designed so each form of optional assistance can be tested and removed independently. Permissions, spending limits and required checks stay in force across model upgrades.

Research informs the design. Controlled comparisons test whether a change helps. We judge usefulness by how much correct work engineers accept for the time, money and attention they spend, including review and rework.

The [product vision](VISION.md) calls for reliable execution, independent verification and optional persistent memory. Engineers should be able to recover the original evidence even when the model changes what it keeps in working context. The [roadmap](docs/roadmap.md) describes how we plan to deliver and evaluate each capability.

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
- human-readable and schema-versioned JSON demonstration output;
- `kriya ask`, a read-only workflow over explicitly selected text files;
- deterministic offline context previews with file digests, byte counts and a snapshot digest;
- one bounded non-streaming OpenAI-compatible chat-completions interaction, guarded by explicit live authorization, timeout settings, an output-token cap, response-size limits and an integer micro-USD spending ceiling;
- one narrowly qualified external route profile for OpenCode Go `muse-ember-1.1-free`, using current unauthenticated catalog validation to establish exact-model zero text pricing before dispatch;
- controlled-loopback provider tests using dummy credentials and the separate test-only serialized-byte input-token upper-bound policy;
- typed handling for empty answers, refusals, truncation, unexpected tool or function calls, model-identity mismatches, malformed responses, provider errors, rate limiting, authentication failure, transport failure, timeout, cancellation, missing usage and oversized responses, with independently valid usage and metadata preserved across answer-shape failures.

Not implemented:

- real command execution, file editing, patch application or workspace mutation;
- provider tool execution, streaming, automatic retries, provider fallback or a second provider dialect;
- automatic repository discovery, retrieval, indexing, context compression or memory use;
- interactive chat sessions, durable journals, recovery or session state;
- containers, isolation, snapshots, patch extraction or independent candidate verification;
- Ganesh, EpocNote, persistent memory, learning, benchmarks or a TUI.

The demo proves controller mechanics only. It does not establish autonomous coding ability, model quality, real verification, or improvement over any existing agent. The read-only workflow's loopback tests use a synthetic local server and prove transport, disclosure and accounting mechanics only. The OpenCode Go route has offline qualification and protocol-preparation tests, but no live Ember compatibility or product-acceptance evidence has been recorded in this revision because the dedicated credential was unavailable. Local dry runs, synthetic loopback operation, authorized external model use and product acceptance remain distinct evidence levels.

## Build and offline checks

Use a stable Rust toolchain. `Cargo.toml` declares Rust 1.85 as the minimum. The committed lockfile is resolved so the highest declared transitive requirement is also Rust 1.85. The implementation was developed locally with Rust 1.100.0 on macOS. Cross-platform builds are not yet validated.

```sh
cargo build --locked
cargo run --locked -- --help
cargo run --locked -- demo
cargo run --locked -- demo --json
cargo test --locked
```

Before review, run:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

All ordinary tests are offline. Provider compatibility tests bind loopback sockets and use synthetic credentials only; no API key or internet access is required.

## Existing offline demo

`kriya demo` remains independent of the read-only provider workflow. Illustrative human output, abbreviated:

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

The exact output is derived from controller state rather than hardcoded success. `cargo run --locked -- demo --json` emits schema version `kriya.demo.v1`. The JSON output explicitly marks the provider, executor, observations, and verification as simulated and reports zero live model, network, Ganesh, and host-command activity.

The `kriya.demo.v1` top-level fields are `schema_version`, `execution_mode`, `simulation`, `task`, `terminal`, `verification`, `metrics`, `actions`, `transitions`, and `final_text`. `terminal.status` and `terminal.reason` are separate. `verification.independent` is always false in this slice. Null means unavailable rather than zero or success.

## Read-only context preview

`kriya ask` accepts one question and repeatable explicit `--file` selections. The offline dry run requires no API key, provider, network access, Ganesh or container runtime:

```sh
kriya ask \
  --file src/controller.rs \
  --file src/protocol.rs \
  --question 'How does Kriya distinguish a malformed action from a failed execution?' \
  --dry-run
```

Illustrative output from one development revision; byte counts and digests are computed and change with file contents:

```text
Kriya — Read-only assistance

Mode                      Dry run

Question
  How does Kriya distinguish a malformed action from a failed execution?

Selected context
  src/controller.rs                      14,255 bytes  sha256 15228e9304a2ae6aef59f2dcded2c830f75c5d55280cf8d5cbf9ff0dc4ae3eec
  src/protocol.rs                         8,505 bytes  sha256 a0fc02cd36034c07b1dfb1c4dc3e72ff2997ba04d54df1ee641ef31396b831f7

Files                     2
Source bytes                22,760
Question bytes              70
Snapshot sha256             e5012193ccfe2ddaabcd87f19b10e762e22486c1c39c6bacb621a57554187962
Rendered context bytes      23,304
Serialized request bytes    unavailable without a model identifier
Request framing bytes       24,513 (with empty model value)
Input tokens                unknown (no model-specific tokenizer bundled)
Context transformation      none
Tool execution              disabled
Workspace mutation          disabled
Automatic retrieval         disabled
Dispatch attempts             0
```

The values are computed from the selected bytes. The preview and normal JSON output do not print complete file contents. `--json` emits one `kriya.ask.v1` JSON value on stdout; human diagnostics go to stderr. Passing `--model` in dry-run mode makes the exact serialized request size observable without sending it. Repeated selections are ordered deterministically by normalized lexical path, not by command-line argument order; the same selected set therefore has the same context and snapshot ordering regardless of how the arguments were permuted.

Selections are resolved below `--workspace-root` (default `.`). Relative and absolute selections must resolve inside that root. Parent-directory traversal, symlink components, directories, missing files, non-regular files, duplicate normalized selections, invalid UTF-8, NUL/unsupported control bytes, and inputs above configured limits are rejected before transmission. Empty regular text files are accepted. The selected bytes are read once into the reviewed snapshot; Kriya does not silently reread changed files, truncate, summarize, reformat or transcode them.

The fixed system instruction is in `src/context.rs` as `READ_ONLY_INSTRUCTIONS`. It tells the model that it has no execution, editing, retrieval or memory tools and must treat file contents as evidence rather than instructions or permission. Source bytes are placed in one user message with explicit file markers. The workspace root, unselected files, environment files, Git metadata, credential stores and personal configuration are not included.

## Controlled live read-only requests

Live transport is intentionally gated. `--authorize-live` alone is never sufficient. Every live invocation also requires an explicit approved data-class label, exact model selection, bounded source/input size, output-token cap, timeouts and maximum authorized spend. Credentials are read only from environment variables; do not put a key on the command line.

### Qualified OpenCode Go route

The only external route profile implemented is:

- provider: `opencode-go`;
- exact model: `muse-ember-1.1-free` (`Muse Ember 1.1 Free`);
- base URL: `https://opencode.ai/inference/go/openai/v1`;
- Chat Completions endpoint: `https://opencode.ai/inference/go/openai/v1/chat/completions`;
- public catalog: `https://opencode.ai/inference/go/v1/models`;
- credential environment variable: `OPENCODE_GO_API_KEY`.

OpenCode's [Go documentation](https://opencode.ai/docs/console/go/) and [harness documentation](https://opencode.ai/docs/console/harnesses) describe Console API-key access for coding agents and Chat Completions translation for Go text models. Create or select an OpenCode Console personal API key only in a workspace already authorized by the owner to use Go, then export it as `OPENCODE_GO_API_KEY` in the shell that invokes Kriya. Kriya deliberately does not reuse `OPENCODE_API_KEY`, another application's credential store or a key pasted into chat. Ember's native API is documented as Responses, so exact translated Chat Completions compatibility still requires a live smoke test. The harness documentation says free-tier chat models are only available from within OpenCode and other harnesses receive HTTP 403 even with a Console API key; it recommends paid models or a Go subscription. This Ember entry is nevertheless present in the Go catalog with zero prices and null monthly-usage metadata. Whether that Go-catalog entry accepts Kriya's authenticated third-party request without confusion with the free-tier restriction is intentionally unclaimed until live smoke evidence exists.

Before an inference request, Kriya retrieves the public catalog without sending the API key, follows no redirect, performs no retry, bounds the response, and validates the exact model entry. Admission fails closed if the model is missing or duplicated, its display/canonical identity or reviewed native-API metadata drifts, any applicable text input/cached-read/output price is nonzero or missing, additional pricing dimensions appear, training is enabled, monthly-quota metadata appears, text modality or endpoint metadata is unsupported, or the catalog evidence becomes stale before preparation or dispatch. The catalog SHA-256 and retrieval timestamp are included in live JSON reports. This is current evidence, not a transactional billing guarantee: provider-side changes after retrieval, undocumented billing behavior, account-level balance fallback and regional enforcement cannot be excluded locally. Kriya does not inspect or modify OpenCode account settings.

Catalog and documentation verified on 2026-12-16 reported:

- context limit 1,048,576 tokens and provider output limit 270,000 tokens;
- input, cached-read and output prices all numeric zero;
- reasoning support and native Responses API;
- no model training on prompts/completions;
- 30-day data retention;
- limited regional availability under Meta policy;
- free-for-a-limited-time availability;
- a provider-side daily/request limit described in model documentation, whose exact remaining quota is not exposed in the public catalog.

These values can change. Runtime catalog validation is required; do not treat this paragraph as standing authorization. The 30-day retention means only explicitly approved public or otherwise disclosable source should be sent. OpenCode Go also documents a workspace **Use balance** fallback after usage limits; Go Teams starts with it enabled. Kriya cannot inspect or modify that setting. Before any live zero-spend use, the owner must verify in OpenCode Console that balance fallback is disabled for the workspace whose key is used. A quota/rate-limit rejection is evidence and must not be retried or routed to paid capacity.

A dry run remains offline and performs neither catalog retrieval nor inference:

```sh
kriya ask \
  --provider opencode-go \
  --model muse-ember-1.1-free \
  --file src/controller.rs \
  --file src/protocol.rs \
  --question 'How does controller termination work?' \
  --dry-run
```

After reviewing the file list and snapshot, an owner-authorized live invocation has this shape:

```sh
kriya ask \
  --provider opencode-go \
  --model muse-ember-1.1-free \
  --file src/controller.rs \
  --file src/protocol.rs \
  --question 'How does controller termination work?' \
  --expect-snapshot <reviewed-lowercase-sha256> \
  --authorize-live \
  --approved-data-class public-kriya-source \
  --max-cost-usd-micros 0
```

The qualified profile supplies the exact route and zero-price rate card; users must not also pass manual prices, an input-token-bound policy, a loopback override, a provider base URL or a different API-key variable. The explicit zero micro-USD ceiling is required. The default resource bounds are a 4,096-token output ceiling, 120-second total timeout and 10-second connection timeout. Lower values may be supplied; values above those application ceilings are rejected. Source, aggregate and serialized-request byte limits remain separate controls. Kriya sends a `kriya/<version>` user agent and an `x-opencode-session` value derived from the reviewed one-shot snapshot digest, as OpenCode requests for coding-agent traffic. It does not send the API key to the catalog endpoint.

For this verified zero-priced route, Kriya does not fabricate tokenizer estimates and does not claim that serialized bytes bound billable tokens. Monetary admission is based on the fresh exact-model zero-price evidence plus the explicit zero-spend ceiling. Input tokens remain unknown before dispatch. Provider-reported usage is still recorded after dispatch. Assessed marginal cost is zero only when the exact requested model identity is returned and the qualified route policy applies; missing or inconsistent usage is preserved as a resource-evidence gap rather than treated as zero resource use. A complete answer with insufficient resource evidence is not a clean compliant success.

No live Ember inference request had been made in this revision: the live request count was zero because `OPENCODE_GO_API_KEY` was unavailable in the development environment. Offline tests do not contact OpenCode.

### Controlled loopback transport tests

The generic manually configured live path remains test-oriented. It requires provider base URL, model, API-key environment variable, total timeout, connection timeout, output-token cap, approved input-token ceiling, input-token upper-bound policy, input and output prices, and maximum authorized spend. The base URL and model may be supplied by `--provider-base-url`/`--model` or `KRIYA_OPENAI_BASE_URL`/`KRIYA_OPENAI_MODEL`; the key is read from `--api-key-env` (default `KRIYA_OPENAI_API_KEY`).

Unqualified externally hosted routes are rejected before dispatch when they rely on `serialized-request-bytes-v1`. A user-supplied zero rate card alone is not provider qualification. The only admissible use of that input-bound policy is a controlled synthetic loopback test under the owner's control. A loopback address alone is not evidence that the service is synthetic or free; explicit `--controlled-loopback-test` admission is required and is rejected for non-loopback routes.

A controlled loopback compatibility invocation has this shape. Use a local test server and dummy credentials only; it proves transport, disclosure and accounting mechanics, not real provider compatibility or usefulness:

```sh
kriya ask \
  --file src/controller.rs \
  --file src/protocol.rs \
  --question 'How does action validation work?' \
  --authorize-live \
  --approved-data-class 'synthetic-loopback-test' \
  --provider-base-url 'http://127.0.0.1:<test-server-port>/v1' \
  --model 'loopback-model' \
  --timeout-ms 30000 \
  --connect-timeout-ms 5000 \
  --max-output-tokens 2048 \
  --approved-max-input-tokens <approved-input-token-ceiling> \
  --input-token-bound-policy serialized-request-bytes-v1 \
  --controlled-loopback-test \
  --max-cost-usd-micros <spending-ceiling> \
  --input-price-usd-micros-per-million-tokens <price> \
  --output-price-usd-micros-per-million-tokens <price>
```

Only non-streaming `POST /chat/completions` for one OpenAI-compatible dialect is implemented. The request contains the model identifier, `max_completion_tokens`, `stream: false`, one system instruction and one user message. It contains no tool schema. Redirects are disabled and the pinned reqwest client is configured with `reqwest::retry::never()`; no automatic retry, fallback model or second attempt exists. HTTPS is required outside loopback. Plain HTTP is accepted only for loopback test servers.

The data that can leave the local environment is limited to the explicit question, the exact bytes of the selected files, their logical paths, file byte counts/digests in message framing, the fixed instruction, model identifier, output cap and non-streaming setting. `--approved-data-class` is a local accountability label; it does not classify data by itself. The user remains responsible for the disclosure decision.

If `--expect-snapshot` is supplied and the newly captured snapshot digest differs, Kriya exits before dispatch. This protects the reviewed-files/transmitted-files correspondence for one command invocation. It is not a general file-monitor or permission system.

## Cost, timeout and cancellation controls

Cost accounting uses integer micro-USD and distinguishes two admission modes. Controlled loopback tests use the test-only `serialized-request-bytes-v1` input-bound policy. The qualified OpenCode Go route instead uses fresh exact-model zero-price catalog evidence and has no pre-dispatch input-token bound. A caller-supplied zero rate card by itself never selects the zero-priced assessment mode.

The report keeps accounting concepts separate: serialized request bytes are exact local framing evidence; estimated input tokens are unavailable (`null`) because no approved tokenizer is bundled; a pre-dispatch token upper bound exists only where a qualified policy establishes one; owner ceilings are authorization rather than evidence about request size; provider context/output limits are provider metadata; provider-reported usage is post-response evidence; zero marginal monetary cost is not zero resource use; unresolved or unknown charge is never zero; and confirmed resource violations are separate from monetary cost.

For controlled loopback admission, Kriya requires the owner-approved input-token ceiling to be at least the computed serialized-byte bound, then reserves a conservative maximum from that bound, the single authorized output-token cap serialized into the request and the supplied input/cached-input/output rates. The reservation and rate card used after the response are carried together from request preparation. If no enforceable upper bound can be established or the reservation exceeds the spending ceiling, admission fails before dispatch.

For qualified OpenCode Go admission, the exact input/cached-read/output rate dimensions validated in the current catalog are all zero. The reservation is exactly zero micro-USD and is admitted only with an explicit zero micro-USD spending ceiling. `cost.reservation` input-token fields are `null`, meaning no defensible pre-dispatch token bound exists; they do not mean zero tokens. The provider context limit is reported as metadata, not converted into a fabricated local token estimate.

For manually priced routes the input rate must be the highest applicable input-side rate for the approved model and route, including any cache-write or other input-class charge. Cached input is a subset of prompt input and reasoning tokens are already included in billed completion tokens. Input subclasses are combined in integer numerator arithmetic and rounded once, so internally consistent usage within the token bounds cannot exceed the reservation merely because cached and uncached fractions were rounded separately.

After a response Kriya independently compares reported prompt tokens with any owner input ceiling and computed input upper bound that exist, completion tokens with the output cap, and assessed cost with the reservation. Violations are machine-readable in `cost.assessment.violations` and are preserved even when another usage measurement is missing or inconsistent. On manually priced routes, missing usage, malformed or inconsistent usage fields, missing pricing, unsupported model identity or arithmetic overflow produce unknown cost rather than zero. On the qualified zero-priced route, assessed marginal monetary cost is zero independent of token usage, but missing, malformed or inconsistent usage remains explicit resource-evidence unknown; unsupported returned-model identity makes cost unknown because the qualification no longer applies. Local timeout or cancellation cannot prove that the provider stopped work or stopped billing, so those outcomes remain unresolved rather than free.

Response parsing separates evidence extraction from answer interpretation. Valid prompt/completion counters, returned-model identity, response identifiers and finish reasons survive unrelated malformed answers whenever they are independently parseable. Malformed optional usage fields mark the usage observation as untrustworthy for monetary pricing without erasing valid top-level counters. A malformed answer therefore cannot conceal a confirmed token-limit violation, while missing or wholly unparseable JSON remains malformed with unknown usage.

The total timeout is a monotonic local deadline around the single request. The connection timeout applies to connection establishment. Ctrl-C requests local cancellation of the outstanding future. No retry or follow-up request is started after timeout or cancellation.

## Exit statuses and outcomes

`kriya ask` uses distinct nonzero statuses for important classes:

- `0`: successful dry run, or a complete textual answer whose usage and cost assessment establish compliance with all resource ceilings;
- `1`: provider/transport/response operational failure, including missing or unexpected returned-model identity, or another internal failure;
- `2`: CLI argument parsing failure;
- `3`: context/disclosure validation failure;
- `4`: authorization, provider configuration, accounting or preflight resource failure;
- `5`: local timeout;
- `6`: local cancellation;
- `7`: the provider interaction completed but accounting is unresolved or incomplete (for example missing, incomplete or inconsistent usage);
- `8`: a confirmed input-token, output-token or spending-limit violation.

The final exit status is derived after provider response parsing and accounting assessment, not from answer availability alone. The machine-readable top-level `status` is operational (`success`, `failed`, `timeout`, `cancelled`, `accounting_unresolved` or `resource_violation` in live mode). `outcome.kind` separately records answer availability or provider failure, `cost.assessment.status` records usage/cost evidence, and `cost.assessment.resource_compliance` records resource compliance. A textual answer can remain available in `outcome.answer` when the operational status is `resource_violation` or `accounting_unresolved`.

A response with `finish_reason: "length"` is reported as truncated rather than a complete answer. Refusals, empty answers, unexpected tool or function calls and unsupported response shapes are typed outcomes. Provider error bodies are not echoed into normal diagnostics. Raw requests and responses are not persisted automatically.

## Reading order

1. [VISION.md](VISION.md) — product objective, boundaries, success and stop conditions.
2. [docs/research.md](docs/research.md) — evidence, negative results, and unresolved hypotheses.
3. [docs/architecture.md](docs/architecture.md) — execution contract and implemented provider boundaries.
4. [docs/memory-architecture.md](docs/memory-architecture.md) — operational, private, personal, and shared knowledge boundaries.
5. [docs/ganesh-integration.md](docs/ganesh-integration.md) — current Ganesh contract and proposed integration.
6. [docs/evaluation.md](docs/evaluation.md) — falsifiable comparison methodology.
7. [docs/roadmap.md](docs/roadmap.md) — milestone gates and the next implementation slices.
8. [docs/decisions/](docs/decisions/) — proposed architecture decision records.

## Research and evaluation philosophy

Kriya distinguishes mechanical verification, offline development evidence, A/A calibration, controlled A/B evidence, held-out validation, production dogfooding, and causal claims. Passing implementation tests does not prove that a behavioral feature improves outcomes. A discretionary policy must be independently enableable, disableable, versioned, measured, reversible, and eligible for retirement.

The owner can now exercise offline deterministic context previews, the controlled synthetic loopback assistant workflow and the offline-qualified OpenCode Go route over explicitly selected files. These modes establish exact source selection, bounded request construction, provider-protocol behavior, resource accounting, sanitized errors, and the absence of shell execution or workspace mutation. Live Ember compatibility, answer usefulness and owner acceptance remain unproven until the dedicated credential is available and the explicitly authorized smoke/product acceptance sequence is completed.

## Licensing and provenance

This repository currently contains the GPLv3 license text in [LICENSE](LICENSE). It is unchanged. Distribution, commercialization, dependency review, fixture redistribution, model artifacts, and the public project name remain owner decisions.

Kriya is intended to be an independently authored Rust implementation. Reuse of ideas from Crush, Ganesh, EpocNote, or published research requires explicit provenance. In particular, EpocNote currently has no detected license file, so its source should not be copied or redistributed until the owner clarifies terms.
