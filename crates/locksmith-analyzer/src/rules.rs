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

    // LOCK003 / LOCK004: per-account checks (use effective writability).
    for account in &ix.accounts {
        if account.effective_writable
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

        if account.effective_writable && matches!(account.classification, Classification::Sysvar) {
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

/// Whether a rule is implemented in this release or planned for later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleStatus {
    Implemented,
    Planned,
}

/// Human-readable documentation for a rule, returned by `explain`.
#[derive(Debug, Clone)]
pub struct RuleDoc {
    pub code: &'static str,
    pub name: &'static str,
    pub status: RuleStatus,
    pub heuristic: bool,
    pub meaning: &'static str,
    pub severity_behavior: &'static str,
    pub why_solana: &'static str,
}

/// Look up the documentation for a rule code (case-insensitive). Returns `None`
/// for unknown codes.
pub fn explain(code: &str) -> Option<RuleDoc> {
    let upper = code.trim().to_ascii_uppercase();
    RULE_DOCS.iter().find(|d| d.code == upper).cloned()
}

/// All known rule codes, in order.
pub fn all_rule_codes() -> Vec<&'static str> {
    RULE_DOCS.iter().map(|d| d.code).collect()
}

const RULE_DOCS: &[RuleDoc] = &[
    RuleDoc {
        code: "LOCK001",
        name: "possible_unnecessary_mut",
        status: RuleStatus::Implemented,
        heuristic: true,
        meaning: "Flags an account marked #[account(mut)] when no obvious direct or \
                  constraint-driven mutation was detected. It honors Anchor constraints \
                  that imply mutation (init/init_if_needed/close/realloc/zero) and the \
                  fields they reference (payer, realloc::payer, close destination). It may \
                  miss mutations made through helper functions or aliases beyond simple \
                  cases, and it suppresses accounts used in CPI-like to_account_info() \
                  patterns to reduce noise. Treat it as a review prompt, not an instruction \
                  to remove mut.",
        severity_behavior: "low by default; medium when the account is a data_account or \
                            account_loader in an already medium/high lock_score instruction.",
        why_solana: "Marking an account writable when it is never modified widens the \
                     instruction's lock set for no reason, reducing parallelism.",
    },
    RuleDoc {
        code: "LOCK002",
        name: "lock_budget_exceeded",
        status: RuleStatus::Implemented,
        heuristic: true,
        meaning: "Fires when an instruction has more effective writable accounts than the \
                  budget (default 6). Effective writability includes explicit mut plus \
                  constraint-implied writes (init/init_if_needed/realloc/close/zero and \
                  referenced payer/close destination roles).",
        severity_behavior: "medium when writable_accounts > 6, high when > 10.",
        why_solana: "Each writable account is locked for the transaction, so a high \
                     writable count reduces how many transactions can run in parallel.",
    },
    RuleDoc {
        code: "LOCK003",
        name: "mutable_program_account",
        status: RuleStatus::Implemented,
        heuristic: true,
        meaning: "Fires when an account classified as a program or interface account is \
                  marked mutable.",
        severity_behavior: "high.",
        why_solana: "Program/executable accounts should be read-only; marking them \
                     writable locks them unnecessarily and is usually a mistake.",
    },
    RuleDoc {
        code: "LOCK004",
        name: "mutable_sysvar",
        status: RuleStatus::Implemented,
        heuristic: true,
        meaning: "Fires when a sysvar account is marked mutable.",
        severity_behavior: "medium.",
        why_solana: "Sysvars are read-only system accounts; writable sysvars add locks \
                     and indicate a metadata mistake.",
    },
    RuleDoc {
        code: "LOCK005",
        name: "remaining_accounts_usage",
        status: RuleStatus::Planned,
        heuristic: true,
        meaning: "Notes that ctx.remaining_accounts is used, so the static footprint is \
                  incomplete.",
        severity_behavior: "Planned: low. Currently only used as a lock_score input.",
        why_solana: "Dynamic remaining accounts cannot be analyzed statically and may add \
                     writable locks at runtime.",
    },
    RuleDoc {
        code: "LOCK006",
        name: "duplicate_mutable_account_risk",
        status: RuleStatus::Planned,
        heuristic: true,
        meaning: "Flags patterns that suggest the same account could be passed mutably \
                  more than once.",
        severity_behavior: "Planned: low. Not implemented yet.",
        why_solana: "Duplicate mutable accounts can cause self-conflicts and unexpected \
                     lock behavior.",
    },
    RuleDoc {
        code: "LOCK007",
        name: "cpi_writable_propagation",
        status: RuleStatus::Planned,
        heuristic: true,
        meaning: "Flags CPI contexts that forward many accounts as writable.",
        severity_behavior: "Planned: medium. Not implemented yet.",
        why_solana: "Writable accounts passed into a CPI keep their locks, propagating \
                     lock pressure across programs.",
    },
    RuleDoc {
        code: "LOCK008",
        name: "account_footprint_regression",
        status: RuleStatus::Implemented,
        heuristic: true,
        meaning: "Compares the current report against a saved baseline and reports when an \
                  instruction's writable-account count or lock_score increased, or when a \
                  new lock-heavy instruction appeared. Useful in CI to catch regressions \
                  before deployment.",
        severity_behavior: "writable +1/+2 => medium, +3 or crossing the budget => high; \
                            lock_score +15 => medium, label rising to high => high; new \
                            instruction => low, medium if >6 writable, high if score >= 70.",
        why_solana: "Catching footprint growth before merge prevents silently increasing \
                     lock contention as a program evolves.",
    },
    RuleDoc {
        code: "LOCK009",
        name: "high_lock_score",
        status: RuleStatus::Implemented,
        heuristic: true,
        meaning: "Fires when an instruction's lock_score is 70 or higher.",
        severity_behavior: "medium.",
        why_solana: "A high lock_score summarizes a lock-heavy instruction that is likely \
                     to contend with other transactions.",
    },
    RuleDoc {
        code: "LOCK010",
        name: "missing_instruction_mapping",
        status: RuleStatus::Implemented,
        heuristic: true,
        meaning: "Fires when an Accounts struct is found but cannot be mapped to a handler.",
        severity_behavior: "low.",
        why_solana: "Unmapped structs cannot be analyzed at the instruction level, so their \
                     footprint is reported without an instruction context.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AccountField, Instruction, Label};

    fn account(name: &str, writable: bool, classification: Classification) -> AccountField {
        AccountField {
            name: name.to_string(),
            type_name: "X".to_string(),
            explicit_mut: writable,
            effective_writable: writable,
            writable_reasons: if writable {
                vec!["explicit_mut".to_string()]
            } else {
                Vec::new()
            },
            explicit_signer_constraint: false,
            effective_signer: classification == Classification::Signer,
            signer_reasons: if classification == Classification::Signer {
                vec!["signer_type".to_string()]
            } else {
                Vec::new()
            },
            classification,
            constraints: Default::default(),
        }
    }

    fn instruction(accounts: Vec<AccountField>, lock_score: u32) -> Instruction {
        let writable_accounts = accounts.iter().filter(|a| a.effective_writable).count();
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

    #[test]
    fn explain_known_rule_is_useful() {
        let doc = explain("LOCK008").expect("LOCK008 should be documented");
        assert_eq!(doc.code, "LOCK008");
        assert_eq!(doc.status, RuleStatus::Implemented);
        assert!(doc.meaning.to_lowercase().contains("baseline"));
    }

    #[test]
    fn explain_is_case_insensitive() {
        assert!(explain("lock002").is_some());
    }

    #[test]
    fn explain_unknown_rule_is_none() {
        assert!(explain("LOCK999").is_none());
        assert!(explain("nonsense").is_none());
    }
}
