//! Detection of Anchor `#[derive(Accounts)]` structs, field type normalization,
//! and account classification.
//!
//! Everything here is a **heuristic** source-level pass. It does not compile the
//! target program; it only inspects the parsed `syn` AST.

use proc_macro2::TokenTree;

use crate::model::{AccountField, AccountsStruct, Classification};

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
        for field in &named.named {
            let name = field
                .ident
                .as_ref()
                .map(|i| i.to_string())
                .unwrap_or_default();
            let type_name = normalize_type_name(&field.ty);
            let classification = classify(&type_name);
            fields.push(AccountField {
                name,
                mutable: field_is_mut(&field.attrs),
                signer: classification == Classification::Signer,
                classification,
                type_name,
            });
        }
    }

    Some(AccountsStruct {
        name: s.ident.to_string(),
        fields,
    })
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
        assert!(fields[0].mutable, "pool with mut should be writable");
        assert!(
            !fields[1].mutable,
            "authority without account attr is read-only"
        );
        assert!(!fields[2].mutable, "init without mut is not writable");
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
