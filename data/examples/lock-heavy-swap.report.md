# Sealevel Locksmith Report

**Project:** `examples/lock-heavy-swap`

## Summary

| Metric | Value |
| --- | --- |
| Instructions | 1 |
| Accounts | 11 |
| Writable accounts | 9 |
| High-lock instructions | 1 |
| Warnings | 3 |

## Instructions

| Instruction | Struct | Total | Writable | Read-only | Signers | lock_score | Label |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| swap | Swap | 11 | 9 | 2 | 1 | 100 | high |

### swap

- Accounts struct: `Swap`
- Total accounts: 11
- Writable: 9
- Read-only: 2
- Signers: 1
- lock_score: 100 (high)

Warnings:

- **LOCK002** (medium): Instruction has 9 writable accounts (budget 6); this instruction is lock-heavy.
- **LOCK003** (high): Account 'token_program' appears to be a program/interface account but is marked mutable.
- **LOCK009** (medium): Instruction lock_score is high (100); consider reducing writable accounts.

---

_This report is a heuristic account-lock footprint report, not a security audit._
