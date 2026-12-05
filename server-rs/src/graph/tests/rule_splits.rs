use anyhow::Result;
use serde_json::{Value, json};

use super::{Fixture, all_scopes, code, global_id, record_batches, request, seed};
use crate::{
    ids::GlobalIdType,
    transactions::store::rule_split::{
        RULE_SPLIT_PERCENT, RULE_SPLIT_PERCENT_TOTAL, RULE_SPLIT_REMAINDER, RULE_SPLIT_RETROACTIVE,
        RULE_SPLIT_WITH_CATEGORY,
    },
};

const RULE: &str = "rule { id category { name } tags { name } split { allocation amount percent merchantName notes isHidden category { name } tags { name } } }";

async fn category(fixture: &Fixture, name: &str) -> Result<async_graphql::ID> {
    let id = sqlx::query_scalar::<_, i64>("SELECT id FROM categories WHERE name = ?")
        .bind(name)
        .fetch_one(&fixture.pool)
        .await?;
    Ok(global_id(GlobalIdType::Category, id))
}

async fn save(fixture: &Fixture, mutation: &str, input: Value) -> Result<(Value, Vec<async_graphql::ServerError>)> {
    let (data, errors) = fixture
        .execute_with(
            &format!("mutation($input: {mutation}Input!) {{ saved: {mutation}(input: $input) {{ retroactivelyUpdated {RULE} }} }}")
                .replace("createRuleInput", "CreateRuleInput")
                .replace("updateRuleInput", "UpdateRuleInput"),
            all_scopes(),
            json!({ "input": input }),
        )
        .await?;
    Ok((data["saved"].clone(), errors))
}

#[tokio::test]
async fn a_split_rule_is_created_read_back_and_replaced() -> Result<()> {
    let fixture = seed().await?;
    let groceries = category(&fixture, "Groceries").await?;
    let gas = category(&fixture, "Gas").await?;
    let tag = global_id(GlobalIdType::Tag, fixture.tag_id);
    let (created, errors) = save(
        &fixture,
        "createRule",
        json!({
            "merchantPattern": "store",
            "changes": {},
            "applyRetroactively": false,
            "split": [
                {"allocation": "PERCENT", "percent": 12.346, "categoryId": groceries, "merchantName": "Store", "notes": "weekly", "tagIds": [tag], "isHidden": true},
                {"allocation": "FIXED", "amount": -2.5, "categoryId": gas},
                {"allocation": "REMAINDER", "categoryId": gas, "merchantName": null, "tagIds": []},
            ],
        }),
    )
    .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(created["retroactivelyUpdated"], 0);
    assert_eq!(created["rule"]["category"], Value::Null);
    assert_eq!(created["rule"]["tags"], json!([]));
    assert_eq!(
        created["rule"]["split"],
        json!([
            {"allocation": "PERCENT", "amount": null, "percent": 12.35, "merchantName": "Store", "notes": "weekly", "isHidden": true, "category": {"name": "Groceries"}, "tags": [{"name": "Household"}]},
            {"allocation": "FIXED", "amount": -2.5, "percent": null, "merchantName": null, "notes": null, "isHidden": false, "category": {"name": "Gas"}, "tags": []},
            {"allocation": "REMAINDER", "amount": null, "percent": null, "merchantName": null, "notes": null, "isHidden": false, "category": {"name": "Gas"}, "tags": []},
        ])
    );

    let id = created["rule"]["id"].clone();
    let (replaced, errors) = save(
        &fixture,
        "updateRule",
        json!({
            "id": id,
            "merchantPattern": "store",
            "changes": {},
            "split": [
                {"allocation": "FIXED", "amount": 3, "categoryId": gas},
                {"allocation": "REMAINDER", "categoryId": groceries},
            ],
        }),
    )
    .await?;
    assert!(errors.is_empty(), "{errors:?}");
    let allocations = |rule: &Value| {
        rule["rule"]["split"]
            .as_array()
            .map(|lines| lines.iter().map(|line| line["allocation"].clone()).collect::<Vec<_>>())
    };
    assert_eq!(allocations(&replaced), Some(vec![json!("FIXED"), json!("REMAINDER")]));

    for split in [json!(null), json!([])] {
        let (cleared, errors) = save(
            &fixture,
            "updateRule",
            json!({"id": id, "merchantPattern": "store", "changes": {"categoryId": gas}, "split": split}),
        )
        .await?;
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(cleared["rule"]["split"], Value::Null);
        assert_eq!(cleared["rule"]["category"]["name"], "Gas");
    }
    Ok(())
}

#[tokio::test]
async fn invalid_split_rules_are_rejected_as_bad_input_and_change_nothing() -> Result<()> {
    let fixture = seed().await?;
    let groceries = category(&fixture, "Groceries").await?;
    let gas = category(&fixture, "Gas").await?;
    let split = json!([
        {"allocation": "PERCENT", "percent": 40, "categoryId": groceries},
        {"allocation": "REMAINDER", "categoryId": gas},
    ]);
    let wrong_type = global_id(GlobalIdType::Tag, fixture.tag_id);
    let cases = [
        (
            json!({"merchantPattern": "coffee", "changes": {}, "applyRetroactively": true, "split": split}),
            RULE_SPLIT_RETROACTIVE.to_owned(),
        ),
        (
            json!({"merchantPattern": "coffee", "changes": {"categoryId": gas}, "split": split}),
            RULE_SPLIT_WITH_CATEGORY.to_owned(),
        ),
        (
            json!({"merchantPattern": "coffee", "changes": {}, "split": [split[1], split[0]]}),
            RULE_SPLIT_REMAINDER.to_owned(),
        ),
        (
            json!({"merchantPattern": "coffee", "changes": {}, "split": [
                {"allocation": "PERCENT", "percent": 100, "categoryId": groceries},
                {"allocation": "REMAINDER", "categoryId": gas},
            ]}),
            RULE_SPLIT_PERCENT.to_owned(),
        ),
        (
            json!({"merchantPattern": "coffee", "changes": {}, "split": [split[0], split[0], split[0], split[1]]}),
            RULE_SPLIT_PERCENT_TOTAL.to_owned(),
        ),
        (
            json!({"merchantPattern": "coffee", "changes": {}, "split": [
                {"allocation": "PERCENT", "percent": 40, "categoryId": wrong_type},
                {"allocation": "REMAINDER", "categoryId": gas},
            ]}),
            "wrong global id type \"Tag\", expected \"Category\"".to_owned(),
        ),
    ];
    for (input, message) in cases {
        let (_, errors) = save(&fixture, "createRule", input.clone()).await?;
        assert_eq!(errors.len(), 1, "{input}: {errors:?}");
        assert_eq!(errors[0].message, message, "{input}");
        assert_eq!(code(&errors[0]), "BAD_USER_INPUT", "{input}");
    }
    let (data, errors) = fixture
        .execute(
            "{ rules { items { split { allocation } } } transactions(input: { first: 10 }) { totalCount edges { node { splitParts { id } } } } }",
            all_scopes(),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(data["rules"]["items"], json!([{"split": null}]));
    assert_eq!(
        data["transactions"],
        json!({"totalCount": 1, "edges": [{"node": {"splitParts": []}}]})
    );
    Ok(())
}

#[tokio::test]
async fn a_rule_list_loads_every_template_in_one_batch() -> Result<()> {
    let fixture = seed().await?;
    let groceries = category(&fixture, "Groceries").await?;
    let gas = category(&fixture, "Gas").await?;
    for pattern in ["store", "market"] {
        let (_, errors) = save(
            &fixture,
            "createRule",
            json!({"merchantPattern": pattern, "changes": {}, "split": [
                {"allocation": "PERCENT", "percent": 40, "categoryId": groceries},
                {"allocation": "REMAINDER", "categoryId": gas},
            ]}),
        )
        .await?;
        assert!(errors.is_empty(), "{errors:?}");
    }
    let schema = fixture.schema();
    let (response, batches) = record_batches(schema.execute(request(
        "{ rules { items { split { allocation category { name } } } } }",
        all_scopes(),
    )))
    .await;
    assert!(response.errors.is_empty(), "{:?}", response.errors);
    let items = response.data.into_json()?["rules"]["items"].clone();
    assert_eq!(
        items
            .as_array()
            .unwrap()
            .iter()
            .map(|rule| rule["split"].as_array().map_or(0, Vec::len))
            .collect::<Vec<_>>(),
        [2, 2, 0]
    );
    assert_eq!(batches, ["RuleSplitKey"]);
    Ok(())
}
