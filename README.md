# Kriya

Kriya is a proposed Rust coding-agent execution harness for studying a narrow question:

> Can a coding-agent harness learn the minimum necessary amount of intervention for each model and task while improving through verified personal experience?

The product objective is to increase correct, accepted work per unit of money, elapsed time, and human attention. Kriya is not presently a working coding agent. This repository is at the **M0 architecture and evaluation-design stage**.

## Why a new harness

Existing coding agents bundle many decisions into their prompts, tools, context management, verification, memory, and recovery behavior. That makes it difficult to tell which mechanism helped, which merely cost tokens, and which only helps a particular model. Kriya starts from a small execution kernel and treats discretionary assistance as an experiment that must justify itself under controlled comparison.

The design emphasizes:

- explicit execution boundaries and user-controlled autonomy;
- one authoritative operational history and a derived, reversible model-facing context;
- independent verification instead of model claims of completion;
- optional persistent memory rather than a mandatory memory subsystem;
- evidence about cost, latency, acceptance, rework, and attention—not only benchmark pass rate;
- retirement of interventions that stop providing measurable value.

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

There is no Cargo project, executable, model integration, benchmark result, or release in this repository yet. The initial documentation establishes the design baseline and review process. Proposed behavior is labeled as such throughout the documents.

Start reading in this order:

1. [VISION.md](VISION.md) — product objective, boundaries, success and stop conditions.
2. [docs/research.md](docs/research.md) — evidence, negative results, and unresolved hypotheses.
3. [docs/architecture.md](docs/architecture.md) — proposed execution contract.
4. [docs/memory-architecture.md](docs/memory-architecture.md) — operational, private, personal, and shared knowledge boundaries.
5. [docs/ganesh-integration.md](docs/ganesh-integration.md) — current Ganesh contract and proposed integration.
6. [docs/evaluation.md](docs/evaluation.md) — falsifiable comparison methodology.
7. [docs/roadmap.md](docs/roadmap.md) — milestone gates and the first implementation slices.
8. [docs/decisions/](docs/decisions/) — proposed architecture decision records.

## Research and evaluation philosophy

Kriya distinguishes mechanical verification, offline development evidence, A/A calibration, controlled A/B evidence, held-out validation, production dogfooding, and causal claims. Passing implementation tests does not prove that a behavioral feature improves outcomes. A discretionary policy must be independently enableable, disableable, versioned, measured, reversible, and eligible for retirement.

The first implementation goal is deliberately modest: an offline, scripted, verifiable execution loop that can produce a reviewable change set from a disposable fixture with Ganesh absent. Live model use, persistent memory, adaptive assistance, and paid evaluation all require later explicit authorization.

## Licensing and provenance

This repository currently contains the GPLv3 license text in [LICENSE](LICENSE). It is unchanged by the M0 design. Distribution, commercialization, dependency review, fixture redistribution, model artifacts, and the public project name remain owner decisions.

Kriya is intended to be an independently authored Rust implementation. Reuse of ideas from Crush, Ganesh, EpocNote, or published research requires explicit provenance. In particular, EpocNote currently has no detected license file, so its source should not be copied or redistributed until the owner clarifies terms.
