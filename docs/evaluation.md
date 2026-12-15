# Evaluation before promotion

Draft protocol, 2026-12-15. No preregistration, permission to spend, model run or Kriya outcome exists. The first slice tests scripted transitions and oracle decisions, not task execution. Independent grading of executed candidates follows in M1.

## Anchor and independent accounting check

The [Crush Nov 21 record](https://github.com/andikapradanaarif/crush/blob/33a1f7b15/docs/milestones/2026-11-21-exp-krep-aa-calibration.md) describes identical implementations on 29 TB2.1 development tasks, eight repetitions per arm, opencode-go/deepseek-v4.1-flash. The M0 review independently reaggregated [the final CSV linked from #397](https://gist.github.com/andikapradanaarif/3cc5c722a0f6de9f7dc511b5cd96fd8b/02f815acab1635a729b590b72fcbb92c43b90970) on 2026-12-15. SHA-256 of the decoded CSV bytes was `e28502ff02664920009b6581c138d35af3618f59d985cd5592297302fbaa897d`. This was an arithmetic check of trial counts and pass rates, not an independent reproduction of the experiment.

| Final ledger | Control | Treatment |
|---|---:|---:|
| Unique task × arm × run_index | 232 | 232 |
| Requeued cells | 15 | 12 |
| Pass / fail / error | 131 / 80 / 21 | 125 / 91 / 16 |
| Outcome passes divided by scheduled | 56.47% | 53.88% |
| Reward passes divided by score-eligible | 62.09% | 57.87% |
| Equal mean of task pass fractions | 59.83% | 56.08% |

Reproduce by asserting unique keys, filtering score_eligible True for the last two rows, averaging reward within each task and arm, then averaging 29 task means for the last row. Of 464 trials, 458 have a reward and 427 are eligible (92.03%). All 37 errors are excluded by the historical scoring rule, including three with reward 1. The 28 agent timeouts and nine nonzero exits should remain visible. The scheduled difference is −2.59 pp, task-equal −3.76 pp. The separate −2.96 pp in the report is not the task-equal difference.

Only the arithmetic above was independently checked. The reported 3.81–4.06 pp expected spread and roughly 13.5% detectable token reduction are historical design estimates. The record satisfies the infrastructure criterion and misses the 3 pp dispersion target. The A/A binary was baa8bdf3af. The N1a and L6 manifests still specify c153a99463. Do not adopt those margins, rate cards, spending authority or pins. New comparisons require new records.

## Reuse the Go evaluator selectively

Use Harbor as an external task runner and verifier when available. Keep the repository unchanged. Start with a Kriya-owned adapter and an isolated evaluator checkout or scratch copy for any generated results. The existing Python adapter uploads a Crush binary and configuration, then expects Crush-specific artifacts. Do not impersonate it. For a live integration run the host controller **outside** the task container. An external Harbor adapter must pass action I/O to the existing environment, with equivalent restrictions and a protected scorer. Prove this boundary first. Avoid nested privileged execution.

[Crush ingest](https://github.com/andikapradanaarif/crush/blob/33a1f7b15/internal/eval/ingest.go) and [record types](https://github.com/andikapradanaarif/crush/blob/33a1f7b15/internal/eval/types.go) support an arm with foreign_agent.name and foreign_agent.model. Trial agent identity comes from config.json or the result fallback. Ingest checks the reported name and model, imports verifier outcome, execution time and agent_result fields n_input_tokens, n_cache_tokens, n_output_tokens and cost_usd. Preserve reward, exception, executed, score eligibility and requeue eligibility separately.

**Limits.** Declared model spelling cannot prove route, reasoning or sampling parity. Ingest stamps the manifest harness revision into Env.CrushSHA, even for foreign records. Cache creation and Kriya policy activations are absent from the foreign mapping. Missing counts can become zeros. Keep a separate versioned Kriya record with actual binary and image digests, model settings, raw provider usage classes, cost basis, task input hash and mechanism events. Join on experiment, invocation, task, arm, run index and Harbor trial ID. Reject collisions and incomplete joins. Compare calculated prices against the original records before using cost gates. Keep native Crush session, prompt-prefix and database-dependent metrics out of the cross-agent comparison.

First test synthetic success, failed check, timeout with reward, missing usage, missing/wrong model, duplicate key and an explicit requeue. Compare expected rows to Go ingestion. No silent reassignment of trial indices. If the existing comparator cannot express a metric, compute that metric from the joined records. Keep Go ingestion and verifier outcomes as a cross-check. This is a source-based feasibility judgment. No end-to-end adapter has been tested.

## Protocol to freeze before live results

1. Write a dated manifest with hypothesis, comparison, estimand, thresholds, exclusions, retry rule, family of tests, sample size, stopping rule, budget ceiling and decision maker. Pin runner, task and scorer hashes, environment image, harness source and binary, prompt and tool schemas, policy, model version, route, reasoning, sampling, timeouts, context, prices and memory snapshot. Verify wire settings with a sanitized record. A model alias alone is insufficient.
2. Separate developer fixtures, calibration, frozen development, sealed transfer and prospective personal tasks. Exclude related task families and solution derivatives across splits. Keep labels, hidden checks and future patches out of model and memory inputs. A revealed holdout becomes development material. Changes after observation require a dated amendment and fresh confirmatory evaluation.
3. Randomize paired arm order within task and repetition blocks. Interleave over time, record concurrency, cache warmth and provider drift. Match tool capabilities except the named treatment. When comparing Crush, enumerate all unavoidable differences and report it as a whole-system reference.
4. Give every cell a fresh environment and independent memory snapshot including caches, audit state and prior captures. Seed both arms before applying the treatment. Verify starting digests, eligible opportunities and exposure. No learning within a frozen read comparison. Use no-op and deliberately wrong-scope controls on synthetic data.
5. Classify setup and infrastructure interruptions independently of scores. Retain every attempt, charge and original outcome. Replace only preregistered infrastructure failures under the same cell key and a new attempt ID with a fixed retry cap. Exhaustion, ordinary failed checks and invalid model actions count as unsuccessful for the product endpoint. Do not drop harder runs merely because they cost more. Report historical-compatible scoring separately.
6. Publish the complete roster, activation counts, exclusions by arm, missing fields, task-level wins and losses, intervals and adverse cases. Any scope leak, unauthorized effect, fabricated verification or lost required evidence blocks promotion. Missing score cells without a registered resolution, scoring drift, absent treatment activation or missing primary cost data prevent the corresponding claim.

## Estimands and decisions

For each task compute the mean success over planned repetitions, then average tasks equally. Show both all-scheduled performance and eligible-only sensitivity. Keep unresolved infrastructure cells visible with best/worst bounds. Report new wins and new losses on matched trials. Give memory-irrelevant and easy preservation tasks their own harm estimates. For real work report explicit acceptance after a fixed review window, reversals, rework and unknown outcomes separately. Passing the benchmark and satisfying the user are different observations.

Cost per success is mean spend per assigned task divided by mean success probability, using identical task weights and including failed attempts, retries and auxiliary models. With zero successes report undefined and total spend. Report provider charges and consistently repriced costs separately. Show token classes, time-to-done distribution including censored timeouts, cache behavior, meter overhead, tool and model calls, retrieval latency, checks, human wait, active review minutes, interventions, post-confirmation revisions and repeated mistakes. For context work report byte-exact restoration, invalidation correctness, stale-handle rejection and hard-fallback counts separately from task success. State the denominator of every rate.

Compute paired task differences. For a fixed development roster resample repeat blocks within each task, keeping arms paired where the design pairs them. For transfer resample independent tasks or repository families as clusters, carrying repetitions together. Report 95% intervals and sensitivity to influential tasks. Recompute ratios inside each draw. One pair per independent binary task permits an exact paired test. Repeated trials never multiply the independent task count. Predeclare one primary contrast, adjust families of confirmatory tests and restrict subgroup claims to planned interactions.

A/A estimates dispersion, variance components and expected spend. Size a new comparison by simulation under a declared effect and budget, targeting at least 80% power at a 5% false-positive level. Include task heterogeneity and realistic attrition. The owner chooses the largest acceptable quality loss and minimum useful saving **before** treatment data. Statistical noise cannot define acceptable product harm. If unaffordable, report a screen or stop.

- **Efficiency** requires the lower confidence bound on success difference above the negative quality margin and the upper bound on cost-per-success ratio below one minus the minimum saving. Attention and regression guardrails must also pass.
- **Capability** requires the lower bound above a prespecified useful gain at matched spend, with a viable equal-budget retry baseline. An oracle pass-at-k ceiling is not a deployable selector.
- **Inconclusive** means keep the simpler default and report the uncertainty. Disable regressing discretionary policies. Replicate a selected development win on sealed data before promotion. Re-test against disabling the intervention after upgrades. Hold enforcement fixed in every arm; failure of a mandatory constraint stops the run, not the constraint.

## Ordered experiments

The baseline records observations without changing execution. Score independent acceptance against the exact candidate, not a model final, an unchecked completion or even a passing declared check. Record user acceptance separately. B–E are comparisons **within** the named milestones, not prerequisites that can only start after those milestones close.

| When | Isolated contrast and prediction | How the hypothesis could fail |
|---|---|---|
| M1 offline | Scripted action and final, deterministic fixture oracle, memory off. A deliberately broken variant must fail | Grader accepts a wrong patch, a stale check, missing events or a fake treatment |
| Post-M1 authorized calibration | Same build in both arms on a new TB2.1 development registration, matched affordable route, then estimate feasible repetitions | Missing accounting, ceiling/floor, asymmetric failures or insufficient power at the ceiling |
| A after calibration | A0 exec vs A1 exec plus bounded edit only. Predict fewer failed edits on the affordable model at non-inferior quality | No edit uptake, extra schema cost, task regressions. Test richer A2 only after diagnosing specific failures. A3 Crush is a separate benchmark |
| B in M2 | Hold reversible renderer fixed and compare automatic vs model-triggered folds on pressure tasks. Include short controls. Later compare a summary arm and broader model-managed view | No pressure, restoration failures, prefix rebuild cost or quality loss. Count hard fallbacks by arm |
| C in M3 | First C0 off vs C1 on demand on handoff and unrelated tasks. Then compare C2 brief, C3 conditional recall and C4 same trigger plus evidence. Isolate just expansion before changing triggers | Missing outcomes despite brief, irrelevant retrieval, incorrect referent, stale advice, or no net savings |
| D in M4 | Identical observation rules, zero advice vs one verification suggestion, then stall advice or advisor in separate tests | Additional calls explain gain, unsolicited prompts harm already successful tasks or trigger is too rare |
| E in M5 | Compare frozen memory to accumulating reviewed items, then same-source summaries vs checked procedures, then one changed writing policy | No recurrent opportunities, new harms, time leakage or gains vanish on unseen tasks |

The compact and structured profiles in the handover are useful later system comparisons. Turning on memory, verification and new tools together would obscure the first causal question. Keep TB4 separate until reproducible, use LoopsBench for retained obligations, and use original or authorized personal replays. Do not repurpose frozen fixtures as training data.

## Learning through use

At each cutoff freeze eligible pre-cutoff captures by both occurrence and settlement time. Exclude all test IDs and relatives regardless of timestamps. Build one cumulative store and one frozen control. On the same new chronological task block run both under an unchanged model and policy. Compare mean paired difference over time, with clustered uncertainty, coverage, retirement and acquisition cost. Compare a static anchor roster only as a diagnostic if it remains hidden throughout. Repeatedly inspecting it invalidates transfer claims. Freeze a final untouched future block. A positive slope requires replication, guardrails and a predeclared meaningful improvement. If opportunities do not recur, report that limitation. Never select the best observed round.
