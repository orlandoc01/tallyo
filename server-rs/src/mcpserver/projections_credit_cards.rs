use serde::Serialize;

use super::projections::{LeanAccount, LeanOwner, map_hydrated_account, map_owner};
use crate::{
    graph::HydratedAccount,
    money::Cents,
    schema::{CreditCardStats, InstitutionCardCount},
};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanInstitutionCardCount {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) institution_name: Option<String>,
    pub(super) count: i32,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanCreditCardStats {
    pub(super) owner: LeanOwner,
    pub(super) open_cards: i32,
    pub(super) per_institution: Vec<LeanInstitutionCardCount>,
    pub(super) total_credit_limit: Cents,
    pub(super) upcoming_annual_fees: Vec<LeanAccount>,
}

pub(super) fn map_credit_card_stats(stats: CreditCardStats, upcoming: Vec<HydratedAccount>) -> LeanCreditCardStats {
    LeanCreditCardStats {
        owner: map_owner(stats.owner),
        open_cards: stats.open_cards,
        per_institution: stats
            .per_institution
            .into_iter()
            .map(
                |InstitutionCardCount {
                     institution_name,
                     count,
                 }| LeanInstitutionCardCount {
                    institution_name,
                    count,
                },
            )
            .collect(),
        total_credit_limit: stats.total_credit_limit,
        upcoming_annual_fees: upcoming.into_iter().map(map_hydrated_account).collect(),
    }
}
