use anyhow::{Context, Result};
use sqlx::SqlitePool;

use super::{not_found, not_too_large, profile_for};
use crate::{
    database,
    schema::{CreateTaxItemInput, TaxItem, UpdateTaxItemInput},
    taxes::{ItemFields, store},
};

pub async fn create_tax_item(pool: &SqlitePool, owner_id: i64, input: CreateTaxItemInput) -> Result<TaxItem> {
    let fields = ItemFields {
        group: input.group,
        name: input.name,
        amount: input.amount,
    };
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            let profile = profile_for(&mut **tx, owner_id, input.year).await?;
            not_too_large(&[fields.amount])?;
            let id = store::create_item(&mut **tx, profile.id, &fields).await?;
            store::item_by_id(&mut **tx, id).await?.context("tax item vanished")
        })
    })
    .await
}

pub async fn update_tax_item(pool: &SqlitePool, id: i64, input: UpdateTaxItemInput) -> Result<TaxItem> {
    database::with_tx(pool, |tx| {
        Box::pin(async move {
            let fields = ItemFields::from(
                store::item_by_id(&mut **tx, id)
                    .await?
                    .ok_or_else(|| not_found("tax item", id))?,
            )
            .overlay(input);
            not_too_large(&[fields.amount])?;
            store::update_item(&mut **tx, id, &fields).await?;
            store::item_by_id(&mut **tx, id).await?.context("tax item vanished")
        })
    })
    .await
}

pub async fn delete_tax_item(pool: &SqlitePool, id: i64) -> Result<bool> {
    store::delete_item(pool, id).await
}
