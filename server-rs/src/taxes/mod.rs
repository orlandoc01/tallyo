mod calc;
mod itemized;
mod rates;
mod service;
pub mod store;
mod types;

pub use service::*;
use types::*;

#[cfg(test)]
pub(crate) use rates::INVALID_STATE;

use rates::{federal_rates, normalize_state, rates, state_rates};

use crate::money::Cents;

const ZERO: Cents = Cents(0);

#[cfg(test)]
mod tests;
