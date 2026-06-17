// Example Anchor-like program that INTENTIONALLY over-marks accounts as mutable.
//
// This file is NOT part of the cargo workspace and is never compiled — Sealevel
// Locksmith only parses it as source text. The `swap` instruction is deliberately
// lock-heavy so the analyzer emits warnings (LOCK002, LOCK003, LOCK009).

use anchor_lang::prelude::*;

declare_id!("LockHeavySwap1111111111111111111111111111111");

#[program]
pub mod lock_heavy_swap {
    use super::*;

    pub fn swap(ctx: Context<Swap>, amount_in: u64) -> Result<()> {
        // Body intentionally omitted; this example focuses on account metadata.
        let _ = (&ctx, amount_in);
        Ok(())
    }
}

#[derive(Accounts)]
pub struct Swap<'info> {
    #[account(mut)]
    pub pool_config: Account<'info, PoolConfig>,
    pub pool_authority: Signer<'info>,
    #[account(mut)]
    pub user_source: Account<'info, TokenAccount>,
    #[account(mut)]
    pub user_destination: Account<'info, TokenAccount>,
    #[account(mut)]
    pub pool_source_vault: Account<'info, TokenAccount>,
    #[account(mut)]
    pub pool_destination_vault: Account<'info, TokenAccount>,
    #[account(mut)]
    pub lp_mint: Account<'info, Mint>,
    #[account(mut)]
    pub fee_account: Account<'info, TokenAccount>,
    #[account(mut)]
    pub oracle: Account<'info, Oracle>,
    // Bug: the token program is read-only/executable and must NOT be mutable.
    #[account(mut)]
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[account]
pub struct PoolConfig {
    pub fee_bps: u16,
}

#[account]
pub struct Oracle {
    pub price: u64,
}
