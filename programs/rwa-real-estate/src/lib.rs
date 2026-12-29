use anchor_lang::prelude::*;

pub mod constants;
pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use instructions::*;
use state::{PropertyStatus, PropertyType, SyntheticSide};

declare_id!("Fg6PaFpoGXkYsidMpWTK6W2BeZ7FEfcYkg476zPFsLnS");

#[program]
pub mod rwa_real_estate {
    use super::*;

    pub fn initialize_protocol(ctx: Context<InitializeProtocol>, fee_bps: u16) -> Result<()> {
        instructions::initialize_protocol(ctx, fee_bps)
    }

    pub fn set_paused(ctx: Context<UpdateProtocol>, paused: bool) -> Result<()> {
        instructions::set_paused(ctx, paused)
    }

    pub fn set_oracle(ctx: Context<UpdateProtocol>, oracle: Pubkey) -> Result<()> {
        instructions::set_oracle(ctx, oracle)
    }

    pub fn set_fee_bps(ctx: Context<UpdateProtocol>, fee_bps: u16) -> Result<()> {
        instructions::set_fee_bps(ctx, fee_bps)
    }

    pub fn set_property_status(
        ctx: Context<SetPropertyStatus>,
        status: PropertyStatus,
    ) -> Result<()> {
        instructions::set_property_status(ctx, status)
    }

    pub fn upsert_kyc(
        ctx: Context<UpsertKyc>,
        wallet: Pubkey,
        verified: bool,
        accredited: bool,
        jurisdiction: String,
        expires_at: i64,
    ) -> Result<()> {
        instructions::upsert_kyc(ctx, wallet, verified, accredited, jurisdiction, expires_at)
    }

    pub fn register_property(
        ctx: Context<RegisterProperty>,
        name: String,
        symbol: String,
        location: String,
        metadata_uri: String,
        property_type: PropertyType,
        valuation: u64,
        annual_yield_bps: u16,
    ) -> Result<()> {
        instructions::register_property(
            ctx,
            name,
            symbol,
            location,
            metadata_uri,
            property_type,
            valuation,
            annual_yield_bps,
        )
    }

    pub fn tokenize_property(ctx: Context<TokenizeProperty>, total_fractions: u64) -> Result<()> {
        instructions::tokenize_property(ctx, total_fractions)
    }

    pub fn update_valuation(ctx: Context<UpdateValuation>, valuation: u64) -> Result<()> {
        instructions::update_valuation(ctx, valuation)
    }

    pub fn buy_fractions(ctx: Context<BuyFractions>, amount: u64) -> Result<()> {
        instructions::buy_fractions(ctx, amount)
    }

    pub fn transfer_fractions(ctx: Context<TransferFractions>, amount: u64) -> Result<()> {
        instructions::transfer_fractions(ctx, amount)
    }

    pub fn withdraw_sale_proceeds(ctx: Context<WithdrawSaleProceeds>, amount: u64) -> Result<()> {
        instructions::withdraw_sale_proceeds(ctx, amount)
    }

    pub fn deposit_yield(ctx: Context<DepositYield>, amount: u64) -> Result<()> {
        instructions::deposit_yield(ctx, amount)
    }

    pub fn claim_yield(ctx: Context<ClaimYield>) -> Result<()> {
        instructions::claim_yield(ctx)
    }

    pub fn open_synthetic(
        ctx: Context<OpenSynthetic>,
        side: SyntheticSide,
        collateral: u64,
        leverage: u8,
    ) -> Result<()> {
        instructions::open_synthetic(ctx, side, collateral, leverage)
    }

    pub fn close_synthetic(ctx: Context<CloseSynthetic>) -> Result<()> {
        instructions::close_synthetic(ctx)
    }

    pub fn liquidate_synthetic(ctx: Context<LiquidateSynthetic>) -> Result<()> {
        instructions::liquidate_synthetic(ctx)
    }
}
