use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

use crate::constants::*;
use crate::errors::RwaError;
use crate::events::{YieldClaimed, YieldDeposited};
use crate::state::{InvestorPosition, Property, ProtocolConfig, YieldVault};

#[derive(Accounts)]
pub struct DepositYield<'info> {
    pub issuer: Signer<'info>,

    #[account(
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump
    )]
    pub protocol: Account<'info, ProtocolConfig>,

    #[account(
        seeds = [PROPERTY_SEED, property.id.to_le_bytes().as_ref()],
        bump = property.bump,
        has_one = issuer @ RwaError::Unauthorized
    )]
    pub property: Account<'info, Property>,

    #[account(
        mut,
        seeds = [YIELD_VAULT_SEED, property.key().as_ref()],
        bump = yield_vault.bump,
        constraint = yield_vault.property == property.key()
    )]
    pub yield_vault: Account<'info, YieldVault>,

    #[account(
        mut,
        constraint = issuer_quote.owner == issuer.key(),
        constraint = issuer_quote.mint == protocol.quote_mint @ RwaError::QuoteMintMismatch
    )]
    pub issuer_quote: Account<'info, TokenAccount>,

    #[account(
        mut,
        constraint = yield_token_vault.key() == yield_vault.token_vault
    )]
    pub yield_token_vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

pub fn deposit_yield(ctx: Context<DepositYield>, amount: u64) -> Result<()> {
    ctx.accounts.protocol.require_active()?;
    ctx.accounts.property.require_tradable()?;
    require!(amount > 0, RwaError::InvalidPropertyParams);
    require!(
        ctx.accounts.property.fractions_sold > 0,
        RwaError::InvalidPropertyParams
    );
    require!(
        ctx.accounts.issuer_quote.amount >= amount,
        RwaError::InsufficientPayment
    );

    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.issuer_quote.to_account_info(),
                to: ctx.accounts.yield_token_vault.to_account_info(),
                authority: ctx.accounts.issuer.to_account_info(),
            },
        ),
        amount,
    )?;

    let shares = ctx.accounts.property.fractions_sold;
    ctx.accounts.yield_vault.accrue(amount, shares)?;
    ctx.accounts.yield_vault.last_distribution_ts = Clock::get()?.unix_timestamp;

    emit!(YieldDeposited {
        property: ctx.accounts.property.key(),
        amount,
        acc_yield_per_share: ctx.accounts.yield_vault.acc_yield_per_share,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct ClaimYield<'info> {
    pub investor_signer: Signer<'info>,

    #[account(
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump
    )]
    pub protocol: Account<'info, ProtocolConfig>,

    #[account(
        seeds = [PROPERTY_SEED, property.id.to_le_bytes().as_ref()],
        bump = property.bump
    )]
    pub property: Account<'info, Property>,

    #[account(
        mut,
        seeds = [YIELD_VAULT_SEED, property.key().as_ref()],
        bump = yield_vault.bump
    )]
    pub yield_vault: Account<'info, YieldVault>,

    #[account(
        mut,
        seeds = [INVESTOR_SEED, property.key().as_ref(), investor_signer.key().as_ref()],
        bump = investor.bump,
        constraint = investor.owner == investor_signer.key() @ RwaError::Unauthorized
    )]
    pub investor: Account<'info, InvestorPosition>,

    #[account(
        mut,
        constraint = yield_token_vault.key() == yield_vault.token_vault
    )]
    pub yield_token_vault: Account<'info, TokenAccount>,

    #[account(
        mut,
        constraint = investor_quote.owner == investor_signer.key(),
        constraint = investor_quote.mint == protocol.quote_mint @ RwaError::QuoteMintMismatch
    )]
    pub investor_quote: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

pub fn claim_yield(ctx: Context<ClaimYield>) -> Result<()> {
    ctx.accounts.protocol.require_active()?;

    let pending = ctx
        .accounts
        .investor
        .pending_yield(ctx.accounts.yield_vault.acc_yield_per_share)?;
    require!(pending > 0, RwaError::NoYield);
    require!(
        ctx.accounts.yield_token_vault.amount >= pending,
        RwaError::InsufficientPayment
    );

    let property_key = ctx.accounts.property.key();
    let seeds: &[&[u8]] = &[
        YIELD_VAULT_SEED,
        property_key.as_ref(),
        &[ctx.accounts.yield_vault.bump],
    ];

    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.yield_token_vault.to_account_info(),
                to: ctx.accounts.investor_quote.to_account_info(),
                authority: ctx.accounts.yield_vault.to_account_info(),
            },
            &[seeds],
        ),
        pending,
    )?;

    ctx.accounts.investor.sync_debt(ctx.accounts.yield_vault.acc_yield_per_share)?;
    ctx.accounts.investor.yield_claimed = ctx
        .accounts
        .investor
        .yield_claimed
        .checked_add(pending)
        .ok_or(error!(RwaError::MathOverflow))?;
    ctx.accounts.yield_vault.total_claimed = ctx
        .accounts
        .yield_vault
        .total_claimed
        .checked_add(pending)
        .ok_or(error!(RwaError::MathOverflow))?;

    emit!(YieldClaimed {
        property: ctx.accounts.property.key(),
        investor: ctx.accounts.investor_signer.key(),
        amount: pending,
    });

    Ok(())
}
