use std::collections::{HashMap, HashSet};

use anyhow::{Result, ensure};
use sqlx::{Executor, Sqlite, SqlitePool};

use crate::{apierror::ApiError, database::queries, transactions::Transaction};

use super::{super::transaction_targets::transactions_by_ids, DELETE_SPLIT_PART, EDIT_SPLIT_ORIGINAL};

pub(super) async fn split_states(
    executor: impl Executor<'_, Database = Sqlite>,
    ids: &[i64],
) -> Result<Vec<queries::SplitStatesRow>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    queries::split_states(executor, queries::SplitStatesParams { ids })
        .await
        .map_err(Into::into)
}

pub(in super::super) async fn ensure_not_split_original(
    executor: impl Executor<'_, Database = Sqlite>,
    id: i64,
) -> Result<()> {
    let states = split_states(executor, &[id]).await?;
    ensure!(
        !states.iter().any(|state| state.is_split),
        ApiError::bad_input(EDIT_SPLIT_ORIGINAL)
    );
    Ok(())
}

pub(in super::super) async fn ensure_not_split_part(
    executor: impl Executor<'_, Database = Sqlite>,
    id: i64,
) -> Result<()> {
    let states = split_states(executor, &[id]).await?;
    ensure!(
        !states.iter().any(|state| state.parent_id.is_some()),
        ApiError::bad_input(DELETE_SPLIT_PART)
    );
    Ok(())
}

pub(in super::super) async fn ids_without(
    executor: impl Executor<'_, Database = Sqlite>,
    ids: Vec<i64>,
    skipped: fn(&queries::SplitStatesRow) -> bool,
) -> Result<Vec<i64>> {
    let skipped_ids = split_states(executor, &ids)
        .await?
        .iter()
        .filter(|state| skipped(state))
        .map(|state| state.id)
        .collect::<HashSet<_>>();
    Ok(ids.into_iter().filter(|id| !skipped_ids.contains(id)).collect())
}

pub(super) async fn part_states(
    executor: impl Executor<'_, Database = Sqlite>,
    original_ids: &[i64],
) -> Result<Vec<queries::SplitPartStatesRow>> {
    if original_ids.is_empty() {
        return Ok(Vec::new());
    }
    queries::split_part_states(executor, queries::SplitPartStatesParams { original_ids })
        .await
        .map_err(Into::into)
}

pub async fn split_parent_ids(pool: &SqlitePool, part_ids: &[i64]) -> Result<HashMap<i64, i64>> {
    split_states(pool, part_ids).await.map(|states| {
        states
            .into_iter()
            .filter_map(|state| state.parent_id.map(|parent_id| (state.id, parent_id)))
            .collect()
    })
}

pub async fn split_parents_by_part_ids(pool: &SqlitePool, part_ids: &[i64]) -> Result<HashMap<i64, Transaction>> {
    let parent_ids = split_parent_ids(pool, part_ids).await?;
    let parents = transactions_by_ids(
        pool,
        &parent_ids
            .values()
            .copied()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect::<Vec<_>>(),
    )
    .await?
    .into_iter()
    .map(|parent| (parent.id, parent))
    .collect::<HashMap<_, _>>();
    Ok(parent_ids
        .into_iter()
        .filter_map(|(part_id, parent_id)| parents.get(&parent_id).cloned().map(|parent| (part_id, parent)))
        .collect())
}

pub async fn split_parts_by_original_ids(
    pool: &SqlitePool,
    original_ids: &[i64],
) -> Result<HashMap<i64, Vec<Transaction>>> {
    let states = part_states(pool, original_ids).await?;
    let mut parts = transactions_by_ids(pool, &states.iter().map(|part| part.id).collect::<Vec<_>>())
        .await?
        .into_iter()
        .map(|part| (part.id, part))
        .collect::<HashMap<_, _>>();
    Ok(states
        .into_iter()
        .filter_map(|state| parts.remove(&state.id).map(|part| (state.original_id, part)))
        .fold(HashMap::new(), |mut parts_by_original, (original_id, part)| {
            parts_by_original.entry(original_id).or_insert_with(Vec::new).push(part);
            parts_by_original
        }))
}
