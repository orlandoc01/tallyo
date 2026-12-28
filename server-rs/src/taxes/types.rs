use crate::{
    money::Cents,
    schema::{
        DeductionMethod, TaxDeduction, TaxDeductionGroup, TaxDividend, TaxItem, TaxItemGroup, TaxPayStub,
        UpdateTaxDeductionInput, UpdateTaxDividendInput, UpdateTaxItemInput, UpdateTaxPayStubInput,
    },
};

#[derive(Clone, Copy, Debug)]
pub(super) struct TaxInputs<'a> {
    pub(super) pay_stubs: &'a [TaxPayStub],
    pub(super) dividends: &'a [TaxDividend],
    pub(super) items: &'a [TaxItem],
    pub(super) deductions: &'a [TaxDeduction],
    pub(super) deduction_method: DeductionMethod,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PayStubFields {
    pub(super) employer: String,
    pub(super) medicare_wages: Cents,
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

#[derive(Clone, Debug, PartialEq)]
pub(super) struct DividendFields {
    pub(super) fund: String,
    pub(super) institution: Option<String>,
    pub(super) gross: Cents,
    pub(super) qualified: Cents,
    pub(super) us_government: Cents,
    pub(super) foreign_tax_paid: Cents,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ItemFields {
    pub(super) group: TaxItemGroup,
    pub(super) name: String,
    pub(super) amount: Cents,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct DeductionFields {
    pub(super) group: TaxDeductionGroup,
    pub(super) name: String,
    pub(super) amount: Cents,
}

impl PayStubFields {
    /// Supplied fields replace the stored ones; absent (or null) fields are unchanged.
    pub(super) fn overlay(self, input: UpdateTaxPayStubInput) -> Self {
        Self {
            employer: input.employer.unwrap_or(self.employer),
            medicare_wages: input.medicare_wages.unwrap_or(self.medicare_wages),
            k401_deferrals: input.k401_deferrals.unwrap_or(self.k401_deferrals),
            other_pre_tax: input.other_pre_tax.unwrap_or(self.other_pre_tax),
            hsa_contributions: input.hsa_contributions.unwrap_or(self.hsa_contributions),
            social_security_wages: input.social_security_wages.unwrap_or(self.social_security_wages),
            federal_withheld: input.federal_withheld.unwrap_or(self.federal_withheld),
            social_security_withheld: input.social_security_withheld.unwrap_or(self.social_security_withheld),
            medicare_withheld: input.medicare_withheld.unwrap_or(self.medicare_withheld),
            state_withheld: input.state_withheld.unwrap_or(self.state_withheld),
            sdi_withheld: input.sdi_withheld.unwrap_or(self.sdi_withheld),
        }
    }
}

impl DividendFields {
    pub(super) fn overlay(self, input: UpdateTaxDividendInput) -> Self {
        Self {
            fund: input.fund.unwrap_or(self.fund),
            institution: input.institution.or(self.institution),
            gross: input.gross.unwrap_or(self.gross),
            qualified: input.qualified.unwrap_or(self.qualified),
            us_government: input.us_government.unwrap_or(self.us_government),
            foreign_tax_paid: input.foreign_tax_paid.unwrap_or(self.foreign_tax_paid),
        }
    }
}

impl ItemFields {
    pub(super) fn overlay(self, input: UpdateTaxItemInput) -> Self {
        Self {
            group: input.group.unwrap_or(self.group),
            name: input.name.unwrap_or(self.name),
            amount: input.amount.unwrap_or(self.amount),
        }
    }
}

impl DeductionFields {
    pub(super) fn overlay(self, input: UpdateTaxDeductionInput) -> Self {
        Self {
            group: input.group.unwrap_or(self.group),
            name: input.name.unwrap_or(self.name),
            amount: input.amount.unwrap_or(self.amount),
        }
    }
}
