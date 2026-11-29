use anyhow::{Context, Result};
use sqlx::{Executor, Sqlite};

use super::affected;
use crate::{accounts::Owner, database::queries, schema::TaxItem, taxes::ItemFields};

pub(in crate::taxes) async fn create_item(
    executor: impl Executor<'_, Database = Sqlite>,
    profile_id: i64,
    fields: &ItemFields,
) -> Result<i64> {
    queries::create_tax_item(
        executor,
        queries::CreateTaxItemParams {
            profile_id,
            item_group: &fields.group.to_string(),
            name: &fields.name,
            amount_cents: fields.amount,
        },
    )
    .await
    .map(|row| row.id)
    .map_err(Into::into)
}

pub(in crate::taxes) async fn update_item(
    executor: impl Executor<'_, Database = Sqlite>,
    id: i64,
    fields: &ItemFields,
) -> Result<()> {
    queries::update_tax_item(
        executor,
        queries::UpdateTaxItemParams {
            item_group: &fields.group.to_string(),
            name: &fields.name,
            amount_cents: fields.amount,
            id,
        },
    )
    .await
    .map_err(Into::into)
}

pub async fn item_by_id(executor: impl Executor<'_, Database = Sqlite>, id: i64) -> Result<Option<TaxItem>> {
    queries::tax_item_by_id_opt(executor, queries::TaxItemByIdParams { id })
        .await?
        .map(|row| {
            item(
                row.tax_items,
                Owner {
                    id: row.owner_id,
                    name: row.owner_name,
                },
            )
        })
        .transpose()
}

pub(in crate::taxes) async fn list_items(
    executor: impl Executor<'_, Database = Sqlite>,
    profile_id: i64,
    owner: &Owner,
) -> Result<Vec<TaxItem>> {
    queries::list_tax_items(executor, queries::ListTaxItemsParams { profile_id })
        .await?
        .into_iter()
        .map(|row| item(row.tax_items, owner.clone()))
        .collect()
}

pub(in crate::taxes) async fn delete_item(executor: impl Executor<'_, Database = Sqlite>, id: i64) -> Result<bool> {
    affected(queries::delete_tax_item(executor, queries::DeleteTaxItemParams { id }).await)
}

fn item(row: queries::TaxItems, owner: Owner) -> Result<TaxItem> {
    Ok(TaxItem {
        id: row.id,
        owner,
        group: row
            .item_group
            .parse()
            .with_context(|| format!("tax item group {:?}", row.item_group))?,
        name: row.name,
        amount: row.amount_cents,
        updated_at: row.updated_at.into(),
    })
}

impl From<TaxItem> for ItemFields {
    fn from(item: TaxItem) -> Self {
        Self {
            group: item.group,
            name: item.name,
            amount: item.amount,
        }
    }
}
