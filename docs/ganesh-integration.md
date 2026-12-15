# Ganesh service contract

Source review against the clean public revision [bf8224c](https://github.com/andikapradanaarif/ganesh/tree/bf8224ca14df666b6dbfd6178bf3d186e4175550) on 2026-12-15. M3 proposal. No client, installation or live service test exists in Kriya M0. Paths below start under Ganesh's `crates/`. Recheck against a clean pinned build before implementation because the inspected branch is active development and its fact-layer code is not freshly certified.

## What the historical gates establish

The [M3 evaluation at 643904b](https://github.com/andikapradanaarif/ganesh/blob/8885799/evaluations/EVALUATION-m3-final.md) reports a deterministic handoff improvement from 2/8 to 8/8. Gemini 3.5 Flash Lite went from 2/8 to 4/8 on the same packet. The four live misses omitted details beyond the compact lesson triggers. Citation resolution passed 6/6. The test of whether citations resolve and the question of whether an agent seeks them have different denominators. Eight examples are insufficient to establish a coding benefit.

On LoCoMo, verbatim-only scored 982/1,540 on non-adversarial questions. Adding consolidated material scored 861/1,540. The full totals were 1,408/1,986 and 1,288/1,986. Reader misses despite a retrieval hit increased from 166 to 309. On LongMemEval-S the respective totals were 63/128 and 36/93, with 35 consolidation errors. Those denominators preclude a clean paired interpretation. The live reader and judge shared a model. Retrieval recall, judged answers and completed software changes need separate metrics.

The [M3 errata](https://github.com/andikapradanaarif/ganesh/blob/8885799/evaluations/EVALUATION-m3-errata.md) bisect a v4 insufficiency regression to a5a2003. [Ganesh #235](https://github.com/andikapradanaarif/ganesh/issues/235) remained open at review. A supported response was possible on a false premise. This is a historical warning, not a rerun on the current branch. Keep a false-premise control and compare brief plus evidence to verbatim evidence alone.

## Access boundary

Start with a manually provisioned, shared, loopback-only service and one database. No direct core dependency. Auth is installed by the host via `X-Ganesh-Key` or Bearer header. Never put keys in URLs, model arguments, logs, fixtures or repository config. Disable redirects and proxy inheritance for this local client. Set connection, response size and total deadlines. Refuse implicit remote endpoints.

In `ganesh-server/src/main.rs`, `Policy::resolve` adds public even without a recognized key. Ownership is the configured project list. Publication is limited to owned projects plus explicit publish targets. A project name cannot contain a comma. The informational caller field has no authority. Search and citation validate an explicit active project before lookup. The implementation of `recipient_project` returns unknown for ambiguous unattributed recipients despite older comments. It does **not** narrow the visibility set. The applicability scope is a different dimension again.

Provision a non-owner key for one project in a trusted local policy. Here non-owner means the key cannot use Ganesh's owner inspection/correction/deletion API; it can still write to projects in its owned-project list. Require an independently verified binding, for example a locally administered policy mapping that proves the key has exactly that project and no publication targets. Do not infer credential breadth from a successful brief or a sample search. Search hits lack a reliable project authorization field. A broad or unverifiable binding disables integration for the run. If public and explicitly shared content are unacceptable, require server-side narrower visibility before enabling reads. Never probe another real project to establish isolation.

Memory-off means zero service calls (including health, feedback and capture) and no previously retrieved material in the working view. On resume, exclude memory-derived content that cannot be revalidated; if it cannot be separated, start a clean view instead. For enabled reads, supply the bound project explicitly wherever supported. Local access does not imply permission to send private evidence to a hosted model.

## First typed calls

Sources are `ganesh-server/src/main.rs` handlers, `ganesh-core/src/types.rs`, `brief.rs` and `store/eligibility.rs`. Field lists describe current JSON. Use header credentials even where legacy key fields exist.

| Endpoint | Request | Response and Kriya handling |
|---|---|---|
| GET /v1/health | No body | status is ok, index_status is indexed or degraded, search_cache has hits and misses. Liveness only |
| POST /v1/brief | project required, optional as_of and scope | project, as_of, checkpoints, lessons, optional truncated. Check echoed project and byte budget. Wrong project can return 403. Treat multiple checkpoints as alternatives |
| POST /v1/search | query required, optional scope, as_of, active_project, caller, top_k (default 3), include_abstained_passages (default false) | status, query, passages, confidence, effective_time and optional diagnostics. Hits include passage_id, revision, citation, article_id, rank, section, text, scope, provenance and time fields. Only admit supported, applicable ok hits by default |
| GET /v1/citations/:token | Path token issued by Ganesh, optional active_project query. No as_of parameter | citation, passage_id, revision, article_id, section, text, source and superseded. Match token and revision to admitted evidence. Missing or unauthorized can both be 404 |
| POST /v1/events/use | revision, project, outcome, optional note | status recorded, revision and outcome. Registered caller, owned recipient and visible revision required. Allowed outcomes are used, helpful, unhelpful and declined. No event ID for safe automatic retries |

Use a real YYYY-MM-DD for explicit as_of. Omission means current time. Search can derive scope from known terms in the query. Send a known applicability scope rather than relying on that inference when relevant. A strict insufficient_context result supplies no usable evidence. Reject conflicting_evidence and ambiguous authority. A diagnostic soft read can include passages despite abstention. Keep it out of the default path. Treat unknown statuses, malformed data and service errors separately from abstention.

**Brief behavior.** The 2,048-byte projection in `build_brief` selects home checkpoints and home or explicitly addressed lessons after eligibility checks. It may shorten fields or shed records. It can include installation, occurred_at, verification_status, revision and citation with checkpoint fields. Normal lessons project use_when and check_locally, omitting the full outcome. Corrections can carry corrected_text and typed_fields_stale. Honor authority_conflict and truncation. An absent item does not imply it never existed.

**Citation behavior.** Opening checks visibility, revocation and support grounding but deliberately has no effective-time horizon. Historical superseded text can still open. Bind requests to a token already returned for this project and snapshot. A citation proves what was said. Recheck current eligibility before using it as advice. Treat audit access and admission separately. Historical trials need time-frozen stores even with as_of. Reads can write delivery telemetry, so use disposable evaluation stores.

Initially the host controls identity and policy. Expose at most search and open operations through one model interface when enabled. Host-generated briefs and conditional expansion are separate experimental arms. Never expose credentials, unrestricted project selection, owner endpoints or an automatic publication action. `ganesh-mcp/src/main.rs` advertises nine tools covering search, facts, explanation, feedback, citation, brief, checkpoint, publication and outcome. REST suffices.

## Writes after the read experiment

Use `ganesh-server/src/tier2api.rs` and the definitions and validation in `ganesh-core/src/tier2/{mod,write}.rs`. Each request uses a stable event_id and project. Scope is optional. These are top-level fields, not a nested envelope.

| POST endpoint | Additional required fields | Optional fields of interest |
|---|---|---|
| /v1/evidence | article_id, title, occurred_at, text | source_type, supersedes, supersede_mode, claim_key |
| /v1/checkpoints | objective, verification_status | occurred_at, completed_work, last_verified_action, blocker, next_step, workspace_rev, supports, supersedes, inline_evidence |
| /v1/lessons | category, use_when, check_locally, what_was_tried, outcome, verification_status | occurred_at, audience, supports, supersedes, claim_key, inline_evidence |

Categories are task, user and environment. Status values are observed, proposed and unverified. There is no wire status named verified. Require Kriya's verification record and owner approval before sending a lesson. The server requires eligible tier-one supports or inline evidence for observed or cross-project claims. It checks home visibility and scope even for supplied optional supports. Send minimal evidence first and use returned revision IDs. Keep audience empty unless explicitly approved.

Follow `ganesh-capture/src/flush.rs` receipt semantics. Accept HTTP 200 only with matching event_id, nonempty revision and status accepted or already_accepted. Record citation and index_status separately. A write may be accepted with degraded indexing. Keep the same event ID and identical content after a lost reply. Distinguish ordering-dependent grounding from invalid content, forbidden project, conflict and retention deletion (410). Never regenerate an ID to force acceptance. Reuse Ganesh capture for durable offline delivery if needed. Do not implement two retry queues. Never retry an ambiguous use report as if it were idempotent.

### Deliberately outside the first client

`ganesh-server/src/factsapi.rs` exposes separate contracts. Recheck the underlying types before any later implementation.

| POST path | Current input and result |
|---|---|
| /v1/facts | FactWriteSpec with idempotency_key, scoped subject, predicate, object, provenance and support data. FactWriteReceipt identifies the fact and claim slot |
| /v1/facts/edges | Owner-only FactEdgeSpec with project, from_fact_id, to_fact_id, edge_type and optional revision. FactEdgeReceipt identifies edge and endpoints |
| /v1/facts/search | query, optional as_of, scope, include_archived, top_k. FactSearchResponse includes facts, time and stale premise alerts |
| /v1/facts/profile | Same query dimensions with max_facts_per_entity in place of top_k. EntityProfileResponse |
| /v1/explain | Fact ID or supported subject, predicate or query selectors with optional time and scope. Explanation JSON |
| /v1/feedback | Tagged ranking or belief request and feedback receipt. Ranking changes tie-breaking. Belief actions require owner authority |
| /v1/facts/archive-stale | as_of, stale_after_days and optional project. Owner maintenance report |

## Capabilities and deployment

The workspace pins ort 2.0.0-rc.10 and ganesh-core depends on it. Startup calls enforce_requirement in embed.rs, rerank.rs and qa_verify.rs. On 2026-12-15 the M0 review recomputed SHA-256 and byte sizes for all three local model-int8.onnx files; they matched the values below and the full digests in evaluations/EVALUATION-m3-final.md.

| Model | Bytes | SHA-256 prefix |
|---|---:|---|
| BGE small English v1.5, 384 dimensions | 34,014,426 | 6c9c6101a956d62d |
| MS MARCO MiniLM | 34,201,341 | c5551b3e44639636 |
| SQuAD 2.0 MiniLM | 33,784,916 | 209727cb5bfa77e9 |

Total 102,000,683 bytes. Disk identity cannot prove a running process loaded the files or that a particular query used all models. For a full-pipeline arm require a clean build record, matching hashes, captured startup model status and all three flags GANESH_REQUIRE_EMBEDDER=1, GANESH_REQUIRE_RERANKER=1 and GANESH_REQUIRE_QA_VERIFIER=1 on that server. Pin retrieval mode and flags, including any wide or soft behavior. Treat unverifiable capability as incomplete for that arm. Ordinary optional reads may fall back to memory-off with a visible reason. Previous startup and RSS samples were single empty-store observations and were not repeated.

Propose a future Ganesh capability response covering API and server versions, readiness, index condition, retrieval mode and each backend's availability and artifact identity. This endpoint is not assumed to exist. Until then pin a compatible build and run consumer contract tests against a disposable policy and database.

Before enabling M3 test two unrelated projects, a deliberately broad fixture key, unknown credentials, implicit public data, publication to one recipient, correction, supersession, revoked access, missing supports, stale checkpoint, brief truncation, conflict, lost write reply and service outage. Confirm a disabled run makes zero requests. Ensure admission decisions never widen access after a failure.

Later managed installation requires consent, authenticated version manifests, verified binaries and model digests, redistribution review per artifact, resumable staging, atomic activation, migration backups and rollback compatibility. Respect OS-specific private state paths. Reuse one existing user service, keep data independent, never stop a shared instance on exit and never delete knowledge on uninstall. Defer remote use, background services and packaging until measured value warrants them.
