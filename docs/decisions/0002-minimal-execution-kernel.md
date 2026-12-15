# 0002 · One serial controller and an isolated executor

**Status:** Proposed
**Date:** 2026-12-15

## Context

Freehand combines multiple treatments, and the [evidence matrix](../research.md) also shows losses on some affordable models. It does not establish that any individual prompt, tool or context mechanism is universally superior. A coding-agent harness still needs a baseline execution contract before memory or assistance experiments can be interpreted.

## Decision

Begin with one serial controller, one general action, one final response, typed stop reasons, independent checks and an append-only operational record. Keep the model outside the authority boundary. Hold the provider, controller and sandbox fixed when changing tool definitions. Run model actions in a disposable isolated workspace and verify a frozen final candidate rather than trusting reported success. See the [execution contract](../architecture.md).

The initial operational record is a versioned JSON-lines journal plus content-addressed immutable artifacts, not SQLite. Define the schemas and replay invariants first, with atomic sealing or quarantine of damaged tails. Adopt SQLite only when relational querying, transactional multi-table invariants or operational evidence justify the dependency.

## Alternatives considered

- **A richer tool framework at the start.** Rejected because it multiplies confounds and implementation cost before the first controlled measurement.
- **Direct host execution.** Rejected for untrusted model actions because accidental or malicious edits can affect the user's repository.
- **SQLite as the first journal.** Deferred because one append-only event stream has simpler crash-ordering semantics; SQLite remains available if relational requirements emerge.
- **Multiple crates or a plugin architecture.** Deferred until independently stable boundaries exist.

## Consequences

The small interface is a baseline, not a winner. The separate controller and disposable workspace cost latency and implementation effort. Checking frozen candidates avoids guessing which shell operations changed files, but adds snapshot and reconstruction complexity. JSONL avoids an early dependency at the cost of building disciplined append, crash-recovery, replay validation and export tooling.

## Revisit when

- Measured failures cluster around edit construction and a paired comparison shows a worthwhile improvement from a helper.
- Journal corruption, query requirements or transactional invariants make the JSONL design inadequate.
- An isolation backend cannot meet the mandatory boundary, in which case live execution stops rather than weakening the boundary.
- A second stable consumer demonstrates duplication that justifies a shared crate or broader abstraction.

Isolation, cancellation, authority and explicit verification remain mandatory for every arm. Edit helpers, advisors and graph schedulers remain deferred.
