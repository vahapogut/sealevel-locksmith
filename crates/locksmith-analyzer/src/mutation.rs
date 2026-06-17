//! LOCK001 `possible_unnecessary_mut`: a **conservative, heuristic** check for
//! `#[account(mut)]` fields that do not appear to be directly mutated, either in
//! the mapped handler body or through an Anchor constraint.
//!
//! This is intentionally cautious:
//! - it inspects obvious, direct mutation patterns in the handler body;
//! - it honors Anchor constraints that imply a mutation Anchor performs outside
//!   the handler body (init/init_if_needed/close/realloc/zero), and the fields
//!   those constraints reference (payer, realloc::payer, close destination);
//! - it does **not** perform borrow analysis or follow helper functions;
//! - it suppresses accounts used in CPI-like `to_account_info()` patterns to
//!   avoid noisy warnings;
//! - it is a *review prompt*, never a claim that `mut` is wrong or unsafe.

use std::collections::BTreeSet;

use crate::model::{AccountField, Classification, Label, Severity, Warning};

/// Build LOCK001 warnings for the mutable accounts of one instruction.
///
/// `body` is the normalized handler body (see
/// [`crate::handlers::Handler::body`]); `ctx_param` is the `Context` parameter
/// name (e.g. `ctx`).
pub fn possible_unnecessary_mut_warnings(
    body: &str,
    ctx_param: &str,
    instruction_name: &str,
    instruction_label: Label,
    accounts: &[AccountField],
) -> Vec<Warning> {
    let mut warnings = Vec::new();
    let referenced = constraint_referenced_fields(accounts);

    for account in accounts {
        // LOCK001 is about explicit `#[account(mut)]` declarations only.
        if !account.explicit_mut || !applies_to(account.classification) {
            continue;
        }

        // The account's own constraints may make Anchor mutate it (during account
        // validation or exit processing) without any visible handler statement.
        if account.constraints.implies_self_mutation() {
            continue;
        }

        // Another account's constraint may mutate this one (e.g. it is a `payer`
        // or `close` destination), so do not flag it on body evidence alone.
        if referenced.contains(account.name.as_str()) {
            continue;
        }

        // Conservatively skip accounts forwarded to a CPI via to_account_info().
        if appears_in_cpi(body, &account.name) {
            continue;
        }

        let base = format!("{ctx_param}.accounts.{}", account.name);
        if mutated_via(body, &base) {
            continue;
        }

        let severity = if matches!(
            account.classification,
            Classification::DataAccount | Classification::AccountLoader
        ) && matches!(instruction_label, Label::Medium | Label::High)
        {
            Severity::Medium
        } else {
            Severity::Low
        };

        warnings.push(Warning {
            rule: "LOCK001".to_string(),
            severity,
            account: Some(account.name.clone()),
            message: format!(
                "Account '{}' is marked mutable, but no obvious direct or constraint-driven \
                 mutation was detected. This may be unnecessary, but the result is heuristic.",
                account.name
            ),
            instruction: Some(instruction_name.to_string()),
        });
    }

    warnings
}

/// Collect field names referenced by another account's mutation-implying
/// constraints (`payer`, `realloc::payer`, `close = <field>`).
fn constraint_referenced_fields(accounts: &[AccountField]) -> BTreeSet<&str> {
    let mut referenced = BTreeSet::new();
    for account in accounts {
        if let Some(p) = &account.constraints.payer {
            referenced.insert(p.as_str());
        }
        if let Some(p) = &account.constraints.realloc_payer {
            referenced.insert(p.as_str());
        }
        if let Some(t) = &account.constraints.close_target {
            referenced.insert(t.as_str());
        }
    }
    referenced
}

/// Classifications LOCK001 applies to (likely data-bearing accounts). Program,
/// interface, sysvar, signer, and unknown are excluded.
fn applies_to(classification: Classification) -> bool {
    matches!(
        classification,
        Classification::DataAccount
            | Classification::AccountLoader
            | Classification::TokenAccount
            | Classification::Mint
            | Classification::SystemAccount
            | Classification::Unchecked
    )
}

/// True if the account is used in an obvious CPI-like `to_account_info()` pattern.
fn appears_in_cpi(body: &str, account: &str) -> bool {
    body.contains(&format!("{account}.to_account_info("))
}

/// True if the handler body contains an obvious direct mutation of `prefix`
/// (either `ctx.accounts.<name>` or, for `&mut` bindings, the same expression).
fn mutated_via(body: &str, prefix: &str) -> bool {
    const METHOD_SUFFIXES: &[&str] = &[
        ".set_inner(",
        ".load_mut(",
        ".sub_lamports(",
        ".add_lamports(",
        ".set_lamports(",
        ".close(",
        ".realloc(",
        ".assign(",
        ".try_borrow_mut_data(",
        ".try_borrow_mut_lamports(",
        ".to_account_info().try_borrow_mut",
    ];
    for suffix in METHOD_SUFFIXES {
        if body.contains(&format!("{prefix}{suffix}")) {
            return true;
        }
    }
    // `let x = &mut ctx.accounts.pool;` (covers simple alias bindings too).
    if body.contains(&format!("&mut {prefix}")) {
        return true;
    }
    assignment_to(body, prefix)
}

/// True if the body assigns to a (possibly nested) field of `prefix`, e.g.
/// `prefix.field =`, `prefix.field += 1`, or `prefix.a.b *= 2`.
fn assignment_to(body: &str, prefix: &str) -> bool {
    let needle = format!("{prefix}.");
    let bytes = body.as_bytes();
    let mut from = 0;
    while let Some(rel) = body[from..].find(&needle) {
        let field_start = from + rel + needle.len();
        let mut j = field_start;
        while j < bytes.len()
            && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_' || bytes[j] == b'.')
        {
            j += 1;
        }
        if is_assignment_op(&bytes[j..]) {
            return true;
        }
        from = field_start;
    }
    false
}

/// True if `rest` starts with an assignment operator (`=`, `+=`, `-=`, `*=`,
/// `/=`) but not a comparison (`==`).
fn is_assignment_op(rest: &[u8]) -> bool {
    match rest.first() {
        Some(b'+') | Some(b'-') | Some(b'*') | Some(b'/') => rest.get(1) == Some(&b'='),
        Some(b'=') => rest.get(1) != Some(&b'='),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::model::AccountConstraints;

    fn field(name: &str, explicit_mut: bool, classification: Classification) -> AccountField {
        AccountField {
            name: name.to_string(),
            type_name: "X".to_string(),
            explicit_mut,
            effective_writable: explicit_mut,
            writable_reasons: if explicit_mut {
                vec!["explicit_mut".to_string()]
            } else {
                Vec::new()
            },
            explicit_signer_constraint: false,
            effective_signer: classification == Classification::Signer,
            signer_reasons: Vec::new(),
            classification,
            constraints: AccountConstraints::default(),
        }
    }

    fn field_with(
        name: &str,
        classification: Classification,
        constraints: AccountConstraints,
    ) -> AccountField {
        AccountField {
            name: name.to_string(),
            type_name: "X".to_string(),
            explicit_mut: true,
            effective_writable: true,
            writable_reasons: vec!["explicit_mut".to_string()],
            explicit_signer_constraint: false,
            effective_signer: classification == Classification::Signer,
            signer_reasons: Vec::new(),
            classification,
            constraints,
        }
    }

    fn lock001(body: &str, accounts: &[AccountField]) -> Vec<Warning> {
        possible_unnecessary_mut_warnings(body, "ctx", "ix", Label::Low, accounts)
    }

    fn fires_for(body: &str, name: &str) -> bool {
        let accounts = vec![field(name, true, Classification::DataAccount)];
        lock001(body, &accounts)
            .iter()
            .any(|w| w.rule == "LOCK001" && w.account.as_deref() == Some(name))
    }

    #[test]
    fn fires_when_no_mutation() {
        let body = "let _value=ctx.accounts.config.value;";
        assert!(fires_for(body, "config"));
    }

    #[test]
    fn no_fire_on_plain_assignment() {
        assert!(!fires_for("ctx.accounts.config.value=1;", "config"));
    }

    #[test]
    fn no_fire_on_compound_assignment() {
        assert!(!fires_for("ctx.accounts.config.counter+=1;", "config"));
        assert!(!fires_for("ctx.accounts.config.counter-=1;", "config"));
        assert!(!fires_for("ctx.accounts.config.counter*=2;", "config"));
    }

    #[test]
    fn no_fire_on_set_inner() {
        assert!(!fires_for(
            "ctx.accounts.config.set_inner(Config::default());",
            "config"
        ));
    }

    #[test]
    fn no_fire_on_load_mut() {
        let accounts = vec![field("config", true, Classification::AccountLoader)];
        assert!(lock001("let c=ctx.accounts.config.load_mut()?;", &accounts).is_empty());
    }

    #[test]
    fn no_fire_on_lamport_helpers() {
        assert!(!fires_for(
            "ctx.accounts.config.sub_lamports(1)?;",
            "config"
        ));
        assert!(!fires_for(
            "ctx.accounts.config.add_lamports(1)?;",
            "config"
        ));
    }

    #[test]
    fn no_fire_on_mut_borrow_alias() {
        let body = "let cfg=&mut ctx.accounts.config;cfg.value=1;";
        assert!(!fires_for(body, "config"));
    }

    #[test]
    fn no_fire_for_program_or_sysvar() {
        // These are handled by LOCK003/LOCK004 and excluded from LOCK001.
        let program = vec![field("token_program", true, Classification::Program)];
        assert!(lock001("", &program).is_empty());
        let sysvar = vec![field("rent", true, Classification::Sysvar)];
        assert!(lock001("", &sysvar).is_empty());
    }

    #[test]
    fn no_fire_for_signer() {
        let signer = vec![field("authority", true, Classification::Signer)];
        assert!(lock001("", &signer).is_empty());
    }

    #[test]
    fn no_fire_when_used_in_cpi() {
        let body = "let ai=ctx.accounts.vault.to_account_info();";
        let accounts = vec![field("vault", true, Classification::TokenAccount)];
        assert!(lock001(body, &accounts).is_empty());
    }

    #[test]
    fn no_fire_on_comparison_only() {
        // `==` must not be treated as an assignment.
        assert!(fires_for("if ctx.accounts.config.value==1 {}", "config"));
    }

    #[test]
    fn no_fire_on_new_mutation_methods() {
        assert!(!fires_for(
            "ctx.accounts.config.realloc(16,false)?;",
            "config"
        ));
        assert!(!fires_for("ctx.accounts.config.assign(&owner);", "config"));
        assert!(!fires_for(
            "ctx.accounts.config.try_borrow_mut_data()?;",
            "config"
        ));
        assert!(!fires_for(
            "ctx.accounts.config.try_borrow_mut_lamports()?;",
            "config"
        ));
    }

    #[test]
    fn no_fire_when_own_constraint_implies_mutation() {
        // close / realloc / init on the account itself suppress LOCK001 even when
        // the account is also explicitly `mut`.
        for c in [
            AccountConstraints {
                close_target: Some("authority".to_string()),
                ..Default::default()
            },
            AccountConstraints {
                realloc: true,
                ..Default::default()
            },
            AccountConstraints {
                init: true,
                ..Default::default()
            },
        ] {
            let account = field_with("config", Classification::DataAccount, c);
            assert!(lock001("", &[account]).is_empty());
        }
    }

    #[test]
    fn no_fire_for_referenced_payer() {
        // `config` is init with `payer = authority`; the (explicitly mut, non-signer)
        // payer must not be flagged just because the body is empty.
        let config = field_with(
            "config",
            Classification::DataAccount,
            AccountConstraints {
                init: true,
                payer: Some("authority".to_string()),
                ..Default::default()
            },
        );
        let authority = field("authority", true, Classification::SystemAccount);
        assert!(lock001("", &[config, authority]).is_empty());
    }

    #[test]
    fn severity_is_medium_for_data_account_in_heavy_instruction() {
        let accounts = vec![field("config", true, Classification::DataAccount)];
        let warnings = possible_unnecessary_mut_warnings("", "ctx", "ix", Label::High, &accounts);
        assert_eq!(warnings[0].severity, Severity::Medium);
    }
}
