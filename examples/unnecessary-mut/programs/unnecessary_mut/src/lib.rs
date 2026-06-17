// Example Anchor-like program where an account is marked mutable but only read.
//
// This file is NOT part of the cargo workspace and is never compiled — Sealevel
// Locksmith only parses it as source text. `config` is `#[account(mut)]` but the
// handler only reads it, so the analyzer emits a (heuristic) LOCK001.

use anchor_lang::prelude::*;

declare_id!("UnnecessaryMut1111111111111111111111111111111");

#[program]
pub mod unnecessary_mut {
    use super::*;

    pub fn read_config(ctx: Context<ReadConfig>) -> Result<()> {
        let _value = ctx.accounts.config.value;
        Ok(())
    }
}

#[derive(Accounts)]
pub struct ReadConfig<'info> {
    #[account(mut)]
    pub config: Account<'info, Config>,
    pub authority: Signer<'info>,
}

#[account]
pub struct Config {
    pub value: u64,
}
