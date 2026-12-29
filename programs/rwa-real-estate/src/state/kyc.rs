use anchor_lang::prelude::*;

use crate::errors::RwaError;

#[account]
#[derive(InitSpace)]
pub struct KycRecord {
    pub wallet: Pubkey,
    pub verified: bool,
    pub accredited: bool,
    #[max_len(8)]
    pub jurisdiction: String,
    pub expires_at: i64,
    pub bump: u8,
}

impl KycRecord {
    pub fn require_valid(&self, now: i64) -> Result<()> {
        require!(self.verified, RwaError::KycRequired);
        require!(self.expires_at == 0 || self.expires_at > now, RwaError::KycRequired);
        Ok(())
    }
}
