mod allocation;
mod import;
mod storage;
mod sync;
mod sync_category;
mod sync_guards;
mod sync_rules;
mod sync_unsplit;
mod validation;

use anyhow::Result;
use sqlx::SqlitePool;

use super::{super::*, *};
use crate::{
    ids::GlobalIdType,
    schema::{CategoryKind, CreateRuleInput, RuleSplitLine, TransactionUpdates, UpdateRuleInput},
    testutil::transactions::{account, category, gid, part, seeded_pfc2, synced, updates},
    transactions::{Rule, Transaction},
};

struct World {
    pool: SqlitePool,
    food: i64,
    coffee: i64,
}

async fn world() -> Result<World> {
    let pool = crate::database::dbtest::open().await?;
    account(&pool, "split-account").await?;
    let food = category(&pool, "Food", CategoryKind::Expense).await?.id;
    let coffee = category(&pool, "Coffee", CategoryKind::Expense).await?.id;
    Ok(World { pool, food, coffee })
}

impl World {
    async fn rule(&self, split: Vec<RuleSplitLineInput>) -> Result<Rule> {
        Ok(create_rule(&self.pool, rule_input(split)).await?.0)
    }

    async fn template(&self, rule_id: i64) -> Result<Vec<RuleSplitLine>> {
        Ok(rule_splits_by_rule_ids(&self.pool, &[rule_id])
            .await?
            .remove(&rule_id)
            .unwrap_or_default())
    }

    async fn parts(&self, original_id: i64) -> Result<Vec<Transaction>> {
        Ok(split_parts_by_original_ids(&self.pool, &[original_id])
            .await?
            .remove(&original_id)
            .unwrap_or_default())
    }
}

fn line(allocation: RuleSplitAllocation, category_id: i64) -> RuleSplitLineInput {
    RuleSplitLineInput {
        allocation,
        amount: None,
        percent: None,
        category_id: gid(GlobalIdType::Category, category_id),
        merchant_name: None,
        notes: None,
        tag_ids: None,
        is_hidden: None,
    }
}

fn fixed(amount: i64, category_id: i64) -> RuleSplitLineInput {
    RuleSplitLineInput {
        amount: Some(Cents(amount)),
        ..line(RuleSplitAllocation::Fixed, category_id)
    }
}

fn percent(percent: f64, category_id: i64) -> RuleSplitLineInput {
    RuleSplitLineInput {
        percent: Some(percent),
        ..line(RuleSplitAllocation::Percent, category_id)
    }
}

fn rest(category_id: i64) -> RuleSplitLineInput {
    line(RuleSplitAllocation::Remainder, category_id)
}

fn rule_input(split: Vec<RuleSplitLineInput>) -> CreateRuleInput {
    CreateRuleInput {
        merchant_pattern: Some("grocery".into()),
        original_pattern: None,
        changes: updates(),
        account_ids: None,
        amount_min: None,
        amount_max: None,
        priority: None,
        apply_retroactively: None,
        split: Some(split),
    }
}

fn rule_update(rule_id: i64, changes: TransactionUpdates, split: Option<Vec<RuleSplitLineInput>>) -> UpdateRuleInput {
    UpdateRuleInput {
        id: gid(GlobalIdType::Rule, rule_id),
        merchant_pattern: Some("grocery".into()),
        original_pattern: None,
        changes,
        account_ids: None,
        amount_min: None,
        amount_max: None,
        priority: None,
        apply_retroactively: None,
        split,
    }
}
