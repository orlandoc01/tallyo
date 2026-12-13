use anyhow::Result;
use async_graphql::ID;

use super::*;
use crate::{
    ids::{GlobalId, GlobalIdType},
    money::Cents,
    schema::{CategoryKind, TransactionUpdates},
    testutil::transactions::{account, category, transaction},
};

fn id(typ: GlobalIdType, value: i64) -> ID {
    ID::from(GlobalId::new(typ, value).encoded_string())
}

#[tokio::test]
async fn manages_rules_filters_relations_and_retroactive_updates() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let account_id = account(&pool, "rule-account").await?;
    let category = category(&pool, "Coffee", CategoryKind::Expense).await?;
    let tag = super::super::create_tag(&pool, "Morning", "#AABBCC").await?;
    let transaction_id = transaction(
        &pool,
        "coffee purchase",
        account_id,
        0,
        Cents(250),
        "2026-01-01T12:00:00Z".parse()?,
    )
    .await?;
    let (rule, updated) = create_rule(
        &pool,
        CreateRuleInput {
            merchant_pattern: Some("coffee".into()),
            original_pattern: None,
            changes: TransactionUpdates {
                merchant_name: Some("Cafe".into()),
                notes: None,
                is_recurring: Some(true),
                is_hidden: Some(false),
                category_id: Some(id(GlobalIdType::Category, category.id)),
                tag_ids: Some(vec![id(GlobalIdType::Tag, tag.id)]),
            },
            account_ids: Some(vec![id(GlobalIdType::Account, account_id)]),
            amount_min: Some(Cents(250)),
            amount_max: Some(Cents(250)),
            priority: Some(4),
            apply_retroactively: Some(true),
            split: None,
        },
    )
    .await?;
    assert_eq!(updated, 1);
    let tags = super::super::tags_by_rule_ids(&pool, &[rule.id]).await?;
    let accounts = crate::accounts::store::accounts_by_rule_ids(&pool, &[rule.id]).await?;
    assert_eq!(
        (
            rule.category.as_ref().map(|item| item.id),
            tags[&rule.id][0].id,
            accounts[&rule.id][0].id
        ),
        (Some(category.id), tag.id, account_id)
    );
    assert_eq!(
        super::super::transaction_by_id(&pool, transaction_id)
            .await?
            .unwrap()
            .merchant_name,
        Some("Cafe".into())
    );
    assert_eq!(
        rules(
            &pool,
            Some(&RulesInput {
                merchant_pattern: Some(" COFFEE ".into()),
                original_pattern: None,
                account_ids: Some(vec![id(GlobalIdType::Account, account_id)]),
                amount_min: Some(Cents(250)),
                amount_max: Some(Cents(250)),
                search: None,
            }),
        )
        .await?
        .len(),
        1
    );
    assert_eq!(
        rules(
            &pool,
            Some(&RulesInput {
                merchant_pattern: None,
                original_pattern: None,
                account_ids: None,
                amount_min: None,
                amount_max: None,
                search: Some("cof".into()),
            }),
        )
        .await?
        .len(),
        1
    );
    assert!(
        rules(
            &pool,
            Some(&RulesInput {
                merchant_pattern: None,
                original_pattern: None,
                account_ids: None,
                amount_min: None,
                amount_max: None,
                search: Some("zzz".into()),
            }),
        )
        .await?
        .is_empty()
    );
    assert_eq!(rule_by_id(&pool, 999).await?, None);

    let (updated_rule, retroactive) = update_rule(
        &pool,
        UpdateRuleInput {
            id: id(GlobalIdType::Rule, rule.id),
            merchant_pattern: Some("coffee".into()),
            original_pattern: Some("receipt".into()),
            changes: TransactionUpdates {
                merchant_name: None,
                notes: None,
                is_recurring: None,
                is_hidden: None,
                category_id: Some(id(GlobalIdType::Category, category.id)),
                tag_ids: Some(Vec::new()),
            },
            account_ids: Some(vec![id(GlobalIdType::Account, account_id)]),
            amount_min: None,
            amount_max: None,
            priority: Some(5),
            apply_retroactively: Some(false),
            split: None,
        },
    )
    .await?;
    assert_eq!(retroactive, 0);
    assert_eq!(updated_rule.priority, 5);
    assert!(super::super::tags_by_rule_ids(&pool, &[rule.id]).await?.is_empty());
    assert!(delete_rule(&pool, rule.id).await?);
    assert!(!delete_rule(&pool, rule.id).await?);
    Ok(())
}

#[tokio::test]
async fn retroactive_pass_ignores_pattern_case() -> Result<()> {
    let pool = crate::database::dbtest::open().await?;
    let account_id = account(&pool, "rule-account").await?;
    let transaction_id = transaction(
        &pool,
        "COFFEE purchase",
        account_id,
        0,
        Cents(250),
        "2026-01-01T12:00:00Z".parse()?,
    )
    .await?;
    let (_, updated) = create_rule(
        &pool,
        CreateRuleInput {
            merchant_pattern: Some("CoFfEe".into()),
            original_pattern: None,
            changes: TransactionUpdates {
                merchant_name: Some("Cafe".into()),
                notes: None,
                is_recurring: None,
                is_hidden: None,
                category_id: None,
                tag_ids: None,
            },
            account_ids: None,
            amount_min: None,
            amount_max: None,
            priority: None,
            apply_retroactively: Some(true),
            split: None,
        },
    )
    .await?;
    assert_eq!(updated, 1);
    assert_eq!(
        super::super::transaction_by_id(&pool, transaction_id)
            .await?
            .unwrap()
            .merchant_name,
        Some("Cafe".into())
    );
    Ok(())
}
