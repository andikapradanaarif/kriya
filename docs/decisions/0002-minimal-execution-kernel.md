# 0002 · One serial controller and an isolated executor

**Status:** Proposed
**Date:** 2026-12-15

## Context

[Freehand v2, Tables 7–8](https://arxiv.org/html/2612.02442v2) combines multiple treatments, and the [evidence matrix](../research.md#model-interface-and-execution) also shows losses on some affordable models. It does not establish that any individual prompt, tool or context mechanism is universally superior. A coding-agent harness still needs a baseline execution contract before memory or assistance experiments can be interpreted.

## Decision

Begin with one serial controller, one general action, one final response, typed stop reasons, independent checks and an append-only operational record. Keep the model outside the authority boundary. Hold the provider, controller and sandbox fixed when changing tool definitions. Run model actions in a disposable isolated workspace and verify a frozen final candidate rather than trusting reported success. See the [execution contract](../architecture.md).

Propose a versioned JSON-lines journal plus immutable content-addressed artifacts for the single-writer fixture. Follow the [commit and recovery order](../architecture.md#durable-observations). Test interruptions before admitting real effects. No storage engine can atomically commit an external execution with its local record.

## Alternatives considered

- **A richer tool framework at the start.** Rejected because it multiplies confounds and implementation cost before the first controlled measurement.
- **Direct host execution.** Rejected for untrusted model actions because accidental or malicious edits can affect the user's repository.
- **SQLite as the first journal.** Deferred for an inspectable single stream, not because files are inherently safer. [SQLite transactions](https://www.sqlite.org/atomiccommit.html) can commit related rows together, but external artifacts still need ordered installation. Prefer SQLite if file recovery cannot stay small and testable or transactional queries become necessary.
- **Multiple crates or a plugin architecture.** Deferred until independently stable boundaries exist.

## Consequences

The small interface is a baseline, not a winner. The separate controller and disposable workspace cost latency and implementation effort. Checking frozen candidates avoids guessing which shell operations changed files, but adds snapshot and reconstruction complexity. JSONL avoids an early dependency at the cost of building disciplined append, crash-recovery, replay validation and export tooling.

## Revisit when

- Measured failures cluster around edit construction and a paired comparison shows a worthwhile improvement from a helper.
- Journal corruption, query requirements or transactional invariants make the JSONL design inadequate.
- An isolation backend cannot meet the mandatory boundary, in which case live execution stops rather than weakening the boundary.
- A second stable consumer demonstrates duplication that justifies a shared crate or broader abstraction.

The baseline has zero discretionary interventions. Isolation, permissions, cancellation, resource ceilings, required approvals and declared verification obligations remain mandatory in every arm. An optional verification reminder is not a required check. Evaluate an edit helper against the single action using [comparison A](../evaluation.md#ordered-experiments) before adoption; local validation is pending.
