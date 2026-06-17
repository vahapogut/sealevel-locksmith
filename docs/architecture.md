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
  - `accounts.rs` — find `#[derive(Accounts)]` structs; normalize field types,
    classify each field, parse Anchor constraints, and compute `explicit_mut`
    vs `effective_writable` (with `writable_reasons`) and `effective_signer`
    (with `signer_reasons`).
  - `handlers.rs` — map handler functions (`Context<Struct>`) to their accounts
    struct and detect `remaining_accounts` usage.
  - `score.rs` — deterministic `lock_score` and label.
  - `rules.rs` — the rule engine (LOCK002/003/004/009/010 implemented).
  - `model.rs` — serde report types.
  - Future modules: `mutation.rs` (LOCK001), `cpi.rs`, `baseline.rs`, `diff.rs`.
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

It analyzes the **statically declared** Anchor account context — the *declared
writable-account footprint*. Runtime account metadata may still differ because of
client-supplied `AccountMeta` values, `remaining_accounts`, CPI behavior, helper
functions, composite account contexts, and unsupported syntax.

v0.1 recognizes these Anchor-implied metadata cases: `init`/`init_if_needed` and
`zero` imply writable; a plain non-PDA `init`/`init_if_needed` may imply a signer,
while PDA (`seeds`) and associated-token initialization do not. LOCK001 still uses
only explicit `mut` and reads mutation-implying constraints so it does not flag
accounts Anchor mutates outside the handler body.

## Determinism

Reports are deterministic for stable diffs in CI: discovered structs are sorted
by name, and paths are normalized to forward slashes.
