use std::collections::HashMap;

use anyhow::Result;
use sqlx::{SqliteConnection, SqlitePool};

use crate::{
    database::queries,
    money::Cents,
    schema::RuleSplitLine,
    transactions::{Category, Tag},
};

use super::{
    super::{
        categories::ensure_categories_exist,
        mapping::{category_from_row, tag_from_fields},
    },
    Allocation, TemplateLine, part_amounts,
};

pub(in super::super) struct StoredLine {
    pub(in super::super) line: queries::RuleSplitLines,
    allocation: Allocation,
    pub(in super::super) category: Category,
    pub(in super::super) tags: Vec<Tag>,
}

impl From<StoredLine> for RuleSplitLine {
    fn from(stored: StoredLine) -> Self {
        let allocation = stored.allocation;
        Self {
            allocation: allocation.kind(),
            amount: allocation.amount(),
            percent: allocation
                .basis_points()
                .map(|basis_points| basis_points as f64 / 100.0),
            category: stored.category,
            merchant_name: stored.line.merchant_name,
            notes: stored.line.notes,
            tags: stored.tags,
            is_hidden: stored.line.is_hidden,
        }
    }
}

pub(in super::super) async fn replace_rule_split(
    executor: &mut SqliteConnection,
    rule_id: i64,
    template: &[TemplateLine],
) -> Result<()> {
    queries::delete_rule_split_lines(&mut *executor, queries::DeleteRuleSplitLinesParams { rule_id }).await?;
    ensure_categories_exist(&mut *executor, template.iter().map(|line| line.category_id)).await?;
    for (position, line) in template.iter().enumerate() {
        let line_id = queries::insert_rule_split_line(
            &mut *executor,
            queries::InsertRuleSplitLineParams {
                rule_id,
                position: position as i64,
                allocation: &line.allocation.kind().to_string(),
                amount_cents: line.allocation.amount(),
                percent_bp: line.allocation.basis_points(),
                category_id: line.category_id,
                merchant_name: line.merchant_name.as_deref(),
                notes: line.notes.as_deref(),
                is_hidden: line.is_hidden,
            },
        )
        .await?
        .id;
        for tag_id in &line.tag_ids {
            queries::insert_rule_split_line_tag(
                &mut *executor,
                queries::InsertRuleSplitLineTagParams {
                    line_id,
                    tag_id: *tag_id,
                },
            )
            .await?;
        }
    }
    Ok(())
}

async fn stored_lines(executor: &mut SqliteConnection, rule_ids: &[i64]) -> Result<HashMap<i64, Vec<StoredLine>>> {
    if rule_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let mut tags_by_line = queries::rule_split_line_tags(&mut *executor, queries::RuleSplitLineTagsParams { rule_ids })
        .await?
        .into_iter()
        .fold(HashMap::<i64, Vec<Tag>>::new(), |mut tags, row| {
            tags.entry(row.line_id).or_default().push(tag_from_fields(
                row.tags.id,
                row.tags.name,
                row.tags.color,
                row.tags.transaction_count,
            ));
            tags
        });
    queries::rule_split_lines(executor, queries::RuleSplitLinesParams { rule_ids })
        .await?
        .into_iter()
        .try_fold(HashMap::<i64, Vec<StoredLine>>::new(), |mut lines, row| {
            lines.entry(row.rule_split_lines.rule_id).or_default().push(StoredLine {
                allocation: Allocation::try_from(&row.rule_split_lines)?,
                tags: tags_by_line.remove(&row.rule_split_lines.id).unwrap_or_default(),
                category: category_from_row(row.category_rows),
                line: row.rule_split_lines,
            });
            Ok(lines)
        })
}

pub async fn rule_splits_by_rule_ids(pool: &SqlitePool, rule_ids: &[i64]) -> Result<HashMap<i64, Vec<RuleSplitLine>>> {
    let mut connection = pool.acquire().await?;
    Ok(stored_lines(&mut connection, rule_ids)
        .await?
        .into_iter()
        .map(|(rule_id, lines)| (rule_id, lines.into_iter().map(RuleSplitLine::from).collect()))
        .collect())
}

pub(in super::super) struct TemplateSplit {
    pub(in super::super) lines: Vec<StoredLine>,
    pub(in super::super) amounts: Vec<Cents>,
}

pub(in super::super) async fn template_split(
    executor: &mut SqliteConnection,
    rule_id: i64,
    original: Cents,
) -> Result<Option<TemplateSplit>> {
    let lines = stored_lines(executor, &[rule_id])
        .await?
        .remove(&rule_id)
        .unwrap_or_default();
    let template = lines.iter().map(|stored| stored.allocation).collect::<Vec<_>>();
    Ok(part_amounts(original, &template).map(|amounts| TemplateSplit { lines, amounts }))
}
