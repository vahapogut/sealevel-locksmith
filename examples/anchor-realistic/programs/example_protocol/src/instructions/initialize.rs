// Accounts struct for the `initialize` handler (which lives in lib.rs).
// Demonstrates an Accounts struct defined outside lib.rs, a PDA init, a plain
// non-PDA init, a mutable signer payer, and a Program account.

use anchor_lang::prelude::*;

use crate::state::Config;

#[derive(Accounts)]
pub struct Initialize<'info> {
    // PDA initialization: writable but NOT a normal transaction signer.
    #[account(
        init,
        payer = authority,
        space = 8 + Config::INIT_SPACE,
        seeds = [b"config"],
        bump
    )]
    pub config: Account<'info, Config>,

    // Plain (non-PDA) initialization: writable AND an effective signer.
    #[account(init, payer = authority, space = 8 + 8)]
    pub treasury: Account<'info, Treasury>,

    // The payer: explicitly mutable and an effective signer.
    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

#[account]
pub struct Treasury {
    pub total: u64,
}
