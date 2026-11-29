use std::{collections::HashMap, ops::RangeInclusive};

use anyhow::Result;
use chrono::{Days, Utc};
use sqlx::{Executor, Sqlite};

use crate::{
    accounts::Account,
    database::queries,
    ids::Date,
    money::Cents,
    schema::{CreditCardStats, InstitutionCardCount},
};

const UPCOMING_FEE_WINDOW_DAYS: u64 = 60;

pub async fn credit_card_stats(
    executor: impl Executor<'_, Database = Sqlite>,
    owner_ids: Option<&[i64]>,
) -> Result<Vec<CreditCardStats>> {
    let cards = queries::list_credit_cards(executor, queries::ListCreditCardsParams { owner_ids })
        .await?
        .into_iter()
        .map(CreditCard::from)
        .collect::<Vec<_>>();
    let window = upcoming_fee_window();
    Ok(cards
        .chunk_by(|left, right| left.account.owner.id == right.account.owner.id)
        .map(|owner_cards| owner_stats(owner_cards, &window))
        .collect())
}

struct CreditCard {
    account: Account,
    institution_name: Option<String>,
    credit_limit: Option<Cents>,
    annual_fee_date: Option<Date>,
}

impl From<queries::ListCreditCardsRow> for CreditCard {
    fn from(row: queries::ListCreditCardsRow) -> Self {
        Self {
            account: (row.accounts, row.owner_name).into(),
            institution_name: row.connection_name,
            credit_limit: row.credit_limit_cents,
            annual_fee_date: row.annual_fee_date,
        }
    }
}

fn upcoming_fee_window() -> RangeInclusive<Date> {
    let today = Utc::now().date_naive();
    Date::from(today)..=Date::from(today + Days::new(UPCOMING_FEE_WINDOW_DAYS))
}

fn owner_stats(cards: &[CreditCard], window: &RangeInclusive<Date>) -> CreditCardStats {
    let open = cards.iter().filter(|card| !card.account.closed).collect::<Vec<_>>();
    let mut per_institution = open
        .iter()
        .fold(HashMap::<Option<&str>, i32>::new(), |mut counts, card| {
            *counts.entry(card.institution_name.as_deref()).or_default() += 1;
            counts
        })
        .into_iter()
        .map(|(name, count)| InstitutionCardCount {
            institution_name: name.map(ToOwned::to_owned),
            count,
        })
        .collect::<Vec<_>>();
    // Ties: named institutions first, then by name; the null bucket (manual cards) last.
    per_institution.sort_by(|left, right| {
        right.count.cmp(&left.count).then_with(|| {
            (left.institution_name.is_none(), &left.institution_name)
                .cmp(&(right.institution_name.is_none(), &right.institution_name))
        })
    });
    let mut upcoming = open
        .iter()
        .filter_map(|card| {
            card.annual_fee_date
                .as_ref()
                .filter(|date| window.contains(date))
                .map(|date| (date, &card.account))
        })
        .collect::<Vec<_>>();
    upcoming.sort_by(|left, right| left.0.cmp(right.0));
    CreditCardStats {
        owner: cards[0].account.owner.clone(),
        open_cards: open.len() as i32,
        per_institution,
        total_credit_limit: open.iter().filter_map(|card| card.credit_limit).sum(),
        upcoming_annual_fees: upcoming.into_iter().map(|(_, account)| account.clone()).collect(),
    }
}
