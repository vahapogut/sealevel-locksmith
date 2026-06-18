# Sealevel Locksmith Report

**Project:** `examples/anchor-realistic`

## Summary

| Metric | Value |
| --- | --- |
| Instructions | 2 |
| Accounts | 10 |
| Writable accounts | 5 |
| High-lock instructions | 0 |
| Warnings | 1 |

## Instructions

| Instruction | Struct | Total | Writable | Read-only | Signers | lock_score | Label |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| initialize | Initialize | 4 | 3 | 1 | 2 | 32 | low |
| update_config | UpdateConfig | 6 | 2 | 4 | 2 | 28 | low |

### initialize

- Accounts struct: `Initialize`
- Total accounts: 4
- Writable: 3
- Read-only: 1
- Signers: 2
- lock_score: 32 (low)

No warnings.

### update_config

- Accounts struct: `UpdateConfig`
- Total accounts: 6
- Writable: 2
- Read-only: 4
- Signers: 2
- lock_score: 28 (low)

Warnings:

- **LOCK001** (low): Account 'stats' is marked mutable, but no obvious direct or constraint-driven mutation was detected. This may be unnecessary, but the result is heuristic.

---

_This report is a heuristic account-lock footprint report, not a security audit._
