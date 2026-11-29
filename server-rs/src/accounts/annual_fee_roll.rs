use std::time::Duration;

use anyhow::Result;
use sqlx::SqlitePool;
use tokio_util::sync::CancellationToken;

use crate::database::{queries, run_periodic};

const ROLL_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// Roll past annual fee dates on open cards forward daily until cancellation.
pub async fn run_annual_fee_roll(cancellation: CancellationToken, pool: &SqlitePool) {
    run_periodic(cancellation, ROLL_INTERVAL, || roll_annual_fee_dates(pool)).await;
}

async fn roll_annual_fee_dates(pool: &SqlitePool) -> Result<()> {
    while queries::roll_annual_fee_dates(pool).await? > 0 {}
    Ok(())
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use chrono::{Months, Utc};
    use sqlx::SqlitePool;

    use super::roll_annual_fee_dates;
    use crate::{
        accounts::{AccountType, CreateManualAccount, Owner, store},
        database::{dbtest, queries},
        ids::Date,
        schema::CreditCardDetailsInput,
        testutil::store::create_owner,
    };

    async fn card(pool: &SqlitePool, owner: &Owner, name: &str, closed: bool, fee_date: Date) -> Result<i64> {
        let account = store::create_manual_account(
            pool,
            CreateManualAccount {
                connection_id: None,
                name: name.to_owned(),
                owner_id: owner.id,
                account_type: AccountType::Credit,
                notes: None,
                closed: Some(closed),
                hidden: None,
                opened_at: None,
                closed_at: None,
                credit_card: Some(CreditCardDetailsInput {
                    credit_limit: None,
                    annual_fee: None,
                    annual_fee_date: Some(fee_date),
                    is_business: None,
                }),
            },
        )
        .await?;
        Ok(account.id)
    }

    async fn fee_date(pool: &SqlitePool, id: i64) -> Result<Date> {
        Ok(
            sqlx::query_scalar("SELECT annual_fee_date FROM credit_card_details WHERE account_id = ?")
                .bind(id)
                .fetch_one(pool)
                .await?,
        )
    }

    #[tokio::test]
    async fn rolls_past_dates_on_open_cards_until_current() -> Result<()> {
        let pool = dbtest::open().await?;
        let owner = create_owner(&pool, "alex").await?;
        let today = Utc::now().date_naive();
        let two_years_ago = Date::from(today - Months::new(24));
        let open = card(&pool, &owner, "Open", false, two_years_ago.clone()).await?;
        let closed = card(&pool, &owner, "Closed", true, two_years_ago.clone()).await?;
        let future = card(&pool, &owner, "Future", false, Date::new("2999-01-01")?).await?;

        roll_annual_fee_dates(&pool).await?;

        let rolled = fee_date(&pool, open).await?;
        assert!(rolled >= Date::from(today), "{rolled:?}");
        assert!(rolled <= Date::from(today + Months::new(12)), "{rolled:?}");
        assert_eq!(fee_date(&pool, closed).await?, two_years_ago);
        assert_eq!(fee_date(&pool, future).await?, Date::new("2999-01-01")?);
        Ok(())
    }

    #[tokio::test]
    async fn one_pass_rolls_a_leap_day_to_march_first() -> Result<()> {
        let pool = dbtest::open().await?;
        let owner = create_owner(&pool, "alex").await?;
        let leap = card(&pool, &owner, "Leap", false, Date::new("2024-02-29")?).await?;

        assert_eq!(queries::roll_annual_fee_dates(&pool).await?, 1);

        assert_eq!(fee_date(&pool, leap).await?, Date::new("2025-03-01")?);
        Ok(())
    }
}
