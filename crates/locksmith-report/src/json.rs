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
    use locksmith_analyzer::model::{AccountField, AccountsStruct, Project, Report};

    #[test]
    fn serializes_expected_shape() {
        let report = Report {
            schema_version: "0.1.0".to_string(),
            project: Project {
                path: "examples/anchor-basic".to_string(),
            },
            accounts_structs: vec![AccountsStruct {
                name: "UpdatePool".to_string(),
                fields: vec![AccountField {
                    name: "pool".to_string(),
                    type_name: "Account".to_string(),
                    mutable: true,
                }],
            }],
        };

        let json = to_json_string(&report).unwrap();
        assert!(json.contains("\"schema_version\": \"0.1.0\""));
        assert!(json.contains("\"name\": \"UpdatePool\""));
        assert!(json.contains("\"mutable\": true"));

        // Round-trips back to the same value.
        let parsed: Report = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, report);
    }
}
