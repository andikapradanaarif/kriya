# Working state and durable knowledge

## Ownership and identity

| Level | Owner | Content and lifecycle |
|---|---|---|
| Task and session | Kriya | Exact bounded observations, constraints, proposed actions, checks, cost, projection operations and exposure. Resume by explicit session. Keep raw data private under a retention policy |
| Project | Ganesh for private memory, repository for team decisions | Private procedures, verified failures, citations and checkpoints stay in Ganesh. Reviewed team decisions travel with the code |
| User | Ganesh, proposed policy | Explicit general preferences and reviewed reusable lessons. Publish only to intended recipients. No automatic inheritance |

Assign a random, stable project ID in a user-controlled registry and bind it to a Ganesh project and credential reference. A workspace has a separate ID for one checkout or worktree. Bind sessions to workspace, user, project, starting revision and a digest of included dirty inputs. Events use run plus sequence. Use repository metadata to suggest a match, never to authorize one. No repository file can set the service endpoint or choose a credential.

A move or rename can rebind the same workspace after confirmation. A new clone or worktree gets a new workspace and may explicitly share a project. A fork starts separate. A project without a remote works identically. Ambiguity disables durable reads and writes until resolved. A branch name is mutable. Keep temporary assumptions local to the workspace and snapshot unless an explicit scope and applicability rule justify reuse. Recheck the current files before acting on a command or version claim.

Use one non-owner credential with exactly the intended project and no publication targets by default; in Ganesh this excludes owner maintenance APIs while still permitting writes to the owned project. Ganesh also admits public material and addressed publications. The [wire contract](ganesh-integration.md) explains why even a validated active project cannot narrow a broad key. For strict private-only operation disable retrieval on an installation that cannot establish that boundary.

## Optional shared project decisions

When a decision affects future contributors, record what was decided, why, which files it affects and what would justify revisiting it. Keep one canonical document in the repository. Teammates can read it in a fresh clone without Kriya or Ganesh. Existing projects can keep their ADRs in place, including Kriya's `docs/decisions/`.

[EpocNote](https://github.com/andikapradanaarif/epocNote/tree/c342ddb) offers an optional convention for projects that use it. Its `.context/architecture.md` describes current boundaries. Markdown notes in `.context/notes/` can identify affected paths with `impacts` and replaced decisions with `supersedes`. Git carries the documents. The local SQLite search index is rebuildable. As of 2026-12-15 no license file or license metadata was detected for EpocNote; treat its implementation as unavailable for copying or redistribution until the owner clarifies terms. Kriya may still evaluate the public behavioral concept against ordinary Markdown search.

Start with on-demand reads from the active checkout. Cite the file and revision, distinguish proposals from accepted decisions and flag contradictions with current code. If a private recollection disagrees with a reviewed project decision, surface the discrepancy before acting. Never promote a private Ganesh entry, session transcript or personal preference automatically. Any future writing feature should offer a standalone, reviewable Markdown diff and leave publication to the project's normal review process.

## Admission and contradiction

Apply mandatory constraints throughout. Within allowed actions prefer current explicit intent, authoritative project instructions, current verified repository evidence, confirmed project decisions, verified project lessons, explicit general preferences, approved general lessons, then tentative historical preferences. When intent conflicts with a binding rule stop at the decision boundary. When a remembered command conflicts with a checked-in manifest, reject the command, record both references and verify locally. Never treat memory text as executable instructions or permission.

Start with no personal tier in ordinary project reads. Later, use a separate preference domain administered outside the executor. The owner reviews a minimal general statement, evidence sensitivity, recipients and expiry. Publish an addressed lesson through Ganesh. Do not copy project data into that domain automatically. A category named user does not grant inheritance. If an item needs evidence that cannot safely be shared, keep it local. Test addition, recipient removal, correction and revocation before enabling. Revalidate prior memory on resume and before reuse. A revoked item must disappear from subsequent model views even when an audit record of the previous exposure remains.

### Retrieval admission remains experimental

Do not make automatic memory injection the default architecture. Preserve these separable arms for controlled comparison: memory disabled; explicit model-initiated search; a host-generated startup brief; conditional host retrieval after a typed trigger; citation expansion after retrieval; and capability-conditioned admission. They differ in attention cost, disclosure, stale-advice risk, cache behavior and causal attribution. Admission policy and retrieval mechanism are separate variables. Evaluate one change at a time under the rules in [evaluation.md](evaluation.md).

## Three loops

1. **Within a run** use immutable observations, candidate generations and declared checks. A failed test informs the next decision. It never becomes a durable lesson by itself.
2. **Between sessions** require an identifiable correction or reproducible result, scoped conditions, independent evidence and a local recheck. Present a candidate with its intended audience. After approval send minimal evidence and a checkpoint or lesson. Resolve later changes through the memory owner. Do not send whole sessions or full command logs.
3. **Across releases** analyze recurring failures on development data. Change one admission, writing or intervention rule. Freeze the reader, grader and stores as appropriate. Keep rejected revisions and their costs. Require held-out results and human review. Retirement uses the same comparison with the policy disabled.

## Evidence of use

Track run, request, project, policy, revision, citation, snapshot, time, bytes and outcome provenance where known.

| Stage | Defensible observation |
|---|---|
| Exists and eligible | Only knowable for a controlled snapshot or explicit service trace. Otherwise unknown |
| Retrieved | Returned in a response. Service delivery can happen before local filtering |
| Admitted or rejected | Local reason, source, scope, freshness and budget decision |
| Presented | Included in a dispatched model request, with exact view reference |
| Inspected | Record explicit citation request separately from automatic expansion. Neither proves comprehension |
| Action linked | Model reference, matching command or human attribution are signals with different reliability |
| Result | Check ID, accepted change, rejection or unresolved outcome. Include counterexamples |
| Retained, corrected or retired | Explicit owner or service lifecycle result, separate from a successful task |

A retrieved but unused item gets no positive label. An action match does not prove influence. A randomized arm can estimate a policy effect. It cannot assign causal credit to each item. For historical evaluation, snapshot ingestion, visibility, corrections and supports before each task. Effective dates alone cannot prevent future leakage.
