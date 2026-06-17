//! Mapping Anchor handler functions to their `Accounts` struct, and capturing
//! enough of the handler body to run conservative mutation heuristics (LOCK001).
//!
//! An Anchor handler looks like:
//!
//! ```ignore
//! pub fn swap(ctx: Context<Swap>, amount: u64) -> Result<()> { ... }
//! ```
//!
//! We map the handler `swap` to the accounts struct `Swap` by reading the first
//! argument's `Context<...>` type. Simple forms are supported: `Context<Swap>`
//! and `Context<'_, '_, '_, 'info, Swap>`. Fully-qualified paths resolve by their
//! last path segment.

use quote::ToTokens;

/// A discovered handler and the accounts struct it references.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handler {
    pub name: String,
    pub accounts_struct: String,
    /// The name of the `Context<...>` parameter (e.g. `ctx`), defaulting to `ctx`.
    pub ctx_param: String,
    /// Whether the body references `remaining_accounts`.
    pub uses_remaining_accounts: bool,
    /// The handler body, normalized so that punctuation has no surrounding
    /// whitespace (`ctx . accounts . pool` becomes `ctx.accounts.pool`) while a
    /// single space is kept between word tokens (`let pool` stays `let pool`).
    pub body: String,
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
    let ctx_param = match &*pat.pat {
        syn::Pat::Ident(pi) => pi.ident.to_string(),
        _ => "ctx".to_string(),
    };
    let body = normalize_ws(&f.block.to_token_stream().to_string());
    let uses_remaining_accounts = body.contains("remaining_accounts");
    Some(Handler {
        name: f.sig.ident.to_string(),
        accounts_struct,
        ctx_param,
        uses_remaining_accounts,
        body,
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

/// Collapse whitespace around punctuation while keeping a single space between
/// adjacent word tokens (identifiers and keywords).
fn normalize_ws(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_whitespace() {
            let prev_word = out
                .chars()
                .last()
                .is_some_and(|p| p.is_alphanumeric() || p == '_');
            let next_word = chars
                .get(i + 1)
                .is_some_and(|&n| n.is_alphanumeric() || n == '_');
            if prev_word && next_word {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out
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
        assert_eq!(handlers[0].ctx_param, "ctx");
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
    fn captures_non_ctx_param_name() {
        let src = r#"
            pub fn swap(context: Context<Swap>) -> Result<()> {
                context.accounts.pool.value = 1;
                Ok(())
            }
        "#;
        let handlers = extract_handlers(&parse(src));
        assert_eq!(handlers[0].ctx_param, "context");
        assert!(handlers[0].body.contains("context.accounts.pool.value="));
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
