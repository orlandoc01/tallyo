use anyhow::Result;
use chrono::Datelike;

use super::{backdate, backdated, fixture, message, profile_input, set_profile};
use crate::{
    schema::FilingStatus,
    taxes::{INVALID_STATE, tax_profiles},
};

#[tokio::test]
async fn profile_upsert_replaces_and_normalizes() -> Result<()> {
    let (pool, owner) = fixture().await?;
    let first = set_profile(&pool, owner.id, profile_input(2026, FilingStatus::Single, "ca")).await?;
    assert_eq!(
        (first.resident_state.as_str(), first.owner.name.as_str()),
        ("CA", "Alex")
    );
    backdate(&pool, "tax_profiles", first.id).await?;

    let second = set_profile(
        &pool,
        owner.id,
        profile_input(2026, FilingStatus::MarriedFilingJointly, "NY"),
    )
    .await?;
    assert_eq!(second.id, first.id);
    assert_eq!(second.filing_status, FilingStatus::MarriedFilingJointly);
    assert_eq!(second.resident_state, "NY");
    assert!(second.updated_at > backdated());

    for state in ["Cal", "C", "c4", " ca"] {
        let rejected = set_profile(&pool, owner.id, profile_input(2026, FilingStatus::Single, state)).await;
        assert_eq!(message(rejected.unwrap_err()), INVALID_STATE, "{state:?}");
    }
    let max_year = chrono::Utc::now().year() + 1;
    for year in [1999, max_year + 1] {
        let rejected = set_profile(&pool, owner.id, profile_input(year, FilingStatus::Single, "CA")).await;
        assert_eq!(
            message(rejected.unwrap_err()),
            format!("year must be between 2000 and {max_year}"),
            "{year}"
        );
    }
    let missing_owner = set_profile(&pool, owner.id + 1, profile_input(2026, FilingStatus::Single, "CA")).await;
    assert_eq!(
        message(missing_owner.unwrap_err()),
        format!("owner {} not found", owner.id + 1)
    );

    for year in [2000, max_year] {
        let accepted = set_profile(&pool, owner.id, profile_input(year, FilingStatus::Single, "CA")).await?;
        assert_eq!(accepted.year, year);
    }
    let listed = tax_profiles(&pool, None).await?.items;
    assert_eq!(
        listed.iter().map(|profile| profile.year).collect::<Vec<_>>(),
        vec![max_year, 2026, 2000],
        "newest year first"
    );
    assert_eq!(listed[1].id, first.id);
    assert!(tax_profiles(&pool, Some(&[owner.id + 1])).await?.items.is_empty());
    Ok(())
}
