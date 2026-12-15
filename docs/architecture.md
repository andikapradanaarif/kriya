# Proposed execution contract

M0 design for review. Kriya has no runtime yet. The first useful result is an independently checkable patch from a disposable workspace. The developer can inspect it without granting a model access to a personal checkout.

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

The authoritative journal is an append-only operational record, not a particular database technology. For M1 prefer one JSON-lines event file per run plus immutable content-addressed artifacts for binary or oversized output. This is simpler to inspect and avoids a database schema before there are concurrent readers or indexed queries. The commit rule is strict: write artifacts through unique temporary names, fsync file content and the containing directory before atomic rename, append the complete event, flush and fsync it before dispatching the effect it authorizes, and validate sequence and terminal uniqueness during replay. A torn trailing frame is quarantined; a complete intent without a settlement remains uncertain rather than being retried automatically. SQLite becomes justified when Kriya needs concurrent sessions, relational invariants across readers, indexed retention, or frequent operational queries. Do not store large binary output inline in either representation.

### Provider contract

Input is an ordered list of role-tagged parts, tool schemas, a context reserve, explicit settings and request ID. Output is one of `Action(call_id, exec)`, `Final(text)`, `Refusal`, `Truncated` or a typed failure, with metering and provider finish reason. Keep opaque provider continuation fields when required. Reject unsupported role mappings, partial arguments, duplicate IDs, ambiguous mixed final/action messages and multiple calls atomically. No implicit retry, provider switching or text-to-shell fallback.

The controller accepts a typed request and produces a decision before any effect. Keep the first command schema to a nonempty command string and an optional positive timeout bounded by the remaining task deadline. Fix the working directory and environment in the task definition. Start a fresh shell for each call against the same disposable files. State such as the current process directory does not survive. Return the correlated exit reason, stdout and stderr separately. Preserve bytes locally and make any text decoding loss explicit.

Propose one non-streaming OpenAI-compatible chat tool-call dialect to match the existing evaluation route, conditional on a wire fixture proving compatibility. Record actual outgoing settings as well as requested settings. A missing sampling field is unknown. The first model sees a descriptive prompt, user goal, applicable instructions, one execution operation with command and bounded timeout, observations and a small meter. The tool executes inside the isolated environment. Normal final text requests completion. The tool list is generated from the same definitions used for validation. Test names and references in rendered text.

## Transitions and obligations

| Current state | Input | Committed result and allowed next step |
|---|---|---|
| Ready | Admitted task, known initial snapshot | Record task and resolved policy, build request |
| Requesting | Capacity and budget reserved, request recorded | Record reply and usage before accepting action or final |
| Deciding | Action | Validate capability, ID, scope and remaining budget. Record allow, denial or required user decision before execution |
| Executing | Authorized action | Record start, then one terminal observation with exit reason, outputs and new snapshot. Return to requesting only if still permitted |
| Deciding | Final text | Freeze candidate. Check declared obligations for those exact inputs |
| Checking | Required checks all passed or none declared | Emit completed with evidence and explicit verification status. Independent grader and user acceptance remain separate |
| Checking | Required check failed, cancelled, stale or unavailable | Record incomplete with reason and evidence. No automatic repair in baseline |
| Any live state | Cancellation, resource ceiling, invalid protocol, uncertain side effect, lost isolation or failed durable write | Stop admission, cancel in-flight work, reconcile known effects, finalize once if storage permits |
| Waiting for approval | Headless prototype | Return blocked with requested decision, exact scope and current diff. No polling or synthetic consent |

Terminal categories are completed, blocked, incomplete, cancelled, exhausted and infrastructure error. Keep refusal, invalid arguments, model timeout, command timeout, check failure and setup failure distinct as reasons. A nonzero tool exit can be an observation useful to the next turn. A timeout with uncertain cleanup cannot. Stop admission immediately on cancellation. A late result may settle spend or evidence but cannot reopen a terminal run. A completed run with no declared checks says **unchecked**. It is never counted as a verified success by itself.

Keep completion vocabulary independent. `model_final` means the model stopped. `controller_terminal` means the run finalized normally or abnormally. `action_settled` means one execution attempt returned or was accounted for. `checks_passed` means declared checks passed for a frozen candidate. `independently_accepted` means an external evaluator accepted that exact candidate. `user_accepted` means the user accepted the change after review. These are separate events; none implies another.

**Conservative verification.** Treat every general execution as potentially mutating, including commands that exit unsuccessfully. Update a workspace generation after each attempt. In M1 run each required check once from a fresh copy of the frozen final candidate with pinned environment, working directory, check definition and timeout. Keep the grader and its fixtures outside the worker's writable tree. Key evidence by snapshot digest and check configuration. Any further edit invalidates the applicable evidence. Never satisfy a mandatory check using a model's prose, an arbitrary shell exit or a stale background result. Extra verification prompts are a separate experiment.

## Authority and isolation

The proposed macOS development backend uses a pre-existing local container runtime with a pinned, preloaded Linux image. macOS does not run Linux containers natively; the runtime normally starts a Linux virtual machine, so image pull, VM startup, container creation, filesystem copy and cleanup must be measured separately from agent execution time. Do not assume Docker, Podman, Lima or any other runtime is installed, running or authorized. Probe the selected backend and record its identity, version, rootless mode, cgroup limits, network controls and image digest before admitting work.

Scope M1 to explicitly supplied, exportable fixture files. Start from a clean copy, omit Git metadata, personal configuration and host credentials, and expose no host mounts, control socket, network or privileged mode to actions. Bound CPU, memory, processes, disk, output and wall time. Exchange files through a controlled archive or scratch directory rather than the user's checkout. Cancellation must kill and remove only resources carrying the run-unique label, wait for descendants or report them unresolved, and never run broad cleanup commands such as a system-wide prune. If required limits, cleanup or isolation are unavailable, return blocked. Never fall back to the host shell. A container still shares a kernel inside the runtime VM and has residual escape risk. Restrict initial use to controlled fixtures. Native macOS execution is a later problem requiring a separately reviewed sandbox or VM design.

The host alone can contact the selected model endpoint. Treat a hosted request as disclosure of approved task material. Keep credentials outside prompts, child environments, telemetry and errors. Do not expose a Ganesh connection inside the worker. Reject ambiguous file exports, escaping paths, device nodes and links outside the supported fixture format. Extract a change set against the initial manifest, including added, changed and deleted files. Verify that it reconstructs the candidate in an empty copy. Never auto-apply it in M1.

The user grants a bounded task envelope once. Changes in product intent, broader access, destructive host actions, publication or extra spend require a new decision. Unsupported actions remain impossible even if a prompt asks for them. Report what has been tried, current verification, and the minimum choice that unblocks progress. Later approval binds task, proposed operation, scope, snapshot and expiry. Revalidate after any change. Measure wait time and post-approval edits.

## Durable observations

Use a single append writer per run. A versioned event has run ID, monotone sequence, kind, schema version, wall timestamp, elapsed time, correlation ID and typed payload. Enforce unique sequence, call identity and one terminal outcome during validation and replay. Use size limits before executing. Store binary or oversized results as immutable artifacts referenced by digest, byte count and capture status. Separate confidential exact records from safe diagnostic exports. Keep storage outside the repository with user-only permissions, explicit retention and export review. An exact local log can contain private source. Disable collection of unrelated material, HTTP headers and secrets. On suspected secret exposure stop transmission and quarantine the affected content. Report any unavailable evidence explicitly.

Minimum event families are task admitted, model requested/responded, action proposed/decided/started/settled, check started/settled and run ended. Record the initial file manifest, policy digest, prompt/schema versions, provider settings, model ID, input references, tool bytes, output completeness, timing, usage and final change digest. M2 adds projection edits and resumed sessions. M3 adds knowledge delivery and admission. M4 adds monitor eligibility, suppression, intervention and effect references.

Persist intent before a call and its result before the next request. A crash after dispatch leaves an uncertain action. On recovery render the last durable state, label unsettled calls, reconcile the environment if possible and never resend them automatically. Durable intents do not guarantee exactly-once execution. If storage fails, stop effects and return an error externally even when the terminal record cannot be written. Replay reconstructs controller state from recorded facts without tools or model calls. A new policy outcome requires a new execution.

The M1 file-based representation trades simple inspection and fewer dependencies for the need to implement careful append, fsync, recovery and validation logic. That logic is small and directly testable with injected crashes. It is not a general concurrent database. If those tests become contorted or concurrent operational access arrives, adopt SQLite deliberately rather than layering database behavior onto files.

## Context and resource limits

Keep instructions and tool definitions stable at the front, append new observations and a one-line meter at the tail. Report turn, remaining context, elapsed and remaining budget. Measure meter and schema overhead. Preserve complete tool evidence up to a declared capture ceiling. A hard output overflow terminates the action, marks capture incomplete and blocks claims requiring the missing bytes. It is not a fold. In M1 avoid lossy compaction. Stop before the next request if it cannot fit with output reserve.

M2 derives a view from the journal. Fold only complete contiguous interaction units, preserving call/result pairs and IDs. Protect current intent, authoritative constraints, unsettled actions, active verification and a recent tail. Replace eligible units by range, short factual label, digest and session-bound handle. Model notes are attributed annotations. Reject invalid ranges, stale view versions, cross-session handles and fabricated observations without mutation. Restore from stored bytes at the tail, identifying original revision and observation time. Re-execution is a new action. Render atomically, validate the resulting provider conversation, and revert a rejected projection. Before actual exhaustion mechanically fold the oldest eligible units if safe. If pinned material still cannot fit, checkpoint and stop. A changed checkout on resume requires re-observation and invalidation of affected checks.

Use a monotonic deadline and hard limits on requests, actions, input/output, storage, runtime and authorized spend. Include checks, memory and assistance in accounting. Reserve a conservative maximum request cost using a versioned rate card, context bound, output cap and billing rules. If a strict monetary cap cannot be enforced with the available data, block that route. Settle from provider usage in integer currency subunits with defined rounding. Separate uncached input, cached reads, cache creation, billed output and any separately charged reasoning without double-counting totals. Preserve unknown fields as unknown. Keep uncertain charges reserved. A local cancellation cannot guarantee remote billing stops.

## Policy lifecycle

Observation reads events and emits metrics without changing requests. Assistance may propose one extra action under a named policy and budget. Enforcement alone can deny or require an action. Evaluate hard constraints first, then optional proposals, then revalidate before dispatch. No monitor or advisor can grant permissions. Stamp the resolved policy and all intervention costs. Start with zero interventions. After a model or price change compare against removal, disable on regressions and require new evidence to re-enable. [Evaluation rules](evaluation.md) govern promotion.
