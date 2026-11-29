use anyhow::Result;

use super::{Resolver, ids::local_ids};
use crate::{
    credit_cards,
    ids::GlobalIdType,
    schema::{CreditCardStatsInput, CreditCardStatsList},
};

impl Resolver {
    pub async fn credit_card_stats(&self, input: Option<CreditCardStatsInput>) -> Result<CreditCardStatsList> {
        let owner_ids = input
            .and_then(|input| input.owner_ids)
            .map(|ids| local_ids(Some(&ids), GlobalIdType::Owner))
            .transpose()?;
        Ok(CreditCardStatsList {
            items: credit_cards::credit_card_stats(&self.pool, owner_ids.as_deref()).await?,
        })
    }
}
