//! Simple, readable Markdown rendering of a [`Report`].

use std::fmt::Write;

use locksmith_analyzer::model::{Label, Report, Severity};

/// Disclaimer printed at the bottom of every Markdown report.
pub const DISCLAIMER: &str =
    "This report is a heuristic account-lock footprint report, not a security audit.";

/// Render a report as a Markdown document.
pub fn to_markdown(report: &Report) -> String {
    let mut out = String::new();

    let _ = writeln!(out, "# Sealevel Locksmith Report");
    let _ = writeln!(out);
    let _ = writeln!(out, "**Project:** `{}`", report.project.path);
    let _ = writeln!(out);

    // Summary.
    let s = &report.summary;
    let _ = writeln!(out, "## Summary");
    let _ = writeln!(out);
    let _ = writeln!(out, "| Metric | Value |");
    let _ = writeln!(out, "| --- | --- |");
    let _ = writeln!(out, "| Instructions | {} |", s.instructions_total);
    let _ = writeln!(out, "| Accounts | {} |", s.accounts_total);
    let _ = writeln!(out, "| Writable accounts | {} |", s.writable_accounts_total);
    let _ = writeln!(
        out,
        "| High-lock instructions | {} |",
        s.high_lock_instructions
    );
    let _ = writeln!(out, "| Warnings | {} |", s.warnings_total);
    let _ = writeln!(out);

    // Instruction table.
    let _ = writeln!(out, "## Instructions");
    let _ = writeln!(out);
    if report.instructions.is_empty() {
        let _ = writeln!(out, "_No instructions were mapped._");
        let _ = writeln!(out);
    } else {
        let _ = writeln!(
            out,
            "| Instruction | Struct | Total | Writable | Read-only | Signers | lock_score | Label |"
        );
        let _ = writeln!(
            out,
            "| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |"
        );
        for ix in &report.instructions {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} | {} | {} |",
                ix.name,
                ix.accounts_struct,
                ix.accounts_total,
                ix.writable_accounts,
                ix.readonly_accounts,
                ix.signers,
                ix.lock_score,
                label_str(ix.label),
            );
        }
        let _ = writeln!(out);

        // Per-instruction detail.
        for ix in &report.instructions {
            let _ = writeln!(out, "### {}", ix.name);
            let _ = writeln!(out);
            let _ = writeln!(out, "- Accounts struct: `{}`", ix.accounts_struct);
            let _ = writeln!(out, "- Total accounts: {}", ix.accounts_total);
            let _ = writeln!(out, "- Writable: {}", ix.writable_accounts);
            let _ = writeln!(out, "- Read-only: {}", ix.readonly_accounts);
            let _ = writeln!(out, "- Signers: {}", ix.signers);
            let _ = writeln!(
                out,
                "- lock_score: {} ({})",
                ix.lock_score,
                label_str(ix.label)
            );
            let _ = writeln!(out);
            if ix.warnings.is_empty() {
                let _ = writeln!(out, "No warnings.");
            } else {
                let _ = writeln!(out, "Warnings:");
                let _ = writeln!(out);
                for w in &ix.warnings {
                    let _ = writeln!(
                        out,
                        "- **{}** ({}): {}",
                        w.rule,
                        severity_str(w.severity),
                        w.message
                    );
                }
            }
            let _ = writeln!(out);
        }
    }

    // Project-level warnings without an instruction context (e.g. LOCK010).
    let orphans: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.instruction.is_none())
        .collect();
    if !orphans.is_empty() {
        let _ = writeln!(out, "## Project-level warnings");
        let _ = writeln!(out);
        for w in orphans {
            let _ = writeln!(
                out,
                "- **{}** ({}): {}",
                w.rule,
                severity_str(w.severity),
                w.message
            );
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "---");
    let _ = writeln!(out);
    let _ = writeln!(out, "_{DISCLAIMER}_");

    out
}

fn label_str(label: Label) -> &'static str {
    match label {
        Label::Low => "low",
        Label::Medium => "medium",
        Label::High => "high",
    }
}

fn severity_str(severity: Severity) -> &'static str {
    match severity {
        Severity::Low => "low",
        Severity::Medium => "medium",
        Severity::High => "high",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use locksmith_analyzer::model::{
        AccountField, Classification, Instruction, Project, Report, Summary, Warning,
    };

    fn report() -> Report {
        let account = AccountField {
            name: "pool".to_string(),
            type_name: "Account".to_string(),
            explicit_mut: true,
            effective_writable: true,
            writable_reasons: vec!["explicit_mut".to_string()],
            explicit_signer_constraint: false,
            effective_signer: false,
            signer_reasons: Vec::new(),
            classification: Classification::DataAccount,
            constraints: Default::default(),
        };
        Report {
            schema_version: "0.1.0".to_string(),
            project: Project {
                path: "examples/lock-heavy-swap".to_string(),
            },
            summary: Summary {
                instructions_total: 1,
                accounts_total: 1,
                writable_accounts_total: 1,
                high_lock_instructions: 1,
                warnings_total: 1,
            },
            instructions: vec![Instruction {
                name: "swap".to_string(),
                accounts_struct: "Swap".to_string(),
                accounts_total: 1,
                writable_accounts: 1,
                readonly_accounts: 0,
                signers: 0,
                program_accounts: 0,
                sysvar_accounts: 0,
                unchecked_accounts: 0,
                remaining_accounts_usage: false,
                lock_score: 100,
                label: Label::High,
                accounts: vec![account],
                warnings: vec![Warning {
                    rule: "LOCK009".to_string(),
                    severity: Severity::Medium,
                    account: None,
                    message: "Instruction lock_score is high (100).".to_string(),
                    instruction: Some("swap".to_string()),
                }],
            }],
            accounts_structs: Vec::new(),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn markdown_contains_key_fields() {
        let md = to_markdown(&report());
        assert!(md.contains("examples/lock-heavy-swap"));
        assert!(md.contains("swap"));
        assert!(md.contains("100"));
        assert!(md.contains("LOCK009"));
        assert!(md.contains(DISCLAIMER));
    }
}
