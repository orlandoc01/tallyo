use anyhow::Result;
use async_graphql::ID;

use super::{
    Resolver,
    ids::{local_id, validate_id, validate_ids, validate_optional_id},
};
use crate::{
    ids::{Date, GlobalIdType},
    schema::{
        AccountSnapshot, AccountSnapshotConnection, AccountSnapshotInput, AccountSnapshotsInput, BalanceReviewAction,
        BalanceSnapshotReviewList, ChangeAccountSnapshotInput, ChangeAccountSnapshotPayload, ResolveBalanceReviewInput,
        ResolveBalanceReviewPayload, SnapshotHoldingInput,
    },
    wealth::{SnapshotDateRange, SnapshotDay, store},
};

impl Resolver {
    pub async fn balance_snapshot_reviews(&self) -> Result<BalanceSnapshotReviewList> {
        Ok(BalanceSnapshotReviewList {
            items: store::in_review_balance_reviews(&self.pool).await?,
        })
    }

    pub async fn resolve_balance_review(
        &self,
        input: ResolveBalanceReviewInput,
    ) -> Result<ResolveBalanceReviewPayload> {
        let review_id = local_id(&input.id, GlobalIdType::BalanceSnapshotReview)?;
        match input.action {
            BalanceReviewAction::ApproveChanges => store::approve_balance_review(&self.pool, review_id).await?,
            BalanceReviewAction::UseProvider => store::use_provider_balance_review(&self.pool, review_id).await?,
        }
        Ok(ResolveBalanceReviewPayload { success: true })
    }

    pub async fn account_snapshot(&self, input: AccountSnapshotInput) -> Result<Option<AccountSnapshot>> {
        validate_optional_id(input.snapshot_id.as_ref(), GlobalIdType::AccountSnapshot)?;
        validate_optional_id(input.account_id.as_ref(), GlobalIdType::Account)?;
        self.wealth.account_snapshot(input).await
    }

    pub async fn account_snapshots(&self, input: AccountSnapshotsInput) -> Result<AccountSnapshotConnection> {
        validate_id(&input.account_id, GlobalIdType::Account)?;
        self.wealth.account_snapshots(input).await
    }

    pub async fn change_account_snapshot(
        &self,
        input: ChangeAccountSnapshotInput,
    ) -> Result<ChangeAccountSnapshotPayload> {
        validate_id(&input.snapshot_id, GlobalIdType::AccountSnapshot)?;
        for holding in &input.holdings {
            validate_id(&holding.asset_id, GlobalIdType::Asset)?;
        }
        let changed = self.wealth.change_account_snapshot(input).await?;
        Ok(ChangeAccountSnapshotPayload {
            snapshot: changed.snapshot,
            account: changed.account,
        })
    }

    pub async fn account_snapshots_in_range(
        &self,
        input: AccountSnapshotsInput,
        range: SnapshotDateRange,
    ) -> Result<AccountSnapshotConnection> {
        validate_id(&input.account_id, GlobalIdType::Account)?;
        self.wealth.account_snapshots_in_range(input, range).await
    }

    pub async fn upsert_snapshot_holdings(
        &self,
        day: &SnapshotDay,
        holdings: Vec<SnapshotHoldingInput>,
    ) -> Result<AccountSnapshot> {
        validate_id(&day.account_id, GlobalIdType::Account)?;
        for holding in &holdings {
            validate_id(&holding.asset_id, GlobalIdType::Asset)?;
        }
        let changed = self.wealth.upsert_snapshot_holdings(day, holdings).await?;
        Ok(changed.snapshot)
    }

    pub async fn remove_snapshot_holdings(&self, day: &SnapshotDay, asset_ids: &[ID]) -> Result<AccountSnapshot> {
        validate_id(&day.account_id, GlobalIdType::Account)?;
        validate_ids(Some(asset_ids), GlobalIdType::Asset)?;
        let changed = self.wealth.remove_snapshot_holdings(day, asset_ids).await?;
        Ok(changed.snapshot)
    }

    pub async fn copy_account_snapshot(&self, from: SnapshotDay, to: Date) -> Result<AccountSnapshot> {
        validate_id(&from.account_id, GlobalIdType::Account)?;
        let changed = self.wealth.copy_account_snapshot(from, to).await?;
        Ok(changed.snapshot)
    }

    pub async fn delete_account_snapshot(&self, day: &SnapshotDay) -> Result<()> {
        validate_id(&day.account_id, GlobalIdType::Account)?;
        self.wealth.delete_account_snapshot(day).await
    }
}
