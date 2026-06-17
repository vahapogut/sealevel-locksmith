# Rules

The v0.1 rule set is heuristic. Warning messages use cautious language
("possible", "appears") and never claim a security finding. Rules are
implemented across phases.

| ID      | Name                          | Status      | Severity                          | Idea (heuristic)                                                              |
| ------- | ----------------------------- | ----------- | --------------------------------- | ---------------------------------------------------------------------------- |
| LOCK001 | possible_unnecessary_mut      | implemented | low (medium for heavy data ix)    | Field is `#[account(mut)]` but no obvious direct mutation found in the handler body. |
| LOCK002 | lock_budget_exceeded          | implemented | medium (>6), high (>10)           | More writable accounts than the budget (default 6).                          |
| LOCK003 | mutable_program_account       | implemented | high                              | A program/interface account is marked mutable.                               |
| LOCK004 | mutable_sysvar                | implemented | medium                            | A sysvar account is marked mutable.                                          |
| LOCK005 | remaining_accounts_usage      | planned     | low                               | `ctx.remaining_accounts` is used, so the static footprint is incomplete.     |
| LOCK006 | duplicate_mutable_account_risk| planned     | low                               | Patterns suggest possible duplicate mutable accounts (no overclaim).         |
| LOCK007 | cpi_writable_propagation      | planned     | medium                            | A CPI context passes many accounts as writable (basic heuristic).            |
| LOCK008 | account_footprint_regression  | implemented | medium/high (see below)           | An instruction's writable-account count or lock_score increased vs baseline. |
| LOCK009 | high_lock_score               | implemented | medium                            | The computed `lock_score` is >= 70.                                          |
| LOCK010 | missing_instruction_mapping   | implemented | low                               | An `Accounts` struct could not be mapped to a handler.                       |

## Effective account metadata (v0.1 model)

The report distinguishes the **explicit mut constraint** from **effective writable**
metadata. Each account field carries:

- `explicit_mut` — the literal `#[account(mut)]` token.
- `effective_writable` — whether the account is writable in the declared
  transaction metadata, including constraint-implied writes.
- `writable_reasons` — deterministic, deduplicated reasons:
  `explicit_mut`, `init`, `init_if_needed`, `realloc`, `zero`, `close_source`,
  `init_payer`, `realloc_payer`, `close_destination`.
- `explicit_signer_constraint` / `effective_signer` / `signer_reasons`
  (`signer_type`, `signer_constraint`, `init_non_pda`, `init_if_needed_non_pda`).

All footprint math (`writable_accounts`, `readonly_accounts`,
`writable_accounts_total`, LOCK002, `lock_score`, baselines, LOCK008, Markdown
tables, CLI output) uses **effective writable**. LOCK001 uses **explicit mut**.

### Anchor-implied metadata recognized in v0.1

- `init` and `init_if_needed` imply **writable**.
- `zero` implies **writable** (Anchor marks zeroed accounts writable). It is still
  used for LOCK001 constraint-driven suppression, but now also counts toward the
  effective writable footprint.
- a plain **non-PDA** `init`/`init_if_needed` account may imply a **signer** (its
  new keypair signs the transaction).
- **PDA** initialization (`seeds = [...]`) and **associated-token** initialization
  (`associated_token::...`) do **not** imply a normal transaction signer.

Terminology used throughout: *declared writable-account footprint*, *effective
writable account*, *explicit mut constraint*, *constraint-implied writability*.
The schema version stays `0.1.0` (no public release yet); there is no migration
code.

> Sealevel Locksmith reports a static declared account footprint. Runtime account
> metadata may still differ because of client-supplied AccountMeta values,
> remaining_accounts, CPI behavior, helper functions, composite account contexts,
> and unsupported syntax.

## Scoring

`lock_score` is a 0–100 account-lock footprint signal — **not** a security or
performance score. The implemented weighting is deterministic:

- `+8` per writable account
- `+2` per total account
- `+10` if `remaining_accounts` is used
- `+10` per mutable program/interface account
- `+10` per mutable sysvar
- capped at `100`

Labels: `low` (< 35), `medium` (35–69), `high` (>= 70). Note:
`remaining_accounts` detection is a simple identifier scan of the handler body;
fuller CPI and mutation analysis come in later phases.

## LOCK008 regression severity

`check` compares the current report against a saved baseline (instructions are
matched by name, then by accounts struct):

- **Writable count increased:** `+1`/`+2` is `medium`; `+3` or more, or crossing
  the writable budget when the baseline was within it, is `high`.
- **lock_score increased:** `+15` or more is `medium`; the label rising to `high`
  is `high`.
- **New instruction:** `low` by default, `medium` if it has more than 6 writable
  accounts, `high` if its `lock_score` is `>= 70`.

Removed instructions are reported as informational notes only and never fail CI.
With `--fail-on-regression`, `check` exits non-zero when any `medium` or `high`
regression is found.

## LOCK001 detection (conservative)

LOCK001 inspects the normalized handler body for obvious direct mutation of each
mutable account (using the actual `Context` parameter name):

- field assignment: `ctx.accounts.x.field = / += / -= / *= /=`
- `set_inner(`, `load_mut(`, `sub_lamports(`, `add_lamports(`,
  `to_account_info().try_borrow_mut`
- `&mut ctx.accounts.x` (which also covers simple `let y = &mut ctx.accounts.x;`
  aliases)

It is intentionally limited and **does not** perform borrow analysis or follow
helper functions. To avoid noisy warnings it suppresses accounts that appear in
CPI-like `to_account_info()` usage, and only applies to data-bearing
classifications (`data_account`, `account_loader`, `token_account`, `mint`,
`system_account`, `unchecked`). Severity is `low`, raised to `medium` only for a
`data_account`/`account_loader` in an already medium/high `lock_score`
instruction. It is a review prompt, not a claim that `mut` is wrong.
