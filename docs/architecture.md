# Proposed execution contract

M0 design for review, with the PR #2 offline slice now implemented. Kriya currently has a synchronous scripted controller and counting fake executor; it has no live provider, durable journal, real executor, isolated workspace, or independent candidate execution. The first useful result remains an independently checkable patch from a disposable workspace. The developer can inspect it without granting a model access to a personal checkout.

## Smallest executable design

Use one stable Rust package, one headless binary, one task at a time and one controller that owns mutable state. Keep five responsibilities in ordinary modules. Split further only when two implementations or independent test needs justify it.

| Boundary | Owns | Why separate |
|---|---|---|
| CLI and configuration | Validate task, approved inputs, limits, provider route and output location. Print final structured result and diagnostics separately | Prevent project material from widening authority |
| Run controller | Typed state, budgets, admission, verification obligations, transition ordering | A single place to decide if anything else may happen |
| Provider | Translate a context snapshot and tool definitions into one request, normalize replies, usage, refusals and errors | Preserve model independence and provider-specific call IDs |
| Executor | Create, run, cancel, inspect and dispose of the isolated task environment. Return observations and candidate changes | A model never receives a host process handle |
| Journal and projection | Append exact events, derive the visible history, meter and evaluation export | One source for debugging, continuation and controlled comparisons |

Use serde and serde_json for versioned data. Tokio is justified once the controller must enforce deadlines and cancellation across process or container I/O. Consider clap for the headless CLI. Introduce reqwest only with the first HTTP provider, not for the scripted offline slice. Start with typed errors at boundaries. Add thiserror, tracing or TOML only with a concrete consumer. No framework, dynamic extensions, daemon, message bus or workspace split. A scripted provider and a fake executor are offline test doubles.

| Trade-off | Chosen cost | Why accept it initially |
|---|---|---|
| One package rather than a workspace | Less enforced compile-time separation | Fewer stability promises and less boilerplate while boundaries are still changing |
| One general command rather than typed file tools | More malformed commands and less model ergonomics | Fewer confounding mechanisms and a smaller authority surface |
| JSONL plus artifacts rather than SQLite | Custom append, fsync, validation and export logic | A single writer has simple ordering; no database dependency or schema migration before relational need exists |
| Disposable Linux environment rather than host execution | Runtime startup, file exchange, cleanup complexity and platform dependency | Model commands cannot directly edit the user's checkout |
| Frozen-candidate verification rather than trusting command exits | Snapshot storage and reconstruction cost | Failed or successful commands may both mutate files; evidence must bind to exact bytes |
| Exact private journal rather than only aggregates | Sensitive local data and retention burden | Causal evaluation and recovery need exact ordering, inputs and effects |

Revisit each row when measurements or operational failures show that its simplifying assumption no longer holds.

For M1 propose one JSON-lines event file per run plus immutable artifacts for binary or oversized output. The [commit order](#durable-observations) applies before dispatching real execution actions. The offline tests cover controller transitions and settlement counts. Durable intent, artifact ordering and recovery remain untested.

The implemented PR #2 controller clones the complete in-memory turn history for each provider request, and the scripted provider clones that request again for inspection. This is acceptable for the tiny bounded demo but makes cumulative copying and retention grow quadratically with transcript length. Revisit the representation before long-running live sessions, large observations, durable journaling or derived context projection, or when memory or latency measurements show a cost; do not add shared persistent collections prematurely.

### Provider contract

Keep provider-specific encodings at the adapter boundary. On a model change, rebuild the working view from authorized evidence and recheck current scope, revision and disclosure permissions. Preserve the original observations under the retention policy. A model may reorganize its view without rewriting history, inheriting a previous provider's permissions or making an old check current again.

Input is an ordered list of role-tagged parts, tool schemas, a context reserve, explicit settings and request ID. Output is one of `Action(call_id, exec)`, `Final(text)`, `Refusal`, `Truncated` or a typed failure, with metering and provider finish reason. Keep opaque provider continuation fields when required. Reject unsupported role mappings, partial arguments, duplicate IDs, ambiguous mixed final/action messages and multiple calls atomically. No implicit retry, provider switching or text-to-shell fallback.

The controller accepts a typed request and produces a decision before any effect. Keep the first command schema to a nonempty command string and an optional positive timeout bounded by the remaining task deadline. Fix the working directory and environment in the task definition. Start a fresh shell for each call against the same disposable files. State such as the current process directory does not survive. Return the correlated exit reason, stdout and stderr separately. Preserve bytes locally and make any text decoding loss explicit.

Propose one non-streaming OpenAI-compatible chat dialect, conditional on a wire fixture proving compatibility. Record actual outgoing settings as well as requested settings. A missing sampling field is unknown.

The proposed read-only alpha takes one question and explicitly selected files. Expose no tools and reject action requests. For the later coding workflow, add one isolated execution operation with a command and bounded timeout, observations and a small meter. Generate the tool list from the same definitions used for validation. Test names and references in rendered text. Normal final text requests completion.

## Transitions and obligations

| Current state | Input | Committed result and allowed next step |
|---|---|---|
| Ready | Admitted task, known initial snapshot | Record task and resolved policy; enter Requesting |
| Requesting | Capacity and budget reserved, request intent committed | Dispatch once. Record correlated reply and usage before entering Deciding |
| Deciding | Action | Validate capability, ID, scope and budget. Record allow → Executing, deny → blocked, or approval required → Waiting for approval |
| Executing | Authorized action | Commit intent before dispatch. Settle once with exit reason, capture status and resulting snapshot. Return to Requesting only if still permitted |
| Deciding | Final text | Freeze candidate and enter Checking for those exact inputs |
| Checking | Required checks all passed or none declared | Emit completed with evidence and explicit verification status. Independent grader and user acceptance remain separate |
| Checking | Required check failed, stale or missing a verdict | Record incomplete with reason and evidence unless a run-level stop applies. No automatic repair in baseline |
| Any live state | Cancellation, resource ceiling, invalid protocol, uncertain side effect, lost isolation or failed durable write | Stop admission, cancel in-flight work, reconcile known effects, finalize once if storage permits |
| Waiting for approval | Headless prototype | Return blocked with requested decision, exact scope and current diff. No polling or synthetic consent |

Terminal categories are completed, blocked, incomplete, cancelled, exhausted and infrastructure error. PR #2 implements completed, incomplete, exhausted and infrastructure-error paths. Blocked and cancelled are represented in the type vocabulary but deliberately have no runtime transition yet because the synchronous offline slice has neither an approval channel nor an external cancellation source. Map a refusal, truncated reply or invalid model action to incomplete with a distinct reason and no action dispatch. A missing required approval or unavailable isolation blocks admission. A hard limit ends the run as exhausted. A provider transport failure, malformed executor result or lost isolation is an infrastructure error. A nonzero exit or command timeout with confirmed cleanup may be returned as an observation; uncertain cleanup forbids continuation.

Serialize stop and dispatch decisions. Recheck cancellation, limits and authority immediately before each dispatch, including checks. Once cancellation is observed before terminal commit, stop admission, request cleanup and finalize as cancelled, even during Checking. Record unresolved attempts and cleanup failures separately from the stop reason. A matching late result may supply missing evidence or reconcile a reservation once; it cannot authorize work, replace a settled outcome, change a terminal verdict or produce a second terminal event. Reject duplicate or mismatched responses.

Keep completion vocabulary independent. `model_final` is a request to finish. `controller_terminal` closes admission permanently. `action_settled` accounts for a specific attempt, not necessarily a successful one. `checks_passed` requires at least one declared check and every obligation passing for the frozen candidate. With none declared, completion is **unchecked**. `independently_accepted` requires a separate grader verdict on that candidate. `user_accepted` requires user review. Do not infer acceptance from any earlier event.

**Conservative verification.** Treat every command as potentially mutating, even on failure. Advance the workspace generation after each attempt. Quiesce the worker before freezing; if writers remain or the snapshot is uncertain, stop without a verified result. Reconstruct the exported changes against the pinned initial manifest in an empty workspace. Require an exact match of paths, file bytes and supported mode bits with the frozen candidate before grading. Run each required check once in a fresh isolated copy with pinned environment, working directory, check definition and timeout. Keep the grader and fixtures outside the worker's writable tree. Bind evidence to generation, candidate digest and check configuration. A later edit invalidates it. Never substitute model prose, a shell exit or a stale result. Optional verification suggestions are a separate experiment.

The implemented offline oracle uses the smallest conservative approximation of that rule: the applicable check observation must be produced by the last settled action. Any later general action, including an unsuccessful or timed-out action, invalidates earlier check evidence; a fresh passing check can establish simulated success again. This does not prove that an action mutated anything, does not bind evidence to candidate bytes, and remains explicitly simulated until snapshots, frozen candidates and isolated checks exist.

## Authority and isolation

The proposed macOS development backend uses a pre-existing local container runtime with a pinned, preloaded Linux image. macOS does not run Linux containers natively; the runtime normally starts a Linux virtual machine, so image pull, VM startup, container creation, filesystem copy and cleanup must be measured separately from agent execution time. Do not assume Docker, Podman, Lima or any other runtime is installed, running or authorized. Probe the selected backend and record its identity, version, rootless mode, cgroup limits, network controls and image digest before admitting work.

Scope M1 to explicitly supplied, exportable fixture files. Start from a clean copy, omit Git metadata, personal configuration and host credentials, and expose no host mounts, control socket, network or privileged mode to actions. Bound CPU, memory, processes, disk, output and wall time. Exchange files through a controlled archive or scratch directory rather than the user's checkout. Cancellation must kill and remove only resources carrying the run-unique label, wait for descendants or report them unresolved, and never run broad cleanup commands such as a system-wide prune. If required limits, cleanup or isolation are unavailable, return blocked. Never fall back to the host shell. A container still shares a kernel inside the runtime VM and has residual escape risk. Restrict initial use to controlled fixtures. Native macOS execution is a later problem requiring a separately reviewed sandbox or VM design.

The host alone can contact the selected model endpoint. Treat a hosted request as disclosure of approved task material. Keep credentials outside prompts, child environments, telemetry and errors. Do not expose a Ganesh connection inside the worker. Reject ambiguous file exports, escaping paths, device nodes and links outside the supported fixture format. Extract a change set against the initial manifest, including added, changed and deleted files. Verify that it reconstructs the candidate in an empty copy. Never auto-apply it in M1.

The user grants a bounded task envelope once. Changes in product intent, broader access, destructive host actions, publication or extra spend require a new decision. Unsupported actions remain impossible even if a prompt asks for them. Report what has been tried, current verification, and the minimum choice that unblocks progress. Later approval binds task, proposed operation, scope, snapshot and expiry. Revalidate after any change. Measure wait time and post-approval edits.

## Durable observations

Use a single append writer per run. A versioned event has run ID, monotone sequence, kind, schema version, wall timestamp, elapsed time, correlation ID and typed payload. Enforce unique sequence, call identity and one terminal outcome during validation and replay. Use size limits before executing. Store binary or oversized results as immutable artifacts referenced by digest, byte count and capture status. Separate confidential exact records from safe diagnostic exports. Keep storage outside the repository with user-only permissions, explicit retention and export review. An exact local log can contain private source. Disable collection of unrelated material, HTTP headers and secrets. On suspected secret exposure stop transmission and quarantine the affected content. Report any unavailable evidence explicitly.

Minimum event families are task admitted, model requested/responded, action proposed/decided/started/settled, check started/settled and run ended. Record the initial file manifest, policy digest, prompt/schema versions, provider settings, model ID, input references, tool bytes, output completeness, timing, usage and final change digest. M2 adds projection edits and resumed sessions. M3 adds knowledge delivery and admission. M4 adds monitor eligibility, suppression, intervention and effect references.

**Commit order (single writer, local filesystem).**

1. Create the private run directory and journal exclusively. Sync each new directory entry in its parent. Sync the journal file and then its parent before relying on the new name.
2. Write each artifact completely to an exclusively created unique temporary file in the destination directory. Check length and digest, flush buffers and sync the file. Install atomically without replacing an existing digest name, then sync the containing directory. On an existing name, verify the final regular file's bytes against length and digest and sync file and directory before reuse. A mismatch stops the run; never overwrite it.
3. Only then append the complete referencing event, including its terminating newline. Handle short writes, flush and sync the journal. Commit the authorization and correlated intent this way **before** dispatching a provider request, executor action or check. A start record means intent, not proof of execution. Commit the result and its artifacts before advancing.
4. On any write, installation or sync failure, including disk exhaustion, stop new work, preserve the evidence, request necessary cleanup and report a storage error outside the journal. Do not assume the failing record is absent or that a terminal record can be persisted.

**Recovery.** Preserve the original. Quarantine an unterminated final fragment and inspect only the validated prefix. Reject malformed complete records, interior damage, invalid transitions, sequence gaps, duplicate settlements or terminals, and missing or mismatched artifacts. Never skip damage to continue. Replay is read-only: no dispatch, cleanup, network or retries. An intent without settlement is uncertain even if the crash preceded dispatch. Report it for separate reconciliation; never infer success or automatically resend. A missing terminal means interrupted, not completed. Durable intent cannot guarantee exactly-once execution.

**Limits.** [POSIX rename](https://pubs.opengroup.org/onlinepubs/9799919799/functions/rename.html) gives atomic visibility, not persistence or no-replace semantics. [Linux fsync(2)](https://man7.org/linux/man-pages/man2/fsync.2.html) requires a separate directory sync for the name. [Apple fsync(2)](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/fsync.2.html) distinguishes a host flush from a drive flush request (`F_FULLFSYNC`). Test the actual filesystem's file and directory barriers; block real dispatch if required semantics are unavailable. Target process interruption, not universal power-loss recovery. Inject failures at each boundary in PR #3. Reconsider [SQLite](decisions/0002-minimal-execution-kernel.md) if this protocol cannot remain small and testable.

## Context and resource limits

Keep instructions and tool definitions stable at the front, append new observations and a one-line meter at the tail. Report turn, remaining context, elapsed and remaining budget. Measure meter and schema overhead. Preserve complete tool evidence up to a declared capture ceiling. A hard output overflow terminates the action, marks capture incomplete and blocks claims requiring the missing bytes. It is not a fold. In M1 avoid lossy compaction. Stop before the next request if it cannot fit with output reserve.

M2 derives a view from the journal. Fold only complete contiguous interaction units, preserving call/result pairs and IDs. Protect current intent, authoritative constraints, unsettled actions, active verification and a recent tail. Replace eligible units by range, short factual label, digest and session-bound handle. Model notes are attributed annotations. Reject invalid ranges, stale view versions, cross-session handles and fabricated observations without mutation. Restore from stored bytes at the tail, identifying original revision and observation time. Re-execution is a new action. Render atomically, validate the resulting provider conversation, and revert a rejected projection. Before actual exhaustion mechanically fold the oldest eligible units if safe. If pinned material still cannot fit, checkpoint and stop. A changed checkout on resume requires re-observation and invalidation of affected checks.

Use a monotonic deadline and hard limits on requests, actions, input/output, storage, runtime and authorized spend. Include checks, memory and assistance. Reserve a conservative maximum request cost using a versioned rate card, context bound, output cap and billing rules. Block a capped route without a defensible upper bound. Admit only if settled spend plus outstanding reservations plus the next maximum fits the ceiling. Replace each reservation once with actual charges in integer currency subunits with defined rounding. Separate uncached input, cached reads, cache creation, billed output and separately charged reasoning without double-counting totals. Unknown usage or price is not zero: retain the unresolved reservation, mark cost incomplete and withhold cost claims. Local cancellation cannot guarantee remote billing stops.

## Policy lifecycle

Observation records behavior without changing execution. Discretionary interventions include stall reminders, advisor calls, replanning, optional check suggestions, automatic recall and context assistance. Start with none. Only mandatory enforcement can deny or require an action. Evaluate it first and revalidate before dispatch. No monitor or advisor grants permissions. Stamp the resolved policy, eligible triggers, actual activations and costs. After model or price changes compare against removing each intervention; disable regressions and require new evidence to re-enable. [Evaluation rules](evaluation.md) govern promotion, never removal of enforcement.
