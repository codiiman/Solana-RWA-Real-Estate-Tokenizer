use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

use crate::constants::*;
use crate::errors::RwaError;
use crate::events::{SyntheticClosed, SyntheticLiquidated, SyntheticOpened};
use crate::state::{
    KycRecord, Property, ProtocolConfig, SyntheticMarket, SyntheticPosition, SyntheticSide,
};

#[derive(Accounts)]
pub struct OpenSynthetic<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump
    )]
    pub protocol: Box<Account<'info, ProtocolConfig>>,

    #[account(
        seeds = [PROPERTY_SEED, property.id.to_le_bytes().as_ref()],
        bump = property.bump
    )]
    pub property: Box<Account<'info, Property>>,

    #[account(
        mut,
        seeds = [SYNTH_MARKET_SEED, property.key().as_ref()],
        bump = synthetic_market.bump,
        constraint = synthetic_market.property == property.key() @ RwaError::MarketNotReady
    )]
    pub synthetic_market: Box<Account<'info, SyntheticMarket>>,

    #[account(
        seeds = [KYC_SEED, owner.key().as_ref()],
        bump = owner_kyc.bump,
        constraint = owner_kyc.wallet == owner.key() @ RwaError::KycRequired
    )]
    pub owner_kyc: Box<Account<'info, KycRecord>>,

    #[account(
        init,
        payer = owner,
        space = 8 + SyntheticPosition::INIT_SPACE,
        seeds = [POSITION_SEED, synthetic_market.key().as_ref(), owner.key().as_ref()],
        bump
    )]
    pub position: Box<Account<'info, SyntheticPosition>>,

    #[account(
        mut,
        constraint = owner_quote.owner == owner.key(),
        constraint = owner_quote.mint == protocol.quote_mint @ RwaError::QuoteMintMismatch
    )]
    pub owner_quote: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = collateral_vault.key() == synthetic_market.collateral_vault
    )]
    pub collateral_vault: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn open_synthetic(
    ctx: Context<OpenSynthetic>,
    side: SyntheticSide,
    collateral: u64,
    leverage: u8,
) -> Result<()> {
    ctx.accounts.protocol.require_active()?;
    ctx.accounts.property.require_tradable()?;
    ctx.accounts.synthetic_market.require_leverage(leverage)?;
    require!(collateral > 0, RwaError::InvalidSyntheticSize);

    let now = Clock::get()?.unix_timestamp;
    ctx.accounts.owner_kyc.require_valid(now)?;
    require!(
        ctx.accounts.owner_quote.amount >= collateral,
        RwaError::InsufficientPayment
    );

    let size = collateral
        .checked_mul(leverage as u64)
        .ok_or(error!(RwaError::MathOverflow))?;
    let mark = ctx.accounts.synthetic_market.last_mark_price;
    require!(mark > 0, RwaError::InvalidValuation);

    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.owner_quote.to_account_info(),
                to: ctx.accounts.collateral_vault.to_account_info(),
                authority: ctx.accounts.owner.to_account_info(),
            },
        ),
        collateral,
    )?;

    let position = &mut ctx.accounts.position;
    position.owner = ctx.accounts.owner.key();
    position.market = ctx.accounts.synthetic_market.key();
    position.property = ctx.accounts.property.key();
    position.side = side;
    position.collateral = collateral;
    position.size = size;
    position.leverage = leverage;
    position.entry_price = mark;
    position.opened_at = now;
    position.bump = ctx.bumps.position;

    match side {
        SyntheticSide::Long => {
            ctx.accounts.synthetic_market.open_interest_long = ctx
                .accounts
                .synthetic_market
                .open_interest_long
                .checked_add(size)
                .ok_or(error!(RwaError::MathOverflow))?;
        }
        SyntheticSide::Short => {
            ctx.accounts.synthetic_market.open_interest_short = ctx
                .accounts
                .synthetic_market
                .open_interest_short
                .checked_add(size)
                .ok_or(error!(RwaError::MathOverflow))?;
        }
    }

    emit!(SyntheticOpened {
        position: position.key(),
        owner: position.owner,
        property: position.property,
        side,
        collateral,
        size,
        entry_price: mark,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct CloseSynthetic<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump
    )]
    pub protocol: Box<Account<'info, ProtocolConfig>>,

    #[account(
        seeds = [PROPERTY_SEED, property.id.to_le_bytes().as_ref()],
        bump = property.bump
    )]
    pub property: Box<Account<'info, Property>>,

    #[account(
        mut,
        seeds = [SYNTH_MARKET_SEED, property.key().as_ref()],
        bump = synthetic_market.bump
    )]
    pub synthetic_market: Box<Account<'info, SyntheticMarket>>,

    #[account(
        mut,
        close = owner,
        seeds = [POSITION_SEED, synthetic_market.key().as_ref(), owner.key().as_ref()],
        bump = position.bump,
        constraint = position.owner == owner.key() @ RwaError::Unauthorized
    )]
    pub position: Box<Account<'info, SyntheticPosition>>,

    #[account(
        mut,
        constraint = owner_quote.owner == owner.key(),
        constraint = owner_quote.mint == protocol.quote_mint @ RwaError::QuoteMintMismatch
    )]
    pub owner_quote: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = collateral_vault.key() == synthetic_market.collateral_vault
    )]
    pub collateral_vault: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
}

pub fn close_synthetic(ctx: Context<CloseSynthetic>) -> Result<()> {
    ctx.accounts.protocol.require_active()?;

    let mark = ctx.accounts.synthetic_market.last_mark_price;
    let payout = ctx.accounts.position.settlement_payout(mark)?;
    let pnl = ctx.accounts.position.unrealized_pnl(mark)?;
    let vault_balance = ctx.accounts.collateral_vault.amount;
    let payable = payout.min(vault_balance);

    if payable > 0 {
        let property_key = ctx.accounts.property.key();
        let seeds: &[&[u8]] = &[
            SYNTH_MARKET_SEED,
            property_key.as_ref(),
            &[ctx.accounts.synthetic_market.bump],
        ];
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.collateral_vault.to_account_info(),
                    to: ctx.accounts.owner_quote.to_account_info(),
                    authority: ctx.accounts.synthetic_market.to_account_info(),
                },
                &[seeds],
            ),
            payable,
        )?;
    }

    match ctx.accounts.position.side {
        SyntheticSide::Long => {
            ctx.accounts.synthetic_market.open_interest_long = ctx
                .accounts
                .synthetic_market
                .open_interest_long
                .saturating_sub(ctx.accounts.position.size);
        }
        SyntheticSide::Short => {
            ctx.accounts.synthetic_market.open_interest_short = ctx
                .accounts
                .synthetic_market
                .open_interest_short
                .saturating_sub(ctx.accounts.position.size);
        }
    }

    let pnl_i64 = i64::try_from(pnl).unwrap_or(if pnl.is_negative() { i64::MIN } else { i64::MAX });

    emit!(SyntheticClosed {
        position: ctx.accounts.position.key(),
        owner: ctx.accounts.owner.key(),
        pnl: pnl_i64,
        payout: payable,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct LiquidateSynthetic<'info> {
    #[account(mut)]
    pub liquidator: Signer<'info>,

    #[account(
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump
    )]
    pub protocol: Box<Account<'info, ProtocolConfig>>,

    #[account(
        seeds = [PROPERTY_SEED, property.id.to_le_bytes().as_ref()],
        bump = property.bump
    )]
    pub property: Box<Account<'info, Property>>,

    #[account(
        mut,
        seeds = [SYNTH_MARKET_SEED, property.key().as_ref()],
        bump = synthetic_market.bump
    )]
    pub synthetic_market: Box<Account<'info, SyntheticMarket>>,

    /// CHECK: position owner receives rent refund
    #[account(mut)]
    pub owner: UncheckedAccount<'info>,

    #[account(
        mut,
        close = owner,
        seeds = [POSITION_SEED, synthetic_market.key().as_ref(), owner.key().as_ref()],
        bump = position.bump,
        constraint = position.owner == owner.key() @ RwaError::Unauthorized
    )]
    pub position: Box<Account<'info, SyntheticPosition>>,

    #[account(
        mut,
        constraint = owner_quote.owner == owner.key(),
        constraint = owner_quote.mint == protocol.quote_mint @ RwaError::QuoteMintMismatch
    )]
    pub owner_quote: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = liquidator_quote.owner == liquidator.key(),
        constraint = liquidator_quote.mint == protocol.quote_mint @ RwaError::QuoteMintMismatch
    )]
    pub liquidator_quote: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = collateral_vault.key() == synthetic_market.collateral_vault
    )]
    pub collateral_vault: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
}

pub fn liquidate_synthetic(ctx: Context<LiquidateSynthetic>) -> Result<()> {
    ctx.accounts.protocol.require_active()?;

    let mark = ctx.accounts.synthetic_market.last_mark_price;
    require!(
        ctx.accounts
            .position
            .is_liquidatable(mark, ctx.accounts.synthetic_market.maintenance_margin_bps)?,
        RwaError::PositionHealthy
    );

    let remaining = ctx.accounts.position.settlement_payout(mark)?;
    let vault_balance = ctx.accounts.collateral_vault.amount;
    let owner_payout = remaining.min(vault_balance);
    let leftover_for_reward = ctx
        .accounts
        .position
        .collateral
        .saturating_sub(owner_payout)
        .min(vault_balance.saturating_sub(owner_payout));
    let liquidator_reward = leftover_for_reward / 10;

    let property_key = ctx.accounts.property.key();
    let seeds: &[&[u8]] = &[
        SYNTH_MARKET_SEED,
        property_key.as_ref(),
        &[ctx.accounts.synthetic_market.bump],
    ];

    if owner_payout > 0 {
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.collateral_vault.to_account_info(),
                    to: ctx.accounts.owner_quote.to_account_info(),
                    authority: ctx.accounts.synthetic_market.to_account_info(),
                },
                &[seeds],
            ),
            owner_payout,
        )?;
    }

    if liquidator_reward > 0 {
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.collateral_vault.to_account_info(),
                    to: ctx.accounts.liquidator_quote.to_account_info(),
                    authority: ctx.accounts.synthetic_market.to_account_info(),
                },
                &[seeds],
            ),
            liquidator_reward,
        )?;
    }

    match ctx.accounts.position.side {
        SyntheticSide::Long => {
            ctx.accounts.synthetic_market.open_interest_long = ctx
                .accounts
                .synthetic_market
                .open_interest_long
                .saturating_sub(ctx.accounts.position.size);
        }
        SyntheticSide::Short => {
            ctx.accounts.synthetic_market.open_interest_short = ctx
                .accounts
                .synthetic_market
                .open_interest_short
                .saturating_sub(ctx.accounts.position.size);
        }
    }

    emit!(SyntheticLiquidated {
        position: ctx.accounts.position.key(),
        owner: ctx.accounts.owner.key(),
        liquidator: ctx.accounts.liquidator.key(),
        remaining_collateral: owner_payout,
    });

    Ok(())
}
