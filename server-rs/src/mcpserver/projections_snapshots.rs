use serde::Serialize;

use super::projections_transactions::LeanPageInfo;
use crate::{
    auth::{Identity, Scope},
    ids::Date,
    money::Cents,
    schema::{AccountSnapshot, AccountSnapshotConnection, Holding},
};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanSnapshotHolding {
    pub(super) asset_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) name: Option<String>,
    pub(super) identifier: String,
    pub(super) quantity: Option<f64>,
    #[serde(rename = "valueUSD")]
    pub(super) value_usd: Cents,
    pub(super) manual: bool,
}

fn map_snapshot_holding(holding: Holding) -> LeanSnapshotHolding {
    LeanSnapshotHolding {
        asset_id: holding.asset_id.to_string(),
        name: holding.asset.name,
        identifier: holding.asset.identifier,
        quantity: holding.quantity,
        value_usd: holding.value_usd,
        manual: holding.manual,
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanSnapshot {
    pub(super) date: Date,
    #[serde(rename = "balanceUSD")]
    pub(super) balance_usd: Cents,
    pub(super) flagged: bool,
    // Omitted (not empty) without read:holdings: an empty list would read as "no holdings that day".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) holdings: Option<Vec<LeanSnapshotHolding>>,
}

pub(super) fn map_snapshot(identity: &Identity, snapshot: AccountSnapshot) -> LeanSnapshot {
    LeanSnapshot {
        date: snapshot.date,
        balance_usd: snapshot.balance_usd,
        flagged: snapshot.flagged,
        holdings: snapshot
            .holdings
            .filter(|_| identity.has_scope(Scope::ReadHoldings))
            .map(|holdings| holdings.into_iter().map(map_snapshot_holding).collect()),
    }
}

#[derive(Debug, PartialEq, Serialize)]
pub(super) struct LeanSnapshotPayload {
    pub(super) snapshot: LeanSnapshot,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanSnapshotConnection {
    pub(super) items: Vec<LeanSnapshot>,
    pub(super) page_info: LeanPageInfo,
    pub(super) total_count: i32,
}

pub(super) fn map_snapshot_connection(
    identity: &Identity,
    connection: AccountSnapshotConnection,
) -> LeanSnapshotConnection {
    LeanSnapshotConnection {
        items: connection
            .edges
            .into_iter()
            .map(|edge| map_snapshot(identity, edge.node))
            .collect(),
        page_info: connection.page_info.into(),
        total_count: connection.total_count,
    }
}
