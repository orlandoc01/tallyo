use anyhow::Result;
use sqlx::SqliteConnection;

use crate::money::Cents;

use super::{super::rule_split::TemplateSplit, PartDraft, save_split};

pub(in super::super) async fn split_by_template(
    executor: &mut SqliteConnection,
    original_id: i64,
    split: TemplateSplit,
) -> Result<()> {
    let drafts = split
        .lines
        .into_iter()
        .zip(split.amounts)
        .filter(|(_, amount)| *amount != Cents(0))
        .map(|(stored, amount)| PartDraft {
            id: None,
            amount,
            category_id: stored.line.category_id,
            merchant_name: stored.line.merchant_name.map(Some),
            notes: stored.line.notes.map(Some),
            tag_ids: None,
            added_tag_ids: stored.tags.iter().map(|tag| tag.id).collect(),
            is_hidden: stored.line.is_hidden.then_some(true),
        })
        .collect::<Vec<_>>();
    save_split(executor, original_id, &drafts).await
}
