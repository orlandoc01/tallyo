mod deductions;
mod dividends;
mod estimate;
mod items;
mod pay_stubs;
mod profiles;

use anyhow::Result;
use sqlx::{Executor, Sqlite};

pub use deductions::*;
pub use dividends::*;
pub use estimate::*;
pub use items::*;
pub use pay_stubs::*;
pub use profiles::*;

use super::store;
use crate::{apierror::ApiError, money::Cents, schema::TaxProfile};

pub(crate) const NO_PROFILE: &str = "set up a tax profile first";
pub(crate) const NEGATIVE_AMOUNT: &str = "amounts must not be negative";
pub(crate) const AMOUNT_TOO_LARGE: &str = "amounts must not exceed $1,000,000,000";
const MAX_AMOUNT: Cents = Cents(100_000_000_000);

fn not_found(what: &str, id: i64) -> ApiError {
    ApiError::bad_input(format!("{what} {id} not found"))
}

fn within_bounds(amounts: &[Cents]) -> Result<()> {
    anyhow::ensure!(
        amounts.iter().all(|amount| *amount >= Cents(0)),
        ApiError::bad_input(NEGATIVE_AMOUNT)
    );
    not_too_large(amounts)
}

fn not_too_large(amounts: &[Cents]) -> Result<()> {
    anyhow::ensure!(
        amounts.iter().all(|amount| amount.0.abs() <= MAX_AMOUNT.0),
        ApiError::bad_input(AMOUNT_TOO_LARGE)
    );
    Ok(())
}

async fn mirror_profile(
    executor: impl Executor<'_, Database = Sqlite>,
    profile: &TaxProfile,
) -> Result<Option<TaxProfile>> {
    let Some(partner) = &profile.partner else {
        return Ok(None);
    };
    Ok(store::profile_by_owner_year(executor, partner.id, profile.year)
        .await?
        .filter(|mirror| mirror.partner.as_ref().map(|owner| owner.id) == Some(profile.owner.id)))
}

async fn profile_for(executor: impl Executor<'_, Database = Sqlite>, owner_id: i64, year: i32) -> Result<TaxProfile> {
    store::profile_by_owner_year(executor, owner_id, year)
        .await?
        .ok_or_else(|| ApiError::bad_input(NO_PROFILE).into())
}
