# Grant Roadmap

Sealevel Locksmith is positioned as **public-good Solana developer tooling**: an
open-source declared writable-account footprint and Anchor account-lock hygiene
analyzer. It is not a security audit tool, formal verifier, transaction optimizer,
reverse-engineering toolkit, or explorer.

## v0.1 (current, feature-frozen)

- Anchor `Accounts` discovery and cross-file handler mapping.
- Explicit vs effective writable modeling, including Anchor constraint-implied
  writability and effective signer inference.
- Implemented rules: LOCK001, LOCK002, LOCK003, LOCK004, LOCK008, LOCK009,
  LOCK010.
- Deterministic `lock_score`, JSON/Markdown reports, baseline + LOCK008 regression
  checks with a CI-friendly failure mode.
- Source-only example fixtures, unit and end-to-end CLI tests, and CI.

## Planned milestones

1. **LOCK005 / LOCK006 / LOCK007** — remaining_accounts usage, duplicate mutable
   account risk, and CPI writable propagation heuristics.
2. **Deeper mutation analysis** — reduce LOCK001 false negatives (helper functions,
   more alias forms) while staying conservative.
3. **IDL-aware reporting** — optional cross-check against a generated IDL.
4. **Client-side footprint analysis** — analyze declared `AccountMeta` lists.
5. **Packaged GitHub Action** and PR comment integration.
6. **Lock-budget configuration file** for per-project thresholds.
7. **More example programs** and an Anchor integration guide.
8. **Documentation site.**

## Non-goals

Security audits, formal verification, runtime performance guarantees, transaction
size optimization, reverse engineering, explorer functionality, wallet/key
handling, and any network/RPC/transaction capability.
