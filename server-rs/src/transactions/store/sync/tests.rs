use anyhow::Result;

use super::*;
use crate::{
    accounts::{AccountType, UpsertAccount, store::upsert_account},
    database::dbtest,
    money::Cents,
    testutil::{
        store::create_owner,
        transactions::{seeded_pfc2, synced},
    },
};

fn transaction(category: Option<&str>) -> SyncedTransaction {
    SyncedTransaction {
        account_id: "account".to_owned(),
        plaid_category: category.map(ToOwned::to_owned),
        ..synced(1234)
    }
}

#[tokio::test]
async fn applies_pfc2_then_preserves_reviewed_transactions() -> Result<()> {
    let pool = dbtest::open().await?;
    let owner = create_owner(&pool, "Alex").await?;
    upsert_account(
        &pool,
        &UpsertAccount {
            external_id: "account".to_owned(),
            connection_id: None,
            owner_id: owner.id,
            name: "Checking".to_owned(),
            account_type: AccountType::Depository,
            subtype: None,
            mask: None,
            notes: None,
            closed: false,
            hidden: false,
            needs_review: false,
        },
    )
    .await?;
    let (category_id, plaid_category) = seeded_pfc2(&pool).await?;
    let mut connection = pool.acquire().await?;
    assert!(upsert_synced_transaction(&mut connection, &transaction(Some(&plaid_category))).await?);
    let row = queries::synced_transaction_state(
        &mut *connection,
        queries::SyncedTransactionStateParams {
            external_id: "transaction",
            source: "plaid",
        },
    )
    .await?;
    assert_eq!(row.category_id, category_id);
    assert!(row.is_reviewed);

    let mut reviewed = transaction(None);
    reviewed.amount = Cents(4321);
    assert!(!upsert_synced_transaction(&mut connection, &reviewed).await?);
    assert_eq!(
        queries::synced_transaction_state(
            &mut *connection,
            queries::SyncedTransactionStateParams {
                external_id: "transaction",
                source: "plaid",
            }
        )
        .await?
        .category_id,
        category_id
    );
    Ok(())
}
