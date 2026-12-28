use serde::Serialize;

use super::{
    projections::{LeanOwner, encode, map_owner},
    projections_tax_deductions::{LeanTaxDeduction, map_tax_deduction},
};
use crate::{
    ids::GlobalIdType,
    money::Cents,
    schema::{
        DeductionMethod, FederalTaxComputation, FederalTaxRates, FilingStatus, ItemizedDeductionCategory,
        ItemizedDeductionComputation, PayrollTaxComputation, StateTaxComputation, StateTaxRates, TaxBracket,
        TaxComputation, TaxDeductionGroup, TaxDividend, TaxEstimate, TaxIncomeComputation, TaxItem, TaxItemGroup,
        TaxPayStub, TaxProfile, TaxRates, TaxTotals,
    },
};

/// A serializable copy of a generated output object. Scalar fields convert with `Into`;
/// a field written as `[LeanType]` is a `Vec` mapped element-wise, and a multi-token type is parenthesized.
/// Field attributes (e.g. `#[serde(...)]`) pass through to the generated struct.
macro_rules! mirror {
    ($lean:ident from $source:ident { $($(#[$attr:meta])* $field:ident: $ty:tt),* $(,)? }) => {
        #[derive(Debug, PartialEq, Serialize)]
        #[serde(rename_all = "camelCase")]
        pub(super) struct $lean {
            $($(#[$attr])* pub(super) $field: mirror_type!($ty),)*
        }

        impl From<$source> for $lean {
            fn from(source: $source) -> Self {
                let $source { $($field),* } = source;
                Self { $($field: mirror_value!($ty, $field),)* }
            }
        }
    };
}

macro_rules! mirror_type {
    ([$ty:ty]) => { Vec<$ty> };
    (($($ty:tt)*)) => { $($ty)* };
    ($ty:ty) => { $ty };
}

macro_rules! mirror_value {
    ([$ty:ty], $value:expr) => {
        $value.into_iter().map(<$ty>::from).collect()
    };
    ($ty:tt, $value:expr) => {
        $value.into()
    };
}

mirror!(LeanTaxBracket from TaxBracket {
    from: Cents,
    #[serde(skip_serializing_if = "Option::is_none")]
    to: (Option<Cents>),
    rate: f64,
    cumulative_tax: Cents,
});

mirror!(LeanTaxIncomeComputation from TaxIncomeComputation {
    medicare_wages: Cents,
    k401_deferrals: Cents,
    other_pre_tax: Cents,
    hsa_contributions: Cents,
    other_wages: Cents,
    taxable_wages: Cents,
    interest: Cents,
    gross_dividends: Cents,
    qualified_dividends: Cents,
    non_qualified_dividends: Cents,
    us_government_dividends: Cents,
    foreign_tax_paid: Cents,
    foreign_source_dividends: Cents,
    short_term_capital_gain: Cents,
    long_term_capital_gain: Cents,
    net_capital_gain: Cents,
    ordinary_short_term_gain: Cents,
    preferential_long_term_gain: Cents,
    capital_loss_deduction: Cents,
    federal_agi: Cents,
    state_agi: Cents,
    net_investment_income: Cents,
    preferential_income: Cents,
    gross_income: Cents,
});

mirror!(LeanItemizedDeductionCategory from ItemizedDeductionCategory {
    group: TaxDeductionGroup,
    entered: Cents,
    limit_adjustment: Cents,
    allowed: Cents,
});

mirror!(LeanItemizedDeductionComputation from ItemizedDeductionComputation {
    state_withheld: Cents,
    state_disability_insurance: Cents,
    state_estimated_payments: Cents,
    categories: [LeanItemizedDeductionCategory],
    salt_cap: Cents,
    total: Cents,
});

mirror!(LeanFederalTaxComputation from FederalTaxComputation {
    agi: Cents,
    standard_deduction: Cents,
    deduction_method: DeductionMethod,
    deduction: Cents,
    itemized: LeanItemizedDeductionComputation,
    taxable_income: Cents,
    ordinary_taxable_income: Cents,
    preferential_taxable_income: Cents,
    ordinary_income_tax: Cents,
    preferential_tax: Cents,
    foreign_tax_credit: Cents,
    foreign_tax_credit_limit: Cents,
    net_investment_income_tax: Cents,
    total_income_tax: Cents,
    marginal_rate: f64,
    preferential_marginal_rate: f64,
    effective_rate: f64,
    withheld: Cents,
    estimated_payments: Cents,
    owed: Cents,
    safe_harbor_liability: Cents,
    safe_harbor_shortfall: Cents,
});

mirror!(LeanPayrollTaxComputation from PayrollTaxComputation {
    medicare_wages: Cents,
    medicare_tax: Cents,
    additional_medicare_tax: Cents,
    social_security_tax: Cents,
    total_liability: Cents,
    social_security_withheld: Cents,
    medicare_withheld: Cents,
    total_withheld: Cents,
    owed: Cents,
});

mirror!(LeanStateTaxComputation from StateTaxComputation {
    state: String,
    agi: Cents,
    standard_deduction: Cents,
    taxable_income: Cents,
    bracket_tax: Cents,
    exemption_credit: Cents,
    income_tax: Cents,
    marginal_rate: f64,
    withheld: Cents,
    estimated_payments: Cents,
    owed: Cents,
    sdi_withheld: Cents,
});

mirror!(LeanTaxTotals from TaxTotals {
    total_taxes: Cents,
    total_owed: Cents,
    effective_rate_of_gross_income: f64,
});

mirror!(LeanTaxComputation from TaxComputation {
    income: LeanTaxIncomeComputation,
    federal: LeanFederalTaxComputation,
    payroll: LeanPayrollTaxComputation,
    state: LeanStateTaxComputation,
    totals: LeanTaxTotals,
});

mirror!(LeanFederalTaxRates from FederalTaxRates {
    standard_deduction: Cents,
    social_security_wage_base: Cents,
    social_security_rate: f64,
    medicare_rate: f64,
    additional_medicare_threshold: Cents,
    additional_medicare_rate: f64,
    net_investment_income_threshold: Cents,
    net_investment_income_rate: f64,
    capital_loss_deduction_cap: Cents,
    k401_deferral_limit: Cents,
    foreign_tax_credit_de_minimis: Cents,
    income_brackets: [LeanTaxBracket],
    preferential_brackets: [LeanTaxBracket],
    salt_deduction_cap: Cents,
    salt_phase_down_threshold: Cents,
    salt_phase_down_rate: f64,
    salt_deduction_floor: Cents,
    charitable_floor_rate: f64,
    medical_floor_rate: f64,
});

mirror!(LeanStateTaxRates from StateTaxRates {
    state: String,
    standard_deduction: Cents,
    sdi_rate: f64,
    personal_exemption_credit: Cents,
    exemption_phase_out_threshold: Cents,
    exemption_phase_out_step: Cents,
    exemption_phase_out_reduction: Cents,
    income_brackets: [LeanTaxBracket],
    #[serde(skip_serializing_if = "Option::is_none")]
    note: (Option<String>),
});

mirror!(LeanTaxRates from TaxRates {
    year: i32,
    filing_status: FilingStatus,
    federal: LeanFederalTaxRates,
    state: LeanStateTaxRates,
});

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxProfile {
    pub(super) id: String,
    pub(super) owner: LeanOwner,
    pub(super) year: i32,
    pub(super) filing_status: FilingStatus,
    pub(super) resident_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) partner: Option<LeanOwner>,
    pub(super) deduction_method: DeductionMethod,
}

pub(super) fn map_tax_profile(profile: TaxProfile) -> LeanTaxProfile {
    LeanTaxProfile {
        id: encode(GlobalIdType::TaxProfile, profile.id),
        owner: map_owner(profile.owner),
        year: profile.year,
        filing_status: profile.filing_status,
        resident_state: profile.resident_state,
        partner: profile.partner.map(map_owner),
        deduction_method: profile.deduction_method,
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxPayStub {
    pub(super) id: String,
    pub(super) owner: LeanOwner,
    pub(super) employer: String,
    pub(super) medicare_wages: Cents,
    pub(super) taxable_wages: Cents,
    pub(super) k401_deferrals: Cents,
    pub(super) other_pre_tax: Cents,
    pub(super) hsa_contributions: Cents,
    pub(super) social_security_wages: Cents,
    pub(super) federal_withheld: Cents,
    pub(super) social_security_withheld: Cents,
    pub(super) medicare_withheld: Cents,
    pub(super) state_withheld: Cents,
    pub(super) sdi_withheld: Cents,
}

pub(super) fn map_tax_pay_stub(stub: TaxPayStub) -> LeanTaxPayStub {
    LeanTaxPayStub {
        id: encode(GlobalIdType::TaxPayStub, stub.id),
        owner: map_owner(stub.owner),
        employer: stub.employer,
        medicare_wages: stub.medicare_wages,
        taxable_wages: stub.taxable_wages,
        k401_deferrals: stub.k401_deferrals,
        other_pre_tax: stub.other_pre_tax,
        hsa_contributions: stub.hsa_contributions,
        social_security_wages: stub.social_security_wages,
        federal_withheld: stub.federal_withheld,
        social_security_withheld: stub.social_security_withheld,
        medicare_withheld: stub.medicare_withheld,
        state_withheld: stub.state_withheld,
        sdi_withheld: stub.sdi_withheld,
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxDividend {
    pub(super) id: String,
    pub(super) owner: LeanOwner,
    pub(super) fund: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) institution: Option<String>,
    pub(super) gross: Cents,
    pub(super) qualified: Cents,
    pub(super) non_qualified: Cents,
    pub(super) us_government: Cents,
    pub(super) foreign_tax_paid: Cents,
}

pub(super) fn map_tax_dividend(dividend: TaxDividend) -> LeanTaxDividend {
    LeanTaxDividend {
        id: encode(GlobalIdType::TaxDividend, dividend.id),
        owner: map_owner(dividend.owner),
        fund: dividend.fund,
        institution: dividend.institution,
        gross: dividend.gross,
        qualified: dividend.qualified,
        non_qualified: dividend.non_qualified,
        us_government: dividend.us_government,
        foreign_tax_paid: dividend.foreign_tax_paid,
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxItem {
    pub(super) id: String,
    pub(super) owner: LeanOwner,
    pub(super) group: TaxItemGroup,
    pub(super) name: String,
    pub(super) amount: Cents,
}

pub(super) fn map_tax_item(item: TaxItem) -> LeanTaxItem {
    LeanTaxItem {
        id: encode(GlobalIdType::TaxItem, item.id),
        owner: map_owner(item.owner),
        group: item.group,
        name: item.name,
        amount: item.amount,
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxEstimate {
    pub(super) profile: LeanTaxProfile,
    pub(super) pay_stubs: Vec<LeanTaxPayStub>,
    pub(super) dividends: Vec<LeanTaxDividend>,
    pub(super) items: Vec<LeanTaxItem>,
    pub(super) deductions: Vec<LeanTaxDeduction>,
    pub(super) supported: bool,
    pub(super) has_source_data: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) rates: Option<LeanTaxRates>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) computation: Option<LeanTaxComputation>,
}

pub(super) fn map_tax_estimate(estimate: TaxEstimate) -> LeanTaxEstimate {
    LeanTaxEstimate {
        profile: map_tax_profile(estimate.profile),
        pay_stubs: estimate.pay_stubs.into_iter().map(map_tax_pay_stub).collect(),
        dividends: estimate.dividends.into_iter().map(map_tax_dividend).collect(),
        items: estimate.items.into_iter().map(map_tax_item).collect(),
        deductions: estimate.deductions.into_iter().map(map_tax_deduction).collect(),
        supported: estimate.supported,
        has_source_data: estimate.has_source_data,
        rates: estimate.rates.map(Into::into),
        computation: estimate.computation.map(Into::into),
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxEstimatePayload {
    pub(super) estimate: Option<LeanTaxEstimate>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxProfilePayload {
    pub(super) profile: LeanTaxProfile,
    pub(super) affected_profiles: Vec<LeanTaxProfile>,
}

pub(super) fn map_tax_profiles(profiles: Vec<TaxProfile>) -> Vec<LeanTaxProfile> {
    profiles.into_iter().map(map_tax_profile).collect()
}

pub(super) fn map_tax_profile_payload(
    profile: TaxProfile,
    affected_profiles: Vec<TaxProfile>,
) -> LeanTaxProfilePayload {
    LeanTaxProfilePayload {
        profile: map_tax_profile(profile),
        affected_profiles: map_tax_profiles(affected_profiles),
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanDeleteTaxEntry {
    pub(super) success: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) affected_profiles: Vec<LeanTaxProfile>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxPayStubPayload {
    pub(super) pay_stub: LeanTaxPayStub,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxDividendPayload {
    pub(super) dividend: LeanTaxDividend,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LeanTaxItemPayload {
    pub(super) item: LeanTaxItem,
}
