//! The deterministic rule engine.
//!
//! This pass implements LOCK002, LOCK003, LOCK004, LOCK009 (per instruction) and
//! LOCK010 (project level). All rules are heuristic; messages avoid claiming a
//! security finding. LOCK001 (mutation analysis), CPI rules, and baseline/diff
//! rules are intentionally deferred to later phases.

use crate::model::{Classification, Instruction, Severity, Warning};

/// Default writable-account budget for LOCK002.
pub const LOCK_BUDGET: usize = 6;

/// Score at or above which LOCK009 fires.
pub const HIGH_LOCK_SCORE: u32 = 70;

/// Evaluate the per-instruction rules and return their warnings in a stable
/// order (LOCK002, then LOCK003/LOCK004 per account, then LOCK009).
pub fn evaluate_instruction(ix: &Instruction) -> Vec<Warning> {
    let mut warnings = Vec::new();

    // LOCK002: too many writable accounts.
    if ix.writable_accounts > LOCK_BUDGET {
        let severity = if ix.writable_accounts > 10 {
            Severity::High
        } else {
            Severity::Medium
        };
        warnings.push(Warning {
            rule: "LOCK002".to_string(),
            severity,
            account: None,
            message: format!(
                "Instruction has {} writable accounts (budget {}); this instruction is lock-heavy.",
                ix.writable_accounts, LOCK_BUDGET
            ),
            instruction: Some(ix.name.clone()),
        });
    }

    // LOCK003 / LOCK004: per-account checks.
    for account in &ix.accounts {
        if account.mutable
            && matches!(
                account.classification,
                Classification::Program | Classification::Interface
            )
        {
            warnings.push(Warning {
                rule: "LOCK003".to_string(),
                severity: Severity::High,
                account: Some(account.name.clone()),
                message: format!(
                    "Account '{}' appears to be a program/interface account but is marked mutable.",
                    account.name
                ),
                instruction: Some(ix.name.clone()),
            });
        }

        if account.mutable && matches!(account.classification, Classification::Sysvar) {
            warnings.push(Warning {
                rule: "LOCK004".to_string(),
                severity: Severity::Medium,
                account: Some(account.name.clone()),
                message: format!("Sysvar account '{}' is marked mutable.", account.name),
                instruction: Some(ix.name.clone()),
            });
        }
    }

    // LOCK009: high lock score.
    if ix.lock_score >= HIGH_LOCK_SCORE {
        warnings.push(Warning {
            rule: "LOCK009".to_string(),
            severity: Severity::Medium,
            account: None,
            message: format!(
                "Instruction lock_score is high ({}); consider reducing writable accounts.",
                ix.lock_score
            ),
            instruction: Some(ix.name.clone()),
        });
    }

    warnings
}

/// LOCK010: an `Accounts` struct could not be mapped to any handler.
pub fn missing_mapping_warning(struct_name: &str) -> Warning {
    Warning {
        rule: "LOCK010".to_string(),
        severity: Severity::Low,
        account: None,
        message: format!(
            "Accounts struct '{struct_name}' could not be mapped to a handler; \
             it is reported without instruction context."
        ),
        instruction: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AccountField, Instruction, Label};

    fn account(name: &str, mutable: bool, classification: Classification) -> AccountField {
        AccountField {
            name: name.to_string(),
            type_name: "X".to_string(),
            mutable,
            signer: classification == Classification::Signer,
            classification,
        }
    }

    fn instruction(accounts: Vec<AccountField>, lock_score: u32) -> Instruction {
        let writable_accounts = accounts.iter().filter(|a| a.mutable).count();
        Instruction {
            name: "ix".to_string(),
            accounts_struct: "Ix".to_string(),
            accounts_total: accounts.len(),
            writable_accounts,
            readonly_accounts: accounts.len() - writable_accounts,
            signers: 0,
            program_accounts: 0,
            sysvar_accounts: 0,
            unchecked_accounts: 0,
            remaining_accounts_usage: false,
            lock_score,
            label: Label::Low,
            accounts,
            warnings: Vec::new(),
        }
    }

    fn rules_of(warnings: &[Warning]) -> Vec<&str> {
        warnings.iter().map(|w| w.rule.as_str()).collect()
    }

    #[test]
    fn lock002_fires_above_budget() {
        let accounts = (0..7)
            .map(|i| account(&format!("a{i}"), true, Classification::DataAccount))
            .collect();
        let warnings = evaluate_instruction(&instruction(accounts, 0));
        let lock002: Vec<_> = warnings.iter().filter(|w| w.rule == "LOCK002").collect();
        assert_eq!(lock002.len(), 1);
        assert_eq!(lock002[0].severity, Severity::Medium);
    }

    #[test]
    fn lock002_high_severity_above_ten() {
        let accounts = (0..11)
            .map(|i| account(&format!("a{i}"), true, Classification::DataAccount))
            .collect();
        let warnings = evaluate_instruction(&instruction(accounts, 0));
        let lock002 = warnings.iter().find(|w| w.rule == "LOCK002").unwrap();
        assert_eq!(lock002.severity, Severity::High);
    }

    #[test]
    fn lock003_fires_on_mutable_program() {
        let accounts = vec![account("token_program", true, Classification::Program)];
        let warnings = evaluate_instruction(&instruction(accounts, 0));
        let w = warnings.iter().find(|w| w.rule == "LOCK003").unwrap();
        assert_eq!(w.severity, Severity::High);
        assert_eq!(w.account.as_deref(), Some("token_program"));
    }

    #[test]
    fn lock004_fires_on_mutable_sysvar() {
        let accounts = vec![account("rent", true, Classification::Sysvar)];
        let warnings = evaluate_instruction(&instruction(accounts, 0));
        let w = warnings.iter().find(|w| w.rule == "LOCK004").unwrap();
        assert_eq!(w.severity, Severity::Medium);
    }

    #[test]
    fn lock009_fires_on_high_score() {
        let warnings = evaluate_instruction(&instruction(vec![], 80));
        assert!(rules_of(&warnings).contains(&"LOCK009"));
    }

    #[test]
    fn clean_instruction_has_no_warnings() {
        let accounts = vec![
            account("pool", true, Classification::DataAccount),
            account("authority", false, Classification::Signer),
        ];
        let warnings = evaluate_instruction(&instruction(accounts, 20));
        assert!(warnings.is_empty());
    }

    #[test]
    fn lock010_is_low_severity() {
        let w = missing_mapping_warning("Orphan");
        assert_eq!(w.rule, "LOCK010");
        assert_eq!(w.severity, Severity::Low);
        assert!(w.instruction.is_none());
    }
}
