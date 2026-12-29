pub const PROTOCOL_SEED: &[u8] = b"protocol";
pub const PROPERTY_SEED: &[u8] = b"property";
pub const MINT_SEED: &[u8] = b"fraction-mint";
pub const SALE_VAULT_SEED: &[u8] = b"sale-vault";
pub const YIELD_VAULT_SEED: &[u8] = b"yield-vault";
pub const SYNTH_MARKET_SEED: &[u8] = b"synth-market";
pub const SYNTH_VAULT_SEED: &[u8] = b"synth-vault";
pub const POSITION_SEED: &[u8] = b"synth-position";
pub const INVESTOR_SEED: &[u8] = b"investor";
pub const KYC_SEED: &[u8] = b"kyc";

pub const MAX_NAME_LEN: usize = 64;
pub const MAX_SYMBOL_LEN: usize = 12;
pub const MAX_LOCATION_LEN: usize = 96;
pub const MAX_URI_LEN: usize = 160;
pub const MAX_JURISDICTION_LEN: usize = 8;

pub const BPS_DENOMINATOR: u64 = 10_000;
pub const YIELD_SCALE: u128 = 1_000_000_000_000;
pub const MAX_FEE_BPS: u16 = 500;
pub const MAX_LEVERAGE: u8 = 10;
pub const DEFAULT_MAINTENANCE_BPS: u16 = 500;
pub const FRACTION_DECIMALS: u8 = 6;
