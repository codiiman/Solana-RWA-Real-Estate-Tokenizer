use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::RwaError;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
pub enum PropertyType {
    Residential,
    Commercial,
    Industrial,
    MixedUse,
    Land,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
pub enum PropertyStatus {
    Draft,
    Tokenized,
    Trading,
    Paused,
    Redeemed,
}

#[account]
#[derive(InitSpace)]
pub struct Property {
    pub id: u64,
    pub issuer: Pubkey,
    #[max_len(64)]
    pub name: String,
    #[max_len(12)]
    pub symbol: String,
    #[max_len(96)]
    pub location: String,
    #[max_len(160)]
    pub metadata_uri: String,
    pub property_type: PropertyType,
    pub status: PropertyStatus,
    pub valuation: u64,
    pub total_fractions: u64,
    pub fractions_sold: u64,
    pub fraction_price: u64,
    pub mint: Pubkey,
    pub sale_vault: Pubkey,
    pub yield_vault: Pubkey,
    pub synthetic_market: Pubkey,
    pub annual_yield_bps: u16,
    pub last_valuation_ts: i64,
    pub created_at: i64,
    pub bump: u8,
    pub mint_bump: u8,
}

impl Property {
    pub fn require_issuer(&self, signer: &Pubkey) -> Result<()> {
        require_keys_eq!(self.issuer, *signer, RwaError::Unauthorized);
        Ok(())
    }

    pub fn require_tradable(&self) -> Result<()> {
        require!(
            self.status == PropertyStatus::Trading,
            RwaError::InvalidPropertyStatus
        );
        Ok(())
    }

    pub fn remaining_fractions(&self) -> Result<u64> {
        self.total_fractions
            .checked_sub(self.fractions_sold)
            .ok_or(error!(RwaError::MathOverflow))
    }

    pub fn reprice_from_valuation(&mut self) -> Result<()> {
        require!(self.valuation > 0, RwaError::InvalidValuation);
        require!(self.total_fractions > 0, RwaError::InvalidPropertyParams);
        self.fraction_price = self
            .valuation
            .checked_div(self.total_fractions)
            .ok_or(error!(RwaError::MathOverflow))?;
        require!(self.fraction_price > 0, RwaError::InvalidValuation);
        Ok(())
    }
}

pub fn assert_str_len(value: &str, max: usize) -> Result<()> {
    require!(value.len() <= max && !value.is_empty(), RwaError::StringTooLong);
    Ok(())
}

pub fn validate_property_strings(
    name: &str,
    symbol: &str,
    location: &str,
    metadata_uri: &str,
) -> Result<()> {
    assert_str_len(name, MAX_NAME_LEN)?;
    assert_str_len(symbol, MAX_SYMBOL_LEN)?;
    assert_str_len(location, MAX_LOCATION_LEN)?;
    assert_str_len(metadata_uri, MAX_URI_LEN)?;
    Ok(())
}
