use anyhow::{Context, Result};
use chrono::{TimeDelta, Utc};

use super::{
    Resolver,
    ids::{local_id, validate_id, validate_ids, validate_optional_id},
};
use crate::{
    accounts::{Account, store as accounts},
    ids::GlobalIdType,
    schema::{
        CreateRuleInput, CreateRulePayload, DeleteRulePayload, RuleList, RuleMatchInput, RuleMatchPreview,
        RuleSplitLine, RuleSplitLineInput, RulesInput, TransactionUpdates, UpdateRuleInput, UpdateRulePayload,
    },
    transactions::{Rule, Tag, store as transactions},
};

const RULE_MATCH_PREVIEW_WINDOW: TimeDelta = TimeDelta::days(90);

/// Go's hydrated rule shape for callers that bypass the GraphQL loaders (MCP).
#[derive(Clone, Debug, PartialEq)]
pub struct HydratedRule {
    pub rule: Rule,
    pub tags: Vec<Tag>,
    pub accounts: Vec<Account>,
    pub split: Vec<RuleSplitLine>,
}

impl Resolver {
    pub async fn rules(&self, input: Option<RulesInput>) -> Result<RuleList> {
        if let Some(input) = &input {
            validate_ids(input.account_ids.as_deref(), GlobalIdType::Account)?;
        }
        Ok(RuleList {
            items: transactions::rules(&self.pool, input.as_ref()).await?,
        })
    }

    pub async fn rule_match_preview(&self, input: RuleMatchInput) -> Result<RuleMatchPreview> {
        validate_ids(input.account_ids.as_deref(), GlobalIdType::Account)?;
        transactions::rule_match_preview(&self.pool, &input, Utc::now() - RULE_MATCH_PREVIEW_WINDOW).await
    }

    pub async fn hydrate_rules(&self, rules: Vec<Rule>) -> Result<Vec<HydratedRule>> {
        let rule_ids = rules.iter().map(|rule| rule.id).collect::<Vec<_>>();
        let mut tags_by_rule = transactions::tags_by_rule_ids(&self.pool, &rule_ids)
            .await
            .context("load rule tags")?;
        let mut accounts_by_rule = accounts::accounts_by_rule_ids(&self.pool, &rule_ids)
            .await
            .context("load rule accounts")?;
        let mut split_by_rule = transactions::rule_splits_by_rule_ids(&self.pool, &rule_ids)
            .await
            .context("load rule split templates")?;
        Ok(rules
            .into_iter()
            .map(|rule| HydratedRule {
                tags: tags_by_rule.remove(&rule.id).unwrap_or_default(),
                accounts: accounts_by_rule.remove(&rule.id).unwrap_or_default(),
                split: split_by_rule.remove(&rule.id).unwrap_or_default(),
                rule,
            })
            .collect())
    }

    pub async fn create_rule(&self, input: CreateRuleInput) -> Result<CreateRulePayload> {
        validate_rule_input(&input.changes, input.account_ids.as_deref(), input.split.as_deref())?;
        let (rule, retroactively_updated) = transactions::create_rule(&self.pool, input).await?;
        Ok(CreateRulePayload {
            rule,
            retroactively_updated: retroactively_updated as i32,
        })
    }

    pub async fn update_rule(&self, input: UpdateRuleInput) -> Result<UpdateRulePayload> {
        validate_id(&input.id, GlobalIdType::Rule)?;
        validate_rule_input(&input.changes, input.account_ids.as_deref(), input.split.as_deref())?;
        let (rule, retroactively_updated) = transactions::update_rule(&self.pool, input).await?;
        Ok(UpdateRulePayload {
            rule,
            retroactively_updated: retroactively_updated as i32,
        })
    }

    pub async fn delete_rule(&self, id: &async_graphql::ID) -> Result<DeleteRulePayload> {
        let rule_id = local_id(id, GlobalIdType::Rule)?;
        Ok(DeleteRulePayload {
            success: transactions::delete_rule(&self.pool, rule_id).await?,
        })
    }
}

fn validate_rule_input(
    changes: &TransactionUpdates,
    account_ids: Option<&[async_graphql::ID]>,
    split: Option<&[RuleSplitLineInput]>,
) -> Result<()> {
    validate_transaction_update_id_types(changes)?;
    for line in split.unwrap_or_default() {
        validate_id(&line.category_id, GlobalIdType::Category)?;
        validate_ids(line.tag_ids.as_deref(), GlobalIdType::Tag)?;
    }
    validate_ids(account_ids, GlobalIdType::Account)
}

pub(super) fn validate_transaction_update_id_types(updates: &TransactionUpdates) -> Result<()> {
    validate_optional_id(updates.category_id.as_ref(), GlobalIdType::Category)?;
    validate_ids(updates.tag_ids.as_deref(), GlobalIdType::Tag)
}
