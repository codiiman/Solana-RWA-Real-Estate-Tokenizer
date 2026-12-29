use anchor_lang::prelude::*;

#[error_code]
pub enum RwaError {
    #[msg("Protocol is paused")]
    ProtocolPaused,
    #[msg("Unauthorized")]
    Unauthorized,
    #[msg("Invalid fee")]
    InvalidFee,
    #[msg("Invalid property parameters")]
    InvalidPropertyParams,
    #[msg("Property is not in the required status")]
    InvalidPropertyStatus,
    #[msg("Investor is not KYC verified or verification expired")]
    KycRequired,
    #[msg("Insufficient fractions available")]
    InsufficientFractions,
    #[msg("Insufficient payment")]
    InsufficientPayment,
    #[msg("Insufficient fraction balance")]
    InsufficientBalance,
    #[msg("Math overflow")]
    MathOverflow,
    #[msg("Invalid valuation")]
    InvalidValuation,
    #[msg("Invalid leverage")]
    InvalidLeverage,
    #[msg("Invalid synthetic size")]
    InvalidSyntheticSize,
    #[msg("Position is healthy and cannot be liquidated")]
    PositionHealthy,
    #[msg("No yield to claim")]
    NoYield,
    #[msg("String exceeds maximum length")]
    StringTooLong,
    #[msg("Quote mint mismatch")]
    QuoteMintMismatch,
    #[msg("Synthetic market is not initialized")]
    MarketNotReady,
    #[msg("Cannot transfer fractions to self")]
    SelfTransfer,
}
