//! Detection of Anchor `#[derive(Accounts)]` structs and their fields.
//!
//! Everything here is a **heuristic** source-level pass. It does not compile the
//! target program; it only inspects the parsed `syn` AST.

use proc_macro2::TokenTree;

use crate::model::{AccountField, AccountsStruct};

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
            fields.push(AccountField {
                name,
                type_name: outer_type_name(&field.ty),
                mutable: field_is_mut(&field.attrs),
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

/// Outer type name: the last path segment of the field type. For example
/// `Account<'info, Pool>` -> `Account`, `Signer<'info>` -> `Signer`,
/// `Box<Account<'info, Pool>>` -> `Box`. Fuller unwrapping is a later phase.
fn outer_type_name(ty: &syn::Type) -> String {
    match ty {
        syn::Type::Path(tp) => tp
            .path
            .segments
            .last()
            .map(|seg| seg.ident.to_string())
            .unwrap_or_else(|| "unknown".to_string()),
        _ => "unknown".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> syn::File {
        syn::parse_file(src).expect("source should parse")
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
    fn extracts_field_names_and_types() {
        let src = r#"
            #[derive(Accounts)]
            pub struct Update<'info> {
                #[account(mut)]
                pub pool: Account<'info, Pool>,
                pub authority: Signer<'info>,
            }
        "#;
        let structs = extract_accounts_structs(&parse(src));
        let fields = &structs[0].fields;
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].name, "pool");
        assert_eq!(fields[0].type_name, "Account");
        assert_eq!(fields[1].name, "authority");
        assert_eq!(fields[1].type_name, "Signer");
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
