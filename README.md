# Sealevel Locksmith

Open-source writable-account and account-lock footprint analyzer for Solana and
Anchor programs.

> **Disclaimer:** Sealevel Locksmith is not a security audit tool and does not
> prove that a program is safe or optimized. It provides heuristic account-lock
> footprint and writable-account hygiene signals for Solana and Anchor programs.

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
  name, normalized type, `#[account(mut)]` status, and classification.
- Map handlers (`pub fn swap(ctx: Context<Swap>, ...)`) to their `Accounts`
  struct to produce **instruction-level account footprint**.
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

Human-readable summary:

```bash
cargo run -p locksmith-cli -- scan examples/anchor-basic
```

JSON report:

```bash
cargo run -p locksmith-cli -- scan examples/anchor-basic --output json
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

Implemented now: **LOCK002**, **LOCK003**, **LOCK004**, **LOCK009**, **LOCK010**.
Planned: **LOCK001** (mutation analysis), **LOCK005**–**LOCK008** (remaining
accounts, duplicate mutable, CPI propagation, baseline regression). See
[`docs/rules.md`](docs/rules.md) for the full design and the `lock_score`
weighting.

## CI usage

CI runs `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, and
`cargo build` across the workspace (see `.github/workflows/ci.yml`). A
baseline/diff mode with CI-friendly exit codes is planned for a later phase.

## Roadmap

1. Handler ↔ `Accounts` mapping and mutation heuristics.
2. Rule engine (`LOCK001`–`LOCK010`) and `lock_score`.
3. Markdown reports.
4. Baseline + diff with regression exit codes for CI.
5. CPI writable-propagation heuristics.
6. More example programs and an Anchor integration guide.

## License

Dual-licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT)
at your option.

[`syn`]: https://docs.rs/syn
