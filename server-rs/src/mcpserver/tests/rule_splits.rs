use anyhow::Result;
use serde_json::json;

use super::{api_error, global_id, server};
use crate::{ids::GlobalIdType, transactions::store::rule_split::RULE_SPLIT_RETROACTIVE};

#[tokio::test]
async fn create_rule_takes_a_split_template_and_list_rules_returns_it() -> Result<()> {
    let (pool, server) = server().await?;
    let category = |name: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>("SELECT id FROM categories WHERE name = ?")
                .bind(name)
                .fetch_one(&pool)
                .await
                .map(|id| global_id(GlobalIdType::Category, id))
        }
    };
    let (groceries, gas) = (category("Groceries").await?, category("Gas").await?);
    let split = json!([
        {"allocation": "PERCENT", "percent": 45, "categoryId": groceries, "merchantName": "Store"},
        {"allocation": "FIXED", "amount": 2.5, "categoryId": gas},
        {"allocation": "REMAINDER", "categoryId": gas},
    ]);
    let created = server
        .create_rule(serde_json::from_value(
            json!({"merchantPattern": "store", "changes": {}, "split": split}),
        )?)
        .await?;
    let expected = json!([
        {"allocation": "PERCENT", "percent": 45.0, "categoryId": groceries, "categoryName": "Groceries", "merchantName": "Store", "isHidden": false},
        {"allocation": "FIXED", "amount": 2.5, "categoryId": gas, "categoryName": "Gas", "isHidden": false},
        {"allocation": "REMAINDER", "categoryId": gas, "categoryName": "Gas", "isHidden": false},
    ]);
    assert_eq!(serde_json::to_value(&created.value.rule)?["split"], expected);
    let listed = server.list_rules(serde_json::from_value(json!({}))?).await?;
    let listed = serde_json::to_value(&listed.value.items)?;
    assert_eq!(listed[0]["split"], expected);
    assert!(listed[0].get("categoryId").is_none());

    let error = server
        .create_rule(serde_json::from_value(
            json!({"merchantPattern": "store", "changes": {}, "applyRetroactively": true, "split": split}),
        )?)
        .await
        .unwrap_err();
    assert_eq!(api_error(&error).message, RULE_SPLIT_RETROACTIVE);
    Ok(())
}
