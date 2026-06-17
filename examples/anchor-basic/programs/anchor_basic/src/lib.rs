// Example Anchor-like program used as analyzer input.
//
// This file is NOT part of the cargo workspace and is never compiled — Sealevel
// Locksmith only parses it as source text. It models a simple program with an
// `initialize` and an `update_pool` instruction with reasonable `mut` usage.

use anchor_lang::prelude::*;

declare_id!("Locksm1th11111111111111111111111111111111111");

#[program]
pub mod anchor_basic {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>, value: u64) -> Result<()> {
        let pool = &mut ctx.accounts.pool;
        pool.authority = ctx.accounts.authority.key();
        pool.value = value;
        Ok(())
    }

    pub fn update_pool(ctx: Context<UpdatePool>, value: u64) -> Result<()> {
        ctx.accounts.pool.value = value;
        Ok(())
    }
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(init, payer = authority, space = 8 + 32 + 8)]
    pub pool: Account<'info, Pool>,
    #[account(mut)]
    pub authority: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct UpdatePool<'info> {
    #[account(mut, has_one = authority)]
    pub pool: Account<'info, Pool>,
    pub authority: Signer<'info>,
}

#[account]
pub struct Pool {
    pub authority: Pubkey,
    pub value: u64,
}
