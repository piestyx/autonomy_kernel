# Demo Reports

WP25 adds deterministic demo report bundles.

A demo report is a concise derived report intended for README snippets, blog
screenshots, and demos. It summarizes existing evidence without dumping full run
capsules, causal artifacts, or event streams by default.

## Purpose

Demo reports answer a human-facing question:

```text
What does the recorded evidence show at a glance?
```

The first report focuses on why latency and changing risk conditions matter. It
compares delayed manual control, local bounded autonomy, and bounded advisory
proposals while preserving the same kernel authority model.

## Latency Risk Demo

The first supported demo report is:

```text
latency-risk-demo
```

It combines compact summaries from:

- `manual-vs-autonomy-risk`
- `bounded-proposal-risk`

The report shows:

- the manual delayed branch submits commands that arrive after conditions shift
  and hit a risk block;
- the local autonomy branch avoids emitting the unsafe action;
- the bounded proposal run records scripted suggestions that avoid risk while
  the kernel remains the execution authority;
- all referenced evidence replay verifies.

## CLI Usage

List supported demo reports:

```bash
cargo run -q -p autonomy-cli -- list-demo-reports
```

The demo report is also visible through the unified run catalog:

```bash
cargo run -q -p autonomy-cli -- show-run latency-risk-demo
```

Generate markdown:

```bash
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo markdown
```

Generate deterministic lines:

```bash
cargo run -q -p autonomy-cli -- demo-report latency-risk-demo lines
```

## Output

Markdown output is concise and human-readable. It includes:

- report status;
- comparative outcome;
- manual delayed branch replay/risk/command/stop/fingerprint summary;
- local autonomy branch replay/risk/command/stop/fingerprint summary;
- bounded proposal replay/proposal/stop/fingerprint summary;
- a short conclusion.

Line output is deterministic and easier to test or compare:

```text
demo|name|latency-risk-demo
demo|status|passed
demo|outcome|autonomy_avoided_risk
demo|execution_authority|kernel
demo|proposal_boundary|advisory_only
manual|control_boundary|delayed_operator_commands
manual|risk_blocks|1
autonomy|control_boundary|local_bounded_autonomy
autonomy|risk_blocks|0
proposal|proposals_suggested|3
proposal|boundary|advisory_only
```

## Boundaries

Demo reports are derived evidence only. They do not:

- execute scenarios through a new path;
- mutate world state;
- append events;
- persist files by default;
- start a dashboard or UI;
- call live LLM/provider APIs;
- introduce networking, async runtime, wall-clock timing, or randomness.

Run capsules, causal artifacts, verification reports, and operator reports remain
separate evidence surfaces.

Demo QA expectations are recorded in `docs/demos/demo-qa.md`.
The demo narrative pack is split across `docs/demos/demo-script.md`,
`docs/demos/demo-walkthrough.md`, and `docs/demos/demo-commands.md`.
