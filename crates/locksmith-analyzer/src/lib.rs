//! Sealevel Locksmith analyzer core.
//!
//! Local, read-only, source-level analysis of Anchor/Solana programs. This pass
//! discovers `#[derive(Accounts)]` structs, maps them to handler functions to
//! produce instruction-level account footprint, computes a deterministic
//! `lock_score`, and runs the first rules. It never touches the network, a
//! wallet, private keys, or signing — it only reads and parses source files.
//!
//! `lock_score` is an account-lock footprint signal, **not** a security score or
//! a performance guarantee.

pub mod accounts;
pub mod baseline;
pub mod diff;
pub mod handlers;
pub mod model;
pub mod mutation;
pub mod parser;
pub mod rules;
pub mod score;

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;

use handlers::Handler;
use model::{
    AccountsStruct, Classification, Instruction, Project, Report, Summary, Warning, SCHEMA_VERSION,
};
use score::ScoreInputs;

/// Scan `root` and produce an instruction-level [`Report`].
///
/// Files that fail to parse are skipped (best-effort, read-only). Output is
/// deterministic: structs and instructions are sorted by name.
pub fn analyze(root: &Path) -> Result<Report> {
    let mut accounts_structs: Vec<AccountsStruct> = Vec::new();
    let mut handlers: Vec<Handler> = Vec::new();

    for path in parser::collect_rust_files(root) {
        // A file we cannot parse should not fail the whole scan.
        if let Ok(ast) = parser::parse_file(&path) {
            accounts_structs.extend(accounts::extract_accounts_structs(&ast));
            handlers.extend(handlers::extract_handlers(&ast));
        }
    }

    accounts_structs.sort_by(|a, b| a.name.cmp(&b.name));

    // Index structs by name for handler lookup.
    let struct_by_name: BTreeMap<&str, &AccountsStruct> = accounts_structs
        .iter()
        .map(|s| (s.name.as_str(), s))
        .collect();

    // Build one instruction per handler that maps to a known struct.
    let mut instructions: Vec<Instruction> = Vec::new();
    let mut mapped_structs: Vec<String> = Vec::new();
    for handler in &handlers {
        if let Some(s) = struct_by_name.get(handler.accounts_struct.as_str()) {
            mapped_structs.push(s.name.clone());
            instructions.push(build_instruction(handler, s));
        }
    }
    instructions.sort_by(|a, b| a.name.cmp(&b.name));

    // LOCK010: structs with no handler mapping.
    let mut warnings: Vec<Warning> = Vec::new();
    for ix in &instructions {
        warnings.extend(ix.warnings.iter().cloned());
    }
    for s in &accounts_structs {
        if !mapped_structs.contains(&s.name) {
            warnings.push(rules::missing_mapping_warning(&s.name));
        }
    }

    let summary = build_summary(&instructions, warnings.len());

    Ok(Report {
        schema_version: SCHEMA_VERSION.to_string(),
        project: Project {
            path: normalize_path(root),
        },
        summary,
        instructions,
        accounts_structs,
        warnings,
    })
}

fn build_instruction(handler: &Handler, s: &AccountsStruct) -> Instruction {
    let accounts = s.fields.clone();
    let accounts_total = accounts.len();
    let writable_accounts = accounts.iter().filter(|a| a.effective_writable).count();
    let signers = accounts.iter().filter(|a| a.effective_signer).count();
    let program_accounts = accounts
        .iter()
        .filter(|a| {
            matches!(
                a.classification,
                Classification::Program | Classification::Interface
            )
        })
        .count();
    let sysvar_accounts = accounts
        .iter()
        .filter(|a| matches!(a.classification, Classification::Sysvar))
        .count();
    let unchecked_accounts = accounts
        .iter()
        .filter(|a| matches!(a.classification, Classification::Unchecked))
        .count();

    let mutable_program_or_interface = accounts
        .iter()
        .filter(|a| {
            a.effective_writable
                && matches!(
                    a.classification,
                    Classification::Program | Classification::Interface
                )
        })
        .count();
    let mutable_sysvar = accounts
        .iter()
        .filter(|a| a.effective_writable && matches!(a.classification, Classification::Sysvar))
        .count();

    let lock_score = score::lock_score(&ScoreInputs {
        writable_accounts,
        accounts_total,
        remaining_accounts_usage: handler.uses_remaining_accounts,
        mutable_program_or_interface,
        mutable_sysvar,
    });

    let mut ix = Instruction {
        name: handler.name.clone(),
        accounts_struct: s.name.clone(),
        accounts_total,
        writable_accounts,
        readonly_accounts: accounts_total - writable_accounts,
        signers,
        program_accounts,
        sysvar_accounts,
        unchecked_accounts,
        remaining_accounts_usage: handler.uses_remaining_accounts,
        lock_score,
        label: score::label_for(lock_score),
        accounts,
        warnings: Vec::new(),
    };
    ix.warnings = rules::evaluate_instruction(&ix);
    // LOCK001 is a separate, conservative heuristic that needs the handler body.
    ix.warnings
        .extend(mutation::possible_unnecessary_mut_warnings(
            &handler.body,
            &handler.ctx_param,
            &ix.name,
            ix.label,
            &ix.accounts,
        ));
    ix
}

fn build_summary(instructions: &[Instruction], warnings_total: usize) -> Summary {
    Summary {
        instructions_total: instructions.len(),
        accounts_total: instructions.iter().map(|i| i.accounts_total).sum(),
        writable_accounts_total: instructions.iter().map(|i| i.writable_accounts).sum(),
        high_lock_instructions: instructions
            .iter()
            .filter(|i| matches!(i.label, model::Label::High))
            .count(),
        warnings_total,
    }
}

/// Normalize a path to forward slashes so reports are identical across OSes.
fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_project(name: &str, source: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src").join("lib.rs"), source).unwrap();
        dir
    }

    #[test]
    fn maps_handler_to_instruction() {
        let dir = write_project(
            "locksmith_map_test",
            r#"
                pub fn update_pool(ctx: Context<UpdatePool>, v: u64) -> Result<()> { Ok(()) }

                #[derive(Accounts)]
                pub struct UpdatePool<'info> {
                    #[account(mut)]
                    pub pool: Account<'info, Pool>,
                    pub authority: Signer<'info>,
                }
            "#,
        );
        let report = analyze(&dir).unwrap();
        assert_eq!(report.instructions.len(), 1);
        let ix = &report.instructions[0];
        assert_eq!(ix.name, "update_pool");
        assert_eq!(ix.accounts_struct, "UpdatePool");
        assert_eq!(ix.writable_accounts, 1);
        assert_eq!(ix.signers, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unmapped_struct_emits_lock010() {
        let dir = write_project(
            "locksmith_lock010_test",
            r#"
                #[derive(Accounts)]
                pub struct Orphan<'info> {
                    pub authority: Signer<'info>,
                }
            "#,
        );
        let report = analyze(&dir).unwrap();
        assert!(report.instructions.is_empty());
        assert!(report.warnings.iter().any(|w| w.rule == "LOCK010"));
        let _ = fs::remove_dir_all(&dir);
    }

    fn example_dir(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(name)
    }

    #[test]
    fn unnecessary_mut_example_triggers_lock001() {
        let report = analyze(&example_dir("unnecessary-mut")).unwrap();
        assert!(report
            .warnings
            .iter()
            .any(|w| w.rule == "LOCK001" && w.account.as_deref() == Some("config")));
    }

    #[test]
    fn anchor_basic_example_has_no_lock001() {
        // anchor-basic mutates its mutable account, so LOCK001 must not fire.
        let report = analyze(&example_dir("anchor-basic")).unwrap();
        assert!(!report.warnings.iter().any(|w| w.rule == "LOCK001"));
    }

    fn assert_no_lock001(name: &str, source: &str) {
        let dir = write_project(name, source);
        let report = analyze(&dir).unwrap();
        let lock001: Vec<_> = report
            .warnings
            .iter()
            .filter(|w| w.rule == "LOCK001")
            .collect();
        assert!(
            lock001.is_empty(),
            "unexpected LOCK001 warnings: {lock001:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn close_constraint_suppresses_lock001() {
        assert_no_lock001(
            "locksmith_close_test",
            r#"
                pub fn close_config(ctx: Context<CloseConfig>) -> Result<()> { Ok(()) }

                #[derive(Accounts)]
                pub struct CloseConfig<'info> {
                    #[account(mut, close = authority)]
                    pub config: Account<'info, Config>,
                    #[account(mut)]
                    pub authority: SystemAccount<'info>,
                }
            "#,
        );
    }

    #[test]
    fn realloc_constraint_suppresses_lock001() {
        assert_no_lock001(
            "locksmith_realloc_test",
            r#"
                pub fn resize(ctx: Context<ResizeConfig>) -> Result<()> { Ok(()) }

                #[derive(Accounts)]
                pub struct ResizeConfig<'info> {
                    #[account(mut, realloc = new_size, realloc::payer = authority, realloc::zero = true)]
                    pub config: Account<'info, Config>,
                    #[account(mut)]
                    pub authority: Signer<'info>,
                }
            "#,
        );
    }

    #[test]
    fn init_payer_suppresses_lock001_for_referenced_payer() {
        assert_no_lock001(
            "locksmith_init_payer_test",
            r#"
                pub fn create(ctx: Context<Create>) -> Result<()> { Ok(()) }

                #[derive(Accounts)]
                pub struct Create<'info> {
                    #[account(init, payer = funder, space = 8 + 64)]
                    pub config: Account<'info, Config>,
                    #[account(mut)]
                    pub funder: SystemAccount<'info>,
                    pub system_program: Program<'info, System>,
                }
            "#,
        );
    }

    const INIT_PROGRAM: &str = r#"
        pub fn create(ctx: Context<Create>) -> Result<()> { Ok(()) }

        #[derive(Accounts)]
        pub struct Create<'info> {
            #[account(init, payer = funder, space = 8 + 64)]
            pub config: Account<'info, Config>,
            #[account(mut)]
            pub funder: SystemAccount<'info>,
            pub system_program: Program<'info, System>,
        }
    "#;

    #[test]
    fn init_and_payer_count_two_effective_writable() {
        let dir = write_project("locksmith_init_count", INIT_PROGRAM);
        let report = analyze(&dir).unwrap();
        let ix = &report.instructions[0];
        // config (init) + funder (mut + init_payer); system_program is read-only.
        assert_eq!(ix.writable_accounts, 2);
        assert_eq!(ix.readonly_accounts, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn adding_init_account_is_lock008_regression() {
        use crate::baseline::Baseline;

        // Baseline: only the (mutable) funder is writable.
        let before = write_project(
            "locksmith_reg_before",
            r#"
                pub fn create(ctx: Context<Create>) -> Result<()> { Ok(()) }

                #[derive(Accounts)]
                pub struct Create<'info> {
                    #[account(mut)]
                    pub funder: SystemAccount<'info>,
                }
            "#,
        );
        let baseline = Baseline::from_report(&analyze(&before).unwrap(), "t".to_string());

        // Current: adds an init account, so the effective writable count rises.
        let after = write_project("locksmith_reg_after", INIT_PROGRAM);
        let report = analyze(&after).unwrap();
        let outcome = diff::diff(&baseline, &report);
        assert!(
            outcome.regressions.iter().any(|w| w.rule == "LOCK008"),
            "expected a LOCK008 regression, got {:?}",
            outcome.regressions
        );

        // Identical footprint produces no regression.
        let same = diff::diff(&baseline, &analyze(&before).unwrap());
        assert!(same.regressions.is_empty());

        let _ = fs::remove_dir_all(&before);
        let _ = fs::remove_dir_all(&after);
    }

    const ZERO_PROGRAM: &str = r#"
        pub fn load(ctx: Context<Load>) -> Result<()> { Ok(()) }

        #[derive(Accounts)]
        pub struct Load<'info> {
            #[account(zero)]
            pub large_account: AccountLoader<'info, LargeAccount>,
            pub authority: Signer<'info>,
        }
    "#;

    #[test]
    fn zero_account_counts_as_writable_and_no_lock001() {
        let dir = write_project("locksmith_zero_count", ZERO_PROGRAM);
        let report = analyze(&dir).unwrap();
        let ix = &report.instructions[0];
        assert_eq!(
            ix.writable_accounts, 1,
            "zero account is effective writable"
        );
        assert!(ix.lock_score > 0);
        assert!(
            !report.warnings.iter().any(|w| w.rule == "LOCK001"),
            "zero is constraint-driven, not an explicit mut"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn adding_zero_account_is_lock008_regression() {
        use crate::baseline::Baseline;

        let before = write_project(
            "locksmith_zero_before",
            r#"
                pub fn load(ctx: Context<Load>) -> Result<()> { Ok(()) }

                #[derive(Accounts)]
                pub struct Load<'info> {
                    pub authority: Signer<'info>,
                }
            "#,
        );
        let baseline = Baseline::from_report(&analyze(&before).unwrap(), "t".to_string());

        let after = write_project("locksmith_zero_after", ZERO_PROGRAM);
        let outcome = diff::diff(&baseline, &analyze(&after).unwrap());
        assert!(outcome.regressions.iter().any(|w| w.rule == "LOCK008"));

        let _ = fs::remove_dir_all(&before);
        let _ = fs::remove_dir_all(&after);
    }
}
