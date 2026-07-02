# Simulation Scope

The V1 proving environment is a deterministic grid-world simulation. Its purpose is to test kernel behavior, event design, replay, task assignment, worker constraints, and failure handling.

The simulation is intentionally limited. It is not the product and should not define the long-term domain of the project.

WP01 introduces the first deterministic Rust world-state skeleton for this environment: typed identifiers, ticks, positions, quantities, workers, resource nodes, storage, direct worker actions, and a pure reducer. It does not yet implement event sourcing, replay logs, schedulers, or planners.

WP04 adds the first deterministic scenario, `mining-bootstrap`. It uses fixed IDs, fixed positions, fixed quantities, and a fixed worker action sequence to prove end-to-end traceability through objective, decision, task, assignment, action events, state transition, and replay.

WP05 adds `worker-failure`, a deterministic local failure and recovery scenario. It injects a worker failure, records a rejected action while disabled, records repair, resumes work, and verifies replay of the full event stream.

WP06 adds `policy-gate`, a deterministic policy validation scenario. It records an oversized mine action as `PolicyRejected`, then records corrected bounded actions through the normal policy-accepted action path and verifies replay of the full event stream.

WP07 adds `scheduled-mining`, a deterministic scheduler-driven scenario. It records scheduler output for manually created mining and deposit tasks, executes scheduled actions through policy gates, and verifies replay of the full event stream.

WP08 adds deterministic causal graph artifacts derived from recorded scenario event streams. The scheduled-mining scenario is used to generate the first artifact.

WP09 adds `proposal-adapter`, a deterministic scenario for the local proposal boundary. It records a rejected constrained proposal, records an accepted constrained proposal, converts the accepted proposal into lifecycle records, then executes through the existing scheduler and policy gates.

WP10 adds an optional BEAM supervision adapter experiment. It supervises a scenario-worker process at the adapter boundary and does not change simulation semantics.

WP11 adds `autonomy-cli`, a deterministic Rust command-line boundary for listing scenarios, running known scenarios, and exporting causal artifacts. It uses existing scenario and artifact APIs and does not change simulation semantics.

WP12 connects the optional BEAM adapter to `autonomy-cli` through an allowlisted process boundary. Rust remains authoritative for scenario execution, replay, policy, scheduler, proposal, and artifact semantics.

WP13 adds deterministic run capsules for known scenarios.

WP14 adds deterministic equivalence fingerprints over canonical evidence exports.

WP15 adds non-mutating evidence verification.

WP16 adds deterministic scenario registry manifests.

WP17 adds deterministic operator reports.

WP18 adds a CI quality gate for Rust, CLI, BEAM, and repository hygiene checks.

WP20 adds `continuous-mining`, a bounded deterministic run that repeats scheduler-driven
mine/deposit assignments until the objective is satisfied or a configured max step count is
reached.

WP21 adds `latency-manual-mining`, a deterministic delayed-command run. It submits operator
commands into a tick-based latency queue, advances time through deterministic waits, applies
commands only once eligible, and verifies replay of the resulting evidence.

WP22 adds `risk-shift-mining`, a deterministic telemetry/risk run. It applies a tick-based
terrain update, assesses risk before reducer execution, records a risk-blocked mining action, and
verifies replay of the resulting evidence.

WP23 adds `manual-vs-autonomy-risk`, a deterministic comparative run. It executes delayed manual
control and bounded local autonomy branches from the same initial world and telemetry schedule,
then compares their replay-verified branch summaries.

WP24 adds `bounded-proposal-risk`, a deterministic bounded proposal run. It uses a scripted local
proposal source to suggest stop/wait/action decisions from deterministic telemetry and risk context,
while keeping risk, policy, reducer, replay, and evidence authority in the kernel.

WP25 adds `latency-risk-demo`, a deterministic demo report bundle. It summarizes the
manual-vs-autonomy comparative run and bounded proposal run for human inspection without adding a
new execution path.

WP27 adds a demo script, walkthrough, and command reference for presenting the latency/risk demo
without changing simulation semantics.

WP30 adds `multi-worker-mining`, a scripted deterministic multi-worker/multi-asset run. It uses
two workers, two resource nodes, a shared storage target, fixed assignments, and replay-verified
event evidence without adding dynamic planning or swarm behavior.

WP31-WP53 add the mission-aware deterministic local control prototype layer. This includes mission
goals and progress evaluation, multi-tick task execution, deterministic allocation, bounded
controller decisions, risk-triggered replanning, controller harness execution, task recovery,
mission phases and outcomes, capability/dependency eligibility, static plan template candidate
generation, deterministic risk windows, a shared mission loop, latency-critical and multi-risk
comparative demos, a bounded mission scenario pack, a latency-critical evidence bundle, a focused
control regression suite, and v0.3.0 readiness documentation. These additions remain bounded,
scripted, deterministic, and gate-routed; they do not add a general planner or production runtime.

## Included in V1

V1 includes:

- Deterministic tick loop.
- Grid map.
- Resource node.
- Storage depot.
- Miner worker.
- Hauler worker.
- Battery level.
- Structured event log.
- Replay from event log.
- Basic task assignment.
- Initial objective: maintain stockpile.
- Deterministic mining bootstrap scenario with replay verification.
- Deterministic worker failure and local recovery scenario with replay verification.
- Deterministic policy-gated action scenario with replay verification.
- Minimal deterministic scheduler for existing mining and deposit assignments.
- Deterministic scheduled-mining scenario with replay verification.
- Deterministic causal graph artifact export for recorded event streams.
- Constrained proposal parsing, validation, acceptance, rejection, and proposal-adapter scenario replay verification.
- Optional BEAM adapter scaffold for supervision-boundary experimentation.
- Deterministic Rust CLI boundary for scenario execution and causal artifact export.
- Controlled BEAM-to-Rust CLI invocation for allowlisted scenario and artifact requests.
- Deterministic run capsules, fingerprints, verification reports, scenario manifests, and operator reports.
- Bounded deterministic continuous-mining run loop.
- Deterministic delayed-command latency queue and latency-manual-mining run.
- Deterministic telemetry/risk model and risk-shift-mining run.
- Deterministic manual-vs-autonomy comparative run using delayed commands and telemetry/risk.
- Deterministic bounded proposal run using scripted local suggestions under kernel gates.
- Deterministic demo report bundle for latency/risk evidence summaries.
- Demo narrative documentation for presenting the latency/risk report and related commands.
- Deterministic multi-worker/multi-asset run using scripted assignments and shared storage.
- Deterministic mission goals, mission phases, and mission outcome classification.
- Multi-tick task execution with explicit interrupt, abort, resume, recovery, and completion
  semantics.
- Pure capability-aware and dependency-aware allocation/recovery eligibility.
- Static bounded plan templates that emit candidate work only.
- Bounded local controller decisions routed through a controller execution harness.
- Risk-triggered replanning, centralized task execution risk gates, and deterministic risk windows.
- Shared deterministic mission execution loop for composing existing primitives over ticks.
- Latency-critical, multi-risk, and bounded mission-pack comparative runs.
- Latency-critical evidence bundle derived from existing replay/capsule data.
- Focused control regression suite for authority, risk, eligibility, recovery, latency, and outcome
  invariants.
- GitHub Actions CI workflow for local project quality gates.

## Excluded from V1

V1 excludes:

- Live LLM calls or provider integrations.
- Automatic natural-language planning.
- Production Erlang/Elixir runtime integration.
- Distributed BEAM clustering.
- Distributed supervision.
- Multi-region clustering.
- Realistic robotics physics.
- Combat.
- Graphics-heavy UI.
- Advanced routing.
- Dynamic hierarchy.
- General rule engine or dynamic constraint learning.
- General planner, optimizer, or automatic objective decomposition.
- Prompt templates, token accounting, provider routing, or HTTP clients.
- Full pathfinding or route planning.
- Graph viewer or interactive UI.
- Rust execution through BEAM ports, NIFs, FFI, HTTP, networking, or shell strings.
- CLI networking, persistence, interactive UI, or dynamic scenario loading.
- Release, deployment, Docker, publishing, or coverage automation.
- Cryptographic signing, tamper-proofing, or real-world safety certification.
- Stochastic environments, real-time latency, competing worlds, or real-time scheduling.
- Real sensor telemetry, stochastic risk scoring, autonomous intervention comparison, or
  intelligence-driven replanning.
- Live intelligence, AI planning, real operator transport, or production autonomy control.
- Bounded proposal sources that execute actions directly or bypass risk, policy, and reducer gates.
- Dashboard-style demo reporting or file persistence by default.
- Demo narrative material that claims production readiness, real robotics, live intelligence,
  networking, persistence, or cryptographic security.
- Dynamic multi-worker planning, swarm intelligence, networking-backed asset coordination, or
  real robotics integration.
- Mission-control claims beyond the deterministic prototype behavior covered by replay, CLI
  smoke checks, and regression tests.

## Initial Scenario Shape

The initial objective is to maintain a stockpile at a storage depot. A miner worker extracts resources from a resource node. A hauler worker moves resources between locations. Battery level constrains action availability.

The kernel should produce structured events for objective acceptance, task creation, task assignment, worker action, state changes, constraint violations, failures, and recovery decisions.

## Determinism Requirements

The tick loop should advance in deterministic steps. Worker action outcomes in V1 should be deterministic given the same initial state and event sequence. Any randomness introduced in later work must be controlled by explicit seed events or equivalent deterministic inputs.

## Proving Value

The grid world should provide enough complexity to expose coordination problems without introducing unnecessary domain noise. It should exercise:

- State transition rules.
- Task assignment.
- Worker authority.
- Battery constraints.
- Policy gates.
- Proposal adapter boundary for constrained local proposal input.
- Optional adapter-level BEAM supervision boundary.
- Deterministic CLI output for known scenario runs and artifacts.
- Allowlisted BEAM-to-Rust CLI process invocation.
- Run capsule, verification, manifest, and operator report generation.
- Bounded continuous-run execution for repeated deterministic scheduler/policy/action cycles.
- Tick-based delayed command eligibility for manual/operator command modelling.
- Tick-based telemetry updates and risk blocking before reducer mutation.
- Branch comparison for delayed manual control versus bounded deterministic local autonomy.
- Scripted advisory proposal generation under deterministic risk context.
- Concise demo reporting derived from existing evidence.
- Human-facing demo script, walkthrough, and command reference for the latency/risk evidence.
- Deterministic multi-worker assignment context and shared-storage evidence.
- Mission-aware local control under bounded scripted risk, capability, dependency, recovery, and
  phase/outcome conditions.
- Focused invariant tests for authority boundaries, risk-before-mutation, recovery, eligibility,
  controller non-authority, and latency eligibility.
- CI smoke checks for the representative scheduled-mining path.
- Minimal scheduler output for existing assignments.
- Causal graph extraction from event streams.
- Failure reporting.
- Replay.
- Causal inspection.

Features outside that proving value should be deferred.
