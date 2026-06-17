//! Stable, pretty-printed JSON rendering of a [`Report`].

use anyhow::Result;
use locksmith_analyzer::model::Report;

/// Serialize a report to a pretty JSON string.
pub fn to_json_string(report: &Report) -> Result<String> {
    Ok(serde_json::to_string_pretty(report)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use locksmith_analyzer::model::{
        AccountField, AccountsStruct, Classification, Instruction, Label, Project, Report, Summary,
    };

    fn sample_report() -> Report {
        let pool = AccountField {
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
        let authority = AccountField {
            name: "authority".to_string(),
            type_name: "Signer".to_string(),
            explicit_mut: false,
            effective_writable: false,
            writable_reasons: Vec::new(),
            explicit_signer_constraint: false,
            effective_signer: true,
            signer_reasons: vec!["signer_type".to_string()],
            classification: Classification::Signer,
            constraints: Default::default(),
        };
        Report {
            schema_version: "0.1.0".to_string(),
            project: Project {
                path: "examples/anchor-basic".to_string(),
            },
            summary: Summary {
                instructions_total: 1,
                accounts_total: 2,
                writable_accounts_total: 1,
                high_lock_instructions: 0,
                warnings_total: 0,
            },
            instructions: vec![Instruction {
                name: "update_pool".to_string(),
                accounts_struct: "UpdatePool".to_string(),
                accounts_total: 2,
                writable_accounts: 1,
                readonly_accounts: 1,
                signers: 1,
                program_accounts: 0,
                sysvar_accounts: 0,
                unchecked_accounts: 0,
                remaining_accounts_usage: false,
                lock_score: 12,
                label: Label::Low,
                accounts: vec![pool.clone(), authority.clone()],
                warnings: Vec::new(),
            }],
            accounts_structs: vec![AccountsStruct {
                name: "UpdatePool".to_string(),
                fields: vec![pool, authority],
            }],
            warnings: Vec::new(),
        }
    }

    #[test]
    fn serializes_expected_shape() {
        let report = sample_report();
        let json = to_json_string(&report).unwrap();

        assert!(json.contains("\"schema_version\": \"0.1.0\""));
        assert!(json.contains("\"instructions_total\": 1"));
        assert!(json.contains("\"name\": \"update_pool\""));
        assert!(json.contains("\"lock_score\": 12"));
        assert!(json.contains("\"label\": \"low\""));
        assert!(json.contains("\"classification\": \"data_account\""));

        // Round-trips back to the same value.
        let parsed: Report = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, report);
    }
}
