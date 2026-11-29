use anyhow::Result;

use super::{CREDIT_CARD_DETAILS_REQUIRE_CREDIT, credit_card_details_by_account_ids};
use crate::{
    accounts::{
        AccountType, CreateManualAccount,
        store::{create_manual_account, update_account},
    },
    database::dbtest,
    ids::Date,
    money::Cents,
    schema::CreditCardDetails,
    testutil::store::{
        account_update, card_details, create_owner, manual_account, manual_card, seed_plaid_account, seed_plaid_item,
        set_card,
    },
};

#[tokio::test]
async fn credit_card_details_require_credit_and_follow_type_changes() -> Result<()> {
    let pool = dbtest::open().await?;
    let owner = create_owner(&pool, "alex").await?;
    let (_, connection) = seed_plaid_item(&pool, &owner, "item").await?;
    let id = seed_plaid_account(&pool, &owner, &connection, "checking").await?;

    let rejected = set_card(&pool, id, card_details(Some(100_000), None))
        .await
        .unwrap_err();
    assert_eq!(rejected.to_string(), CREDIT_CARD_DETAILS_REQUIRE_CREDIT);
    assert!(credit_card_details_by_account_ids(&pool, &[id]).await?.is_empty());

    let mut update = account_update(Some(AccountType::Credit), None);
    update.credit_card = Some(card_details(Some(100_000), Some(Date::new("2027-03-01")?)));
    update_account(&pool, id, update).await?;
    assert_eq!(
        credit_card_details_by_account_ids(&pool, &[id]).await?.remove(&id),
        Some(CreditCardDetails {
            credit_limit: Some(Cents(100_000)),
            annual_fee: None,
            annual_fee_date: Some(Date::new("2027-03-01")?),
            is_business: false,
        })
    );

    set_card(&pool, id, card_details(None, None)).await?;
    let replaced = credit_card_details_by_account_ids(&pool, &[id]).await?.remove(&id);
    assert_eq!(replaced.and_then(|details| details.credit_limit), None);

    update_account(&pool, id, account_update(Some(AccountType::Depository), None)).await?;
    assert!(credit_card_details_by_account_ids(&pool, &[id]).await?.is_empty());

    let rejected = create_manual_account(
        &pool,
        CreateManualAccount {
            credit_card: Some(card_details(None, None)),
            ..manual_account(&owner, "Cash")
        },
    )
    .await
    .unwrap_err();
    assert_eq!(rejected.to_string(), CREDIT_CARD_DETAILS_REQUIRE_CREDIT);
    let created = create_manual_account(
        &pool,
        manual_card(&owner, "Store card", Some(card_details(Some(5_000), None))),
    )
    .await?;
    assert_eq!(
        credit_card_details_by_account_ids(&pool, &[created.id])
            .await?
            .remove(&created.id)
            .and_then(|details| details.credit_limit),
        Some(Cents(5_000))
    );
    Ok(())
}

#[tokio::test]
async fn opened_and_closed_dates_round_trip() -> Result<()> {
    let pool = dbtest::open().await?;
    let owner = create_owner(&pool, "alex").await?;
    let cash = create_manual_account(&pool, manual_account(&owner, "Cash")).await?;
    let conflict = create_manual_account(
        &pool,
        manual_card(&owner, "Cash", Some(card_details(Some(5_000), None))),
    )
    .await?;
    assert_eq!(conflict.id, cash.id);
    assert_eq!(conflict.r#type, AccountType::Depository);
    assert!(credit_card_details_by_account_ids(&pool, &[cash.id]).await?.is_empty());
    let kept = create_manual_account(&pool, manual_card(&owner, "Kept", Some(card_details(Some(100), None)))).await?;
    create_manual_account(&pool, manual_card(&owner, "Kept", Some(card_details(Some(200), None)))).await?;
    assert_eq!(
        credit_card_details_by_account_ids(&pool, &[kept.id])
            .await?
            .remove(&kept.id)
            .and_then(|details| details.credit_limit),
        Some(Cents(100))
    );
    let created = create_manual_account(
        &pool,
        CreateManualAccount {
            opened_at: Some(Date::new("2020-05-01")?),
            closed_at: Some(Date::new("2024-05-01")?),
            ..manual_card(&owner, "Old card", None)
        },
    )
    .await?;
    assert_eq!(created.opened_at, Some(Date::new("2020-05-01")?));
    assert_eq!(created.closed_at, Some(Date::new("2024-05-01")?));

    let mut update = account_update(None, None);
    update.opened_at = Some(Date::new("2021-06-15")?);
    let updated = update_account(&pool, created.id, update).await?;
    assert_eq!(updated.opened_at, Some(Date::new("2021-06-15")?));
    assert_eq!(updated.closed_at, Some(Date::new("2024-05-01")?));

    let mut rename = account_update(None, None);
    rename.name = Some("Renamed".to_owned());
    let untouched = update_account(&pool, created.id, rename).await?;
    assert_eq!(untouched.opened_at, Some(Date::new("2021-06-15")?));
    assert_eq!(untouched.closed_at, Some(Date::new("2024-05-01")?));
    Ok(())
}
