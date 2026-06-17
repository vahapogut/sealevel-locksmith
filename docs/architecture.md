# Architecture

Sealevel Locksmith is a local, read-only, source-level analyzer. It never uses
the network, a wallet, private keys, or signing.

## Workspace layout

- **`locksmith-cli`** — the `locksmith` binary (clap). Subcommands: `scan`,
  `baseline`, `check`, `explain`. In the v0.1 first pass only `scan` is wired up.
- **`locksmith-analyzer`** — the analysis core, independent of I/O so it is easy
  to unit test:
  - `parser.rs` — walk the project for `.rs` files (skipping `target/`,
    `node_modules/`, etc.) and parse each with `syn`.
  - `accounts.rs` — find `#[derive(Accounts)]` structs and extract field name,
    outer type name, and `#[account(mut)]` status.
  - `model.rs` — serde report types.
  - Future modules: `mutation.rs`, `cpi.rs`, `rules.rs`, `score.rs`,
    `baseline.rs`, `diff.rs`.
- **`locksmith-report`** — render a report. `json.rs` ships first; `markdown.rs`
  follows.

## Data flow

```
cli scan <path>
   -> analyzer::analyze(path) -> Report
   -> report::json::to_json_string(&report)
   -> stdout
```

## Heuristic, not proof

All detection is heuristic and operates on the parsed AST. The tool does not
compile the target program, perform borrow analysis, or inspect bytecode. Output
language deliberately avoids overclaiming.

## Determinism

Reports are deterministic for stable diffs in CI: discovered structs are sorted
by name, and paths are normalized to forward slashes.
