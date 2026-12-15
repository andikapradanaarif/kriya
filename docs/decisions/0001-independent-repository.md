# 0001 · Keep a separate, bounded prototype

**Status:** Proposed
**Date:** 2026-12-15

## Context

Kriya already exists at 4aec56b on main with an origin remote and a [GPLv3 license text](../../LICENSE). No initialization or license replacement is part of this decision. Kriya remains a working name. The existing remote says nothing about package or trademark availability.

Crush remains the cheaper place to ship one incremental improvement because it already has the Go implementation, evaluator, feature surface and daily-use workflow. It is also a large modified system in which model, provider, tools, prompts, memory and evaluation instrumentation move together. That coupling makes clean causal comparisons expensive.

## Decision

Use Kriya as a small independent Rust prototype for controlling which behavior is present, measuring all calls and making the execution boundary explicit. Continue using Crush for daily work. The repository and license remain as-is until the owner separately decides distribution and commercialization intent.

## Alternatives considered

- **Continue in Crush.** Lower implementation cost, but greater confounding, migration cost for experiments and risk that harness-specific behavior becomes inseparable from daily-driver compatibility.
- **Create a full replacement immediately.** Rejected. It duplicates too much mature functionality before the central hypothesis is tested.
- **Depend directly on Ganesh or reuse existing agent frameworks.** Rejected for the initial kernel because it obscures the execution boundary and adds dependencies before a demonstrated need.

## Consequences

The project pays for a second provider adapter, executor and evaluation adapter. In exchange, experiments can start from fewer moving parts and the memory-off baseline is meaningful. Maintaining two harnesses is a recurring cost, not a one-time cost.

## Provenance before reuse

- Crush's [local revision license](https://github.com/andikapradanaarif/crush/blob/33a1f7b15/LICENSE.md) contains FSL-1.1-MIT terms including competing-use limits and a version-relative future license, plus a separate MIT notice. Check the specific version, origin and contribution rights. See the [FSL text](https://fsl.software/FSL-1.1-MIT.template.md).
- Ganesh's LICENSE and workspace declare [Elastic License 2.0](https://www.elastic.co/licensing/elastic-license). Review managed service, notices, modifications and any redistribution separately. An HTTP boundary does not settle these questions.
- EpocNote had no detected license file or license metadata on 2026-12-15. Do not copy or redistribute its implementation until the owner clarifies terms.
- Keep the existing [GPLv3 text](https://www.gnu.org/licenses/gpl-3.0.en.html) unchanged. Ask the owner about distribution and commercialization before deciding licensing intent. Do not infer a relicensing grant or an “or later” choice.

Author code, prompts, tests and fixtures independently from behavior and published methods. For every proposed import record source, version, author, license, permission, modifications and notice obligations. Include dependencies, binaries, evaluation material, model weights and tokenizers. Translation alone does not establish permission. Review external distribution separately with qualified advice where needed.

## Revisit when

- The [post-kernel memory-off baseline](../roadmap.md) shows no path to controlled comparisons unattainable in Crush.
- Comparable experiments can be done more cheaply in Crush without changing the estimand.
- Maintenance of a second harness exceeds the value of its isolation and measurement control.
- Distribution, commercialization or licensing intent is decided by the owner.
