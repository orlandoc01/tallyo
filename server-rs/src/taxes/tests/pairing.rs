use anyhow::Result;
use sqlx::SqlitePool;

use super::{fixture, message, profile_input};
use crate::{
    accounts::Owner,
    schema::{FilingStatus, SetTaxProfilePayload, TaxProfile},
    taxes::{
        PARTNER_IS_OWNER, PARTNER_REQUIRES_MARRIED, delete_owner, delete_tax_profile, set_tax_profile, tax_profiles,
    },
    testutil::store::{create_owner, seed_manual_account},
};

use FilingStatus::{HeadOfHousehold, MarriedFilingJointly, MarriedFilingSeparately, Single};

type Summary<'a> = (&'a str, i32, FilingStatus, &'a str, Option<&'a str>);

fn summary(profile: &TaxProfile) -> Summary<'_> {
    (
        &profile.owner.name,
        profile.year,
        profile.filing_status,
        &profile.resident_state,
        profile.partner.as_ref().map(|partner| partner.name.as_str()),
    )
}

fn summaries(profiles: &[TaxProfile]) -> Vec<Summary<'_>> {
    profiles.iter().map(summary).collect()
}

async fn pair(
    pool: &SqlitePool,
    owner: &Owner,
    partner: Option<&Owner>,
    year: i32,
    filing_status: FilingStatus,
    state: &str,
) -> Result<SetTaxProfilePayload> {
    set_tax_profile(
        pool,
        owner.id,
        partner.map(|partner| partner.id),
        profile_input(year, filing_status, state),
    )
    .await
}

#[tokio::test]
async fn pairing_writes_the_mirror_onto_a_new_or_existing_partner_profile() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    let existing = pair(&pool, &sam, None, 2026, Single, "NY").await?.profile;

    let paired = pair(&pool, &alex, Some(&sam), 2026, MarriedFilingJointly, "ca").await?;
    assert_eq!(
        summary(&paired.profile),
        ("Alex", 2026, MarriedFilingJointly, "CA", Some("Sam"))
    );
    assert_eq!(
        summaries(&paired.affected_profiles),
        [("Sam", 2026, MarriedFilingJointly, "CA", Some("Alex"))]
    );
    assert_eq!(paired.affected_profiles[0].id, existing.id);

    let unchanged_pairing = pair(&pool, &sam, Some(&alex), 2026, MarriedFilingSeparately, "NY").await?;
    assert_eq!(
        summary(&unchanged_pairing.profile),
        ("Sam", 2026, MarriedFilingSeparately, "NY", Some("Alex"))
    );
    assert_eq!(
        summaries(&unchanged_pairing.affected_profiles),
        [("Alex", 2026, MarriedFilingSeparately, "NY", Some("Sam"))]
    );
    assert_eq!(unchanged_pairing.affected_profiles[0].id, paired.profile.id);

    let created = pair(&pool, &alex, Some(&sam), 2025, MarriedFilingJointly, "CA").await?;
    assert_eq!(
        summaries(&created.affected_profiles),
        [("Sam", 2025, MarriedFilingJointly, "CA", Some("Alex"))]
    );
    assert_eq!(
        summaries(&tax_profiles(&pool, Some(&[sam.id])).await?.items),
        [
            ("Sam", 2026, MarriedFilingSeparately, "NY", Some("Alex")),
            ("Sam", 2025, MarriedFilingJointly, "CA", Some("Alex")),
        ],
        "pairings are per year"
    );
    Ok(())
}

#[tokio::test]
async fn re_pairing_reverts_both_former_partners_to_single() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    let owner = create_owner(&pool, "Owner").await?;
    let test = create_owner(&pool, "Test").await?;
    pair(&pool, &alex, Some(&sam), 2026, MarriedFilingJointly, "CA").await?;
    pair(&pool, &owner, Some(&test), 2026, MarriedFilingSeparately, "NY").await?;

    let re_paired = pair(&pool, &alex, Some(&owner), 2026, MarriedFilingJointly, "CA").await?;
    assert_eq!(
        summary(&re_paired.profile),
        ("Alex", 2026, MarriedFilingJointly, "CA", Some("Owner"))
    );
    assert_eq!(
        summaries(&re_paired.affected_profiles),
        [
            ("Owner", 2026, MarriedFilingJointly, "CA", Some("Alex")),
            ("Sam", 2026, Single, "CA", None),
            ("Test", 2026, Single, "NY", None),
        ]
    );
    assert_eq!(
        summaries(&tax_profiles(&pool, None).await?.items),
        [
            ("Alex", 2026, MarriedFilingJointly, "CA", Some("Owner")),
            ("Owner", 2026, MarriedFilingJointly, "CA", Some("Alex")),
            ("Sam", 2026, Single, "CA", None),
            ("Test", 2026, Single, "NY", None),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn un_pairing_through_set_delete_profile_and_delete_owner() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;

    pair(&pool, &alex, Some(&sam), 2026, MarriedFilingJointly, "CA").await?;
    let single = pair(&pool, &alex, None, 2026, Single, "NY").await?;
    assert_eq!(summary(&single.profile), ("Alex", 2026, Single, "NY", None));
    assert_eq!(
        summaries(&single.affected_profiles),
        [("Sam", 2026, Single, "CA", None)]
    );

    pair(&pool, &alex, Some(&sam), 2026, MarriedFilingJointly, "CA").await?;
    let married_alone = pair(&pool, &alex, None, 2026, MarriedFilingJointly, "CA").await?;
    assert_eq!(
        summary(&married_alone.profile),
        ("Alex", 2026, MarriedFilingJointly, "CA", None)
    );
    assert_eq!(
        summaries(&married_alone.affected_profiles),
        [("Sam", 2026, Single, "CA", None)]
    );
    let again = pair(&pool, &alex, None, 2026, MarriedFilingJointly, "CA").await?;
    assert!(again.affected_profiles.is_empty());

    let alex_2026 = pair(&pool, &alex, Some(&sam), 2026, MarriedFilingSeparately, "NY")
        .await?
        .profile;
    pair(&pool, &alex, Some(&sam), 2025, MarriedFilingJointly, "CA").await?;
    let deleted = delete_tax_profile(&pool, alex_2026.id).await?;
    assert!(deleted.success);
    assert_eq!(
        summaries(&deleted.affected_profiles),
        [("Sam", 2026, Single, "NY", None)]
    );
    let missing = delete_tax_profile(&pool, alex_2026.id).await?;
    assert!(!missing.success && missing.affected_profiles.is_empty());
    assert_eq!(
        summaries(&tax_profiles(&pool, Some(&[sam.id])).await?.items),
        [
            ("Sam", 2026, Single, "NY", None),
            ("Sam", 2025, MarriedFilingJointly, "CA", Some("Alex")),
        ],
        "other years stay paired"
    );

    pair(&pool, &sam, Some(&alex), 2026, MarriedFilingJointly, "CA").await?;
    assert!(delete_owner(&pool, alex.id).await?);
    assert_eq!(
        summaries(&tax_profiles(&pool, None).await?.items),
        [("Sam", 2026, Single, "CA", None), ("Sam", 2025, Single, "CA", None)]
    );
    assert!(!delete_owner(&pool, alex.id).await?);
    Ok(())
}

#[tokio::test]
async fn partner_validation_rejects_without_writing() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    for filing_status in [Single, HeadOfHousehold] {
        let rejected = pair(&pool, &alex, Some(&sam), 2026, filing_status, "CA").await;
        assert_eq!(
            message(rejected.unwrap_err()),
            PARTNER_REQUIRES_MARRIED,
            "{filing_status}"
        );
    }
    let rejected = pair(&pool, &alex, Some(&alex), 2026, MarriedFilingJointly, "CA").await;
    assert_eq!(message(rejected.unwrap_err()), PARTNER_IS_OWNER);

    pair(&pool, &alex, Some(&sam), 2026, MarriedFilingSeparately, "CA").await?;
    let missing = Owner {
        id: sam.id + 1,
        name: String::new(),
    };
    let rejected = pair(&pool, &alex, Some(&missing), 2026, MarriedFilingJointly, "NY").await;
    assert_eq!(
        message(rejected.unwrap_err()),
        format!("owner {} not found", missing.id)
    );
    assert_eq!(
        summaries(&tax_profiles(&pool, None).await?.items),
        [
            ("Alex", 2026, MarriedFilingSeparately, "CA", Some("Sam")),
            ("Sam", 2026, MarriedFilingSeparately, "CA", Some("Alex")),
        ],
        "a missing partner is rejected before anything is written"
    );
    Ok(())
}

#[tokio::test]
async fn a_failed_owner_delete_keeps_the_pairing() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    pair(&pool, &alex, Some(&sam), 2026, MarriedFilingJointly, "CA").await?;
    seed_manual_account(&pool, &sam, "Savings").await?;

    assert!(delete_owner(&pool, sam.id).await.is_err());
    assert_eq!(
        summaries(&tax_profiles(&pool, Some(&[alex.id])).await?.items),
        [("Alex", 2026, MarriedFilingJointly, "CA", Some("Sam"))],
        "the un-pair rolled back with the delete"
    );
    Ok(())
}
