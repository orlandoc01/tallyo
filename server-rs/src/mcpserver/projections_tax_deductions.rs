use serde::Serialize;

use super::projections::{LeanOwner, encode, map_owner};
use crate::{
    ids::GlobalIdType,
    money::Cents,
    schema::{TaxDeduction, TaxDeductionGroup},
};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxDeduction {
    pub(super) id: String,
    pub(super) owner: LeanOwner,
    pub(super) group: TaxDeductionGroup,
    pub(super) name: String,
    pub(super) amount: Cents,
}

pub(super) fn map_tax_deduction(deduction: TaxDeduction) -> LeanTaxDeduction {
    LeanTaxDeduction {
        id: encode(GlobalIdType::TaxDeduction, deduction.id),
        owner: map_owner(deduction.owner),
        group: deduction.group,
        name: deduction.name,
        amount: deduction.amount,
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxDeductionPayload {
    pub(super) deduction: LeanTaxDeduction,
}
