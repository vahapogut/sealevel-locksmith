//! Baseline snapshot: a compact, comparable record of a project's instruction
//! footprint, used by `check` to detect regressions (LOCK008).

use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

use crate::model::{Label, Report};

/// Schema version of the baseline file format.
pub const BASELINE_SCHEMA_VERSION: &str = "0.1.0";

/// A saved baseline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Baseline {
    pub schema_version: String,
    pub generated_at: String,
    pub project_path: String,
    pub instructions: Vec<BaselineInstruction>,
}

/// One instruction's footprint, as captured in a baseline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaselineInstruction {
    pub name: String,
    pub accounts_struct: String,
    pub accounts_total: usize,
    pub writable_accounts: usize,
    pub readonly_accounts: usize,
    pub lock_score: u32,
    pub label: Label,
    pub accounts: Vec<BaselineAccount>,
}

/// An account name and its effective writability, captured in a baseline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaselineAccount {
    pub name: String,
    pub effective_writable: bool,
}

impl Baseline {
    /// Build a baseline from a report and a timestamp.
    pub fn from_report(report: &Report, generated_at: String) -> Self {
        let instructions = report
            .instructions
            .iter()
            .map(|i| BaselineInstruction {
                name: i.name.clone(),
                accounts_struct: i.accounts_struct.clone(),
                accounts_total: i.accounts_total,
                writable_accounts: i.writable_accounts,
                readonly_accounts: i.readonly_accounts,
                lock_score: i.lock_score,
                label: i.label,
                accounts: i
                    .accounts
                    .iter()
                    .map(|a| BaselineAccount {
                        name: a.name.clone(),
                        effective_writable: a.effective_writable,
                    })
                    .collect(),
            })
            .collect();

        Baseline {
            schema_version: BASELINE_SCHEMA_VERSION.to_string(),
            generated_at,
            project_path: report.project.path.clone(),
            instructions,
        }
    }
}

/// Current UTC time as an RFC 3339 / ISO-8601 string.
pub fn now_iso8601() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "unknown".to_string())
}

/// Serialize a baseline to pretty JSON.
pub fn to_json_string(baseline: &Baseline) -> Result<String> {
    Ok(serde_json::to_string_pretty(baseline)?)
}

/// Write a baseline JSON file.
pub fn save(baseline: &Baseline, path: &Path) -> Result<()> {
    let json = to_json_string(baseline)?;
    std::fs::write(path, json)
        .with_context(|| format!("failed to write baseline {}", path.display()))?;
    Ok(())
}

/// Read a baseline JSON file, validating its schema version.
pub fn load(path: &Path) -> Result<Baseline> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read baseline {}", path.display()))?;
    let baseline: Baseline = serde_json::from_str(&text)
        .with_context(|| format!("failed to parse baseline {}", path.display()))?;
    if baseline.schema_version != BASELINE_SCHEMA_VERSION {
        bail!(
            "unsupported baseline schema version '{}' in {} (this build supports '{}')",
            baseline.schema_version,
            path.display(),
            BASELINE_SCHEMA_VERSION
        );
    }
    Ok(baseline)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Instruction, Project, Summary};

    fn report_with(instructions: Vec<Instruction>) -> Report {
        Report {
            schema_version: "0.1.0".to_string(),
            project: Project {
                path: "examples/x".to_string(),
            },
            summary: Summary {
                instructions_total: instructions.len(),
                accounts_total: 0,
                writable_accounts_total: 0,
                high_lock_instructions: 0,
                warnings_total: 0,
            },
            instructions,
            accounts_structs: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn instruction(name: &str, writable: usize, score: u32) -> Instruction {
        Instruction {
            name: name.to_string(),
            accounts_struct: "S".to_string(),
            accounts_total: writable,
            writable_accounts: writable,
            readonly_accounts: 0,
            signers: 0,
            program_accounts: 0,
            sysvar_accounts: 0,
            unchecked_accounts: 0,
            remaining_accounts_usage: false,
            lock_score: score,
            label: Label::Low,
            accounts: Vec::new(),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn round_trips_through_json() {
        let report = report_with(vec![instruction("swap", 3, 40)]);
        let baseline = Baseline::from_report(&report, "2026-06-18T00:00:00Z".to_string());
        let json = to_json_string(&baseline).unwrap();
        let parsed: Baseline = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, baseline);
        assert_eq!(parsed.instructions[0].name, "swap");
        assert_eq!(parsed.generated_at, "2026-06-18T00:00:00Z");
    }

    #[test]
    fn load_rejects_malformed_json() {
        let dir = std::env::temp_dir().join("locksmith_baseline_bad");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("bad.json");
        std::fs::write(&path, "{ not valid json").unwrap();
        let err = load(&path).unwrap_err();
        assert!(err.to_string().contains("parse baseline"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_rejects_unsupported_schema_version() {
        let dir = std::env::temp_dir().join("locksmith_baseline_ver");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("v2.json");
        std::fs::write(
            &path,
            r#"{"schema_version":"9.9.9","generated_at":"t","project_path":"x","instructions":[]}"#,
        )
        .unwrap();
        let err = load(&path).unwrap_err();
        assert!(err
            .to_string()
            .contains("unsupported baseline schema version"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
