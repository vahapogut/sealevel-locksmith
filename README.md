# Sealevel Locksmith

Open-source analyzer for the **declared writable-account footprint** of Solana
and Anchor programs — a static Anchor account-lock hygiene signal.

> **Disclaimer:** Sealevel Locksmith is not a security audit tool and does not
> prove that a program is safe or optimized. It provides heuristic account-lock
> footprint and writable-account hygiene signals for Solana and Anchor programs.

> **Scope:** Sealevel Locksmith reports a static declared account footprint.
> Runtime account metadata may still differ because of client-supplied
> `AccountMeta` values, `remaining_accounts`, CPI behavior, helper functions,
> composite account contexts, and unsupported syntax. Treat the output as a
> hygiene signal, not a complete view of the runtime footprint.

## What problem does it solve?

Solana's runtime decides which transactions can execute in parallel based on the
accounts each transaction declares as **writable** vs **read-only**. When a
program marks more accounts writable than it needs, those accounts get locked
during execution, which increases lock contention and reduces parallel
execution potential.

Anchor makes it very easy to write `#[account(mut)]`. That is correct when an
account's data or lamports are modified — but it is also easy to overuse.
Sealevel Locksmith makes a program's writable-account footprint **visible and
measurable** so teams can catch lock-heavy instructions before deployment and in
CI.

## Why Solana account locks matter

Each transaction explicitly lists its accounts and which ones are writable. The
scheduler uses this metadata to run non-conflicting transactions in parallel.
Unnecessary writable accounts widen the set of locks an instruction takes,
making conflicts with other transactions more likely.

## What this version can do

- Point the tool at an Anchor program directory.
- Traverse and parse Rust source with [`syn`].
- Detect structs annotated with `#[derive(Accounts)]` and extract each field's
  name, normalized type, classification, and writability — distinguishing the
  **explicit `mut` constraint** (`explicit_mut`) from the **effective writable**
  metadata (`effective_writable`), which also includes constraint-implied writes
  (`init`/`init_if_needed`/`realloc`/`close` and referenced `payer`/`close`
  destination roles, plus `zero`, recorded in `writable_reasons`). Signers are
  likewise `effective_signer` — from the `Signer` type, `#[account(signer)]`, or a
  plain non-PDA `init`/`init_if_needed` (whose new keypair signs); PDA and
  associated-token initialization do not imply a normal signer.
- Map handlers (`pub fn swap(ctx: Context<Swap>, ...)`) to their `Accounts`
  struct to produce **instruction-level account footprint** using effective
  writability.
- Compute a deterministic **`lock_score`** (0–100) with a `low`/`medium`/`high`
  label.
- Run the first rules: **LOCK002** (writable-account budget), **LOCK003**
  (mutable program/interface account), **LOCK004** (mutable sysvar), **LOCK009**
  (high lock score), and **LOCK010** (unmapped `Accounts` struct).
- Emit a JSON report (and a human-readable summary).

> `lock_score` is an account-lock footprint signal, **not** a security score or a
> performance guarantee.

## What it cannot do

- It is **not** a security scanner, auditor, or formal verifier.
- It does **not** use RPC, a wallet, private keys, seed phrases, or signing.
- It does **not** prove correctness, safety, or performance.
- Detection is **heuristic** and source-level only. Mutation analysis (LOCK001),
  CPI heuristics, and baseline/diff for CI come in later phases.

## Install & build

Requires a stable Rust toolchain.

```bash
git clone https://github.com/vahapogut/sealevel-locksmith
cd sealevel-locksmith
cargo build --workspace
```

## Usage

```text
locksmith scan <PATH> [--output text|json|markdown] [--save <FILE>]
locksmith baseline <PATH> --out <FILE>
locksmith check <PATH> --baseline <FILE> [--fail-on-regression]
locksmith explain <RULE_CODE>
```

Human-readable summary:

```bash
cargo run -p locksmith-cli -- scan examples/anchor-basic
```

JSON or Markdown report (optionally saved to a file):

```bash
cargo run -p locksmith-cli -- scan examples/anchor-basic --output json
cargo run -p locksmith-cli -- scan examples/lock-heavy-swap --output markdown \
  --save ./data/examples/lock-heavy-swap.report.md
```

Create a baseline and check the current footprint against it:

```bash
cargo run -p locksmith-cli -- baseline examples/lock-heavy-swap \
  --out ./data/examples/lock-heavy-swap.baseline.json

cargo run -p locksmith-cli -- check examples/lock-heavy-swap \
  --baseline ./data/examples/lock-heavy-swap.baseline.json --fail-on-regression
```

Explain a rule:

```bash
cargo run -p locksmith-cli -- explain LOCK008
```

## Example output

Scanning the intentionally lock-heavy example:

```bash
cargo run -p locksmith-cli -- scan examples/lock-heavy-swap
```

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

## Rules overview

Implemented now: **LOCK001** (possible unnecessary `mut`), **LOCK002**,
**LOCK003**, **LOCK004**, **LOCK008** (baseline regression), **LOCK009**,
**LOCK010**. Planned: **LOCK005**–**LOCK007** (remaining accounts, duplicate
mutable, CPI propagation). See [`docs/rules.md`](docs/rules.md) for the full
design and the `lock_score` weighting, or run `locksmith explain <RULE_CODE>`.

### LOCK001 is a conservative heuristic

LOCK001 flags an account marked `#[account(mut)]` when no obvious direct mutation
was detected in the mapped handler body. It is a **review prompt, not** an
instruction to remove `mut`. Specifically, it:

- is heuristic and does **not** perform full Rust borrow analysis;
- may miss mutations made through helper functions;
- may miss mutations through aliases beyond simple `&mut ctx.accounts.x` bindings;
- suppresses accounts used in CPI-like `to_account_info()` patterns to reduce
  noisy warnings;
- only applies to data-bearing accounts (not programs, interfaces, sysvars, or
  signers).

Always review the account manually before removing `mut`.

## CI usage

The workspace CI runs `cargo fmt --check`, `cargo clippy -D warnings`,
`cargo test`, and `cargo build` (see `.github/workflows/ci.yml`).

To guard against account-footprint regressions in your own program, commit a
baseline and run `check --fail-on-regression` in a pull-request workflow. It
exits non-zero when an instruction's writable-account count or `lock_score`
increases (LOCK008):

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

## Roadmap

Done: instruction-level reporting, `lock_score`, JSON + Markdown reports,
baseline/diff with CI exit codes (LOCK008), and `explain`.

Next:

1. Mutation heuristics for LOCK001 (`#[account(mut)]` with no detected mutation).
2. CPI writable-propagation heuristics (LOCK007).
3. Duplicate mutable account and remaining-accounts rules (LOCK005, LOCK006).
4. A packaged GitHub Action and more example programs.

## License

Dual-licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT)
at your option.

[`syn`]: https://docs.rs/syn
