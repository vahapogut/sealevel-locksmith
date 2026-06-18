// A handler defined OUTSIDE lib.rs, together with its Accounts struct.
// Demonstrates cross-file handler discovery, a real mutation, one possible
// unnecessary explicit mut (LOCK001), a Signer type, an #[account(signer)] on an
// UncheckedAccount, a read-only account, and a Sysvar classification.

use anchor_lang::prelude::*;

use crate::state::Config;

pub fn update_config(ctx: Context<UpdateConfig>, new_fee_bps: u16) -> Result<()> {
    ctx.accounts.config.fee_bps = new_fee_bps;
    Ok(())
}

#[derive(Accounts)]
pub struct UpdateConfig<'info> {
    #[account(mut, has_one = admin)]
    pub config: Account<'info, Config>,

    // Explicitly mutable but never mutated in the handler -> heuristic LOCK001.
    #[account(mut)]
    pub stats: Account<'info, Stats>,

    pub admin: Signer<'info>,

    /// CHECK: example UncheckedAccount with an explicit signer constraint.
    #[account(signer)]
    pub delegate: UncheckedAccount<'info>,

    // A read-only program account.
    pub system_program: Program<'info, System>,

    // A read-only sysvar account.
    pub rent: Sysvar<'info, Rent>,
}

#[account]
pub struct Stats {
    pub updates: u64,
}
