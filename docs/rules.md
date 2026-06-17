# Rules

The v0.1 rule set is heuristic. Warning messages use cautious language
("possible", "appears") and never claim a security finding. Rules are
implemented across phases.

| ID      | Name                          | Status      | Severity                          | Idea (heuristic)                                                              |
| ------- | ----------------------------- | ----------- | --------------------------------- | ---------------------------------------------------------------------------- |
| LOCK001 | possible_unnecessary_mut      | planned     | medium                            | Field is `#[account(mut)]` but no direct mutation found in the handler body. |
| LOCK002 | lock_budget_exceeded          | implemented | medium (>6), high (>10)           | More writable accounts than the budget (default 6).                          |
| LOCK003 | mutable_program_account       | implemented | high                              | A program/interface account is marked mutable.                               |
| LOCK004 | mutable_sysvar                | implemented | medium                            | A sysvar account is marked mutable.                                          |
| LOCK005 | remaining_accounts_usage      | planned     | low                               | `ctx.remaining_accounts` is used, so the static footprint is incomplete.     |
| LOCK006 | duplicate_mutable_account_risk| planned     | low                               | Patterns suggest possible duplicate mutable accounts (no overclaim).         |
| LOCK007 | cpi_writable_propagation      | planned     | medium                            | A CPI context passes many accounts as writable (basic heuristic).            |
| LOCK008 | account_footprint_regression  | planned     | medium                            | An instruction's writable-account count increased vs the baseline.           |
| LOCK009 | high_lock_score               | implemented | medium                            | The computed `lock_score` is >= 70.                                          |
| LOCK010 | missing_instruction_mapping   | implemented | low                               | An `Accounts` struct could not be mapped to a handler.                       |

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
