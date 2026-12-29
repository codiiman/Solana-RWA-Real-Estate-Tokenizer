use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::RwaError;
use crate::events::PropertyStatusChanged;
use crate::state::{Property, PropertyStatus, ProtocolConfig};

#[derive(Accounts)]
pub struct UpdateProtocol<'info> {
    pub admin: Signer<'info>,

    #[account(
        mut,
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump,
        has_one = admin @ RwaError::Unauthorized
    )]
    pub protocol: Account<'info, ProtocolConfig>,
}

pub fn set_paused(ctx: Context<UpdateProtocol>, paused: bool) -> Result<()> {
    ctx.accounts.protocol.paused = paused;
    Ok(())
}

pub fn set_oracle(ctx: Context<UpdateProtocol>, oracle: Pubkey) -> Result<()> {
    ctx.accounts.protocol.oracle = oracle;
    Ok(())
}

pub fn set_fee_bps(ctx: Context<UpdateProtocol>, fee_bps: u16) -> Result<()> {
    require!(fee_bps <= MAX_FEE_BPS, RwaError::InvalidFee);
    ctx.accounts.protocol.fee_bps = fee_bps;
    Ok(())
}

#[derive(Accounts)]
pub struct SetPropertyStatus<'info> {
    pub authority: Signer<'info>,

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
}

pub fn set_property_status(ctx: Context<SetPropertyStatus>, status: PropertyStatus) -> Result<()> {
    let authority = ctx.accounts.authority.key();
    let protocol = &ctx.accounts.protocol;
    let property = &mut ctx.accounts.property;

    require!(
        authority == protocol.admin || authority == property.issuer,
        RwaError::Unauthorized
    );

    property.status = status;

    emit!(PropertyStatusChanged {
        property: property.key(),
        status,
    });

    Ok(())
}
