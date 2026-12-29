use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::constants::*;
use crate::errors::RwaError;
use crate::events::{PropertyRegistered, PropertyTokenized, ValuationUpdated};
use crate::state::{
    validate_property_strings, Property, PropertyStatus, PropertyType, ProtocolConfig,
    SyntheticMarket, YieldVault,
};

#[derive(Accounts)]
pub struct RegisterProperty<'info> {
    #[account(mut)]
    pub issuer: Signer<'info>,

    #[account(
        mut,
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump
    )]
    pub protocol: Account<'info, ProtocolConfig>,

    #[account(
        init,
        payer = issuer,
        space = 8 + Property::INIT_SPACE,
        seeds = [PROPERTY_SEED, protocol.property_count.to_le_bytes().as_ref()],
        bump
    )]
    pub property: Account<'info, Property>,

    pub system_program: Program<'info, System>,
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
    ctx.accounts.protocol.require_active()?;
    validate_property_strings(&name, &symbol, &location, &metadata_uri)?;
    require!(valuation > 0, RwaError::InvalidValuation);
    require!(annual_yield_bps <= 5_000, RwaError::InvalidPropertyParams);

    let clock = Clock::get()?;
    let property_id = ctx.accounts.protocol.property_count;

    let property = &mut ctx.accounts.property;
    property.id = property_id;
    property.issuer = ctx.accounts.issuer.key();
    property.name = name;
    property.symbol = symbol;
    property.location = location;
    property.metadata_uri = metadata_uri;
    property.property_type = property_type;
    property.status = PropertyStatus::Draft;
    property.valuation = valuation;
    property.total_fractions = 0;
    property.fractions_sold = 0;
    property.fraction_price = 0;
    property.mint = Pubkey::default();
    property.sale_vault = Pubkey::default();
    property.yield_vault = Pubkey::default();
    property.synthetic_market = Pubkey::default();
    property.annual_yield_bps = annual_yield_bps;
    property.last_valuation_ts = clock.unix_timestamp;
    property.created_at = clock.unix_timestamp;
    property.bump = ctx.bumps.property;
    property.mint_bump = 0;

    ctx.accounts.protocol.property_count = property_id
        .checked_add(1)
        .ok_or(error!(RwaError::MathOverflow))?;

    emit!(PropertyRegistered {
        property: property.key(),
        issuer: property.issuer,
        property_id,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct TokenizeProperty<'info> {
    #[account(mut)]
    pub issuer: Signer<'info>,

    #[account(
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump
    )]
    pub protocol: Box<Account<'info, ProtocolConfig>>,

    #[account(
        mut,
        seeds = [PROPERTY_SEED, property.id.to_le_bytes().as_ref()],
        bump = property.bump,
        has_one = issuer @ RwaError::Unauthorized
    )]
    pub property: Box<Account<'info, Property>>,

    #[account(
        init,
        payer = issuer,
        seeds = [MINT_SEED, property.key().as_ref()],
        bump,
        mint::decimals = FRACTION_DECIMALS,
        mint::authority = property,
        mint::freeze_authority = property
    )]
    pub fraction_mint: Box<Account<'info, Mint>>,

    #[account(
        init,
        payer = issuer,
        seeds = [SALE_VAULT_SEED, property.key().as_ref()],
        bump,
        token::mint = quote_mint,
        token::authority = property
    )]
    pub sale_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        init,
        payer = issuer,
        space = 8 + YieldVault::INIT_SPACE,
        seeds = [YIELD_VAULT_SEED, property.key().as_ref()],
        bump
    )]
    pub yield_vault: Box<Account<'info, YieldVault>>,

    #[account(
        init,
        payer = issuer,
        seeds = [b"yield-token-vault", property.key().as_ref()],
        bump,
        token::mint = quote_mint,
        token::authority = yield_vault
    )]
    pub yield_token_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        init,
        payer = issuer,
        space = 8 + SyntheticMarket::INIT_SPACE,
        seeds = [SYNTH_MARKET_SEED, property.key().as_ref()],
        bump
    )]
    pub synthetic_market: Box<Account<'info, SyntheticMarket>>,

    #[account(
        init,
        payer = issuer,
        seeds = [SYNTH_VAULT_SEED, property.key().as_ref()],
        bump,
        token::mint = quote_mint,
        token::authority = synthetic_market
    )]
    pub synthetic_collateral_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        constraint = quote_mint.key() == protocol.quote_mint @ RwaError::QuoteMintMismatch
    )]
    pub quote_mint: Box<Account<'info, Mint>>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

pub fn tokenize_property(ctx: Context<TokenizeProperty>, total_fractions: u64) -> Result<()> {
    ctx.accounts.protocol.require_active()?;
    require!(
        ctx.accounts.property.status == PropertyStatus::Draft,
        RwaError::InvalidPropertyStatus
    );
    require!(total_fractions > 0, RwaError::InvalidPropertyParams);

    let property = &mut ctx.accounts.property;
    property.total_fractions = total_fractions;
    property.reprice_from_valuation()?;
    property.mint = ctx.accounts.fraction_mint.key();
    property.sale_vault = ctx.accounts.sale_vault.key();
    property.yield_vault = ctx.accounts.yield_vault.key();
    property.synthetic_market = ctx.accounts.synthetic_market.key();
    property.status = PropertyStatus::Trading;
    property.mint_bump = ctx.bumps.fraction_mint;

    let yield_vault = &mut ctx.accounts.yield_vault;
    yield_vault.property = property.key();
    yield_vault.token_vault = ctx.accounts.yield_token_vault.key();
    yield_vault.total_deposited = 0;
    yield_vault.total_claimed = 0;
    yield_vault.acc_yield_per_share = 0;
    yield_vault.last_distribution_ts = Clock::get()?.unix_timestamp;
    yield_vault.bump = ctx.bumps.yield_vault;
    yield_vault.vault_bump = ctx.bumps.yield_token_vault;

    let market = &mut ctx.accounts.synthetic_market;
    market.property = property.key();
    market.collateral_vault = ctx.accounts.synthetic_collateral_vault.key();
    market.open_interest_long = 0;
    market.open_interest_short = 0;
    market.max_leverage = MAX_LEVERAGE;
    market.maintenance_margin_bps = DEFAULT_MAINTENANCE_BPS;
    market.last_mark_price = property.fraction_price;
    market.bump = ctx.bumps.synthetic_market;
    market.vault_bump = ctx.bumps.synthetic_collateral_vault;

    emit!(PropertyTokenized {
        property: property.key(),
        mint: property.mint,
        total_fractions,
        fraction_price: property.fraction_price,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct UpdateValuation<'info> {
    pub oracle: Signer<'info>,

    #[account(
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump
    )]
    pub protocol: Account<'info, ProtocolConfig>,

    #[account(
        mut,
        seeds = [PROPERTY_SEED, property.id.to_le_bytes().as_ref()],
        bump = property.bump
    )]
    pub property: Account<'info, Property>,

    #[account(
        mut,
        seeds = [SYNTH_MARKET_SEED, property.key().as_ref()],
        bump = synthetic_market.bump,
        constraint = synthetic_market.property == property.key() @ RwaError::MarketNotReady
    )]
    pub synthetic_market: Account<'info, SyntheticMarket>,
}

pub fn update_valuation(ctx: Context<UpdateValuation>, valuation: u64) -> Result<()> {
    ctx.accounts.protocol.require_active()?;
    ctx.accounts.protocol.require_oracle(&ctx.accounts.oracle.key())?;
    require!(valuation > 0, RwaError::InvalidValuation);
    require!(
        ctx.accounts.property.status == PropertyStatus::Trading
            || ctx.accounts.property.status == PropertyStatus::Paused,
        RwaError::InvalidPropertyStatus
    );

    let clock = Clock::get()?;
    let property = &mut ctx.accounts.property;
    property.valuation = valuation;
    property.reprice_from_valuation()?;
    property.last_valuation_ts = clock.unix_timestamp;

    ctx.accounts.synthetic_market.last_mark_price = property.fraction_price;

    emit!(ValuationUpdated {
        property: property.key(),
        valuation,
        fraction_price: property.fraction_price,
        timestamp: clock.unix_timestamp,
    });

    Ok(())
}
