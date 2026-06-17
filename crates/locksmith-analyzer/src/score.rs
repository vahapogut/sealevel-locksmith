//! Deterministic `lock_score` computation.
//!
//! `lock_score` is an account-lock footprint signal, **not** a security score or
//! a performance guarantee. The weighting is intentionally simple and stable so
//! that the score is reproducible across runs and useful as a CI signal.

use crate::model::Label;

/// Inputs to the score, all derived from an instruction's accounts.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScoreInputs {
    pub writable_accounts: usize,
    pub accounts_total: usize,
    pub remaining_accounts_usage: bool,
    pub mutable_program_or_interface: usize,
    pub mutable_sysvar: usize,
}

/// Compute a 0-100 lock score from the inputs.
///
/// - +8 per writable account
/// - +2 per total account
/// - +10 if `remaining_accounts` is used
/// - +10 per mutable program/interface account
/// - +10 per mutable sysvar
/// - capped at 100
pub fn lock_score(inputs: &ScoreInputs) -> u32 {
    let mut score: u32 = 0;
    score += 8 * inputs.writable_accounts as u32;
    score += 2 * inputs.accounts_total as u32;
    if inputs.remaining_accounts_usage {
        score += 10;
    }
    score += 10 * inputs.mutable_program_or_interface as u32;
    score += 10 * inputs.mutable_sysvar as u32;
    score.min(100)
}

/// Map a score to a label: `low` (< 35), `medium` (35-69), `high` (>= 70).
pub fn label_for(score: u32) -> Label {
    if score >= 70 {
        Label::High
    } else if score >= 35 {
        Label::Medium
    } else {
        Label::Low
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_and_caps() {
        // 3 writable (24) + 5 total (10) = 34 -> low.
        let s = lock_score(&ScoreInputs {
            writable_accounts: 3,
            accounts_total: 5,
            ..Default::default()
        });
        assert_eq!(s, 34);
        assert_eq!(label_for(s), Label::Low);

        // 8 writable (64) + 10 total (20) = 84 -> high, no cap needed.
        let s = lock_score(&ScoreInputs {
            writable_accounts: 8,
            accounts_total: 10,
            ..Default::default()
        });
        assert_eq!(s, 84);
        assert_eq!(label_for(s), Label::High);

        // Extreme inputs cap at 100.
        let s = lock_score(&ScoreInputs {
            writable_accounts: 20,
            accounts_total: 20,
            remaining_accounts_usage: true,
            mutable_program_or_interface: 2,
            mutable_sysvar: 1,
        });
        assert_eq!(s, 100);
    }

    #[test]
    fn extra_weights_apply() {
        // 4 writable (32) + 6 total (12) + remaining (10) + 1 mutable program (10) = 64.
        let s = lock_score(&ScoreInputs {
            writable_accounts: 4,
            accounts_total: 6,
            remaining_accounts_usage: true,
            mutable_program_or_interface: 1,
            mutable_sysvar: 0,
        });
        assert_eq!(s, 64);
        assert_eq!(label_for(s), Label::Medium);
    }
}
