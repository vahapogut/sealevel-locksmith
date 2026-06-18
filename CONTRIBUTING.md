# Contributing

Thanks for your interest in Sealevel Locksmith. It is an open-source, local,
read-only static analyzer for Solana Anchor programs.

## Scope

Sealevel Locksmith analyzes the **declared writable-account footprint** and
Anchor account-lock hygiene. It is **not** a security audit tool, a formal
verifier, a runtime profiler, or an on-chain client. Please keep contributions
within this scope, and never add RPC, network, wallet, private-key, seed-phrase,
transaction-signing, or transaction-sending capabilities.

## Development

A stable Rust toolchain is required. Before opening a pull request, run:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

All four must pass. CI runs the same checks plus a few CLI smoke tests.

## Guidelines

- Keep findings **heuristic and honest** — avoid overclaiming. Warning messages
  use cautious language ("possible", "appears") and never assert a vulnerability
  or a guaranteed optimization.
- Keep report output **deterministic** (stable ordering; the only expected
  nondeterministic field is the baseline `generated_at`).
- Prefer adding tests for any new behavior. Production code should avoid
  unnecessary `unwrap`/`expect`; tests may use them where reasonable.
- Update `docs/` and example artifacts when behavior changes
  (`data/examples/*.report.json` / `.md` and baselines).

## Examples

The fixtures in `examples/` are **source-only** parser inputs. They do not need to
compile as Anchor programs.

## License

By contributing, you agree that your contributions are dual-licensed under
Apache-2.0 or MIT, matching the project license.
