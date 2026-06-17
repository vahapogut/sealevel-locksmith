# Sealevel Locksmith Report

**Project:** `examples/anchor-basic`

## Summary

| Metric | Value |
| --- | --- |
| Instructions | 2 |
| Accounts | 5 |
| Writable accounts | 2 |
| High-lock instructions | 0 |
| Warnings | 0 |

## Instructions

| Instruction | Struct | Total | Writable | Read-only | Signers | lock_score | Label |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| initialize | Initialize | 3 | 1 | 2 | 1 | 14 | low |
| update_pool | UpdatePool | 2 | 1 | 1 | 1 | 12 | low |

### initialize

- Accounts struct: `Initialize`
- Total accounts: 3
- Writable: 1
- Read-only: 2
- Signers: 1
- lock_score: 14 (low)

No warnings.

### update_pool

- Accounts struct: `UpdatePool`
- Total accounts: 2
- Writable: 1
- Read-only: 1
- Signers: 1
- lock_score: 12 (low)

No warnings.

---

_This report is a heuristic account-lock footprint report, not a security audit._
