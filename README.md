# Sealevel Locksmith

Open-source declared writable-account footprint analyzer for Solana Anchor programs.

> **Disclaimer:** Sealevel Locksmith is not a security audit tool and does not
> prove that a program is safe, performant, or optimized. It provides heuristic
> static signals about declared writable-account footprint and Anchor
> account-lock hygiene.

## Why account-lock hygiene matters

Solana's runtime decides which transactions can run in parallel from the accounts
each transaction declares **writable** vs **read-only**. Every writable account is
locked for the duration of the transaction, so marking more accounts writable than
necessary increases lock contention and reduces parallel-execution potential.

Anchor makes it easy to write `#[account(mut)]`, and constraints like `init`,
`realloc`, `close`, and `zero` imply writes too. Sealevel Locksmith makes a
program's **declared** writable-account footprint visible and measurable, so teams
can catch lock-heavy instructions and footprint regressions before deployment and
in CI.

## What v0.1 analyzes

- `#[derive(Accounts)]` structs and their fields (across multiple files).
- Handler → `Accounts` mapping (`pub fn swap(ctx: Context<Swap>, ...)`).
- **Explicit mut** (`explicit_mut`) vs **effective writable** (`effective_writable`)
  with `writable_reasons`, including Anchor constraint-implied writes
  (`init`, `init_if_needed`, `realloc`, `close`, `zero`, and referenced
  `payer`/`close` destination roles).
- **Effective signer** (`effective_signer`) with `signer_reasons`
  (`Signer` type, `#[account(signer)]`, plain non-PDA `init`/`init_if_needed`).
- A deterministic `lock_score` (0–100) with `low`/`medium`/`high` labels.
- Implemented rules and a baseline/regression check for CI.

## Installation

Requires a stable Rust toolchain.

```bash
git clone https://github.com/vahapogut/sealevel-locksmith
cd sealevel-locksmith
cargo build --workspace
```

Install the CLI locally:

```bash
cargo install --path crates/locksmith-cli
```

## Quick start

```bash
cargo run -p locksmith-cli -- scan examples/anchor-basic
```

## Commands

```text
locksmith scan <PATH> [--output text|json|markdown] [--save <FILE>]
locksmith baseline <PATH> --out <FILE>
locksmith check <PATH> --baseline <FILE> [--fail-on-regression]
locksmith explain <RULE_CODE>
```

- **scan** — analyze a local Anchor program source directory.
- **baseline** — save the current declared writable-account footprint.
- **check** — compare the current footprint against a saved baseline.
- **explain** — explain a Locksmith rule.

## Example text output

```text
Sealevel Locksmith — scan of examples/lock-heavy-swap
Instructions: 1
Writable accounts: 9 | Warnings: 3

  swap [struct Swap]  writable=9 score=100 (high)
    - LOCK002 (medium): Instruction has 9 writable accounts (budget 6); this instruction is lock-heavy.
    - LOCK003 (high): Account 'token_program' appears to be a program/interface account but is marked mutable.
    - LOCK009 (medium): Instruction lock_score is high (100); consider reducing writable accounts.

Note: lock_score is an account-lock footprint signal, not a security score.
```

## JSON output

```bash
cargo run -p locksmith-cli -- scan examples/anchor-basic --output json
```

Each account reports `explicit_mut`, `effective_writable`, `writable_reasons`,
`explicit_signer_constraint`, `effective_signer`, and `signer_reasons`. See
[`data/examples/`](data/examples/) for full committed reports.

## Markdown output

```bash
cargo run -p locksmith-cli -- scan examples/lock-heavy-swap --output markdown \
  --save ./locksmith-report.md
```

## Baseline and regression checks

```bash
cargo run -p locksmith-cli -- baseline examples/lock-heavy-swap \
  --out ./locksmith-baseline.json

cargo run -p locksmith-cli -- check examples/lock-heavy-swap \
  --baseline ./locksmith-baseline.json --fail-on-regression
```

`check` reports **LOCK008** when an instruction's effective writable-account count
or `lock_score` increases, or when a new lock-heavy instruction appears. With
`--fail-on-regression` it exits non-zero on a medium/high regression.

## GitHub Actions example

```yaml
name: Sealevel Locksmith

on:
  pull_request:

jobs:
  locksmith:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo run -p locksmith-cli -- check examples/lock-heavy-swap --baseline data/examples/lock-heavy-swap.baseline.json --fail-on-regression
```

## Implemented rules

| ID | Name | Severity |
| --- | --- | --- |
| LOCK001 | possible_unnecessary_mut | low (medium for heavy data instructions) |
| LOCK002 | lock_budget_exceeded | medium (> 6), high (> 10) |
| LOCK003 | mutable_program_account | high |
| LOCK004 | mutable_sysvar | medium |
| LOCK008 | account_footprint_regression | medium/high |
| LOCK009 | high_lock_score | medium |
| LOCK010 | missing_instruction_mapping | low |

Run `locksmith explain <RULE_CODE>` for details, or see [`docs/rules.md`](docs/rules.md).

## Planned rules

`LOCK005` (remaining_accounts usage), `LOCK006` (duplicate mutable account risk),
and `LOCK007` (CPI writable propagation) are **planned** and do not run in v0.1.
`explain` reports them with `Status: planned`.

## Effective writable-account semantics

`effective_writable` is true for `explicit_mut`, `init`, `init_if_needed`,
`realloc`, `zero`, `close` (the closed account), and for fields referenced as a
`payer`, `realloc::payer`, or `close` destination. All footprint math
(`writable_accounts`, `readonly_accounts`, summary totals, `lock_score`, LOCK002,
baselines, LOCK008, Markdown/text output) uses `effective_writable`. LOCK001 uses
only `explicit_mut`.

## Effective signer semantics

`effective_signer` is true for the `Signer` type, `#[account(signer)]`, and a
plain **non-PDA** `init`/`init_if_needed` account (whose new account signs). PDA
initialization (`seeds = [...]`) and associated-token initialization
(`associated_token::...`) do **not** imply a normal transaction signer.

## Known limitations

Sealevel Locksmith reports a **static declared** account footprint. Runtime
account metadata may still differ:

- client-supplied `AccountMeta` values can differ from the static Anchor context;
- `remaining_accounts` are not fully modeled;
- CPI behavior is not fully modeled;
- mutation through helper functions may not be detected;
- composite account contexts and unsupported syntax may be parsed incompletely;
- `lock_score` is a hygiene signal, **not** a performance guarantee;
- **LOCK001 is a review prompt, not** an automatic instruction to remove `mut`.

See [`docs/limitations.md`](docs/limitations.md).

## Security and privacy model

Sealevel Locksmith is a **local, read-only source analyzer**. It never asks for
private keys or seed phrases, never connects to an RPC or network, and never signs
or sends transactions. Its findings are **not** security-audit results. See
[`SECURITY.md`](SECURITY.md).

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md). Before sending a PR:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

## License

Dual-licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT)
at your option.
