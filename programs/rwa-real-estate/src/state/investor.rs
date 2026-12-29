use anchor_lang::prelude::*;

use crate::constants::YIELD_SCALE;
use crate::errors::RwaError;

#[account]
#[derive(InitSpace)]
pub struct InvestorPosition {
    pub owner: Pubkey,
    pub property: Pubkey,
    pub fractions: u64,
    pub yield_debt: u128,
    pub yield_claimed: u64,
    pub bump: u8,
}

impl InvestorPosition {
    pub fn pending_yield(&self, acc_yield_per_share: u128) -> Result<u64> {
        let accrued = (self.fractions as u128)
            .checked_mul(acc_yield_per_share)
            .and_then(|v| v.checked_div(YIELD_SCALE))
            .ok_or(error!(RwaError::MathOverflow))?;
        let pending = accrued
            .checked_sub(self.yield_debt)
            .ok_or(error!(RwaError::MathOverflow))?;
        u64::try_from(pending).map_err(|_| error!(RwaError::MathOverflow))
    }

    pub fn sync_debt(&mut self, acc_yield_per_share: u128) -> Result<()> {
        self.yield_debt = (self.fractions as u128)
            .checked_mul(acc_yield_per_share)
            .and_then(|v| v.checked_div(YIELD_SCALE))
            .ok_or(error!(RwaError::MathOverflow))?;
        Ok(())
    }
}
