# Limitations

Sealevel Locksmith reports a **static declared account footprint**. It is a
hygiene signal, not a security audit, formal verification, or performance
guarantee. The runtime account-lock set can differ from what is statically
declared.

## What may differ at runtime

- **Client-supplied `AccountMeta`** — clients build the actual account list and
  may set writability differently from the Anchor context.
- **`remaining_accounts`** — dynamic accounts appended at runtime are not fully
  modeled; the tool only notes their usage as a `lock_score` input.
- **CPI behavior** — accounts forwarded into a CPI keep their locks; Locksmith
  does not fully model cross-program writability (LOCK007 is planned).
- **Helper functions** — mutations performed inside helper functions or through
  aliases beyond simple `&mut ctx.accounts.x` bindings may not be detected.
- **Composite account contexts** — nested/composed `Accounts` structs and
  unusual constraint syntax may be parsed incompletely.

## Heuristic specifics

- **LOCK001** is a **review prompt**, not an instruction to remove `mut`. It uses
  only explicit `mut`, honors mutation-implying constraints, and suppresses
  accounts used in CPI-like `to_account_info()` patterns to reduce noise. It can
  produce false negatives by design (conservative).
- **`lock_score`** is an account-lock footprint signal, **not** a performance
  guarantee or a security score.
- **Constraint parsing** matches simple single-identifier values (e.g.
  `payer = authority`); unusual expressions may be ignored.
- **Handler mapping** matches `Context<T>` by the type's last path segment;
  type aliases and highly dynamic patterns may not map (reported as LOCK010).

## Cross-file mapping

Handlers and `Accounts` structs are merged across all parsed `.rs` files and
mapped by name. A handler in `lib.rs` can map to an `Accounts` struct defined in
another file. Files that fail to parse are skipped (best-effort, read-only), which
can leave some structs unmapped (LOCK010).
