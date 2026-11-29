use anyhow::{Result, ensure};
use async_graphql::ID;
use schemars::JsonSchema;
use serde::Deserialize;

use super::{
    Server,
    projections_snapshots::{LeanSnapshotConnection, LeanSnapshotPayload, map_snapshot, map_snapshot_connection},
    tools::{CONFIRM_REQUIRED, Output, Success, dollars},
};
use crate::{
    apierror::ApiError,
    auth::Identity,
    ids::{Date, GlobalId},
    schema::{AccountSnapshot, AccountSnapshotsInput, SnapshotHoldingInput},
    wealth::{SnapshotDateRange, SnapshotDay},
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ListSnapshotsInput {
    #[schemars(with = "GlobalId")]
    pub(super) account_id: ID,
    pub(super) start_date: Option<Date>,
    pub(super) end_date: Option<Date>,
    pub(super) first: Option<i32>,
    pub(super) after: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct UpdateSnapshotHoldingsInput {
    #[schemars(with = "GlobalId")]
    pub(super) account_id: ID,
    pub(super) date: Date,
    pub(super) holdings: Vec<SnapshotHoldingInput>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DeleteSnapshotHoldingsInput {
    #[schemars(with = "GlobalId")]
    pub(super) account_id: ID,
    pub(super) date: Date,
    #[schemars(with = "Vec<GlobalId>")]
    pub(super) asset_ids: Vec<ID>,
    pub(super) confirm: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CopySnapshotInput {
    #[schemars(with = "GlobalId")]
    pub(super) account_id: ID,
    pub(super) from_date: Date,
    pub(super) to_date: Date,
    pub(super) confirm: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DeleteSnapshotInput {
    #[schemars(with = "GlobalId")]
    pub(super) account_id: ID,
    pub(super) date: Date,
    pub(super) confirm: bool,
}

fn snapshot_output(identity: &Identity, verb: &str, snapshot: AccountSnapshot) -> Output<LeanSnapshotPayload> {
    Output {
        summary: format!(
            "{verb} snapshot for {}; balance is now ${}.",
            snapshot.date.as_str(),
            dollars(snapshot.balance_usd)
        ),
        value: LeanSnapshotPayload {
            snapshot: map_snapshot(identity, snapshot),
        },
    }
}

impl Server {
    pub(super) async fn list_snapshots(
        &self,
        identity: &Identity,
        input: ListSnapshotsInput,
    ) -> Result<Output<LeanSnapshotConnection>> {
        let connection = self
            .resolver
            .account_snapshots_in_range(
                AccountSnapshotsInput {
                    account_id: input.account_id,
                    first: input.first,
                    after: input.after,
                },
                SnapshotDateRange {
                    start: input.start_date,
                    end: input.end_date,
                },
            )
            .await?;
        Ok(Output {
            summary: format!(
                "Fetched {} snapshots ({} total).",
                connection.edges.len(),
                connection.total_count
            ),
            value: map_snapshot_connection(identity, connection),
        })
    }

    pub(super) async fn update_snapshot_holdings(
        &self,
        identity: &Identity,
        input: UpdateSnapshotHoldingsInput,
    ) -> Result<Output<LeanSnapshotPayload>> {
        let snapshot = self
            .resolver
            .upsert_snapshot_holdings(
                &SnapshotDay {
                    account_id: input.account_id,
                    date: input.date,
                },
                input.holdings,
            )
            .await?;
        Ok(snapshot_output(identity, "Updated", snapshot))
    }

    pub(super) async fn delete_snapshot_holdings(
        &self,
        identity: &Identity,
        input: DeleteSnapshotHoldingsInput,
    ) -> Result<Output<LeanSnapshotPayload>> {
        ensure!(input.confirm, ApiError::bad_input(CONFIRM_REQUIRED));
        let snapshot = self
            .resolver
            .remove_snapshot_holdings(
                &SnapshotDay {
                    account_id: input.account_id,
                    date: input.date,
                },
                &input.asset_ids,
            )
            .await?;
        Ok(snapshot_output(identity, "Removed holdings from", snapshot))
    }

    pub(super) async fn copy_snapshot(
        &self,
        identity: &Identity,
        input: CopySnapshotInput,
    ) -> Result<Output<LeanSnapshotPayload>> {
        ensure!(input.confirm, ApiError::bad_input(CONFIRM_REQUIRED));
        let summary_verb = format!("Copied {} onto", input.from_date.as_str());
        let snapshot = self
            .resolver
            .copy_account_snapshot(
                SnapshotDay {
                    account_id: input.account_id,
                    date: input.from_date,
                },
                input.to_date,
            )
            .await?;
        Ok(snapshot_output(identity, &summary_verb, snapshot))
    }

    pub(super) async fn delete_snapshot(&self, input: DeleteSnapshotInput) -> Result<Output<Success>> {
        ensure!(input.confirm, ApiError::bad_input(CONFIRM_REQUIRED));
        let summary = format!("Deleted snapshot for {}.", input.date.as_str());
        self.resolver
            .delete_account_snapshot(&SnapshotDay {
                account_id: input.account_id,
                date: input.date,
            })
            .await?;
        Ok(Output {
            summary,
            value: Success { success: true },
        })
    }
}
