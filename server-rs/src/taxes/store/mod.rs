mod deductions;
mod dividends;
mod items;
mod pay_stubs;
mod profiles;

use anyhow::Context;

use crate::schema::FilingStatus;

pub use deductions::*;
pub use dividends::*;
pub use items::*;
pub(in crate::taxes) use pay_stubs::*;
pub use profiles::*;

fn affected(result: Result<u64, sqlx::Error>) -> anyhow::Result<bool> {
    result.map(|rows| rows > 0).map_err(Into::into)
}

fn profile_key(year: i64, filing_status: &str) -> anyhow::Result<(i32, FilingStatus)> {
    Ok((
        i32::try_from(year).with_context(|| format!("tax profile year {year}"))?,
        filing_status
            .parse()
            .with_context(|| format!("tax profile filing status {filing_status:?}"))?,
    ))
}
