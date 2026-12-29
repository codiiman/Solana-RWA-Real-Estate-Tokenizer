use anchor_lang::prelude::*;

use crate::constants::YIELD_SCALE;
use crate::errors::RwaError;

#[account]
#[derive(InitSpace)]
pub struct YieldVault {
    pub property: Pubkey,
    pub token_vault: Pubkey,
    pub total_deposited: u64,
    pub total_claimed: u64,
    pub acc_yield_per_share: u128,
    pub last_distribution_ts: i64,
    pub bump: u8,
    pub vault_bump: u8,
}

impl YieldVault {
    pub fn accrue(&mut self, amount: u64, shares_outstanding: u64) -> Result<()> {
        require!(shares_outstanding > 0, RwaError::InvalidPropertyParams);
        let increment = (amount as u128)
            .checked_mul(YIELD_SCALE)
            .and_then(|v| v.checked_div(shares_outstanding as u128))
            .ok_or(error!(RwaError::MathOverflow))?;
        self.acc_yield_per_share = self
            .acc_yield_per_share
            .checked_add(increment)
            .ok_or(error!(RwaError::MathOverflow))?;
        self.total_deposited = self
            .total_deposited
            .checked_add(amount)
            .ok_or(error!(RwaError::MathOverflow))?;
        Ok(())
    }
}
