mod coinbase;
mod coinbase_assets;
mod debank;
mod debank_agreement;
mod debank_retry;
mod manual;
mod plaid;
mod plaid_dedupe;
mod plaid_investment_valuation;
mod plaid_investments;
mod realestate;
mod simplefin;

pub use coinbase::CoinbaseSyncAdapter;
pub use debank::DebankSyncAdapter;
pub use manual::ManualSyncAdapter;
pub use plaid::PlaidSyncAdapter;
pub use realestate::RealEstateSyncAdapter;
pub use simplefin::SimpleFinSyncAdapter;

#[cfg(test)]
mod coinbase_asset_tests;
#[cfg(test)]
mod coinbase_sync_tests;
#[cfg(test)]
mod coinbase_test_world;
#[cfg(test)]
mod tests;
