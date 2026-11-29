use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, anyhow, ensure};
use sha2::{Digest, Sha256};
use sqlx::{Executor, Sqlite, SqlitePool};

use crate::{
    accounts::{Account, AccountRecord, AccountType, AccountUpdate, CreateManualAccount, SourceTable, UpsertAccount},
    apierror::ApiError,
    database::{self, queries},
    ids::Date,
    schema::CreditCardDetailsInput,
};

use super::{
    connection_by_id,
    credit_card_details::{
        CREDIT_CARD_DETAILS_REQUIRE_CREDIT, delete_credit_card_details, replace_credit_card_details,
    },
    owner_by_id,
    subtypes::is_valid_subtype_for_type,
};

pub async fn accounts(executor: impl Executor<'_, Database = Sqlite>) -> Result<Vec<Account>> {
    queries::account_records(executor, queries::AccountRecordsParams::default())
        .await
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(Into::into)
}

pub async fn accounts_by_item(executor: impl Executor<'_, Database = Sqlite>, item_id: i64) -> Result<Vec<Account>> {
    queries::account_records(
        executor,
        queries::AccountRecordsParams {
            item_id: Some(item_id),
            ..Default::default()
        },
    )
    .await
    .map(|rows| rows.into_iter().map(Into::into).collect())
    .map_err(Into::into)
}

pub async fn syncable_account_external_ids_by_item(
    executor: impl Executor<'_, Database = Sqlite>,
    item_id: i64,
) -> Result<Vec<String>> {
    queries::account_records(
        executor,
        queries::AccountRecordsParams {
            item_id: Some(item_id),
            ..Default::default()
        },
    )
    .await
    .map(|rows| {
        rows.into_iter()
            .filter(|row| !row.accounts.manual && !row.accounts.is_closed)
            .map(|row| row.accounts.external_id)
            .collect()
    })
    .map_err(Into::into)
}

pub async fn account_by_id(executor: impl Executor<'_, Database = Sqlite>, id: i64) -> Result<Option<Account>> {
    queries::account_records(
        executor,
        queries::AccountRecordsParams {
            id: Some(id),
            ..Default::default()
        },
    )
    .await
    .map(|rows| rows.into_iter().next().map(Into::into))
    .map_err(Into::into)
}

pub async fn account_by_external_id(
    executor: impl Executor<'_, Database = Sqlite>,
    external_id: &str,
) -> Result<Option<Account>> {
    let external_ids = [external_id.to_owned()];
    queries::account_records(
        executor,
        queries::AccountRecordsParams {
            external_ids: Some(&external_ids),
            ..Default::default()
        },
    )
    .await
    .map(|rows| rows.into_iter().next().map(Into::into))
    .map_err(Into::into)
}

pub async fn accounts_by_external_ids(
    executor: impl Executor<'_, Database = Sqlite>,
    external_ids: &[String],
) -> Result<HashMap<String, Account>> {
    if external_ids.is_empty() {
        return Ok(HashMap::new());
    }
    queries::account_records(
        executor,
        queries::AccountRecordsParams {
            external_ids: Some(external_ids),
            ..Default::default()
        },
    )
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|row| (row.accounts.external_id.clone(), row.into()))
            .collect()
    })
    .map_err(Into::into)
}

pub async fn accounts_by_ids(
    executor: impl Executor<'_, Database = Sqlite>,
    ids: &[i64],
) -> Result<HashMap<i64, AccountRecord>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    queries::account_records(
        executor,
        queries::AccountRecordsParams {
            ids: Some(ids),
            ..Default::default()
        },
    )
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|row| {
                let record = AccountRecord::from(row);
                (record.account.id, record)
            })
            .collect()
    })
    .map_err(Into::into)
}

pub async fn accounts_by_items(
    executor: impl Executor<'_, Database = Sqlite>,
    item_ids: &[i64],
) -> Result<HashMap<i64, Vec<Account>>> {
    accounts_by_connection_sources(executor, SourceTable::PlaidItems, item_ids).await
}

pub async fn accounts_by_rule_ids(
    executor: impl Executor<'_, Database = Sqlite>,
    rule_ids: &[i64],
) -> Result<HashMap<i64, Vec<Account>>> {
    if rule_ids.is_empty() {
        return Ok(HashMap::new());
    }
    queries::accounts_by_rule_ids(executor, queries::AccountsByRuleIDsParams { rule_ids })
        .await
        .map(|rows| {
            rows.into_iter()
                .fold(HashMap::<i64, Vec<Account>>::new(), |mut grouped, row| {
                    grouped
                        .entry(row.rule_id)
                        .or_default()
                        .push((row.accounts, row.owner_name).into());
                    grouped
                })
        })
        .map_err(Into::into)
}

pub async fn accounts_by_connection_sources(
    executor: impl Executor<'_, Database = Sqlite>,
    source_table: SourceTable,
    source_ids: &[i64],
) -> Result<HashMap<i64, Vec<Account>>> {
    let source_table = source_table.to_string();
    queries::accounts_by_connection_sources(
        executor,
        queries::AccountsByConnectionSourcesParams {
            source_table: &source_table,
            source_ids,
        },
    )
    .await
    .map(|rows| {
        rows.into_iter()
            .fold(HashMap::<i64, Vec<Account>>::new(), |mut grouped, row| {
                grouped
                    .entry(row.source_id)
                    .or_default()
                    .push((row.accounts, row.owner_name).into());
                grouped
            })
    })
    .map_err(Into::into)
}

pub async fn upsert_account(executor: impl Executor<'_, Database = Sqlite>, account: &UpsertAccount) -> Result<i64> {
    let account_type = account.account_type.to_string();
    queries::upsert_account(
        executor,
        queries::UpsertAccountParams {
            external_id: &account.external_id,
            connection_id: account.connection_id,
            owner_id: account.owner_id,
            name: &account.name,
            r#type: &account_type,
            subtype: account.subtype.as_deref(),
            mask: account.mask.as_deref(),
            notes: account.notes.as_deref(),
            is_closed: account.closed,
            is_hidden: account.hidden,
            needs_review: account.needs_review,
        },
    )
    .await
    .map(|row| row.id)
    .map_err(Into::into)
}

pub async fn create_manual_account(pool: &SqlitePool, input: CreateManualAccount) -> Result<Account> {
    let owner = owner_by_id(pool, input.owner_id).await.context("lookup owner")?;
    if owner.is_none() {
        return Err(ApiError::bad_input(format!("unknown owner id {}", input.owner_id)).into());
    }
    if let Some(connection_id) = input.connection_id {
        let connection = connection_by_id(pool, connection_id)
            .await
            .context("lookup connection")?;
        if connection.is_none() {
            return Err(ApiError::bad_input(format!("connection {connection_id} not found")).into());
        }
    }
    ensure!(
        input.credit_card.is_none() || input.account_type == AccountType::Credit,
        ApiError::bad_input(CREDIT_CARD_DETAILS_REQUIRE_CREDIT)
    );

    let external_id = manual_account_id(input.connection_id, &input.name, input.owner_id);
    let id = database::with_tx(pool, |transaction| {
        Box::pin(async move {
            let notes = normalized_notes(input.notes.as_deref());
            let row = queries::insert_manual_account_opt(
                &mut **transaction,
                queries::InsertManualAccountParams {
                    external_id: &external_id,
                    connection_id: input.connection_id,
                    owner_id: input.owner_id,
                    name: &input.name,
                    r#type: &input.account_type.to_string(),
                    notes: notes.as_deref(),
                    is_closed: input.closed.unwrap_or(false),
                    is_hidden: input.hidden.unwrap_or(false),
                    opened_at: input.opened_at,
                    closed_at: input.closed_at,
                },
            )
            .await
            .context("insert manual account")?;
            // Details only attach to a freshly inserted account; the conflict branch may belong to another type.
            match row {
                Some(row) => {
                    if let Some(credit_card) = input.credit_card {
                        replace_credit_card_details(&mut **transaction, row.id, credit_card)
                            .await
                            .context("replace credit card details")?;
                    }
                    Ok(row.id)
                }
                None => Ok(account_by_external_id(&mut **transaction, &external_id)
                    .await?
                    .ok_or_else(|| anyhow!("manual account {external_id} not found"))?
                    .id),
            }
        })
    })
    .await?;
    account_by_id(pool, id)
        .await?
        .ok_or_else(|| anyhow!("account {id} not found"))
}

pub async fn update_account(pool: &SqlitePool, id: i64, update: AccountUpdate) -> Result<Account> {
    let params = account_update_params(pool, id, &update).await?;
    if !params.changed {
        return account_by_id(pool, id)
            .await?
            .ok_or_else(|| anyhow!("account {id} not found"));
    }
    database::with_tx(pool, |transaction| {
        Box::pin(async move {
            let rows = queries::update_account_fields(&mut **transaction, params.query()).await?;
            if rows == 0 {
                return Err(ApiError::bad_input(format!("account {id} not found")).into());
            }
            if let Some(hidden) = params.hidden {
                queries::update_transactions_hidden_by_account(
                    &mut **transaction,
                    queries::UpdateTransactionsHiddenByAccountParams {
                        is_hidden: hidden,
                        account_id: id,
                    },
                )
                .await
                .context("update transactions hidden")?;
            }
            if let Some(credit_card) = params.credit_card {
                replace_credit_card_details(&mut **transaction, id, credit_card)
                    .await
                    .context("replace credit card details")?;
            } else if params.leaves_credit {
                delete_credit_card_details(&mut **transaction, id)
                    .await
                    .context("delete credit card details")?;
            }
            Ok(())
        })
    })
    .await?;
    account_by_id(pool, id)
        .await?
        .ok_or_else(|| anyhow!("account {id} not found"))
}

pub async fn remove_manual_account(pool: &SqlitePool, id: i64) -> Result<()> {
    let account = account_by_id(pool, id)
        .await
        .context("lookup account")?
        .ok_or_else(|| anyhow!("lookup account: account {id} not found"))?;
    if !account.manual {
        return Err(ApiError::bad_input(format!("account {id} is not manual")).into());
    }
    let rows = queries::delete_manual_account_by_id(pool, queries::DeleteManualAccountByIdParams { id })
        .await
        .context("delete manual account")?;
    if rows == 0 {
        return Err(ApiError::bad_input(format!("account {id} not found")).into());
    }
    Ok(())
}

pub async fn hidden_account_ids_by_connection(
    executor: impl Executor<'_, Database = Sqlite>,
    connection_id: i64,
) -> Result<HashSet<String>> {
    queries::hidden_account_ids_by_connection(
        executor,
        queries::HiddenAccountIDsByConnectionParams {
            connection_id: Some(connection_id),
        },
    )
    .await
    .map(|rows| rows.into_iter().map(|row| row.external_id).collect())
    .map_err(Into::into)
}

fn manual_account_id(connection_id: Option<i64>, name: &str, owner_id: i64) -> String {
    let key = connection_id.map_or_else(|| "manual".to_owned(), |id| id.to_string());
    let hash = Sha256::digest(format!("{key}|{name}|{owner_id}").as_bytes());
    format!("manual-{}", hex::encode(hash)[..12].to_owned())
}

fn normalized_notes(notes: Option<&str>) -> Option<String> {
    notes
        .map(str::trim)
        .filter(|notes| !notes.is_empty())
        .map(ToOwned::to_owned)
}

struct AccountUpdateParams {
    id: i64,
    name: Option<String>,
    owner_id: Option<i64>,
    account_type: Option<String>,
    subtype: Option<Option<String>>,
    notes: Option<Option<String>>,
    closed: Option<bool>,
    hidden: Option<bool>,
    opened_at: Option<Date>,
    closed_at: Option<Date>,
    credit_card: Option<CreditCardDetailsInput>,
    leaves_credit: bool,
    changed: bool,
}

impl AccountUpdateParams {
    fn query(&self) -> queries::UpdateAccountFieldsParams<'_> {
        queries::UpdateAccountFieldsParams {
            set_name: self.name.is_some(),
            name: self.name.as_deref().unwrap_or_default(),
            set_owner: self.owner_id.is_some(),
            owner_id: self.owner_id,
            set_type: self.account_type.is_some(),
            r#type: self.account_type.as_deref().unwrap_or_default(),
            set_subtype: self.subtype.is_some(),
            subtype: self.subtype.as_ref().and_then(|subtype| subtype.as_deref()),
            set_notes: self.notes.is_some(),
            notes: self.notes.as_ref().and_then(|notes| notes.as_deref()),
            set_closed: self.closed.is_some(),
            is_closed: self.closed.unwrap_or(false),
            set_hidden: self.hidden.is_some(),
            is_hidden: self.hidden.unwrap_or(false),
            set_opened_at: self.opened_at.is_some(),
            opened_at: self.opened_at.clone(),
            set_closed_at: self.closed_at.is_some(),
            closed_at: self.closed_at.clone(),
            id: self.id,
        }
    }
}

async fn account_update_params(pool: &SqlitePool, id: i64, update: &AccountUpdate) -> Result<AccountUpdateParams> {
    if let Some(owner_id) = update.owner_id
        && owner_by_id(pool, owner_id).await.context("lookup owner")?.is_none()
    {
        return Err(anyhow!("unknown owner id {owner_id}"));
    }
    let current = if update.account_type.is_some() || update.subtype.is_some() || update.credit_card.is_some() {
        Some(
            account_by_id(pool, id)
                .await
                .context("lookup account")?
                .ok_or_else(|| anyhow!("account {id} not found"))?,
        )
    } else {
        None
    };
    if let (Some(next_type), Some(current)) = (update.account_type, current.as_ref()) {
        if next_type == AccountType::Property || current.r#type == AccountType::Property {
            return Err(
                ApiError::bad_input("real estate account type is managed by linkRealEstate/unlinkRealEstate").into(),
            );
        }
        if (next_type == AccountType::CryptoWallet || current.r#type == AccountType::CryptoWallet) && !current.manual {
            return Err(
                ApiError::bad_input("crypto wallet account type is managed by linkEVMWallet/unlinkEVMWallet").into(),
            );
        }
    }
    let subtype = update.subtype.as_deref().map(|subtype| {
        let subtype = subtype.trim();
        (!subtype.is_empty()).then(|| subtype.to_owned())
    });
    if let Some(Some(subtype)) = subtype.as_ref() {
        let account_type = update
            .account_type
            .or_else(|| current.as_ref().map(|account| account.r#type))
            .expect("subtype lookup loads account");
        if !is_valid_subtype_for_type(account_type, subtype) {
            return Err(ApiError::bad_input(format!(
                "subtype {subtype:?} is not valid for account type {account_type}"
            ))
            .into());
        }
    }
    if update.credit_card.is_some() {
        let account_type = update
            .account_type
            .or_else(|| current.as_ref().map(|account| account.r#type))
            .expect("credit card lookup loads account");
        ensure!(
            account_type == AccountType::Credit,
            ApiError::bad_input(CREDIT_CARD_DETAILS_REQUIRE_CREDIT)
        );
    }
    Ok(AccountUpdateParams {
        id,
        name: update.name.clone(),
        owner_id: update.owner_id,
        account_type: update.account_type.map(|account_type| account_type.to_string()),
        subtype,
        notes: update.notes.as_deref().map(|notes| normalized_notes(Some(notes))),
        closed: update.closed,
        hidden: update.hidden,
        opened_at: update.opened_at.clone(),
        closed_at: update.closed_at.clone(),
        credit_card: update.credit_card.clone(),
        leaves_credit: update
            .account_type
            .is_some_and(|account_type| account_type != AccountType::Credit),
        changed: update.name.is_some()
            || update.owner_id.is_some()
            || update.account_type.is_some()
            || update.subtype.is_some()
            || update.notes.is_some()
            || update.closed.is_some()
            || update.hidden.is_some()
            || update.opened_at.is_some()
            || update.closed_at.is_some()
            || update.credit_card.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use crate::{
        accounts::{AccountType, CreateManualAccount},
        database::dbtest,
        testutil::store::{account_update, create_owner, linked_account, seed_plaid_account, seed_plaid_item},
    };

    use super::*;

    #[tokio::test]
    async fn needs_review_is_set_once_and_cleared_by_type_update() -> Result<()> {
        let pool = dbtest::open().await?;
        let owner = create_owner(&pool, "alex").await?;
        let (_, connection) = seed_plaid_item(&pool, &owner, "item").await?;
        let mut account = linked_account(&owner, connection.id, "review");
        account.needs_review = true;
        let id = upsert_account(&pool, &account).await?;
        account.needs_review = false;
        upsert_account(&pool, &account).await?;
        assert!(account_by_id(&pool, id).await?.unwrap().needs_review);

        update_account(&pool, id, account_update(Some(AccountType::Depository), None)).await?;
        assert!(!account_by_id(&pool, id).await?.unwrap().needs_review);
        Ok(())
    }

    #[tokio::test]
    async fn resync_preserves_stored_name_and_mask() -> Result<()> {
        let pool = dbtest::open().await?;
        let owner = create_owner(&pool, "alex").await?;
        let (_, connection) = seed_plaid_item(&pool, &owner, "item").await?;
        let mut account = linked_account(&owner, connection.id, "card");
        account.mask = None;
        let id = upsert_account(&pool, &account).await?;
        let rename = AccountUpdate {
            name: Some("Travel card".into()),
            ..account_update(None, None)
        };
        update_account(&pool, id, rename).await?;

        account.name = "PROVIDER NAME".into();
        account.mask = Some("4242".into());
        account.account_type = AccountType::Credit;
        upsert_account(&pool, &account).await?;
        let stored = account_by_id(&pool, id).await?.unwrap();
        assert_eq!(stored.name, "Travel card");
        assert_eq!(stored.mask.as_deref(), Some("4242"));
        assert_eq!(stored.r#type, AccountType::Depository);

        account.mask = Some("9999".into());
        upsert_account(&pool, &account).await?;
        assert_eq!(account_by_id(&pool, id).await?.unwrap().mask.as_deref(), Some("4242"));
        Ok(())
    }

    #[tokio::test]
    async fn account_type_locks_reject_provider_managed_changes() -> Result<()> {
        let pool = dbtest::open().await?;
        let owner = create_owner(&pool, "alex").await?;
        let (_, connection) = seed_plaid_item(&pool, &owner, "item").await?;
        let account_id = seed_plaid_account(&pool, &owner, &connection, "checking").await?;
        assert!(
            update_account(&pool, account_id, account_update(Some(AccountType::Property), None))
                .await
                .is_err()
        );

        let property = create_manual_account(
            &pool,
            CreateManualAccount {
                connection_id: None,
                name: "Home".into(),
                owner_id: owner.id,
                account_type: AccountType::Property,
                notes: None,
                closed: None,
                hidden: None,
                opened_at: None,
                closed_at: None,
                credit_card: None,
            },
        )
        .await?;
        assert!(
            update_account(&pool, property.id, account_update(Some(AccountType::Other), None))
                .await
                .is_err()
        );

        let mut wallet = linked_account(&owner, connection.id, "wallet");
        wallet.account_type = AccountType::CryptoWallet;
        let wallet_id = upsert_account(&pool, &wallet).await?;
        assert!(
            update_account(&pool, wallet_id, account_update(Some(AccountType::Other), None))
                .await
                .is_err()
        );

        let manual_wallet = create_manual_account(
            &pool,
            CreateManualAccount {
                connection_id: None,
                name: "Wallet".into(),
                owner_id: owner.id,
                account_type: AccountType::CryptoWallet,
                notes: None,
                closed: None,
                hidden: None,
                opened_at: None,
                closed_at: None,
                credit_card: None,
            },
        )
        .await?;
        assert_eq!(
            update_account(&pool, manual_wallet.id, account_update(Some(AccountType::Other), None))
                .await?
                .r#type,
            AccountType::Other
        );
        Ok(())
    }

    #[tokio::test]
    async fn account_subtypes_must_match_the_effective_type() -> Result<()> {
        let pool = dbtest::open().await?;
        let owner = create_owner(&pool, "alex").await?;
        let (_, connection) = seed_plaid_item(&pool, &owner, "item").await?;
        let id = seed_plaid_account(&pool, &owner, &connection, "checking").await?;
        assert!(
            update_account(&pool, id, account_update(Some(AccountType::Credit), Some("checking")))
                .await
                .is_err()
        );

        assert_eq!(
            update_account(
                &pool,
                id,
                account_update(Some(AccountType::Credit), Some("credit card"))
            )
            .await?
            .subtype
            .as_deref(),
            Some("credit card")
        );
        assert_eq!(
            update_account(&pool, id, account_update(None, Some(""))).await?.subtype,
            None
        );
        Ok(())
    }

    #[tokio::test]
    async fn manual_accounts_are_idempotent_and_linked_accounts_cannot_be_removed() -> Result<()> {
        let pool = dbtest::open().await?;
        let owner = create_owner(&pool, "alex").await?;
        let input = CreateManualAccount {
            connection_id: None,
            name: "Cash".into(),
            owner_id: owner.id,
            account_type: AccountType::Depository,
            notes: None,
            closed: None,
            hidden: None,
            opened_at: None,
            closed_at: None,
            credit_card: None,
        };
        let first = create_manual_account(&pool, input.clone()).await?;
        let second = create_manual_account(&pool, input).await?;
        assert_eq!(first.id, second.id);
        assert_eq!(accounts(&pool).await?.len(), 1);

        let (_, connection) = seed_plaid_item(&pool, &owner, "item").await?;
        let linked_id = seed_plaid_account(&pool, &owner, &connection, "checking").await?;
        assert!(remove_manual_account(&pool, linked_id).await.is_err());
        remove_manual_account(&pool, first.id).await?;
        Ok(())
    }

    #[tokio::test]
    async fn empty_batch_lookups_return_empty_maps() -> Result<()> {
        let pool = dbtest::open().await?;
        assert!(accounts_by_ids(&pool, &[]).await?.is_empty());
        assert!(accounts_by_items(&pool, &[]).await?.is_empty());
        Ok(())
    }
}
