use anchor_lang::prelude::*;
use anchor_spl::token::Mint;

use crate::constants::*;
use crate::errors::RwaError;
use crate::events::ProtocolInitialized;
use crate::state::ProtocolConfig;

#[derive(Accounts)]
pub struct InitializeProtocol<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,

    /// CHECK: oracle authority stored on config
    pub oracle: UncheckedAccount<'info>,

    pub quote_mint: Account<'info, Mint>,

    #[account(
        init,
        payer = admin,
        space = ProtocolConfig::LEN,
        seeds = [PROTOCOL_SEED],
        bump
    )]
    pub protocol: Account<'info, ProtocolConfig>,

    pub system_program: Program<'info, System>,
}

pub fn initialize_protocol(ctx: Context<InitializeProtocol>, fee_bps: u16) -> Result<()> {
    require!(fee_bps <= MAX_FEE_BPS, RwaError::InvalidFee);

    let protocol = &mut ctx.accounts.protocol;
    protocol.admin = ctx.accounts.admin.key();
    protocol.oracle = ctx.accounts.oracle.key();
    protocol.quote_mint = ctx.accounts.quote_mint.key();
    protocol.fee_bps = fee_bps;
    protocol.paused = false;
    protocol.property_count = 0;
    protocol.bump = ctx.bumps.protocol;

    emit!(ProtocolInitialized {
        admin: protocol.admin,
        oracle: protocol.oracle,
        quote_mint: protocol.quote_mint,
        fee_bps,
    });

    Ok(())
}
