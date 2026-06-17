# Rules

The v0.1 rule set is heuristic. Warning messages use cautious language
("possible", "appears") and never claim a security finding. Rules are
implemented across phases; this first pass establishes Anchor `Accounts`
detection, which every rule below builds on.

| ID      | Name                          | Idea (heuristic)                                                              |
| ------- | ----------------------------- | ---------------------------------------------------------------------------- |
| LOCK001 | possible_unnecessary_mut      | Field is `#[account(mut)]` but no direct mutation found in the handler body. |
| LOCK002 | lock_budget_exceeded          | More writable accounts than a configurable threshold (default 6).            |
| LOCK003 | mutable_program_account       | A `Program`/`Interface`/executable account is marked mutable.                |
| LOCK004 | mutable_sysvar                | A sysvar-like account is marked mutable.                                     |
| LOCK005 | remaining_accounts_usage      | `ctx.remaining_accounts` is used, so the static footprint is incomplete.     |
| LOCK006 | duplicate_mutable_account_risk| Patterns suggest possible duplicate mutable accounts (no overclaim).         |
| LOCK007 | cpi_writable_propagation      | A CPI context passes many accounts as writable (basic heuristic).            |
| LOCK008 | account_footprint_regression  | An instruction's writable-account count increased vs the baseline.           |
| LOCK009 | high_lock_score               | The computed `lock_score` is high.                                           |
| LOCK010 | missing_instruction_mapping   | An `Accounts` struct could not be confidently mapped to a handler.           |

## Scoring (planned)

`lock_score` is a 0–100 account-lock footprint signal — **not** a security or
performance score. Weights: writable-account count (high), total accounts
(medium), `remaining_accounts` usage, CPI writable propagation, mutable program/
sysvar accounts, and small bumps for high-frequency instruction names. Labels:
`low` (< 35), `medium` (35–69), `high` (70+).
