//! Sealevel Locksmith analyzer core.
//!
//! Local, read-only, source-level analysis of Anchor/Solana programs. This
//! first pass discovers `#[derive(Accounts)]` structs and their fields. It never
//! touches the network, a wallet, private keys, or signing — it only reads and
//! parses source files.

pub mod accounts;
pub mod model;
pub mod parser;

use std::path::Path;

use anyhow::Result;

use model::{AccountsStruct, Project, Report, SCHEMA_VERSION};

/// Scan `root` for Anchor `Accounts` structs and produce a [`Report`].
///
/// Files that fail to parse are skipped (best-effort, read-only). The output is
/// deterministic: structs are sorted by name for stable JSON/CI diffs.
pub fn analyze(root: &Path) -> Result<Report> {
    let mut accounts_structs: Vec<AccountsStruct> = Vec::new();

    for path in parser::collect_rust_files(root) {
        // A file we cannot parse should not fail the whole scan.
        if let Ok(ast) = parser::parse_file(&path) {
            accounts_structs.extend(accounts::extract_accounts_structs(&ast));
        }
    }

    accounts_structs.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(Report {
        schema_version: SCHEMA_VERSION.to_string(),
        project: Project {
            path: normalize_path(root),
        },
        accounts_structs,
    })
}

/// Normalize a path to forward slashes so reports are identical across OSes.
fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn analyze_discovers_accounts_structs() {
        let dir = std::env::temp_dir().join("locksmith_analyze_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("src").join("lib.rs"),
            r#"
                #[derive(Accounts)]
                pub struct UpdatePool<'info> {
                    #[account(mut)]
                    pub pool: Account<'info, Pool>,
                    pub authority: Signer<'info>,
                }
            "#,
        )
        .unwrap();

        let report = analyze(&dir).unwrap();
        assert_eq!(report.schema_version, "0.1.0");
        assert_eq!(report.accounts_structs.len(), 1);
        let s = &report.accounts_structs[0];
        assert_eq!(s.name, "UpdatePool");
        assert!(s.fields[0].mutable);
        assert!(!s.fields[1].mutable);

        let _ = fs::remove_dir_all(&dir);
    }
}
