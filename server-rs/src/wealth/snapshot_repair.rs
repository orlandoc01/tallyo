use std::collections::HashSet;

use anyhow::{Result, ensure};
use async_graphql::ID;

use crate::{
    accounts::store::account_by_id,
    apierror::ApiError,
    ids::{Date, GlobalIdType},
    schema::SnapshotHoldingInput,
};

use super::{
    ChangeAccountSnapshotResult, SnapshotDay, SnapshotEditHolding, SnapshotRow, WealthService,
    snapshot_edit::{is_manual_snapshot_source, snapshot_edit_holdings},
    snapshot_editor::{local_id, snapshot_edit_balance_usd},
    store,
};

pub(crate) const ACCOUNT_NOT_FOUND: &str = "account not found";
pub const SNAPSHOT_NOT_FOUND: &str = "no snapshot for the account on that date";
pub(crate) const ASSET_NOT_IN_SNAPSHOT: &str = "every assetId must be a holding in the snapshot";
pub(super) const HOLDINGS_REQUIRED: &str = "holdings must not be empty";
pub(super) const ASSET_IDS_REQUIRED: &str = "assetIds must not be empty";
pub(super) const DUPLICATE_ASSET: &str = "holdings must not repeat an assetId";
pub(super) const SAME_DAY_COPY: &str = "fromDate and toDate must differ";

impl WealthService {
    pub async fn upsert_snapshot_holdings(
        &self,
        day: &SnapshotDay,
        holdings: Vec<SnapshotHoldingInput>,
    ) -> Result<ChangeAccountSnapshotResult> {
        ensure!(!holdings.is_empty(), ApiError::bad_input(HOLDINGS_REQUIRED));
        let _repair = self.snapshot_repair.lock().await;
        let row = self.required_snapshot(day).await?;
        let previous = store::snapshot_holdings_by_snapshot_id(&self.pool, row.id).await?;
        let edited = snapshot_edit_holdings(&self.pool, &holdings, &previous).await?;
        let edited_ids = edited.iter().map(|holding| holding.asset_id).collect::<HashSet<_>>();
        ensure!(edited_ids.len() == edited.len(), ApiError::bad_input(DUPLICATE_ASSET));
        let manual = is_manual_snapshot_source(&row.source);
        let holdings = previous
            .iter()
            .filter(|holding| !edited_ids.contains(&holding.asset.id))
            .map(SnapshotEditHolding::from)
            .chain(
                edited
                    .into_iter()
                    .map(|holding| SnapshotEditHolding { manual, ..holding }),
            )
            .collect::<Vec<_>>();
        let balance_usd = snapshot_edit_balance_usd(&holdings);
        self.apply_snapshot_edit(row, &previous, holdings, balance_usd).await
    }

    pub async fn remove_snapshot_holdings(
        &self,
        day: &SnapshotDay,
        asset_ids: &[ID],
    ) -> Result<ChangeAccountSnapshotResult> {
        ensure!(!asset_ids.is_empty(), ApiError::bad_input(ASSET_IDS_REQUIRED));
        let removed = asset_ids
            .iter()
            .map(|id| local_id(id, GlobalIdType::Asset))
            .collect::<Result<HashSet<_>>>()?;
        let _repair = self.snapshot_repair.lock().await;
        let row = self.required_snapshot(day).await?;
        let previous = store::snapshot_holdings_by_snapshot_id(&self.pool, row.id).await?;
        let (dropped, kept): (Vec<_>, Vec<_>) =
            previous.iter().partition(|holding| removed.contains(&holding.asset.id));
        ensure!(
            dropped.len() == removed.len(),
            ApiError::bad_input(ASSET_NOT_IN_SNAPSHOT)
        );
        let holdings = kept.into_iter().map(SnapshotEditHolding::from).collect::<Vec<_>>();
        let balance_usd = snapshot_edit_balance_usd(&holdings);
        self.apply_snapshot_edit(row, &previous, holdings, balance_usd).await
    }

    pub async fn copy_account_snapshot(&self, from: SnapshotDay, to: Date) -> Result<ChangeAccountSnapshotResult> {
        ensure!(from.date != to, ApiError::bad_input(SAME_DAY_COPY));
        let _repair = self.snapshot_repair.lock().await;
        let source = self.required_snapshot(&from).await?;
        let target = self.required_snapshot(&SnapshotDay { date: to, ..from }).await?;
        let holdings = store::snapshot_holdings_by_snapshot_id(&self.pool, source.id)
            .await?
            .iter()
            .map(SnapshotEditHolding::from)
            .collect();
        let previous = store::snapshot_holdings_by_snapshot_id(&self.pool, target.id).await?;
        self.apply_snapshot_edit(target, &previous, holdings, source.balance_usd)
            .await
    }

    pub async fn delete_account_snapshot(&self, day: &SnapshotDay) -> Result<()> {
        let _repair = self.snapshot_repair.lock().await;
        let row = self.required_snapshot(day).await?;
        store::delete_account_snapshot(&self.pool, row.account_id, row.id).await
    }

    pub(super) async fn required_account_id(&self, account_id: &ID) -> Result<i64> {
        let account_id = local_id(account_id, GlobalIdType::Account)?;
        ensure!(
            account_by_id(&self.pool, account_id).await?.is_some(),
            ApiError::bad_input(ACCOUNT_NOT_FOUND)
        );
        Ok(account_id)
    }

    async fn required_snapshot(&self, day: &SnapshotDay) -> Result<SnapshotRow> {
        let account_id = self.required_account_id(&day.account_id).await?;
        self.snapshot_on_day(account_id, &day.date)
            .await?
            .ok_or_else(|| ApiError::bad_input(SNAPSHOT_NOT_FOUND).into())
    }
}
