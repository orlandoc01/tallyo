use strum::IntoEnumIterator;

use super::{
    ZERO,
    calc::{Context, items_total},
};
use crate::{
    money::Cents,
    schema::{
        DeductionMethod, FederalTaxRates, ItemizedDeductionCategory, ItemizedDeductionComputation, TaxDeductionGroup,
        TaxItemGroup,
    },
};

pub(super) struct Deduction {
    pub(super) method: DeductionMethod,
    pub(super) amount: Cents,
    pub(super) itemized: ItemizedDeductionComputation,
}

fn salt_cap(agi: Cents, rates: &FederalTaxRates) -> Cents {
    let phase_down = (agi - rates.salt_phase_down_threshold)
        .max(ZERO)
        .scaled(rates.salt_phase_down_rate);
    (rates.salt_deduction_cap - phase_down).max(rates.salt_deduction_floor)
}

impl Context<'_> {
    pub(super) fn deduction(&self, rates: &FederalTaxRates) -> Deduction {
        let itemized = self.itemized(rates);
        let method = self.inputs.deduction_method;
        Deduction {
            method,
            amount: match method {
                DeductionMethod::Standard => rates.standard_deduction,
                DeductionMethod::Itemized => itemized.total,
            },
            itemized,
        }
    }

    fn deduction_lines(&self, group: TaxDeductionGroup) -> Cents {
        self.inputs
            .deductions
            .iter()
            .filter(|deduction| deduction.group == group)
            .map(|deduction| deduction.amount)
            .sum()
    }

    fn itemized(&self, rates: &FederalTaxRates) -> ItemizedDeductionComputation {
        let agi = self.income.federal_agi;
        let state_withheld = self.withheld.state;
        let state_disability_insurance = self.withheld.sdi;
        let state_estimated_payments = items_total(self.inputs, TaxItemGroup::StateEstimatedPayment).max(ZERO);
        let salt_cap = salt_cap(agi, rates);
        let floor = |rate: f64| agi.max(ZERO).scaled(rate);
        let categories: Vec<ItemizedDeductionCategory> = TaxDeductionGroup::iter()
            .map(|group| {
                let lines = self.deduction_lines(group);
                let (entered, limit_adjustment) = match group {
                    TaxDeductionGroup::StateLocalTax => {
                        let entered = state_withheld + state_disability_insurance + state_estimated_payments + lines;
                        (entered, -(entered - salt_cap).max(ZERO))
                    }
                    TaxDeductionGroup::CharitableGift => (lines, -lines.min(floor(rates.charitable_floor_rate))),
                    TaxDeductionGroup::MedicalExpense => (lines, -lines.min(floor(rates.medical_floor_rate))),
                    TaxDeductionGroup::MortgageInterest | TaxDeductionGroup::Other => (lines, ZERO),
                };
                ItemizedDeductionCategory {
                    group,
                    entered,
                    limit_adjustment,
                    allowed: entered + limit_adjustment,
                }
            })
            .collect();
        ItemizedDeductionComputation {
            state_withheld,
            state_disability_insurance,
            state_estimated_payments,
            total: categories.iter().map(|category| category.allowed).sum(),
            categories,
            salt_cap,
        }
    }
}
