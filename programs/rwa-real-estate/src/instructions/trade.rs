use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::constants::*;
use crate::errors::RwaError;
use crate::events::{FractionsPurchased, FractionsTransferred};
use crate::state::{
    fee_amount, InvestorPosition, KycRecord, Property, ProtocolConfig, YieldVault,
};

#[derive(Accounts)]
pub struct BuyFractions<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,

    #[account(
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump
    )]
    pub protocol: Box<Account<'info, ProtocolConfig>>,

    #[account(
        mut,
        seeds = [PROPERTY_SEED, property.id.to_le_bytes().as_ref()],
        bump = property.bump
    )]
    pub property: Box<Account<'info, Property>>,

    #[account(
        mut,
        seeds = [MINT_SEED, property.key().as_ref()],
        bump = property.mint_bump
    )]
    pub fraction_mint: Box<Account<'info, Mint>>,

    #[account(
        seeds = [KYC_SEED, buyer.key().as_ref()],
        bump = buyer_kyc.bump,
        constraint = buyer_kyc.wallet == buyer.key() @ RwaError::KycRequired
    )]
    pub buyer_kyc: Box<Account<'info, KycRecord>>,

    #[account(
        init_if_needed,
        payer = buyer,
        space = 8 + InvestorPosition::INIT_SPACE,
        seeds = [INVESTOR_SEED, property.key().as_ref(), buyer.key().as_ref()],
        bump
    )]
    pub investor: Box<Account<'info, InvestorPosition>>,

    #[account(
        seeds = [YIELD_VAULT_SEED, property.key().as_ref()],
        bump = yield_vault.bump
    )]
    pub yield_vault: Box<Account<'info, YieldVault>>,

    #[account(
        mut,
        constraint = buyer_quote.owner == buyer.key(),
        constraint = buyer_quote.mint == protocol.quote_mint @ RwaError::QuoteMintMismatch
    )]
    pub buyer_quote: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [SALE_VAULT_SEED, property.key().as_ref()],
        bump,
        constraint = sale_vault.key() == property.sale_vault
    )]
    pub sale_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = fee_vault.mint == protocol.quote_mint @ RwaError::QuoteMintMismatch
    )]
    pub fee_vault: Box<Account<'info, TokenAccount>>,

    #[account(
        init_if_needed,
        payer = buyer,
        associated_token::mint = fraction_mint,
        associated_token::authority = buyer
    )]
    pub buyer_fractions: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, anchor_spl::associated_token::AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn buy_fractions(ctx: Context<BuyFractions>, amount: u64) -> Result<()> {
    ctx.accounts.protocol.require_active()?;
    ctx.accounts.property.require_tradable()?;
    require!(amount > 0, RwaError::InvalidPropertyParams);

    let now = Clock::get()?.unix_timestamp;
    ctx.accounts.buyer_kyc.require_valid(now)?;

    let remaining = ctx.accounts.property.remaining_fractions()?;
    require!(amount <= remaining, RwaError::InsufficientFractions);

    let notional = amount
        .checked_mul(ctx.accounts.property.fraction_price)
        .ok_or(error!(RwaError::MathOverflow))?;
    let fee = fee_amount(notional, ctx.accounts.protocol.fee_bps)?;
    let total_due = notional
        .checked_add(fee)
        .ok_or(error!(RwaError::MathOverflow))?;
    require!(
        ctx.accounts.buyer_quote.amount >= total_due,
        RwaError::InsufficientPayment
    );

    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.buyer_quote.to_account_info(),
                to: ctx.accounts.sale_vault.to_account_info(),
                authority: ctx.accounts.buyer.to_account_info(),
            },
        ),
        notional,
    )?;

    if fee > 0 {
        token::transfer(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.buyer_quote.to_account_info(),
                    to: ctx.accounts.fee_vault.to_account_info(),
                    authority: ctx.accounts.buyer.to_account_info(),
                },
            ),
            fee,
        )?;
    }

    let property_id_bytes = ctx.accounts.property.id.to_le_bytes();
    let seeds: &[&[u8]] = &[
        PROPERTY_SEED,
        property_id_bytes.as_ref(),
        &[ctx.accounts.property.bump],
    ];

    token::mint_to(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            token::MintTo {
                mint: ctx.accounts.fraction_mint.to_account_info(),
                to: ctx.accounts.buyer_fractions.to_account_info(),
                authority: ctx.accounts.property.to_account_info(),
            },
            &[seeds],
        ),
        amount,
    )?;

    let investor = &mut ctx.accounts.investor;
    if investor.owner == Pubkey::default() {
        investor.owner = ctx.accounts.buyer.key();
        investor.property = ctx.accounts.property.key();
        investor.fractions = 0;
        investor.yield_debt = 0;
        investor.yield_claimed = 0;
        investor.bump = ctx.bumps.investor;
    }

    let pending = investor.pending_yield(ctx.accounts.yield_vault.acc_yield_per_share)?;
    investor.fractions = investor
        .fractions
        .checked_add(amount)
        .ok_or(error!(RwaError::MathOverflow))?;
    investor.sync_debt(ctx.accounts.yield_vault.acc_yield_per_share)?;
    investor.yield_debt = investor
        .yield_debt
        .checked_sub(pending as u128)
        .ok_or(error!(RwaError::MathOverflow))?;

    ctx.accounts.property.fractions_sold = ctx
        .accounts
        .property
        .fractions_sold
        .checked_add(amount)
        .ok_or(error!(RwaError::MathOverflow))?;

    emit!(FractionsPurchased {
        property: ctx.accounts.property.key(),
        buyer: ctx.accounts.buyer.key(),
        amount,
        paid: total_due,
        fee,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct TransferFractions<'info> {
    pub from: Signer<'info>,

    #[account(
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump
    )]
    pub protocol: Box<Account<'info, ProtocolConfig>>,

    #[account(
        mut,
        seeds = [PROPERTY_SEED, property.id.to_le_bytes().as_ref()],
        bump = property.bump
    )]
    pub property: Box<Account<'info, Property>>,

    #[account(
        seeds = [KYC_SEED, from.key().as_ref()],
        bump = from_kyc.bump,
        constraint = from_kyc.wallet == from.key() @ RwaError::KycRequired
    )]
    pub from_kyc: Box<Account<'info, KycRecord>>,

    /// CHECK: recipient wallet
    pub to: UncheckedAccount<'info>,

    #[account(
        seeds = [KYC_SEED, to.key().as_ref()],
        bump = to_kyc.bump,
        constraint = to_kyc.wallet == to.key() @ RwaError::KycRequired
    )]
    pub to_kyc: Box<Account<'info, KycRecord>>,

    #[account(
        mut,
        seeds = [INVESTOR_SEED, property.key().as_ref(), from.key().as_ref()],
        bump = from_investor.bump
    )]
    pub from_investor: Box<Account<'info, InvestorPosition>>,

    #[account(
        init_if_needed,
        payer = from,
        space = 8 + InvestorPosition::INIT_SPACE,
        seeds = [INVESTOR_SEED, property.key().as_ref(), to.key().as_ref()],
        bump
    )]
    pub to_investor: Box<Account<'info, InvestorPosition>>,

    #[account(
        seeds = [YIELD_VAULT_SEED, property.key().as_ref()],
        bump = yield_vault.bump
    )]
    pub yield_vault: Box<Account<'info, YieldVault>>,

    #[account(
        mut,
        constraint = from_fractions.owner == from.key(),
        constraint = from_fractions.mint == property.mint
    )]
    pub from_fractions: Box<Account<'info, TokenAccount>>,

    #[account(
        init_if_needed,
        payer = from,
        associated_token::mint = fraction_mint,
        associated_token::authority = to
    )]
    pub to_fractions: Box<Account<'info, TokenAccount>>,

    #[account(
        seeds = [MINT_SEED, property.key().as_ref()],
        bump = property.mint_bump
    )]
    pub fraction_mint: Box<Account<'info, Mint>>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, anchor_spl::associated_token::AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn transfer_fractions(ctx: Context<TransferFractions>, amount: u64) -> Result<()> {
    ctx.accounts.protocol.require_active()?;
    ctx.accounts.property.require_tradable()?;
    require!(amount > 0, RwaError::InvalidPropertyParams);
    require_keys_neq!(
        ctx.accounts.from.key(),
        ctx.accounts.to.key(),
        RwaError::SelfTransfer
    );

    let now = Clock::get()?.unix_timestamp;
    ctx.accounts.from_kyc.require_valid(now)?;
    ctx.accounts.to_kyc.require_valid(now)?;
    require!(
        ctx.accounts.from_investor.fractions >= amount,
        RwaError::InsufficientBalance
    );

    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.from_fractions.to_account_info(),
                to: ctx.accounts.to_fractions.to_account_info(),
                authority: ctx.accounts.from.to_account_info(),
            },
        ),
        amount,
    )?;

    let acc = ctx.accounts.yield_vault.acc_yield_per_share;

    let from_pending = ctx.accounts.from_investor.pending_yield(acc)?;
    ctx.accounts.from_investor.fractions = ctx
        .accounts
        .from_investor
        .fractions
        .checked_sub(amount)
        .ok_or(error!(RwaError::MathOverflow))?;
    ctx.accounts.from_investor.sync_debt(acc)?;
    ctx.accounts.from_investor.yield_debt = ctx
        .accounts
        .from_investor
        .yield_debt
        .checked_sub(from_pending as u128)
        .ok_or(error!(RwaError::MathOverflow))?;

    let to_investor = &mut ctx.accounts.to_investor;
    if to_investor.owner == Pubkey::default() {
        to_investor.owner = ctx.accounts.to.key();
        to_investor.property = ctx.accounts.property.key();
        to_investor.fractions = 0;
        to_investor.yield_debt = 0;
        to_investor.yield_claimed = 0;
        to_investor.bump = ctx.bumps.to_investor;
    }
    let to_pending = to_investor.pending_yield(acc)?;
    to_investor.fractions = to_investor
        .fractions
        .checked_add(amount)
        .ok_or(error!(RwaError::MathOverflow))?;
    to_investor.sync_debt(acc)?;
    to_investor.yield_debt = to_investor
        .yield_debt
        .checked_sub(to_pending as u128)
        .ok_or(error!(RwaError::MathOverflow))?;

    emit!(FractionsTransferred {
        property: ctx.accounts.property.key(),
        from: ctx.accounts.from.key(),
        to: ctx.accounts.to.key(),
        amount,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct WithdrawSaleProceeds<'info> {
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
        seeds = [SALE_VAULT_SEED, property.key().as_ref()],
        bump,
        constraint = sale_vault.key() == property.sale_vault
    )]
    pub sale_vault: Account<'info, TokenAccount>,

    #[account(
        mut,
        constraint = issuer_quote.owner == issuer.key(),
        constraint = issuer_quote.mint == protocol.quote_mint @ RwaError::QuoteMintMismatch
    )]
    pub issuer_quote: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

pub fn withdraw_sale_proceeds(ctx: Context<WithdrawSaleProceeds>, amount: u64) -> Result<()> {
    require!(amount > 0, RwaError::InvalidPropertyParams);
    require!(
        ctx.accounts.sale_vault.amount >= amount,
        RwaError::InsufficientPayment
    );

    let property_id_bytes = ctx.accounts.property.id.to_le_bytes();
    let seeds: &[&[u8]] = &[
        PROPERTY_SEED,
        property_id_bytes.as_ref(),
        &[ctx.accounts.property.bump],
    ];

    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.sale_vault.to_account_info(),
                to: ctx.accounts.issuer_quote.to_account_info(),
                authority: ctx.accounts.property.to_account_info(),
            },
            &[seeds],
        ),
        amount,
    )?;

    Ok(())
}
