use anchor_lang::prelude::*;

use crate::constants::{BPS_DENOMINATOR, MAX_LEVERAGE};
use crate::errors::RwaError;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
pub enum SyntheticSide {
    Long,
    Short,
}

#[account]
#[derive(InitSpace)]
pub struct SyntheticMarket {
    pub property: Pubkey,
    pub collateral_vault: Pubkey,
    pub open_interest_long: u64,
    pub open_interest_short: u64,
    pub max_leverage: u8,
    pub maintenance_margin_bps: u16,
    pub last_mark_price: u64,
    pub bump: u8,
    pub vault_bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct SyntheticPosition {
    pub owner: Pubkey,
    pub market: Pubkey,
    pub property: Pubkey,
    pub side: SyntheticSide,
    pub collateral: u64,
    pub size: u64,
    pub leverage: u8,
    pub entry_price: u64,
    pub opened_at: i64,
    pub bump: u8,
}

impl SyntheticMarket {
    pub fn require_leverage(&self, leverage: u8) -> Result<()> {
        require!(
            leverage >= 1 && leverage <= self.max_leverage && leverage <= MAX_LEVERAGE,
            RwaError::InvalidLeverage
        );
        Ok(())
    }
}

impl SyntheticPosition {
    pub fn unrealized_pnl(&self, mark_price: u64) -> Result<i128> {
        require!(self.entry_price > 0 && mark_price > 0, RwaError::InvalidValuation);
        let delta = mark_price as i128 - self.entry_price as i128;
        let signed = match self.side {
            SyntheticSide::Long => delta,
            SyntheticSide::Short => -delta,
        };
        let pnl = signed
            .checked_mul(self.size as i128)
            .and_then(|v| v.checked_div(self.entry_price as i128))
            .ok_or(error!(RwaError::MathOverflow))?;
        Ok(pnl)
    }

    pub fn equity(&self, mark_price: u64) -> Result<i128> {
        let pnl = self.unrealized_pnl(mark_price)?;
        Ok(self.collateral as i128 + pnl)
    }

    pub fn is_liquidatable(&self, mark_price: u64, maintenance_bps: u16) -> Result<bool> {
        let equity = self.equity(mark_price)?;
        if equity <= 0 {
            return Ok(true);
        }
        let maintenance = (self.size as u128)
            .checked_mul(maintenance_bps as u128)
            .and_then(|v| v.checked_div(BPS_DENOMINATOR as u128))
            .ok_or(error!(RwaError::MathOverflow))?;
        Ok((equity as u128) < maintenance)
    }

    pub fn settlement_payout(&self, mark_price: u64) -> Result<u64> {
        let equity = self.equity(mark_price)?;
        if equity <= 0 {
            Ok(0)
        } else {
            u64::try_from(equity).map_err(|_| error!(RwaError::MathOverflow))
        }
    }
}
