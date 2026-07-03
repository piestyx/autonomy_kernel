# CI Quality Gate

The repository includes a GitHub Actions workflow intended to run on push and pull
request. The workflow checks the deterministic Rust workspace, the optional BEAM
adapter, representative CLI boundaries, and basic repository hygiene.

CI is a quality gate only. It does not publish packages, deploy services, upload
coverage, build Docker images, write artifacts, or change execution semantics.

## Workflow

The workflow is defined in `.github/workflows/ci.yml` and has three jobs:

- `rust`: checks Rust formatting, runs Rust tests, runs a named control
  invariant regression smoke, treats clippy warnings as errors, checks diff
  whitespace, and runs representative CLI smoke checks.
- `beam`: checks Elixir formatting and runs the optional BEAM adapter tests. This
  job also installs Rust because BEAM tests invoke the Rust CLI through the
  allowlisted process boundary.
- `hygiene`: checks diff whitespace and fails if banned private project-name
  references are found outside generated build directories.

## Rust Gate

The Rust job runs:

```bash
cargo fmt --check
cargo test
cargo test -p autonomy-replay --test control_regression
cargo clippy --all-targets --all-features -- -D warnings
git diff --check
```

It also runs deterministic flagship control mission smokes:

```bash
cargo run -q -p autonomy-cli -- run-comparative latency-critical-mission 10 3
cargo run -q -p autonomy-cli -- run-comparative multi-risk-mission 14 3
cargo run -q -p autonomy-cli -- run-comparative terminal-blocked-mission 10 3
```

It also runs deterministic CLI smoke checks:

```bash
cargo run -p autonomy-cli -- list-scenarios
cargo run -p autonomy-cli -- run-scenario scheduled-mining
cargo run -p autonomy-cli -- verify-scenario scheduled-mining
cargo run -p autonomy-cli -- validate-scenario-manifest scheduled-mining
cargo run -p autonomy-cli -- operator-report scheduled-mining lines
cargo run -p autonomy-cli -- export-capsule scheduled-mining lines
```

The smoke checks intentionally cover one representative scheduled scenario. Unit
tests cover the full known scenario set, including mission-control regression
tests and deterministic comparative runs.

## BEAM Gate

The BEAM job runs from `adapters/beam`:

```bash
mix format --check-formatted
mix test
```

The BEAM adapter tests exercise the controlled CLI process boundary. They do not
move kernel authority into BEAM and do not use NIFs, FFI, HTTP, networking, or
shell-string command execution.

## Hygiene Gate

The hygiene job fails on whitespace errors and banned private project-name
references:

```bash
git diff --check
if grep -R "pie[Bb]ot\|Pie[Bb]ot" . \
  --exclude-dir=.git \
  --exclude-dir=target \
  --exclude-dir=_build \
  --exclude-dir=deps; then
  echo "Banned private project reference found"
  exit 1
fi
```

## Local Pre-Push Checks

Before pushing, run the same checks locally:

```bash
cargo fmt --check
cargo test
cargo test -p autonomy-replay --test control_regression
cargo clippy --all-targets --all-features -- -D warnings
git diff --check
cargo run -p autonomy-cli -- verify-scenario scheduled-mining
cargo run -p autonomy-cli -- operator-report scheduled-mining lines
cargo run -p autonomy-cli -- list-runs
cargo run -p autonomy-cli -- run-comparative latency-critical-mission 10 3
cargo run -p autonomy-cli -- run-comparative multi-risk-mission 14 3
cargo run -p autonomy-cli -- run-comparative terminal-blocked-mission 10 3
cargo run -p autonomy-cli -- demo-report latency-critical-mission-evidence markdown

cd adapters/beam
mix format --check-formatted
mix test
```

The local commands do not prove that GitHub Actions has passed remotely. They
only verify the same quality gate inputs in the local environment.

For tag preparation, complete the checklist for the target milestone after local
checks and after observing a green GitHub Actions run on the target commit:

- `docs/release/v1-tag-checklist.md` for the V1 kernel/evidence spine.
- `docs/release/v0.2-tag-checklist.md` for the latency/risk demo layer.
- `docs/release/v0.3-tag-checklist.md` for the mission-aware deterministic local
  control prototype.
- `docs/release/v0.4-tag-checklist.md` for the post-v0.3 control-path hardening
  layer.
- `docs/release/v0.5-tag-checklist.md` for the adapter-prep and
  local-intelligence-input boundary layer.

## Non-Goals

The CI workflow deliberately does not implement:

- Release automation.
- Package publishing.
- Deployment.
- Docker builds.
- Coverage services.
- Artifact uploads.
- Networked runtime behavior.
- Persistence features.
- Live LLM or provider integration.
