use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::RwaError;
use crate::events::KycUpdated;
use crate::state::{assert_str_len, KycRecord, ProtocolConfig};

#[derive(Accounts)]
#[instruction(wallet: Pubkey)]
pub struct UpsertKyc<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,

    #[account(
        seeds = [PROTOCOL_SEED],
        bump = protocol.bump,
        has_one = admin @ RwaError::Unauthorized
    )]
    pub protocol: Account<'info, ProtocolConfig>,

    #[account(
        init_if_needed,
        payer = admin,
        space = 8 + KycRecord::INIT_SPACE,
        seeds = [KYC_SEED, wallet.as_ref()],
        bump
    )]
    pub kyc: Account<'info, KycRecord>,

    pub system_program: Program<'info, System>,
}

pub fn upsert_kyc(
    ctx: Context<UpsertKyc>,
    wallet: Pubkey,
    verified: bool,
    accredited: bool,
    jurisdiction: String,
    expires_at: i64,
) -> Result<()> {
    assert_str_len(&jurisdiction, MAX_JURISDICTION_LEN)?;

    let kyc = &mut ctx.accounts.kyc;
    kyc.wallet = wallet;
    kyc.verified = verified;
    kyc.accredited = accredited;
    kyc.jurisdiction = jurisdiction;
    kyc.expires_at = expires_at;
    kyc.bump = ctx.bumps.kyc;

    emit!(KycUpdated {
        wallet,
        verified,
        expires_at,
    });

    Ok(())
}
