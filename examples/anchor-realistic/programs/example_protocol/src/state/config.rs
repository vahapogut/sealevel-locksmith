// Account state shared across instructions.

use anchor_lang::prelude::*;

#[account]
pub struct Config {
    pub admin: Pubkey,
    pub fee_bps: u16,
}

impl Config {
    pub const INIT_SPACE: usize = 32 + 2;
}
