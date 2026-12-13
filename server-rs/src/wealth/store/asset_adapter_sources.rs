use anyhow::{Result, ensure};
use sqlx::{Executor, Sqlite, SqlitePool};

use crate::{
    database::queries,
    wealth::{AdapterSource, Asset, AssetRecord},
};

use super::assets::assets_by_ids;

pub async fn asset_by_adapter_source(pool: &SqlitePool, source: &AdapterSource) -> Result<Option<Asset>> {
    asset_record_by_adapter_source(pool, source)
        .await
        .map(|maybe_record| maybe_record.map(|record| record.asset))
}

pub async fn register_asset_adapter_source(pool: &SqlitePool, asset_id: i64, source: &AdapterSource) -> Result<()> {
    let adapter = source.adapter.to_string();
    queries::insert_asset_adapter_source(
        pool,
        queries::InsertAssetAdapterSourceParams {
            asset_id,
            source_adapter: &adapter,
            source_id: &source.source_id,
        },
    )
    .await
    .map_err(Into::into)
}

pub async fn asset_record_by_adapter_source(pool: &SqlitePool, source: &AdapterSource) -> Result<Option<AssetRecord>> {
    let adapter = source.adapter.to_string();
    let maybe_row = queries::asset_adapter_source_asset_id_opt(
        pool,
        queries::AssetAdapterSourceAssetIdParams {
            source_adapter: &adapter,
            source_id: &source.source_id,
        },
    )
    .await?;
    match maybe_row {
        Some(row) => asset_record(pool, row.asset_id).await,
        None => Ok(None),
    }
}

/// The one crypto asset standing for the Coinbase currency `code`; none when no asset or several qualify.
pub async fn sole_crypto_asset_candidate(pool: &SqlitePool, code: &str) -> Result<Option<AssetRecord>> {
    let code = code.to_lowercase();
    let code_usd = format!("{code}-usd");
    let rows = queries::crypto_asset_candidates(
        pool,
        queries::CryptoAssetCandidatesParams {
            code: &code,
            code_usd: Some(&code_usd),
        },
    )
    .await?;
    match rows.as_slice() {
        [row] => asset_record(pool, row.id).await,
        _ => Ok(None),
    }
}

async fn asset_record(pool: &SqlitePool, id: i64) -> Result<Option<AssetRecord>> {
    assets_by_ids(pool, &[id]).await.map(|mut records| records.remove(&id))
}

pub async fn validate_asset_merge(
    executor: impl Executor<'_, Database = Sqlite>,
    duplicate_asset_id: i64,
    target_asset_id: i64,
) -> Result<()> {
    ensure!(duplicate_asset_id != target_asset_id, "asset IDs must differ");
    let collision = queries::asset_merge_collision_exists(
        executor,
        queries::AssetMergeCollisionExistsParams {
            duplicate_asset_id,
            target_asset_id,
        },
    )
    .await?
    .has_collision;
    ensure!(
        !collision,
        "cannot merge assets {duplicate_asset_id} and {target_asset_id} because a snapshot or account/date holds both"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::{asset_by_adapter_source, validate_asset_merge};
    use crate::{
        database::dbtest,
        wealth::{AdapterSource, SyncerId},
    };

    #[tokio::test]
    async fn finds_adapter_assets_and_rejects_self_merges() -> Result<()> {
        let pool = dbtest::open().await?;
        let asset_id = sqlx::query_scalar::<_, i64>(
            "INSERT INTO assets (asset_type, identifier, classifier) VALUES ('CRYPTO', 'ETH', 'CRYPTOCURRENCY') RETURNING id",
        )
        .fetch_one(&pool)
        .await?;
        sqlx::query(
            "INSERT INTO asset_adapter_sources (asset_id, source_adapter, source_id) VALUES (?, 'debank', '0xeth')",
        )
        .bind(asset_id)
        .execute(&pool)
        .await?;
        let source = AdapterSource {
            adapter: SyncerId::Debank,
            source_id: "0xeth".to_owned(),
        };

        assert_eq!(
            asset_by_adapter_source(&pool, &source).await?.map(|asset| asset.id),
            Some(asset_id)
        );
        assert!(
            asset_by_adapter_source(
                &pool,
                &AdapterSource {
                    source_id: "missing".to_owned(),
                    ..source
                }
            )
            .await?
            .is_none()
        );
        assert_eq!(
            validate_asset_merge(&pool, asset_id, asset_id)
                .await
                .unwrap_err()
                .to_string(),
            "asset IDs must differ"
        );
        validate_asset_merge(&pool, asset_id, asset_id + 1).await?;
        Ok(())
    }
}
