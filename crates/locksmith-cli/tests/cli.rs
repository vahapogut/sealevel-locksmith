//! End-to-end CLI tests. These run the built `locksmith` binary against the
//! committed source-only fixtures. They require no network, RPC, wallet, key, or
//! external service.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn example(name: &str) -> PathBuf {
    workspace_root().join("examples").join(name)
}

fn locksmith() -> Command {
    Command::new(env!("CARGO_BIN_EXE_locksmith"))
}

fn run(args: &[&str]) -> Output {
    locksmith()
        .args(args)
        .output()
        .expect("failed to run locksmith")
}

fn unique_temp(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("locksmith_cli_{name}_{nanos}"))
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn scan_text_output() {
    let out = run(&["scan", example("anchor-basic").to_str().unwrap()]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("Instructions:"));
    assert!(text.contains("initialize"));
}

#[test]
fn scan_json_output() {
    let out = run(&[
        "scan",
        example("anchor-basic").to_str().unwrap(),
        "--output",
        "json",
    ]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("\"schema_version\": \"0.1.0\""));
    assert!(text.contains("\"effective_writable\""));
}

#[test]
fn scan_markdown_output() {
    let out = run(&[
        "scan",
        example("lock-heavy-swap").to_str().unwrap(),
        "--output",
        "markdown",
    ]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("# Sealevel Locksmith Report"));
    assert!(text.contains("not a security audit"));
}

#[test]
fn scan_realistic_fixture_maps_handlers() {
    let out = run(&[
        "scan",
        example("anchor-realistic").to_str().unwrap(),
        "--output",
        "json",
    ]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("\"name\": \"initialize\""));
    assert!(text.contains("\"name\": \"update_config\""));
}

#[test]
fn baseline_then_identical_check_is_clean() {
    let out_file = unique_temp("baseline");
    let baseline = run(&[
        "baseline",
        example("lock-heavy-swap").to_str().unwrap(),
        "--out",
        out_file.to_str().unwrap(),
    ]);
    assert!(baseline.status.success());
    assert!(out_file.exists());

    let check = run(&[
        "check",
        example("lock-heavy-swap").to_str().unwrap(),
        "--baseline",
        out_file.to_str().unwrap(),
        "--fail-on-regression",
    ]);
    assert!(check.status.success(), "identical baseline must exit 0");
    assert!(stdout(&check).contains("No account-footprint regressions"));

    let _ = std::fs::remove_file(&out_file);
}

fn write_old_baseline() -> PathBuf {
    // A baseline with a smaller writable footprint than lock-heavy-swap's swap,
    // so the current report is a high-severity LOCK008 regression.
    let path = unique_temp("oldbaseline").with_extension("json");
    std::fs::create_dir_all(path.parent().unwrap()).ok();
    std::fs::write(
        &path,
        r#"{
  "schema_version": "0.1.0",
  "generated_at": "2026-01-01T00:00:00Z",
  "project_path": "examples/lock-heavy-swap",
  "instructions": [
    {
      "name": "swap",
      "accounts_struct": "Swap",
      "accounts_total": 8,
      "writable_accounts": 6,
      "readonly_accounts": 2,
      "lock_score": 60,
      "label": "medium",
      "accounts": []
    }
  ]
}"#,
    )
    .unwrap();
    path
}

#[test]
fn regression_without_flag_exits_zero() {
    let baseline = write_old_baseline();
    let out = run(&[
        "check",
        example("lock-heavy-swap").to_str().unwrap(),
        "--baseline",
        baseline.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "no flag means exit 0 even on regression"
    );
    assert!(stdout(&out).contains("LOCK008"));
    let _ = std::fs::remove_file(&baseline);
}

#[test]
fn regression_with_flag_exits_nonzero() {
    let baseline = write_old_baseline();
    let out = run(&[
        "check",
        example("lock-heavy-swap").to_str().unwrap(),
        "--baseline",
        baseline.to_str().unwrap(),
        "--fail-on-regression",
    ]);
    assert!(
        !out.status.success(),
        "regression with flag must exit non-zero"
    );
    assert_eq!(out.status.code(), Some(1));
    let _ = std::fs::remove_file(&baseline);
}

#[test]
fn explain_lock001() {
    let out = run(&["explain", "LOCK001"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("LOCK001"));
    assert!(text.contains("implemented"));
}

#[test]
fn explain_lock008() {
    let out = run(&["explain", "LOCK008"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("baseline"));
}

#[test]
fn explain_planned_rule_says_planned() {
    let out = run(&["explain", "LOCK005"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("planned"));
}

#[test]
fn unknown_rule_errors() {
    let out = run(&["explain", "LOCK999"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("unknown rule"));
}

#[test]
fn nonexistent_path_errors() {
    let out = run(&["scan", "./definitely-does-not-exist-xyz"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("does not exist"));
}

#[test]
fn file_instead_of_directory_errors() {
    // Point scan at a file (this test source) rather than a directory.
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let out = run(&["scan", file.to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("expected a directory"));
}

#[test]
fn missing_baseline_errors() {
    let out = run(&[
        "check",
        example("anchor-basic").to_str().unwrap(),
        "--baseline",
        "./no-such-baseline.json",
    ]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("baseline"));
}

#[test]
fn unsupported_output_value_errors() {
    let out = run(&[
        "scan",
        example("anchor-basic").to_str().unwrap(),
        "--output",
        "yaml",
    ]);
    assert!(!out.status.success());
}
