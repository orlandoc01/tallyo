use std::iter;

use anyhow::{Context, Result};
use chrono::{Datelike, Utc};
use sqlx::{Executor, Sqlite, SqlitePool, Transaction};

use super::{mirror_profile, not_found, profile_for};
use crate::{
    accounts::{self, store::owner_by_id},
    apierror::ApiError,
    database,
    schema::{
        DeductionMethod, DeleteTaxProfilePayload, FilingStatus, SetTaxDeductionMethodInput,
        SetTaxDeductionMethodPayload, SetTaxProfileInput, SetTaxProfilePayload, TaxProfile, TaxProfileList,
    },
    taxes::{
        normalize_state,
        store::{self, Filing},
    },
};

const MIN_YEAR: i32 = 2000;
pub(crate) const PARTNER_REQUIRES_MARRIED: &str =
    "partnerOwnerId requires filingStatus MARRIED_FILING_JOINTLY or MARRIED_FILING_SEPARATELY";
pub(crate) const PARTNER_IS_OWNER: &str = "partnerOwnerId must differ from ownerId";

fn validate_year(year: i32) -> Result<()> {
    let max_year = Utc::now().year() + 1;
    anyhow::ensure!(
        (MIN_YEAR..=max_year).contains(&year),
        ApiError::bad_input(format!("year must be between {MIN_YEAR} and {max_year}"))
    );
    Ok(())
}

pub async fn tax_profiles(pool: &SqlitePool, owner_ids: Option<&[i64]>) -> Result<TaxProfileList> {
    Ok(TaxProfileList {
        items: store::list_profiles(pool, owner_ids).await?,
    })
}

fn validate_partner(owner_id: i64, partner_owner_id: Option<i64>, filing_status: FilingStatus) -> Result<()> {
    anyhow::ensure!(
        partner_owner_id.is_none()
            || matches!(
                filing_status,
                FilingStatus::MarriedFilingJointly | FilingStatus::MarriedFilingSeparately
            ),
        ApiError::bad_input(PARTNER_REQUIRES_MARRIED)
    );
    anyhow::ensure!(
        partner_owner_id != Some(owner_id),
        ApiError::bad_input(PARTNER_IS_OWNER)
    );
    Ok(())
}

async fn profiles_by_ids(
    tx: &mut Transaction<'_, Sqlite>,
    ids: impl IntoIterator<Item = i64>,
) -> Result<Vec<TaxProfile>> {
    let mut profiles = Vec::new();
    for id in ids {
        profiles.push(
            store::profile_by_id(&mut **tx, id)
                .await?
                .context("tax profile vanished")?,
        );
    }
    Ok(profiles)
}

async fn stored_method(
    executor: impl Executor<'_, Database = Sqlite>,
    owner_id: Option<i64>,
    year: i32,
) -> Result<Option<DeductionMethod>> {
    let Some(owner_id) = owner_id else {
        return Ok(None);
    };
    Ok(store::profile_by_owner_year(executor, owner_id, year)
        .await?
        .map(|profile| profile.deduction_method))
}

pub async fn set_tax_profile(
    pool: &SqlitePool,
    owner_id: i64,
    partner_owner_id: Option<i64>,
    input: SetTaxProfileInput,
) -> Result<SetTaxProfilePayload> {
    validate_year(input.year)?;
    validate_partner(owner_id, partner_owner_id, input.filing_status)?;
    let state = normalize_state(&input.resident_state)?;
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            for id in iter::once(owner_id).chain(partner_owner_id) {
                owner_by_id(&mut **tx, id)
                    .await?
                    .ok_or_else(|| not_found("owner", id))?;
            }
            let own_method = stored_method(&mut **tx, Some(owner_id), input.year).await?;
            let partner_method = stored_method(&mut **tx, partner_owner_id, input.year).await?;
            let former_partners =
                store::unpair_partners(&mut **tx, owner_id, partner_owner_id, Some(input.year)).await?;
            let filing = Filing {
                status: input.filing_status,
                resident_state: &state,
                partner_owner_id,
            };
            let id = store::upsert_profile(&mut **tx, owner_id, input.year, filing).await?;
            let mirror_id = match partner_owner_id {
                Some(partner_owner_id) => Some(
                    store::upsert_profile(
                        &mut **tx,
                        partner_owner_id,
                        input.year,
                        Filing {
                            partner_owner_id: Some(owner_id),
                            ..filing
                        },
                    )
                    .await?,
                ),
                None => None,
            };
            let method_to_write = match (own_method, partner_method, mirror_id) {
                (None, Some(partner_method), _) => Some((id, partner_method)),
                (Some(own_method), _, Some(mirror_id)) => Some((mirror_id, own_method)),
                _ => None,
            };
            if let Some((profile_id, method)) = method_to_write {
                store::set_deduction_method(&mut **tx, profile_id, method).await?;
            }
            Ok(SetTaxProfilePayload {
                profile: store::profile_by_id(&mut **tx, id)
                    .await?
                    .context("tax profile vanished")?,
                affected_profiles: profiles_by_ids(tx, mirror_id.into_iter().chain(former_partners)).await?,
            })
        })
    })
    .await
}

pub async fn set_tax_deduction_method(
    pool: &SqlitePool,
    owner_id: i64,
    input: SetTaxDeductionMethodInput,
) -> Result<SetTaxDeductionMethodPayload> {
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            let profile = profile_for(&mut **tx, owner_id, input.year).await?;
            let partner_profile_id = mirror_profile(&mut **tx, &profile).await?.map(|mirror| mirror.id);
            for id in iter::once(profile.id).chain(partner_profile_id) {
                store::set_deduction_method(&mut **tx, id, input.method).await?;
            }
            Ok(SetTaxDeductionMethodPayload {
                profile: store::profile_by_id(&mut **tx, profile.id)
                    .await?
                    .context("tax profile vanished")?,
                affected_profiles: profiles_by_ids(tx, partner_profile_id).await?,
            })
        })
    })
    .await
}

pub async fn delete_tax_profile(pool: &SqlitePool, id: i64) -> Result<DeleteTaxProfilePayload> {
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            let Some(profile) = store::profile_by_id(&mut **tx, id).await? else {
                return Ok(DeleteTaxProfilePayload {
                    success: false,
                    affected_profiles: Vec::new(),
                });
            };
            let success = store::delete_profile(&mut **tx, id).await?;
            let unpaired = store::unpair_partners(&mut **tx, profile.owner.id, None, Some(profile.year)).await?;
            Ok(DeleteTaxProfilePayload {
                success,
                affected_profiles: profiles_by_ids(tx, unpaired).await?,
            })
        })
    })
    .await
}

/// Un-pairs the profiles filing with the owner before the delete cascades to the owner's own profiles.
pub async fn delete_owner(pool: &SqlitePool, owner_id: i64) -> Result<bool> {
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            store::unpair_partners(&mut **tx, owner_id, None, None).await?;
            accounts::store::delete_owner(&mut **tx, owner_id).await
        })
    })
    .await
}
