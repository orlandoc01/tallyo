use anyhow::Result;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use super::{all_scopes, code, global_id, record_batches, request, seed};
use crate::{
    ids::GlobalIdType,
    transactions::store::splits::{
        DELETE_SPLIT_PART, EDIT_SPLIT_ORIGINAL, NOT_SPLIT, SPLIT_PART_TARGET, SPLIT_SUM_MISMATCH, SPLIT_TOO_FEW_PARTS,
        SPLIT_UNCATEGORIZED_PART,
    },
};

const TOTALS: &str = r#"{
    transactionsSummary(filter: {}) { totalAmount }
    spendingByCategory(filter: { datetimeRange: { from: "2026-01-01T00:00:00Z", to: "2026-02-01T00:00:00Z" } }) { totalAmount }
    cashFlow(filter: { datetimeRange: { from: "2026-01-01T00:00:00Z", to: "2026-02-01T00:00:00Z" } }) { periods { summary { income expenses savings } } }
    budgetReport(input: { month: "2026-01" }) { expensesActual incomeActual remainingActual }
}"#;

const SPLIT: &str = r#"mutation($id: ID!, $parts: [SplitPartInput!]!) {
    splitTransaction(input: { id: $id, parts: $parts }) {
        transaction { id amount splitParent { id } splitParts { id amount isReviewed isSplitRemainder category { name } splitParent { id } } }
    }
}"#;

async fn category(pool: &SqlitePool, name: &str) -> Result<async_graphql::ID> {
    let id = sqlx::query_scalar::<_, i64>("SELECT id FROM categories WHERE name = ?")
        .bind(name)
        .fetch_one(pool)
        .await?;
    Ok(global_id(GlobalIdType::Category, id))
}

#[tokio::test]
async fn splitting_keeps_totals_and_links_parts_to_their_original() -> Result<()> {
    let fixture = seed().await?;
    let id = global_id(GlobalIdType::Transaction, fixture.tagged_transaction_id);
    let groceries = category(&fixture.pool, "Groceries").await?;
    let gas = category(&fixture.pool, "Gas").await?;
    let (before, errors) = fixture.execute(TOTALS, all_scopes()).await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(before["transactionsSummary"]["totalAmount"], 2.5);
    assert_eq!(before["budgetReport"]["expensesActual"], 2.5);

    let (data, errors) = fixture
        .execute_with(
            SPLIT,
            all_scopes(),
            json!({"id": id, "parts": [
                {"amount": 1.5, "categoryId": groceries},
                {"amount": 1.0, "categoryId": gas, "notes": null},
            ]}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    let original = &data["splitTransaction"]["transaction"];
    assert_eq!((&original["id"], &original["splitParent"]), (&json!(id), &Value::Null));
    let parts = original["splitParts"].as_array().unwrap();
    assert_eq!(
        parts
            .iter()
            .map(|part| json!([
                part["amount"],
                part["category"]["name"],
                part["isReviewed"],
                part["isSplitRemainder"],
                part["splitParent"]["id"]
            ]))
            .collect::<Vec<_>>(),
        [
            json!([1.5, "Groceries", true, false, id]),
            json!([1, "Gas", true, false, id])
        ]
    );
    let part_ids = parts.iter().map(|part| part["id"].clone()).collect::<Vec<_>>();

    let (after, errors) = fixture.execute(TOTALS, all_scopes()).await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(after, before);

    let query = "{ transactions(input: { first: 10 }) { totalCount edges { node { id splitParent { id } splitParts { id } } } } }";
    let (response, mut batches) = record_batches(fixture.schema().execute(request(query, all_scopes()))).await;
    assert!(response.errors.is_empty(), "{:?}", response.errors);
    let data = response.data.into_json()?;
    assert_eq!(data["transactions"]["totalCount"], 2);
    let mut listed = data["transactions"]["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| {
            json!([
                edge["node"]["id"],
                edge["node"]["splitParent"]["id"],
                edge["node"]["splitParts"]
            ])
        })
        .collect::<Vec<_>>();
    listed.sort_by_key(|row| part_ids.iter().position(|part_id| *part_id == row[0]));
    assert_eq!(listed, [json!([part_ids[0], id, []]), json!([part_ids[1], id, []])]);
    batches.sort_unstable();
    assert_eq!(
        batches,
        ["SplitParentKey", "SplitPartsKey"],
        "one batch per loader key type"
    );

    let (data, errors) = fixture
        .execute_with(
            "query($part: ID!, $original: ID!) {
                node(id: $part) { ... on Transaction { splitParent { id } } }
                transaction(id: $original) { splitParts { id } }
            }",
            all_scopes(),
            json!({"part": part_ids[1], "original": id}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(data["node"]["splitParent"]["id"], json!(id));
    assert_eq!(
        data["transaction"]["splitParts"],
        json!([{"id": part_ids[0]}, {"id": part_ids[1]}])
    );

    let (data, errors) = fixture
        .execute_with(
            SPLIT,
            all_scopes(),
            json!({"id": id, "parts": [
                {"id": part_ids[1], "amount": 0.5, "categoryId": gas},
                {"amount": 2.0, "categoryId": groceries},
            ]}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    let edited = data["splitTransaction"]["transaction"]["splitParts"]
        .as_array()
        .unwrap();
    assert_eq!(
        edited.iter().map(|part| part["amount"].clone()).collect::<Vec<_>>(),
        [json!(0.5), json!(2)]
    );
    assert_eq!(edited[0]["id"], part_ids[1]);
    Ok(())
}

#[tokio::test]
async fn split_mutations_reject_bad_targets_and_unsplit_restores_the_original() -> Result<()> {
    let fixture = seed().await?;
    let id = global_id(GlobalIdType::Transaction, fixture.tagged_transaction_id);
    let groceries = category(&fixture.pool, "Groceries").await?;
    let unsplit =
        "mutation($id: ID!) { unsplitTransaction(id: $id) { transaction { id isReviewed splitParts { id } } } }";
    let part = |amount: f64| json!({"amount": amount, "categoryId": groceries});

    for (query, variables, message) in [
        (SPLIT, json!({"id": id, "parts": [part(2.5)]}), SPLIT_TOO_FEW_PARTS),
        (
            SPLIT,
            json!({"id": id, "parts": [part(1.0), part(1.0)]}),
            SPLIT_SUM_MISMATCH,
        ),
        (
            SPLIT,
            json!({"id": id, "parts": [part(1.0), {"amount": 1.5, "categoryId": global_id(GlobalIdType::Category, 0)}]}),
            SPLIT_UNCATEGORIZED_PART,
        ),
        (unsplit, json!({"id": id}), NOT_SPLIT),
    ] {
        let (_, errors) = fixture.execute_with(query, all_scopes(), variables).await?;
        assert_eq!(errors.len(), 1, "{message}: {errors:?}");
        assert_eq!(errors[0].message, message);
        assert_eq!(code(&errors[0]), "BAD_USER_INPUT", "{message}");
    }

    let (data, errors) = fixture
        .execute_with(SPLIT, all_scopes(), json!({"id": id, "parts": [part(1.0), part(1.5)]}))
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    let part_id = data["splitTransaction"]["transaction"]["splitParts"][0]["id"].clone();
    for (query, variables, message) in [
        (
            SPLIT,
            json!({"id": part_id, "parts": [part(0.5), part(0.5)]}),
            SPLIT_PART_TARGET,
        ),
        (unsplit, json!({"id": part_id}), NOT_SPLIT),
        (
            "mutation($id: ID!) { deleteTransaction(id: $id) { success } }",
            json!({"id": part_id}),
            DELETE_SPLIT_PART,
        ),
        (
            "mutation($id: ID!) { updateTransaction(input: { id: $id, updates: { notes: \"note\" } }) { transaction { id } } }",
            json!({"id": id}),
            EDIT_SPLIT_ORIGINAL,
        ),
    ] {
        let (_, errors) = fixture.execute_with(query, all_scopes(), variables).await?;
        assert_eq!(errors.len(), 1, "{message}: {errors:?}");
        assert_eq!(errors[0].message, message);
        assert_eq!(code(&errors[0]), "BAD_USER_INPUT", "{message}");
    }

    let (data, errors) = fixture.execute_with(unsplit, all_scopes(), json!({"id": id})).await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        data["unsplitTransaction"]["transaction"],
        json!({"id": id, "isReviewed": false, "splitParts": []})
    );
    Ok(())
}
