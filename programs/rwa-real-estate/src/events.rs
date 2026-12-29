use anchor_lang::prelude::*;

use crate::state::{PropertyStatus, SyntheticSide};

#[event]
pub struct ProtocolInitialized {
    pub admin: Pubkey,
    pub oracle: Pubkey,
    pub quote_mint: Pubkey,
    pub fee_bps: u16,
}

#[event]
pub struct PropertyRegistered {
    pub property: Pubkey,
    pub issuer: Pubkey,
    pub property_id: u64,
}

#[event]
pub struct PropertyTokenized {
    pub property: Pubkey,
    pub mint: Pubkey,
    pub total_fractions: u64,
    pub fraction_price: u64,
}

#[event]
pub struct ValuationUpdated {
    pub property: Pubkey,
    pub valuation: u64,
    pub fraction_price: u64,
    pub timestamp: i64,
}

#[event]
pub struct FractionsPurchased {
    pub property: Pubkey,
    pub buyer: Pubkey,
    pub amount: u64,
    pub paid: u64,
    pub fee: u64,
}

#[event]
pub struct FractionsTransferred {
    pub property: Pubkey,
    pub from: Pubkey,
    pub to: Pubkey,
    pub amount: u64,
}

#[event]
pub struct YieldDeposited {
    pub property: Pubkey,
    pub amount: u64,
    pub acc_yield_per_share: u128,
}

#[event]
pub struct YieldClaimed {
    pub property: Pubkey,
    pub investor: Pubkey,
    pub amount: u64,
}

#[event]
pub struct SyntheticOpened {
    pub position: Pubkey,
    pub owner: Pubkey,
    pub property: Pubkey,
    pub side: SyntheticSide,
    pub collateral: u64,
    pub size: u64,
    pub entry_price: u64,
}

#[event]
pub struct SyntheticClosed {
    pub position: Pubkey,
    pub owner: Pubkey,
    pub pnl: i64,
    pub payout: u64,
}

#[event]
pub struct SyntheticLiquidated {
    pub position: Pubkey,
    pub owner: Pubkey,
    pub liquidator: Pubkey,
    pub remaining_collateral: u64,
}

#[event]
pub struct KycUpdated {
    pub wallet: Pubkey,
    pub verified: bool,
    pub expires_at: i64,
}

#[event]
pub struct PropertyStatusChanged {
    pub property: Pubkey,
    pub status: PropertyStatus,
}
