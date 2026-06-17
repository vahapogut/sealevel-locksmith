//! Detection of Anchor `#[derive(Accounts)]` structs, field type normalization,
//! and account classification.
//!
//! Everything here is a **heuristic** source-level pass. It does not compile the
//! target program; it only inspects the parsed `syn` AST.

use std::collections::HashMap;

use proc_macro2::TokenTree;

use crate::model::{AccountConstraints, AccountField, AccountsStruct, Classification};

/// Extract every `#[derive(Accounts)]` struct from a parsed file, recursing into
/// inline modules (Anchor projects often nest contexts inside `mod` blocks).
pub fn extract_accounts_structs(file: &syn::File) -> Vec<AccountsStruct> {
    let mut out = Vec::new();
    collect_from_items(&file.items, &mut out);
    out
}

fn collect_from_items(items: &[syn::Item], out: &mut Vec<AccountsStruct>) {
    for item in items {
        match item {
            syn::Item::Struct(s) => {
                if let Some(found) = struct_to_accounts(s) {
                    out.push(found);
                }
            }
            syn::Item::Mod(m) => {
                if let Some((_, inner)) = &m.content {
                    collect_from_items(inner, out);
                }
            }
            _ => {}
        }
    }
}

fn struct_to_accounts(s: &syn::ItemStruct) -> Option<AccountsStruct> {
    if !has_accounts_derive(&s.attrs) {
        return None;
    }

    let mut fields = Vec::new();
    if let syn::Fields::Named(named) = &s.fields {
        fields = named.named.iter().map(build_field).collect();
        add_referenced_writable_reasons(&mut fields);
        for field in &mut fields {
            field.writable_reasons = finalize_reasons(std::mem::take(&mut field.writable_reasons));
            field.effective_writable = !field.writable_reasons.is_empty();
        }
    }

    Some(AccountsStruct {
        name: s.ident.to_string(),
        fields,
    })
}

/// Build a field with its self-derived writable reasons and signer info. Reasons
/// driven by *other* fields' constraints are added later by
/// [`add_referenced_writable_reasons`], and `effective_writable` is finalized
/// after that.
fn build_field(field: &syn::Field) -> AccountField {
    let name = field
        .ident
        .as_ref()
        .map(|i| i.to_string())
        .unwrap_or_default();
    let type_name = normalize_type_name(&field.ty);
    let classification = classify(&type_name);
    let constraints = parse_constraints(&field.attrs);
    let explicit_mut = field_is_mut(&field.attrs);
    let explicit_signer_constraint = field_has_signer(&field.attrs);

    let mut writable_reasons = Vec::new();
    if explicit_mut {
        writable_reasons.push("explicit_mut".to_string());
    }
    if constraints.init {
        writable_reasons.push("init".to_string());
    }
    if constraints.init_if_needed {
        writable_reasons.push("init_if_needed".to_string());
    }
    if constraints.realloc {
        writable_reasons.push("realloc".to_string());
    }
    if constraints.close_target.is_some() {
        writable_reasons.push("close_source".to_string());
    }
    if constraints.zero {
        writable_reasons.push("zero".to_string());
    }

    let mut signer_reasons = Vec::new();
    if classification == Classification::Signer {
        signer_reasons.push("signer_type".to_string());
    }
    if explicit_signer_constraint {
        signer_reasons.push("signer_constraint".to_string());
    }
    // A non-PDA, non-associated-token `init`/`init_if_needed` account must be a
    // signer (the new account itself signs), unlike PDA or ATA initialization.
    let non_pda_init = !constraints.has_seeds && !constraints.associated_token_init;
    if constraints.init && non_pda_init {
        signer_reasons.push("init_non_pda".to_string());
    }
    if constraints.init_if_needed && non_pda_init {
        signer_reasons.push("init_if_needed_non_pda".to_string());
    }
    let signer_reasons = finalize_signer_reasons(signer_reasons);
    let effective_signer = !signer_reasons.is_empty();

    AccountField {
        name,
        type_name,
        explicit_mut,
        effective_writable: false,
        writable_reasons,
        explicit_signer_constraint,
        effective_signer,
        signer_reasons,
        classification,
        constraints,
    }
}

/// Add writable reasons that come from another field's constraints: a `payer`
/// for init/init_if_needed (`init_payer`), a `realloc::payer` (`realloc_payer`),
/// and a `close` destination (`close_destination`).
fn add_referenced_writable_reasons(fields: &mut [AccountField]) {
    let mut additions: Vec<(String, &'static str)> = Vec::new();
    for field in fields.iter() {
        let c = &field.constraints;
        if c.init || c.init_if_needed {
            if let Some(payer) = &c.payer {
                additions.push((payer.clone(), "init_payer"));
            }
        }
        if let Some(payer) = &c.realloc_payer {
            additions.push((payer.clone(), "realloc_payer"));
        }
        if let Some(target) = &c.close_target {
            additions.push((target.clone(), "close_destination"));
        }
    }

    let index: HashMap<String, usize> = fields
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.clone(), i))
        .collect();
    for (name, reason) in additions {
        if let Some(&i) = index.get(&name) {
            fields[i].writable_reasons.push(reason.to_string());
        }
    }
}

/// Sort writable reasons into a stable canonical order and deduplicate them.
fn finalize_reasons(mut reasons: Vec<String>) -> Vec<String> {
    reasons.sort_by_key(|r| reason_rank(r));
    reasons.dedup();
    reasons
}

fn reason_rank(reason: &str) -> u8 {
    match reason {
        "explicit_mut" => 0,
        "init" => 1,
        "init_if_needed" => 2,
        "realloc" => 3,
        "zero" => 4,
        "close_source" => 5,
        "init_payer" => 6,
        "realloc_payer" => 7,
        "close_destination" => 8,
        _ => 9,
    }
}

/// Sort signer reasons into a stable canonical order and deduplicate them.
fn finalize_signer_reasons(mut reasons: Vec<String>) -> Vec<String> {
    reasons.sort_by_key(|r| signer_reason_rank(r));
    reasons.dedup();
    reasons
}

fn signer_reason_rank(reason: &str) -> u8 {
    match reason {
        "signer_type" => 0,
        "signer_constraint" => 1,
        "init_non_pda" => 2,
        "init_if_needed_non_pda" => 3,
        _ => 4,
    }
}

/// True if the struct has a `#[derive(..., Accounts, ...)]` attribute.
fn has_accounts_derive(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("derive"))
        .any(|a| meta_list_has_ident(a, "Accounts"))
}

/// True if a field carries `#[account(mut, ...)]`. We scan the top-level tokens
/// of the `account(...)` attribute for a bare `mut` so that combined forms like
/// `#[account(mut, has_one = authority)]` are detected, while `#[account(init,
/// ...)]` is not.
fn field_is_mut(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("account"))
        .any(|a| meta_list_has_ident(a, "mut"))
}

/// True if a field carries an explicit `#[account(signer)]` constraint.
fn field_has_signer(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("account"))
        .any(|a| meta_list_has_ident(a, "signer"))
}

/// Parse mutation-relevant Anchor constraints from a field's `#[account(...)]`.
fn parse_constraints(attrs: &[syn::Attribute]) -> AccountConstraints {
    let mut constraints = AccountConstraints::default();
    for attr in attrs {
        if !attr.path().is_ident("account") {
            continue;
        }
        if let syn::Meta::List(list) = &attr.meta {
            apply_constraint_tokens(&list.tokens.to_string(), &mut constraints);
        }
    }
    constraints
}

/// Apply comma-separated constraint segments (e.g. `mut , close = authority`).
fn apply_constraint_tokens(tokens: &str, c: &mut AccountConstraints) {
    for segment in tokens.split(',') {
        let segment = segment.trim();
        if segment.is_empty() {
            continue;
        }
        match segment.find('=') {
            Some(eq) => {
                let key: String = segment[..eq]
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                let value = simple_ident(&segment[eq + 1..]);
                match key.as_str() {
                    "close" => c.close_target = value,
                    "payer" => c.payer = value,
                    "realloc" => c.realloc = true,
                    "realloc::payer" => {
                        c.realloc = true;
                        c.realloc_payer = value;
                    }
                    k if k.starts_with("realloc::") => c.realloc = true,
                    "seeds" => c.has_seeds = true,
                    k if k.starts_with("seeds::") => c.has_seeds = true,
                    k if k.starts_with("associated_token") => c.associated_token_init = true,
                    _ => {}
                }
            }
            None => {
                let key: String = segment.chars().filter(|c| !c.is_whitespace()).collect();
                match key.as_str() {
                    "init" => c.init = true,
                    "init_if_needed" => c.init_if_needed = true,
                    "zero" => c.zero = true,
                    _ => {}
                }
            }
        }
    }
}

/// Return `value` if it is a single simple Rust identifier, else `None`.
fn simple_ident(value: &str) -> Option<String> {
    let value = value.trim();
    let is_ident = !value.is_empty()
        && value.chars().enumerate().all(|(i, ch)| {
            if i == 0 {
                ch.is_ascii_alphabetic() || ch == '_'
            } else {
                ch.is_ascii_alphanumeric() || ch == '_'
            }
        });
    is_ident.then(|| value.to_string())
}

/// Scan the immediate tokens of an attribute's `(...)` list for a given ident.
fn meta_list_has_ident(attr: &syn::Attribute, ident: &str) -> bool {
    if let syn::Meta::List(list) = &attr.meta {
        for tt in list.tokens.clone() {
            if let TokenTree::Ident(id) = tt {
                if id == ident {
                    return true;
                }
            }
        }
    }
    false
}

/// Normalize a field type to its account type name, unwrapping the common
/// `Box<...>` and `Option<...>` wrappers to the inner account type.
///
/// `Account<'info, Pool>` -> `Account`, `Signer<'info>` -> `Signer`,
/// `Box<Account<'info, Pool>>` -> `Account`, `Option<Account<'info, Pool>>` ->
/// `Account`. Anything we cannot resolve becomes `unknown`.
pub fn normalize_type_name(ty: &syn::Type) -> String {
    if let syn::Type::Path(tp) = ty {
        if let Some(seg) = tp.path.segments.last() {
            let ident = seg.ident.to_string();
            if matches!(ident.as_str(), "Box" | "Option") {
                if let Some(inner) = first_type_arg(&seg.arguments) {
                    return normalize_type_name(inner);
                }
            }
            return ident;
        }
    }
    "unknown".to_string()
}

fn first_type_arg(args: &syn::PathArguments) -> Option<&syn::Type> {
    if let syn::PathArguments::AngleBracketed(ab) = args {
        for arg in &ab.args {
            if let syn::GenericArgument::Type(t) = arg {
                return Some(t);
            }
        }
    }
    None
}

/// Map a normalized account type name to a coarse classification.
pub fn classify(type_name: &str) -> Classification {
    match type_name {
        "Account" => Classification::DataAccount,
        "AccountLoader" => Classification::AccountLoader,
        "Signer" => Classification::Signer,
        "Program" => Classification::Program,
        "Interface" => Classification::Interface,
        "Sysvar" => Classification::Sysvar,
        "UncheckedAccount" => Classification::Unchecked,
        "SystemAccount" => Classification::SystemAccount,
        "InterfaceAccount" => Classification::DataAccount,
        "Mint" => Classification::Mint,
        "TokenAccount" => Classification::TokenAccount,
        _ => Classification::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> syn::File {
        syn::parse_file(src).expect("source should parse")
    }

    fn field_type(src: &str) -> String {
        let structs = extract_accounts_structs(&parse(src));
        structs[0].fields[0].type_name.clone()
    }

    #[test]
    fn detects_derive_accounts() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Swap<'info> {
                pub authority: Signer<'info>,
            }
        "#;
        let structs = extract_accounts_structs(&parse(src));
        assert_eq!(structs.len(), 1);
        assert_eq!(structs[0].name, "Swap");
    }

    #[test]
    fn normalizes_account_types() {
        assert_eq!(
            field_type(
                r#"#[derive(Accounts)] pub struct C<'info> { pub a: Account<'info, Pool> }"#
            ),
            "Account"
        );
        assert_eq!(
            field_type(r#"#[derive(Accounts)] pub struct C<'info> { pub a: Signer<'info> }"#),
            "Signer"
        );
        assert_eq!(
            field_type(
                r#"#[derive(Accounts)] pub struct C<'info> { pub a: Program<'info, System> }"#
            ),
            "Program"
        );
        assert_eq!(
            field_type(
                r#"#[derive(Accounts)] pub struct C<'info> { pub a: Box<Account<'info, Pool>> }"#
            ),
            "Account"
        );
    }

    #[test]
    fn classifies_types() {
        assert_eq!(classify("Account"), Classification::DataAccount);
        assert_eq!(classify("AccountLoader"), Classification::AccountLoader);
        assert_eq!(classify("Signer"), Classification::Signer);
        assert_eq!(classify("Program"), Classification::Program);
        assert_eq!(classify("Interface"), Classification::Interface);
        assert_eq!(classify("Sysvar"), Classification::Sysvar);
        assert_eq!(classify("UncheckedAccount"), Classification::Unchecked);
        assert_eq!(classify("SystemAccount"), Classification::SystemAccount);
        assert_eq!(classify("InterfaceAccount"), Classification::DataAccount);
        assert_eq!(classify("Mint"), Classification::Mint);
        assert_eq!(classify("TokenAccount"), Classification::TokenAccount);
        assert_eq!(classify("Whatever"), Classification::Unknown);
    }

    #[test]
    fn detects_account_mut() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Update<'info> {
                #[account(mut, has_one = authority)]
                pub pool: Account<'info, Pool>,
                pub authority: Signer<'info>,
                #[account(init, payer = authority, space = 8)]
                pub fresh: Account<'info, Pool>,
            }
        "#;
        let fields = &extract_accounts_structs(&parse(src))[0].fields;
        assert!(
            fields[0].explicit_mut,
            "pool with mut is explicitly mutable"
        );
        assert!(
            !fields[1].explicit_mut,
            "authority without account attr is not explicit mut"
        );
        assert!(
            !fields[2].explicit_mut,
            "init without mut is not explicit mut"
        );
    }

    fn field_named<'a>(s: &'a AccountsStruct, name: &str) -> &'a AccountField {
        s.fields.iter().find(|f| f.name == name).expect("field")
    }

    #[test]
    fn init_account_is_effective_writable_without_explicit_mut() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Initialize<'info> {
                #[account(init, payer = authority, space = 8 + 64)]
                pub config: Account<'info, Config>,
                #[account(mut)]
                pub authority: Signer<'info>,
                pub system_program: Program<'info, System>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];

        let config = field_named(s, "config");
        assert!(!config.explicit_mut);
        assert!(config.effective_writable);
        assert!(config.writable_reasons.contains(&"init".to_string()));

        let authority = field_named(s, "authority");
        assert!(authority.effective_writable);
        assert!(authority
            .writable_reasons
            .contains(&"explicit_mut".to_string()));
        assert!(authority
            .writable_reasons
            .contains(&"init_payer".to_string()));

        let system_program = field_named(s, "system_program");
        assert!(!system_program.effective_writable);
    }

    #[test]
    fn realloc_target_and_payer_are_effective_writable() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Resize<'info> {
                #[account(realloc = new_size, realloc::payer = payer, realloc::zero = true)]
                pub config: Account<'info, Config>,
                #[account(mut)]
                pub payer: Signer<'info>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];
        assert!(field_named(s, "config").effective_writable);
        assert!(field_named(s, "config")
            .writable_reasons
            .contains(&"realloc".to_string()));
        assert!(field_named(s, "payer")
            .writable_reasons
            .contains(&"realloc_payer".to_string()));
    }

    #[test]
    fn close_source_and_destination_are_effective_writable() {
        let src = r#"
            #[derive(Accounts)]
            pub struct CloseConfig<'info> {
                #[account(close = destination)]
                pub config: Account<'info, Config>,
                #[account(mut)]
                pub destination: SystemAccount<'info>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];
        assert!(field_named(s, "config")
            .writable_reasons
            .contains(&"close_source".to_string()));
        assert!(field_named(s, "destination")
            .writable_reasons
            .contains(&"close_destination".to_string()));
    }

    #[test]
    fn plain_readonly_account_is_not_writable() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Read<'info> {
                pub config: Account<'info, Config>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];
        assert!(!field_named(s, "config").effective_writable);
        assert!(field_named(s, "config").writable_reasons.is_empty());
    }

    #[test]
    fn signer_constraint_makes_effective_signer() {
        let src = r#"
            #[derive(Accounts)]
            pub struct C<'info> {
                #[account(signer)]
                pub authority: UncheckedAccount<'info>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];
        let authority = field_named(s, "authority");
        assert!(authority.effective_signer);
        assert!(authority
            .signer_reasons
            .contains(&"signer_constraint".to_string()));
    }

    #[test]
    fn signer_type_makes_effective_signer() {
        let src = r#"
            #[derive(Accounts)]
            pub struct C<'info> {
                pub authority: Signer<'info>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];
        let authority = field_named(s, "authority");
        assert!(authority.effective_signer);
        assert!(authority
            .signer_reasons
            .contains(&"signer_type".to_string()));
    }

    #[test]
    fn zero_account_is_effective_writable_without_explicit_mut() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Big<'info> {
                #[account(zero)]
                pub large_account: AccountLoader<'info, LargeAccount>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];
        let acc = field_named(s, "large_account");
        assert!(!acc.explicit_mut);
        assert!(acc.effective_writable);
        assert!(acc.writable_reasons.contains(&"zero".to_string()));
    }

    #[test]
    fn plain_init_is_effective_signer() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Create<'info> {
                #[account(init, payer = authority, space = 8 + 64)]
                pub config: Account<'info, Config>,
                #[account(mut)]
                pub authority: Signer<'info>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];
        let config = field_named(s, "config");
        assert!(!config.explicit_signer_constraint);
        assert!(config.effective_signer);
        assert!(config.signer_reasons.contains(&"init_non_pda".to_string()));
    }

    #[test]
    fn plain_init_if_needed_is_effective_signer() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Create<'info> {
                #[account(init_if_needed, payer = authority, space = 8 + 64)]
                pub config: Account<'info, Config>,
                #[account(mut)]
                pub authority: Signer<'info>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];
        let config = field_named(s, "config");
        assert!(config.effective_signer);
        assert!(config
            .signer_reasons
            .contains(&"init_if_needed_non_pda".to_string()));
    }

    #[test]
    fn pda_init_is_not_effective_signer() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Create<'info> {
                #[account(init, payer = authority, space = 8 + 64, seeds = [b"config"], bump)]
                pub config: Account<'info, Config>,
                #[account(mut)]
                pub authority: Signer<'info>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];
        assert!(!field_named(s, "config").effective_signer);
    }

    #[test]
    fn associated_token_init_is_not_effective_signer() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Create<'info> {
                #[account(init, payer = authority, associated_token::mint = mint, associated_token::authority = authority)]
                pub token_account: InterfaceAccount<'info, TokenAccount>,
                #[account(mut)]
                pub authority: Signer<'info>,
                pub mint: InterfaceAccount<'info, Mint>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];
        assert!(!field_named(s, "token_account").effective_signer);
    }

    #[test]
    fn writable_reason_order_is_deterministic() {
        let src = r#"
            #[derive(Accounts)]
            pub struct C<'info> {
                #[account(mut, close = dest)]
                pub config: Account<'info, Config>,
                #[account(mut)]
                pub dest: SystemAccount<'info>,
            }
        "#;
        let s = &extract_accounts_structs(&parse(src))[0];
        assert_eq!(
            field_named(s, "config").writable_reasons,
            vec!["explicit_mut".to_string(), "close_source".to_string()]
        );
    }

    #[test]
    fn parses_init_payer_constraints() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Initialize<'info> {
                #[account(init, payer = authority, space = 8 + 64)]
                pub config: Account<'info, Config>,
                #[account(mut)]
                pub authority: Signer<'info>,
            }
        "#;
        let c = &extract_accounts_structs(&parse(src))[0].fields[0].constraints;
        assert!(c.init);
        assert_eq!(c.payer.as_deref(), Some("authority"));
    }

    #[test]
    fn parses_close_and_realloc_constraints() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Mix<'info> {
                #[account(mut, close = authority)]
                pub closed: Account<'info, Config>,
                #[account(mut, realloc = new_size, realloc::payer = authority, realloc::zero = true)]
                pub resized: Account<'info, Config>,
            }
        "#;
        let fields = &extract_accounts_structs(&parse(src))[0].fields;
        assert_eq!(
            fields[0].constraints.close_target.as_deref(),
            Some("authority")
        );
        assert!(fields[1].constraints.realloc);
        assert_eq!(
            fields[1].constraints.realloc_payer.as_deref(),
            Some("authority")
        );
    }

    #[test]
    fn ignores_non_accounts_structs() {
        let src = r#"
            #[account]
            pub struct Pool {
                pub value: u64,
            }
            pub struct Plain {
                pub x: u64,
            }
            #[derive(Accounts)]
            pub struct Ctx<'info> {
                pub signer: Signer<'info>,
            }
        "#;
        let structs = extract_accounts_structs(&parse(src));
        assert_eq!(structs.len(), 1);
        assert_eq!(structs[0].name, "Ctx");
    }
}
