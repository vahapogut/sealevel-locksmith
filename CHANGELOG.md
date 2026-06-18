# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/), and this project adheres to
semantic versioning.

## 0.1.0

First feature-frozen release candidate.

### Added

- Anchor `#[derive(Accounts)]` struct discovery, across multiple files and inline
  modules.
- Handler → `Accounts` mapping (`Context<T>`), with the handler body captured for
  mutation heuristics.
- Explicit (`explicit_mut`) and effective (`effective_writable`) writable-account
  modeling with deterministic `writable_reasons`.
- Anchor constraint-implied writability: `init`, `init_if_needed`, `realloc`,
  `close` (source and destination), `zero`, and referenced `payer` /
  `realloc::payer` roles.
- Effective signer inference (`effective_signer`) from the `Signer` type,
  `#[account(signer)]`, and plain non-PDA `init` / `init_if_needed`, with PDA and
  associated-token initialization excluded.
- Conservative `LOCK001` (possible unnecessary explicit `mut`) heuristic that
  honors constraints and CPI-like usage.
- Instruction-level account footprint reports and a deterministic `lock_score`
  (0–100) with `low` / `medium` / `high` labels.
- Implemented rules: `LOCK001`, `LOCK002`, `LOCK003`, `LOCK004`, `LOCK008`,
  `LOCK009`, `LOCK010`. Planned: `LOCK005`, `LOCK006`, `LOCK007`.
- JSON and Markdown reports.
- Baseline snapshots and `LOCK008` account-footprint regression checks, with a
  CI-friendly `--fail-on-regression` failure mode.
- `explain` command documenting every rule and its status.
- Source-only example fixtures: `anchor-basic`, `unnecessary-mut`,
  `lock-heavy-swap`, `anchor-realistic`.
- Unit and end-to-end CLI tests, plus GitHub Actions CI.

### Notes

- Local and read-only: no RPC, network, wallet, private key, seed phrase, or
  transaction signing/sending. This is a static hygiene tool, not a security
  audit.
- `schema_version` is `0.1.0`; reports are deterministic except for the baseline
  `generated_at` timestamp.
