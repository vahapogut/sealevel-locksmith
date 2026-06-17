//! Baseline diff: LOCK008 account-footprint regression detection.
//!
//! Instructions are matched by name first, then by accounts struct. Removed
//! instructions are reported as informational notes only (not failures in v0.1).

use crate::baseline::{Baseline, BaselineInstruction};
use crate::model::{Instruction, Label, Report, Severity, Warning};
use crate::rules::LOCK_BUDGET;

/// Result of comparing a current report against a baseline.
#[derive(Debug, Clone, Default)]
pub struct DiffOutcome {
    /// LOCK008 regression warnings.
    pub regressions: Vec<Warning>,
    /// Names of instructions present in the baseline but not in the current report.
    pub removed: Vec<String>,
}

/// True if any regression is medium or high (i.e. should fail CI).
pub fn has_failing_regression(regressions: &[Warning]) -> bool {
    regressions
        .iter()
        .any(|w| matches!(w.severity, Severity::Medium | Severity::High))
}

/// Compare `current` against `baseline` and produce LOCK008 warnings.
pub fn diff(baseline: &Baseline, current: &Report) -> DiffOutcome {
    let mut outcome = DiffOutcome::default();

    for cur in &current.instructions {
        match match_baseline(baseline, cur) {
            Some(base) => {
                if let Some(w) = writable_regression(base, cur) {
                    outcome.regressions.push(w);
                }
                if let Some(w) = score_regression(base, cur) {
                    outcome.regressions.push(w);
                }
            }
            None => outcome.regressions.push(new_instruction(cur)),
        }
    }

    for base in &baseline.instructions {
        let still_present = current
            .instructions
            .iter()
            .any(|c| c.name == base.name || c.accounts_struct == base.accounts_struct);
        if !still_present {
            outcome.removed.push(base.name.clone());
        }
    }

    outcome
}

fn match_baseline<'a>(
    baseline: &'a Baseline,
    cur: &Instruction,
) -> Option<&'a BaselineInstruction> {
    baseline
        .instructions
        .iter()
        .find(|b| b.name == cur.name)
        .or_else(|| {
            baseline
                .instructions
                .iter()
                .find(|b| b.accounts_struct == cur.accounts_struct)
        })
}

/// Case A: writable account count increased.
fn writable_regression(base: &BaselineInstruction, cur: &Instruction) -> Option<Warning> {
    if cur.writable_accounts <= base.writable_accounts {
        return None;
    }
    let delta = cur.writable_accounts - base.writable_accounts;
    let crosses_budget =
        cur.writable_accounts > LOCK_BUDGET && base.writable_accounts <= LOCK_BUDGET;
    let severity = if delta >= 3 || crosses_budget {
        Severity::High
    } else {
        Severity::Medium
    };
    Some(Warning {
        rule: "LOCK008".to_string(),
        severity,
        account: None,
        message: format!(
            "Instruction '{}' writable account count increased from {} to {}.",
            cur.name, base.writable_accounts, cur.writable_accounts
        ),
        instruction: Some(cur.name.clone()),
    })
}

/// Case B: lock_score increased significantly.
fn score_regression(base: &BaselineInstruction, cur: &Instruction) -> Option<Warning> {
    if cur.lock_score <= base.lock_score {
        return None;
    }
    let delta = cur.lock_score - base.lock_score;
    let became_high = matches!(cur.label, Label::High) && !matches!(base.label, Label::High);
    if !became_high && delta < 15 {
        return None;
    }
    let severity = if became_high {
        Severity::High
    } else {
        Severity::Medium
    };
    Some(Warning {
        rule: "LOCK008".to_string(),
        severity,
        account: None,
        message: format!(
            "Instruction '{}' lock_score increased from {} to {}.",
            cur.name, base.lock_score, cur.lock_score
        ),
        instruction: Some(cur.name.clone()),
    })
}

/// Case C: a new instruction appeared in the current report.
fn new_instruction(cur: &Instruction) -> Warning {
    let severity = if cur.lock_score >= 70 {
        Severity::High
    } else if cur.writable_accounts > 6 {
        Severity::Medium
    } else {
        Severity::Low
    };
    Warning {
        rule: "LOCK008".to_string(),
        severity,
        account: None,
        message: format!(
            "New instruction '{}' appears in current report and has {} writable accounts.",
            cur.name, cur.writable_accounts
        ),
        instruction: Some(cur.name.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::baseline::Baseline;
    use crate::model::{Instruction, Project, Summary};

    fn make_instruction(name: &str, writable: usize, score: u32, label: Label) -> Instruction {
        Instruction {
            name: name.to_string(),
            accounts_struct: format!("{name}Ctx"),
            accounts_total: writable + 1,
            writable_accounts: writable,
            readonly_accounts: 1,
            signers: 0,
            program_accounts: 0,
            sysvar_accounts: 0,
            unchecked_accounts: 0,
            remaining_accounts_usage: false,
            lock_score: score,
            label,
            accounts: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn make_report(instructions: Vec<Instruction>) -> Report {
        Report {
            schema_version: "0.1.0".to_string(),
            project: Project {
                path: "x".to_string(),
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

    fn baseline_of(instructions: Vec<Instruction>) -> Baseline {
        Baseline::from_report(&make_report(instructions), "t".to_string())
    }

    #[test]
    fn identical_has_no_regression() {
        let ix = vec![make_instruction("swap", 4, 40, Label::Medium)];
        let baseline = baseline_of(ix.clone());
        let outcome = diff(&baseline, &make_report(ix));
        assert!(outcome.regressions.is_empty());
        assert!(!has_failing_regression(&outcome.regressions));
    }

    #[test]
    fn small_writable_increase_is_medium() {
        let baseline = baseline_of(vec![make_instruction("swap", 4, 40, Label::Medium)]);
        let current = make_report(vec![make_instruction("swap", 5, 42, Label::Medium)]);
        let outcome = diff(&baseline, &current);
        let w = outcome
            .regressions
            .iter()
            .find(|w| w.message.contains("writable"))
            .unwrap();
        assert_eq!(w.rule, "LOCK008");
        assert_eq!(w.severity, Severity::Medium);
        assert!(has_failing_regression(&outcome.regressions));
    }

    #[test]
    fn large_writable_increase_is_high() {
        let baseline = baseline_of(vec![make_instruction("swap", 4, 40, Label::Medium)]);
        let current = make_report(vec![make_instruction("swap", 7, 50, Label::Medium)]);
        let outcome = diff(&baseline, &current);
        let w = outcome
            .regressions
            .iter()
            .find(|w| w.message.contains("writable"))
            .unwrap();
        assert_eq!(w.severity, Severity::High);
    }

    #[test]
    fn score_increase_to_high_is_high() {
        let baseline = baseline_of(vec![make_instruction("swap", 4, 40, Label::Medium)]);
        // writable unchanged so only the score regression fires.
        let current = make_report(vec![make_instruction("swap", 4, 80, Label::High)]);
        let outcome = diff(&baseline, &current);
        let w = outcome
            .regressions
            .iter()
            .find(|w| w.message.contains("lock_score"))
            .unwrap();
        assert_eq!(w.severity, Severity::High);
    }

    #[test]
    fn new_instruction_is_reported() {
        let baseline = baseline_of(vec![make_instruction("swap", 4, 40, Label::Medium)]);
        let current = make_report(vec![
            make_instruction("swap", 4, 40, Label::Medium),
            make_instruction("rebalance", 8, 72, Label::High),
        ]);
        let outcome = diff(&baseline, &current);
        let w = outcome
            .regressions
            .iter()
            .find(|w| w.message.contains("New instruction"))
            .unwrap();
        assert_eq!(w.severity, Severity::High);
    }

    #[test]
    fn removed_instruction_is_informational_not_failing() {
        let baseline = baseline_of(vec![
            make_instruction("swap", 4, 40, Label::Medium),
            make_instruction("close", 1, 10, Label::Low),
        ]);
        let current = make_report(vec![make_instruction("swap", 4, 40, Label::Medium)]);
        let outcome = diff(&baseline, &current);
        assert_eq!(outcome.removed, vec!["close".to_string()]);
        assert!(!has_failing_regression(&outcome.regressions));
    }
}
