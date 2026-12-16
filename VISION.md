# Kriya vision

**Working vision · 2026-12-15 · working name**

Kriya is an independent Rust coding-agent execution harness for one technical user who needs long-running software work completed correctly without paying for unnecessary tokens, waiting unnecessary time, or answering unnecessary interruptions.

The central research question is:

> Can a coding-agent harness learn the minimum necessary amount of intervention for each model and task while improving through verified personal experience?

The product objective is to maximize correct, accepted work completed per unit of monetary cost, elapsed time, and human attention. A faster wrong patch is a loss. A cheaper patch that creates hidden rework is also a loss.

Research guides engineering decisions, experiments test proposed improvements, and real user workflows determine whether those improvements are valuable.

## Product direction

Kriya should support independent model selection, affordable and frontier models, cross-session continuity, reversible working context, explicit execution boundaries, evidence-based verification, optional persistent memory, reproducible evaluation, and measurable improvement through use.

The model controls strategy and attention inside a bounded task envelope. The user retains authority over product intent, significant scope changes, destructive or irreversible actions, important architectural decisions, publication, and spending. Enforcement must not depend on model goodwill or capability.

Start with observation and zero discretionary interventions. Observation records behavior without changing execution. Interventions are optional assistance: test each against no assistance and retain it only where controlled evidence supports it. Version, measure and retire each independently. Required human approvals and runtime constraints are enforcement, not interventions; they apply even to the most capable model.

## Design for intelligence abundance

Models may soon reason better at lower cost and handle much larger inputs. Design Kriya so a model upgrade can simplify the harness while preserving the user's accumulated experience. Keep strategy and attention under model control within the same permissions, budgets and verification obligations.

Distinguish **capacity** (what fits), **utilization** (what the model uses) and **correctness** (what still applies). A larger window can hold both a superseded decision and its replacement. The agent should be able to identify which governs the current checkout, inspect the evidence and explain a conflict.

Within the user's retention and sharing rules, keep original observations recoverable and link derived lessons to their sources, dates and scope. A replacement model should be able to revisit the evidence without inheriting its predecessor's conclusions. Test whether that reduces repeated mistakes, rework and explanations the user has to give again. These are [open research questions](docs/research.md#questions-for-model-upgrades).

## Success criteria

Measure these separately:

- independently checked task success and user acceptance after review;
- provider cost, infrastructure cost, elapsed time, and time-to-recoverable-state;
- human wait, active review minutes, interruptions, post-approval changes, and rework;
- verification coverage, stale or fabricated evidence, unauthorized effects, and safety failures;
- memory retrieval, admission, use, correction, revocation, counterexamples, and harm on unrelated tasks;
- uncertainty, missing evidence, infrastructure failures, and negative results.

A successful early experiment produces a reviewable change set, the evidence for it, outstanding risks and a usage report distinguishing known costs from unknown charges. Explicit session continuation follows in M2. It does not need feature parity with commercial agents.

## Responsibilities

- **Kriya** owns operational execution truth: model interaction, permissions, budgets, cancellation, exact session history, working-context projection, verification obligations, policy execution, and evaluation telemetry.
- **Ganesh** independently owns private persistent memory, retrieval, evidence, temporal applicability, correction, revocation, and explicit publication. Kriya must work with Ganesh absent, and Ganesh must remain independently usable.
- **The repository** owns reviewed shared project decisions. Ordinary Markdown and ADR conventions must remain readable without any product. EpocNote is an optional future indexing experiment, not a required dependency.
- **Crush** remains the daily driver, reference implementation, behavioral evidence archive, and whole-system baseline.

These boundaries prevent duplicate authoritative knowledge stores and keep private experience separate from shared project decisions.

## Explicit non-goals

- Feature-count competition or parity with existing coding agents.
- Team-wide collaboration in the initial execution scope.
- Automatic conversion of private memory into public or shared documentation.
- Unrestricted host execution, hidden network access, or convenience fallbacks that weaken isolation.
- Automatic policy evolution without human review and controlled evidence.
- Treating a transcript, retrieval hit, successful test, or feature activation as verified learning.

## Stop or reconsider conditions

Continue only while the prototype can produce trustworthy comparisons at a sustainable cost. Reconsider the independent Rust implementation if equivalent controlled experiments can be run more cheaply in Crush without changing the estimand. Stop expanding Kriya if the execution boundary cannot be made trustworthy, evaluation cannot separate improvement from noise, ordinary work becomes materially worse without compensating benefit, or memory repeatedly creates more harm than value. In those cases preserve the findings and carry useful mechanisms back to Crush or Ganesh.

## Review order

1. [Evidence and open hypotheses](docs/research.md) and [source inventory](docs/algorithm-inventory.md)
2. [Execution contract](docs/architecture.md), [memory ownership](docs/memory-architecture.md), and [Ganesh wire contract](docs/ganesh-integration.md)
3. [Evaluation plan](docs/evaluation.md) and [implementation roadmap](docs/roadmap.md)
4. Proposed decisions on [independence](docs/decisions/0001-independent-repository.md), [execution](docs/decisions/0002-minimal-execution-kernel.md), and [memory](docs/decisions/0003-ganesh-service-boundary.md)

This repository contains a GPLv3 license text. Distribution terms and public naming remain owner decisions. No live coding agent, real isolated execution, or benchmark result is claimed here.
