# Security Policy

## Model

Sealevel Locksmith is a **local, read-only source analyzer**. It:

- parses Anchor/Rust source files on your machine and prints reports;
- never asks for, reads, or stores private keys, seed phrases, or mnemonics;
- never connects to an RPC endpoint or any network service;
- never signs or sends transactions;
- has no database, no hosted API, and no web UI.

Its findings are **heuristic static signals**, not security-audit results, and do
not prove that a program is safe, performant, or optimized.

## Reporting a vulnerability

If you find a security issue in Sealevel Locksmith itself (for example, a way to
make the analyzer crash, hang, or behave unsafely on attacker-controlled input),
please report it privately:

- Preferred: open a report via **GitHub Security Advisories** on this repository
  (Security tab → "Report a vulnerability"), if enabled.
- Otherwise, open a regular GitHub issue describing the problem **without**
  including any sensitive data.

Please do not include private keys, seed phrases, credentials, or other secrets in
any report — this tool never needs them, and neither do we.

## Supported versions

This project is at `0.1.0` (pre-release). Security fixes target the latest commit
on the default branch.
