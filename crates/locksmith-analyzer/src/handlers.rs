//! Mapping Anchor handler functions to their `Accounts` struct.
//!
//! An Anchor handler looks like:
//!
//! ```ignore
//! pub fn swap(ctx: Context<Swap>, amount: u64) -> Result<()> { ... }
//! ```
//!
//! We map the handler `swap` to the accounts struct `Swap` by reading the first
//! argument's `Context<...>` type. Simple forms are supported:
//! `Context<Swap>` and `Context<'_, '_, '_, 'info, Swap>`. Fully-qualified paths
//! (e.g. `Context<crate::Swap>`) resolve by their last path segment.

use proc_macro2::TokenTree;
use quote::ToTokens;

/// A discovered handler and the accounts struct it references.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handler {
    pub name: String,
    pub accounts_struct: String,
    pub uses_remaining_accounts: bool,
}

/// Extract every handler (a `fn` whose first argument is a `Context<...>`).
pub fn extract_handlers(file: &syn::File) -> Vec<Handler> {
    let mut out = Vec::new();
    collect_handlers(&file.items, &mut out);
    out
}

fn collect_handlers(items: &[syn::Item], out: &mut Vec<Handler>) {
    for item in items {
        match item {
            syn::Item::Fn(f) => {
                if let Some(h) = handler_from_fn(f) {
                    out.push(h);
                }
            }
            syn::Item::Mod(m) => {
                if let Some((_, inner)) = &m.content {
                    collect_handlers(inner, out);
                }
            }
            _ => {}
        }
    }
}

fn handler_from_fn(f: &syn::ItemFn) -> Option<Handler> {
    let first = f.sig.inputs.first()?;
    let syn::FnArg::Typed(pat) = first else {
        return None;
    };
    let accounts_struct = context_struct_name(&pat.ty)?;
    Some(Handler {
        name: f.sig.ident.to_string(),
        accounts_struct,
        uses_remaining_accounts: block_uses_remaining_accounts(&f.block),
    })
}

/// Given a `Context<...>` type, return the name of its accounts struct (the last
/// type argument's last path segment).
fn context_struct_name(ty: &syn::Type) -> Option<String> {
    let syn::Type::Path(tp) = ty else {
        return None;
    };
    let seg = tp.path.segments.last()?;
    if seg.ident != "Context" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &seg.arguments else {
        return None;
    };
    let mut name = None;
    for arg in &args.args {
        if let syn::GenericArgument::Type(syn::Type::Path(p)) = arg {
            if let Some(last) = p.path.segments.last() {
                name = Some(last.ident.to_string());
            }
        }
    }
    name
}

/// Heuristic: does the handler body reference `remaining_accounts`?
fn block_uses_remaining_accounts(block: &syn::Block) -> bool {
    stream_has_ident(block.to_token_stream(), "remaining_accounts")
}

fn stream_has_ident(stream: proc_macro2::TokenStream, ident: &str) -> bool {
    for tt in stream {
        match tt {
            TokenTree::Ident(id) if id == ident => return true,
            TokenTree::Group(g) if stream_has_ident(g.stream(), ident) => return true,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> syn::File {
        syn::parse_file(src).expect("source should parse")
    }

    #[test]
    fn maps_simple_context() {
        let src = r#"
            pub fn swap(ctx: Context<Swap>, amount: u64) -> Result<()> { Ok(()) }
        "#;
        let handlers = extract_handlers(&parse(src));
        assert_eq!(handlers.len(), 1);
        assert_eq!(handlers[0].name, "swap");
        assert_eq!(handlers[0].accounts_struct, "Swap");
        assert!(!handlers[0].uses_remaining_accounts);
    }

    #[test]
    fn maps_context_with_lifetimes() {
        let src = r#"
            pub fn swap(ctx: Context<'_, '_, '_, 'info, Swap>) -> Result<()> { Ok(()) }
        "#;
        let handlers = extract_handlers(&parse(src));
        assert_eq!(handlers[0].accounts_struct, "Swap");
    }

    #[test]
    fn detects_remaining_accounts_usage() {
        let src = r#"
            pub fn crank(ctx: Context<Crank>) -> Result<()> {
                for acc in ctx.remaining_accounts.iter() {}
                Ok(())
            }
        "#;
        let handlers = extract_handlers(&parse(src));
        assert!(handlers[0].uses_remaining_accounts);
    }

    #[test]
    fn ignores_non_handlers() {
        let src = r#"
            pub fn helper(x: u64) -> u64 { x }
        "#;
        assert!(extract_handlers(&parse(src)).is_empty());
    }

    #[test]
    fn finds_handlers_inside_program_module() {
        let src = r#"
            #[program]
            pub mod amm {
                use super::*;
                pub fn swap(ctx: Context<Swap>) -> Result<()> { Ok(()) }
            }
        "#;
        let handlers = extract_handlers(&parse(src));
        assert_eq!(handlers.len(), 1);
        assert_eq!(handlers[0].accounts_struct, "Swap");
    }
}
