use anyhow::Result;
use sqlx::{Executor, Sqlite, SqlitePool, Transaction};

use super::mirror_profile;
use crate::{
    apierror::ApiError,
    database,
    schema::{
        FilingStatus, TaxDeduction, TaxDividend, TaxEstimate, TaxItem, TaxPayStub, TaxProfile, TaxRates, TaxRatesInput,
    },
    taxes::{TaxInputs, calc, federal_rates, normalize_state, rates, store},
};

pub fn tax_rates(input: TaxRatesInput) -> Result<TaxRates> {
    let state = normalize_state(&input.state)?;
    rates(input.year, input.filing_status, &state).ok_or_else(|| {
        ApiError::bad_input(format!(
            "no rate table for {} {} {state}",
            input.year, input.filing_status
        ))
        .into()
    })
}

struct Sources {
    pay_stubs: Vec<TaxPayStub>,
    dividends: Vec<TaxDividend>,
    items: Vec<TaxItem>,
    deductions: Vec<TaxDeduction>,
}

impl Sources {
    async fn load(tx: &mut Transaction<'_, Sqlite>, profile: &TaxProfile) -> Result<Self> {
        let federal = federal_rates(profile.year, profile.filing_status);
        Ok(Self {
            pay_stubs: store::list_pay_stubs(&mut **tx, profile.id)
                .await?
                .into_iter()
                .map(|row| store::pay_stub(row, profile.owner.clone(), federal))
                .collect(),
            dividends: store::list_dividends(&mut **tx, profile.id, &profile.owner).await?,
            items: store::list_items(&mut **tx, profile.id, &profile.owner).await?,
            deductions: store::list_deductions(&mut **tx, profile.id, &profile.owner).await?,
        })
    }

    fn followed_by(mut self, other: Self) -> Self {
        self.pay_stubs.extend(other.pay_stubs);
        self.dividends.extend(other.dividends);
        self.items.extend(other.items);
        self.deductions.extend(other.deductions);
        self
    }
}

async fn joint_partner_profile(
    executor: impl Executor<'_, Database = Sqlite>,
    profile: &TaxProfile,
) -> Result<Option<TaxProfile>> {
    if profile.filing_status != FilingStatus::MarriedFilingJointly {
        return Ok(None);
    }
    Ok(mirror_profile(executor, profile)
        .await?
        .filter(|mirror| mirror.filing_status == profile.filing_status))
}

pub async fn tax_estimate(pool: &SqlitePool, owner_id: i64, year: i32) -> Result<Option<TaxEstimate>> {
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            let Some(profile) = store::profile_by_owner_year(&mut **tx, owner_id, year).await? else {
                return Ok(None);
            };
            let own = Sources::load(tx, &profile).await?;
            let Sources {
                pay_stubs,
                dividends,
                items,
                deductions,
            } = match joint_partner_profile(&mut **tx, &profile).await? {
                Some(partner_profile) => own.followed_by(Sources::load(tx, &partner_profile).await?),
                None => own,
            };
            let rates = rates(profile.year, profile.filing_status, &profile.resident_state);
            let computation = rates.as_ref().map(|rates| {
                calc::compute(
                    TaxInputs {
                        pay_stubs: &pay_stubs,
                        dividends: &dividends,
                        items: &items,
                        deductions: &deductions,
                        deduction_method: profile.deduction_method,
                    },
                    rates,
                )
            });
            Ok(Some(TaxEstimate {
                profile,
                supported: rates.is_some(),
                has_source_data: !(pay_stubs.is_empty() && dividends.is_empty() && items.is_empty()),
                pay_stubs,
                dividends,
                items,
                deductions,
                rates,
                computation,
            }))
        })
    })
    .await
}
