# Sealevel Locksmith Report

**Project:** `examples/unnecessary-mut`

## Summary

| Metric | Value |
| --- | --- |
| Instructions | 1 |
| Accounts | 2 |
| Writable accounts | 1 |
| High-lock instructions | 0 |
| Warnings | 1 |

## Instructions

| Instruction | Struct | Total | Writable | Read-only | Signers | lock_score | Label |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| read_config | ReadConfig | 2 | 1 | 1 | 1 | 12 | low |

### read_config

- Accounts struct: `ReadConfig`
- Total accounts: 2
- Writable: 1
- Read-only: 1
- Signers: 1
- lock_score: 12 (low)

Warnings:

- **LOCK001** (low): Account 'config' is marked mutable, but no obvious direct mutation was detected in the mapped handler. This may be unnecessary, but the result is heuristic.

---

_This report is a heuristic account-lock footprint report, not a security audit._
