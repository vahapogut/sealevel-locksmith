# Demo Transcript

A recorded run of Sealevel Locksmith v0.1.0 against the committed source-only
fixtures. All paths are repository-relative. No wallet, private key, seed phrase,
RPC, network access, or transaction signing is required or used.

## Environment

- Date: 2026-06-18
- rustc: 1.95.0
- cargo: 1.95.0
- OS: Windows 11

## Commands and results

### Version

```text
$ locksmith --version
locksmith 0.1.0
```

### Scan: anchor-basic (clean)

```text
$ locksmith scan examples/anchor-basic
Sealevel Locksmith — scan of examples/anchor-basic
Instructions: 2
Writable accounts: 3 | Warnings: 0
```

### Scan: unnecessary-mut (LOCK001)

```text
$ locksmith scan examples/unnecessary-mut
  - LOCK001 (low): Account 'config' is marked mutable, but no obvious direct or
    constraint-driven mutation was detected. This may be unnecessary, but the
    result is heuristic.
```

### Scan: lock-heavy-swap (LOCK002 / LOCK003 / LOCK009)

```text
$ locksmith scan examples/lock-heavy-swap
  swap [struct Swap]  writable=9 score=100 (high)
    - LOCK002 (medium): Instruction has 9 writable accounts (budget 6); this instruction is lock-heavy.
    - LOCK003 (high): Account 'token_program' appears to be a program/interface account but is marked mutable.
    - LOCK009 (medium): Instruction lock_score is high (100); consider reducing writable accounts.
```

### Scan: anchor-realistic (cross-file mapping)

```text
$ locksmith scan examples/anchor-realistic
Instructions: 2
  initialize [struct Initialize]  writable=3 score=32 (low)
  update_config [struct UpdateConfig]  writable=2 score=28 (low)
    - LOCK001 (low): Account 'stats' is marked mutable, but no obvious direct or
      constraint-driven mutation was detected. This may be unnecessary, but the
      result is heuristic.
```

`initialize` (handler in `lib.rs`) maps to `Initialize` (in
`instructions/initialize.rs`); `update_config` (handler and struct in
`instructions/update_config.rs`) maps within its file.

### Baseline and clean check

```text
$ locksmith baseline examples/lock-heavy-swap --out ./locksmith-baseline.json
Saved baseline for 1 instruction(s) to ./locksmith-baseline.json

$ locksmith check examples/lock-heavy-swap --baseline ./locksmith-baseline.json
No account-footprint regressions detected.   # exit 0
```

### LOCK008 regression (with --fail-on-regression)

Checking against an older baseline whose `swap` had 6 writable accounts and a
`lock_score` of 60:

```text
$ locksmith check examples/lock-heavy-swap --baseline ./old-baseline.json --fail-on-regression
Account-footprint changes (2):
  - LOCK008 (high): Instruction 'swap' writable account count increased from 6 to 9.
  - LOCK008 (high): Instruction 'swap' lock_score increased from 60 to 100.
# exit 1
```

## Tests

`cargo test --workspace` — 89 tests passed (analyzer unit tests, report tests,
and end-to-end CLI tests), no failures.

## Confirmation

No wallet, private key, seed phrase, RPC endpoint, network access, or transaction
signing/sending is required or used at any point.
