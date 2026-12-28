use anyhow::Result;
use sqlx::SqlitePool;

use super::{backdate, backdated, ca_profile, fixture, message, method_input, profile_input};
use crate::{
    accounts::Owner,
    schema::{DeductionMethod, FilingStatus, SetTaxDeductionMethodPayload, TaxProfile},
    taxes::{NO_PROFILE, delete_owner, delete_tax_profile, set_tax_deduction_method, set_tax_profile, tax_profiles},
    testutil::store::create_owner,
};

use DeductionMethod::{Itemized, Standard};
use FilingStatus::{MarriedFilingJointly, MarriedFilingSeparately, Single};

async fn set_method(
    pool: &SqlitePool,
    owner: &Owner,
    year: i32,
    method: DeductionMethod,
) -> Result<SetTaxDeductionMethodPayload> {
    set_tax_deduction_method(pool, owner.id, method_input(year, method)).await
}

async fn pair(
    pool: &SqlitePool,
    owner: &Owner,
    partner: Option<&Owner>,
    filing_status: FilingStatus,
) -> Result<Vec<(String, DeductionMethod)>> {
    let payload = set_tax_profile(
        pool,
        owner.id,
        partner.map(|partner| partner.id),
        profile_input(2026, filing_status, "CA"),
    )
    .await?;
    Ok(methods(
        std::iter::once(&payload.profile).chain(&payload.affected_profiles),
    ))
}

fn methods<'a>(profiles: impl IntoIterator<Item = &'a TaxProfile>) -> Vec<(String, DeductionMethod)> {
    profiles
        .into_iter()
        .map(|profile| (profile.owner.name.clone(), profile.deduction_method))
        .collect()
}

fn named<const N: usize>(expected: [(&str, DeductionMethod); N]) -> Vec<(String, DeductionMethod)> {
    expected
        .into_iter()
        .map(|(name, method)| (name.to_owned(), method))
        .collect()
}

async fn stored(pool: &SqlitePool) -> Result<Vec<(String, DeductionMethod)>> {
    Ok(methods(&tax_profiles(pool, None).await?.items))
}

#[tokio::test]
async fn an_unpaired_profile_stores_its_method_and_set_tax_profile_keeps_it() -> Result<()> {
    let (pool, alex) = fixture().await?;
    assert_eq!(
        message(set_method(&pool, &alex, 2026, Itemized).await.unwrap_err()),
        NO_PROFILE
    );
    let created = ca_profile(&pool, &alex).await?;
    assert_eq!(created.deduction_method, Standard);
    assert_eq!(
        message(set_method(&pool, &alex, 2025, Itemized).await.unwrap_err()),
        NO_PROFILE,
        "the profile is looked up by year"
    );
    backdate(&pool, "tax_profiles", created.id).await?;

    let changed = set_method(&pool, &alex, 2026, Itemized).await?;
    assert_eq!(
        (changed.profile.id, changed.profile.deduction_method),
        (created.id, Itemized)
    );
    assert!(changed.profile.updated_at > backdated());
    assert!(changed.affected_profiles.is_empty());

    assert_eq!(
        pair(&pool, &alex, None, FilingStatus::HeadOfHousehold).await?,
        named([("Alex", Itemized)])
    );
    assert_eq!(
        set_method(&pool, &alex, 2026, Standard).await?.profile.deduction_method,
        Standard
    );
    Ok(())
}

#[tokio::test]
async fn setting_the_method_on_one_spouse_changes_both() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    for filing_status in [MarriedFilingJointly, MarriedFilingSeparately] {
        let paired = pair(&pool, &alex, Some(&sam), filing_status).await?;
        assert_eq!(
            paired,
            named([("Alex", Standard), ("Sam", Standard)]),
            "{filing_status}"
        );
        let itemized = set_method(&pool, &alex, 2026, Itemized).await?;
        assert_eq!(
            methods(std::iter::once(&itemized.profile).chain(&itemized.affected_profiles)),
            named([("Alex", Itemized), ("Sam", Itemized)]),
            "{filing_status}"
        );
        assert_eq!(stored(&pool).await?, named([("Alex", Itemized), ("Sam", Itemized)]));

        let standard = set_method(&pool, &sam, 2026, Standard).await?;
        assert_eq!(
            methods(std::iter::once(&standard.profile).chain(&standard.affected_profiles)),
            named([("Sam", Standard), ("Alex", Standard)]),
            "{filing_status}"
        );
        assert_eq!(stored(&pool).await?, named([("Alex", Standard), ("Sam", Standard)]));
    }
    Ok(())
}

#[tokio::test]
async fn an_existing_profile_keeps_its_method_and_its_mirror_takes_it() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    let owner = create_owner(&pool, "Owner").await?;
    let test = create_owner(&pool, "Test").await?;
    for single in [&alex, &sam, &owner] {
        pair(&pool, single, None, Single).await?;
    }
    set_method(&pool, &alex, 2026, Itemized).await?;

    assert_eq!(
        pair(&pool, &alex, Some(&sam), MarriedFilingJointly).await?,
        named([("Alex", Itemized), ("Sam", Itemized)]),
        "an existing STANDARD profile becomes the mirror"
    );
    assert_eq!(
        pair(&pool, &owner, Some(&alex), MarriedFilingSeparately).await?,
        named([("Owner", Standard), ("Alex", Standard), ("Sam", Itemized)]),
        "an existing STANDARD profile re-points an ITEMIZED partner; the former partner keeps its method"
    );
    set_method(&pool, &owner, 2026, Itemized).await?;
    assert_eq!(
        pair(&pool, &owner, Some(&test), MarriedFilingJointly).await?,
        named([("Owner", Itemized), ("Test", Itemized), ("Alex", Itemized)]),
        "a created mirror starts on the method of the profile being set"
    );
    Ok(())
}

#[tokio::test]
async fn a_profile_created_by_the_call_adopts_its_partners_method() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    let owner = create_owner(&pool, "Owner").await?;
    let test = create_owner(&pool, "Test").await?;
    pair(&pool, &alex, None, Single).await?;
    set_method(&pool, &alex, 2026, Itemized).await?;
    assert_eq!(
        pair(&pool, &sam, Some(&alex), MarriedFilingJointly).await?,
        named([("Sam", Itemized), ("Alex", Itemized)]),
        "a new profile onto an ITEMIZED partner"
    );
    assert_eq!(
        pair(&pool, &owner, Some(&sam), MarriedFilingSeparately).await?,
        named([("Owner", Itemized), ("Sam", Itemized), ("Alex", Itemized)]),
        "a new profile re-pointing an ITEMIZED partner"
    );

    set_method(&pool, &alex, 2026, Standard).await?;
    assert_eq!(
        pair(&pool, &test, Some(&alex), MarriedFilingJointly).await?,
        named([("Test", Standard), ("Alex", Standard)]),
        "a new profile onto a STANDARD partner"
    );
    Ok(())
}

#[tokio::test]
async fn un_pairing_leaves_both_methods_alone() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    pair(&pool, &alex, Some(&sam), MarriedFilingJointly).await?;
    set_method(&pool, &sam, 2026, Itemized).await?;

    assert_eq!(
        pair(&pool, &alex, None, Single).await?,
        named([("Alex", Itemized), ("Sam", Itemized)])
    );
    let alone = set_method(&pool, &alex, 2026, Standard).await?;
    assert!(alone.affected_profiles.is_empty());
    assert_eq!(stored(&pool).await?, named([("Alex", Standard), ("Sam", Itemized)]));

    pair(&pool, &sam, Some(&alex), MarriedFilingSeparately).await?;
    let sam_profile = tax_profiles(&pool, Some(&[sam.id])).await?.items.remove(0);
    let deleted = delete_tax_profile(&pool, sam_profile.id).await?;
    assert_eq!(methods(&deleted.affected_profiles), named([("Alex", Itemized)]));

    let owner = create_owner(&pool, "Owner").await?;
    pair(&pool, &owner, Some(&alex), MarriedFilingJointly).await?;
    assert_eq!(stored(&pool).await?, named([("Alex", Itemized), ("Owner", Itemized)]));
    set_method(&pool, &owner, 2026, Standard).await?;
    set_method(&pool, &alex, 2026, Itemized).await?;
    assert!(delete_owner(&pool, owner.id).await?);
    assert_eq!(stored(&pool).await?, named([("Alex", Itemized)]));
    assert!(
        set_method(&pool, &alex, 2026, Itemized)
            .await?
            .affected_profiles
            .is_empty()
    );
    Ok(())
}
