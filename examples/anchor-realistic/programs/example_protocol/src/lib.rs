// Realistic multi-file Anchor-like fixture for the parser.
//
// This is NOT compiled — Sealevel Locksmith only parses it as source text. It
// exercises a normal Anchor layout: a `#[program]` module here, Accounts structs
// and a handler in `instructions/`, and account state in `state/`.

use anchor_lang::prelude::*;

pub mod instructions;
pub mod state;

use instructions::*;

declare_id!("ExampLeProtoco111111111111111111111111111111");

#[program]
pub mod example_protocol {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>, fee_bps: u16) -> Result<()> {
        // Real explicit mutation of an init account's fields.
        ctx.accounts.config.fee_bps = fee_bps;
        ctx.accounts.config.admin = ctx.accounts.authority.key();
        ctx.accounts.treasury.total = 0;
        Ok(())
    }
}
