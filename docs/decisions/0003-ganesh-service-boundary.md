# 0003 · Optional Ganesh over local REST

**Status:** Proposed
**Date:** 2026-12-15

## Context

Kriya owns exact run history. Ganesh owns private durable memory, retrieval, permissions, evidence and lifecycle. The repository remains authoritative for [reviewed team decisions](../memory-architecture.md#optional-shared-project-decisions). Ganesh carries local ONNX inference dependencies and an independently evolving data model. Kriya must operate with memory absent.

## Decision

Start disconnected. After the execution kernel and reversible working context exist, connect optionally to one separately managed user-local Ganesh service through a small typed HTTP client. Use one logically partitioned database and a narrow project binding. Never link `ganesh-core` by default. See the [integration contract](../ganesh-integration.md).

## Alternatives considered

- **Direct core linkage.** Rejected because it pulls inference dependencies into the harness and couples release and failure modes.
- **A second embedded semantic store in Kriya.** Rejected because it creates competing correction, revocation and lifecycle paths.
- **Separate service instances per project.** Rejected initially because they duplicate runtime state; logical partitioning and credentials should be tested first.
- **Managed installation by Kriya.** Deferred until memory demonstrates measurable value; memory-off operation remains mandatory.

## Consequences

Kriya accepts HTTP failures, explicit version compatibility, credential provisioning and degraded-mode behavior. In exchange, Ganesh remains independently useful, Kriya remains small, and memory absence is a clean baseline. A multi-project credential may still be broader than the current task requires, so credential breadth must be measured and reviewed rather than assumed safe.

## Revisit when

- Another consumer demonstrates actual client duplication sufficient to justify a shared protocol crate.
- Policy cannot express required project or personal-data isolation in one service.
- Memory produces measurable benefit and a managed installation lifecycle becomes worth owning.
- Evidence shows retrieval or capture harms outweigh the benefit, in which case the integration is removed rather than made mandatory.
