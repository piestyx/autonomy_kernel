# V1 Tag Checklist

Complete this checklist before creating a V1 tag. The tag should be created by
the human operator, not by repository automation.

This checklist is for the deterministic kernel/evidence spine baseline. The
latency/risk demo milestone is tracked separately in `docs/release/v0.2-tag-checklist.md`.

## Local Validation

- [~] `cargo fmt --check`
- [~] `cargo test`
- [~] `cargo clippy --all-targets --all-features -- -D warnings`
- [~] `git diff --check`
- [~] CLI smoke checks pass:
  - [~] `cargo run -p autonomy-cli -- list-scenarios`
  - [~] `cargo run -p autonomy-cli -- run-scenario scheduled-mining`
  - [~] `cargo run -p autonomy-cli -- verify-scenario scheduled-mining`
  - [~] `cargo run -p autonomy-cli -- validate-scenario-manifest scheduled-mining`
  - [~] `cargo run -p autonomy-cli -- operator-report scheduled-mining lines`
  - [~] `cargo run -p autonomy-cli -- export-capsule scheduled-mining lines`
- [~] `cd adapters/beam && mix format --check-formatted`
- [~] `cd adapters/beam && mix test`
- [~] Banned private project-name grep returns no matches.

## Remote Validation

- [~] GitHub Actions CI is green on the target commit.

## Documentation Review

- [~] README reviewed.
- [~] Release notes reviewed.
- [~] Changelog reviewed.
- [~] Architecture documentation reviewed.
- [~] CLI documentation reviewed.
- [~] CI documentation reviewed.
- [~] Claims and limitations reviewed.
- [~] No private agent notes.
- [~] No references to prior private projects.
- [~] No production-readiness claims.
- [~] No cryptographic security claims.
- [~] No live LLM/provider integration claims.
- [~] No real robot operation claims.
- [~] No claim that a V1 tag exists before it is created.
- [~] No claim that remote CI has passed unless it has actually passed.

## Tag Preparation

- [~] Working tree reviewed.
- [~] Human operator creates the tag.
- [~] Human operator pushes the tag when ready.
