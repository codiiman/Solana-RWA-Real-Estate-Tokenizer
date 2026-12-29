use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::RwaError;

#[account]
pub struct ProtocolConfig {
    pub admin: Pubkey,
    pub oracle: Pubkey,
    pub quote_mint: Pubkey,
    pub fee_bps: u16,
    pub paused: bool,
    pub property_count: u64,
    pub bump: u8,
}

impl ProtocolConfig {
    pub const LEN: usize = 8 + 32 + 32 + 32 + 2 + 1 + 8 + 1;

    pub fn require_active(&self) -> Result<()> {
        require!(!self.paused, RwaError::ProtocolPaused);
        Ok(())
    }

    pub fn require_admin(&self, signer: &Pubkey) -> Result<()> {
        require_keys_eq!(self.admin, *signer, RwaError::Unauthorized);
        Ok(())
    }

    pub fn require_oracle(&self, signer: &Pubkey) -> Result<()> {
        require!(
            *signer == self.oracle || *signer == self.admin,
            RwaError::Unauthorized
        );
        Ok(())
    }
}

pub fn fee_amount(notional: u64, fee_bps: u16) -> Result<u64> {
    notional
        .checked_mul(fee_bps as u64)
        .and_then(|v| v.checked_div(BPS_DENOMINATOR))
        .ok_or(error!(RwaError::MathOverflow))
}
