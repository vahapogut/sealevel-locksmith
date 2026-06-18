# Release Checklist

Steps to cut a Sealevel Locksmith release. v0.1.0 is feature-frozen; do not add
analysis rules or any network/wallet/key/transaction capability.

## Pre-release verification

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
cargo build --workspace --release --locked
cargo doc --workspace --no-deps
```

CLI smoke tests:

```bash
cargo run -p locksmith-cli --locked -- --version          # locksmith 0.1.0
cargo run -p locksmith-cli --locked -- scan examples/anchor-basic --output json
cargo run -p locksmith-cli --locked -- scan examples/anchor-realistic --output json
cargo run -p locksmith-cli --locked -- explain LOCK001
cargo run -p locksmith-cli --locked -- explain LOCK008
```

Baseline / regression:

- identical baseline `check` exits 0;
- a medium/high regression with `--fail-on-regression` exits 1;
- invalid input exits non-zero cleanly with no panic.

## Hygiene

- Version is `0.1.0` in every publishable crate.
- `Cargo.lock` is committed (this repo ships a CLI application).
- Regenerated `data/examples/` artifacts; only baseline `generated_at` varies.
- No absolute/local paths, secrets, generated binaries, or temp install dirs
  committed.
- No `Co-Authored-By` trailers; author attribution is correct.

## Cutting the release (do only when explicitly approved)

1. Update `CHANGELOG.md`.
2. Commit the release candidate.
3. Tag `v0.1.0`.
4. Push the branch and tag.
5. Create the GitHub release from the tag.

> v0.1.0: stop after the release-candidate commit. Do not tag, push, or publish
> until explicitly approved.
