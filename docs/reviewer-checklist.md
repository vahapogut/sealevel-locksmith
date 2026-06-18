# Reviewer Checklist

A five-minute verification path. Run from the repository root with a stable Rust
toolchain.

## Build and test

```bash
cargo build --workspace
```
Expected: builds all three crates successfully.

```bash
cargo test --workspace
```
Expected: all tests pass (89 at v0.1.0), no failures.

## Scan the example fixtures

```bash
cargo run -p locksmith-cli -- scan examples/anchor-basic
```
Expected: 2 instructions (`initialize`, `update_pool`), 0 warnings.

```bash
cargo run -p locksmith-cli -- scan examples/unnecessary-mut
```
Expected: 1 instruction (`read_config`) with one **LOCK001** (low) finding for
`config`.

```bash
cargo run -p locksmith-cli -- scan examples/lock-heavy-swap
```
Expected: 1 instruction (`swap`), `score=100 (high)`, with **LOCK002**, **LOCK003**,
and **LOCK009** findings.

```bash
cargo run -p locksmith-cli -- scan examples/anchor-realistic
```
Expected: 2 instructions mapped across files (`initialize`, `update_config`), with
one **LOCK001** for `stats`.

## Baseline and regression

```bash
cargo run -p locksmith-cli -- baseline examples/lock-heavy-swap --out ./tmp-baseline.json
```
Expected: writes a baseline for 1 instruction. (`tmp-baseline.json` is gitignored.)

```bash
cargo run -p locksmith-cli -- check examples/lock-heavy-swap --baseline ./tmp-baseline.json
```
Expected: "No account-footprint regressions detected." and exit code 0.

## Explain rules

```bash
cargo run -p locksmith-cli -- explain LOCK001
```
Expected: `LOCK001 — possible_unnecessary_mut  [implemented]`, marked heuristic.

```bash
cargo run -p locksmith-cli -- explain LOCK008
```
Expected: `LOCK008 — account_footprint_regression  [implemented]`, describing the
baseline comparison.

## Cleanup

```bash
rm -f ./tmp-baseline.json
```
