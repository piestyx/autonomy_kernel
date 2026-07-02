# Fingerprinting

WP14 adds deterministic fingerprints for comparing scenario evidence.

A fingerprint is a compact value derived from canonical deterministic text. It is intended for equivalence checks: if two canonical exports have the same fingerprint, they are likely the same export; if they differ, the exports differ.

Fingerprints are not cryptographic signatures and do not provide tamper resistance.

## Algorithm

The current implementation uses FNV-1a 64-bit over canonical UTF-8 bytes:

```text
offset basis: 14695981039346656037
prime: 1099511628211
format: fp:<16 lowercase hex digits>
```

This algorithm is dependency-free and stable. It is not collision-resistant and should not be used as a security boundary.

## Canonical Inputs

Fingerprints are computed only from deterministic canonical text. They are not computed from Rust debug output or unordered structures.

Current canonical inputs include:

- State summary line exports.
- Event summary line exports.
- Event stream line exports.
- Causal artifact line exports.
- Run capsule line exports.

The run capsule fingerprint is computed from the line-based capsule export without the `fingerprint|capsule|...` line. This avoids recursive self-inclusion while still including the other fingerprint lines.

## Run Capsules

Run capsules include grouped fingerprints:

```text
fingerprint|initial_state|fp:...
fingerprint|final_state|fp:...
fingerprint|event_stream|fp:...
fingerprint|event_summary|fp:...
fingerprint|causal_artifact|fp:...
fingerprint|capsule|fp:...
```

The text export includes the same values in a `fingerprints` section.

## CLI Usage

Capsule exports include fingerprints automatically:

```bash
cargo run -p autonomy-cli -- export-capsule scheduled-mining lines
cargo run -p autonomy-cli -- export-capsule proposal-adapter text
```

No separate fingerprint command is required in WP14.

WP15 reuses these fingerprints in the deterministic verification layer. Verification recomputes
fingerprints from canonical exports and checks that capsule-stored values still match.

## Boundaries

Fingerprints do not:

- Sign data.
- Prove authenticity.
- Prove tamper resistance.
- Replace replay verification.
- Replace evidence verification.
- Replace event logs.
- Add timestamps.
- Write files by default.
- Add database persistence.
- Add networking or runtime services.

Canonical format changes may intentionally change fingerprints.
