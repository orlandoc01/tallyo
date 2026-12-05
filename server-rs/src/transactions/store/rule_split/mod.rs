mod storage;
#[cfg(test)]
mod tests;

use anyhow::{Result, bail, ensure};

use crate::{
    apierror::ApiError,
    database::queries,
    ids::GlobalIdType,
    money::Cents,
    schema::{RuleSplitAllocation, RuleSplitLineInput},
};

use super::{
    categories::UNCATEGORIZED_CATEGORY_ID,
    query::{local_id, local_ids},
    transaction_updates::trimmed,
};

pub use storage::rule_splits_by_rule_ids;
pub(super) use storage::{TemplateSplit, replace_rule_split, template_split};

pub(crate) const RULE_SPLIT_TOO_FEW_LINES: &str = "a split template needs at least two lines";
pub(crate) const RULE_SPLIT_REMAINDER: &str = "a split template needs exactly one REMAINDER line, sent last";
pub(crate) const RULE_SPLIT_FIXED: &str = "a FIXED line needs an amount other than zero and no percent";
pub(crate) const RULE_SPLIT_PERCENT: &str = "a PERCENT line needs a percent from 0.01 to 99.99 and no amount";
pub(crate) const RULE_SPLIT_REMAINDER_VALUE: &str = "a REMAINDER line takes neither an amount nor a percent";
pub(crate) const RULE_SPLIT_PERCENT_TOTAL: &str = "PERCENT lines must total 99.99 or less";
pub(crate) const RULE_SPLIT_UNCATEGORIZED: &str = "a split template line needs a category";
pub(crate) const RULE_SPLIT_WITH_CATEGORY: &str = "a rule with a split cannot set changes.categoryId";
pub(crate) const RULE_SPLIT_RETROACTIVE: &str = "a split rule cannot be applied retroactively";

const MAX_PERCENT_BASIS_POINTS: i64 = 9_999;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Allocation {
    Fixed(Cents),
    Percent { basis_points: i64 },
    Remainder,
}

impl Allocation {
    pub(super) fn kind(self) -> RuleSplitAllocation {
        match self {
            Self::Fixed(_) => RuleSplitAllocation::Fixed,
            Self::Percent { .. } => RuleSplitAllocation::Percent,
            Self::Remainder => RuleSplitAllocation::Remainder,
        }
    }

    pub(super) fn amount(self) -> Option<Cents> {
        match self {
            Self::Fixed(amount) => Some(amount),
            _ => None,
        }
    }

    pub(super) fn basis_points(self) -> Option<i64> {
        match self {
            Self::Percent { basis_points } => Some(basis_points),
            _ => None,
        }
    }

    fn share(self, original: Cents) -> Cents {
        match self {
            Self::Fixed(amount) => amount,
            Self::Percent { basis_points } => original.scaled(basis_points as f64 / 10_000.0),
            Self::Remainder => Cents(0),
        }
    }
}

impl TryFrom<&RuleSplitLineInput> for Allocation {
    type Error = anyhow::Error;

    fn try_from(input: &RuleSplitLineInput) -> Result<Self> {
        match (input.allocation, input.amount, input.percent) {
            (RuleSplitAllocation::Fixed, Some(amount), None) if amount != Cents(0) => Ok(Self::Fixed(amount)),
            (RuleSplitAllocation::Fixed, ..) => bail!(ApiError::bad_input(RULE_SPLIT_FIXED)),
            (RuleSplitAllocation::Percent, None, Some(percent)) => {
                let basis_points = (percent * 100.0).round();
                ensure!(
                    (1.0..=MAX_PERCENT_BASIS_POINTS as f64).contains(&basis_points),
                    ApiError::bad_input(RULE_SPLIT_PERCENT)
                );
                Ok(Self::Percent {
                    basis_points: basis_points as i64,
                })
            }
            (RuleSplitAllocation::Percent, ..) => bail!(ApiError::bad_input(RULE_SPLIT_PERCENT)),
            (RuleSplitAllocation::Remainder, None, None) => Ok(Self::Remainder),
            (RuleSplitAllocation::Remainder, ..) => bail!(ApiError::bad_input(RULE_SPLIT_REMAINDER_VALUE)),
        }
    }
}

impl TryFrom<&queries::RuleSplitLines> for Allocation {
    type Error = anyhow::Error;

    fn try_from(line: &queries::RuleSplitLines) -> Result<Self> {
        match (line.allocation.parse()?, line.amount_cents, line.percent_bp) {
            (RuleSplitAllocation::Fixed, Some(amount), _) => Ok(Self::Fixed(amount)),
            (RuleSplitAllocation::Percent, _, Some(basis_points)) => Ok(Self::Percent { basis_points }),
            (RuleSplitAllocation::Remainder, ..) => Ok(Self::Remainder),
            _ => bail!("rule split line {} has no value for its allocation", line.id),
        }
    }
}

pub(super) struct TemplateLine {
    pub(super) allocation: Allocation,
    pub(super) category_id: i64,
    pub(super) merchant_name: Option<String>,
    pub(super) notes: Option<String>,
    pub(super) tag_ids: Vec<i64>,
    pub(super) is_hidden: bool,
}

impl TryFrom<&RuleSplitLineInput> for TemplateLine {
    type Error = anyhow::Error;

    fn try_from(input: &RuleSplitLineInput) -> Result<Self> {
        let category_id = local_id(&input.category_id, GlobalIdType::Category)?;
        ensure!(
            category_id != UNCATEGORIZED_CATEGORY_ID,
            ApiError::bad_input(RULE_SPLIT_UNCATEGORIZED)
        );
        Ok(Self {
            allocation: Allocation::try_from(input)?,
            category_id,
            merchant_name: input.merchant_name.as_deref().and_then(trimmed),
            notes: input.notes.as_deref().and_then(trimmed),
            tag_ids: local_ids(input.tag_ids.as_deref(), GlobalIdType::Tag)?,
            is_hidden: input.is_hidden.unwrap_or(false),
        })
    }
}

pub(super) fn template_from_input(lines: Option<&[RuleSplitLineInput]>) -> Result<Vec<TemplateLine>> {
    let lines = lines.unwrap_or_default();
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    ensure!(lines.len() >= 2, ApiError::bad_input(RULE_SPLIT_TOO_FEW_LINES));
    let template = lines.iter().map(TemplateLine::try_from).collect::<Result<Vec<_>>>()?;
    let is_remainder = |line: &TemplateLine| line.allocation == Allocation::Remainder;
    ensure!(
        template.iter().filter(|line| is_remainder(line)).count() == 1 && template.last().is_some_and(is_remainder),
        ApiError::bad_input(RULE_SPLIT_REMAINDER)
    );
    let percent_total = template
        .iter()
        .filter_map(|line| line.allocation.basis_points())
        .sum::<i64>();
    ensure!(
        percent_total <= MAX_PERCENT_BASIS_POINTS,
        ApiError::bad_input(RULE_SPLIT_PERCENT_TOTAL)
    );
    Ok(template)
}

/// One amount per line (zero means no part), or None when fewer than two are non-zero.
pub(super) fn part_amounts(original: Cents, template: &[Allocation]) -> Option<Vec<Cents>> {
    let allocated = template.iter().try_fold(0_i64, |allocated, allocation| {
        allocated.checked_add(allocation.share(original).0)
    })?;
    let remainder = Cents(original.0.checked_sub(allocated)?);
    let amounts = template
        .iter()
        .map(|allocation| match allocation {
            Allocation::Remainder => remainder,
            allocation => allocation.share(original),
        })
        .collect::<Vec<_>>();
    (amounts.iter().filter(|amount| **amount != Cents(0)).count() >= 2).then_some(amounts)
}
