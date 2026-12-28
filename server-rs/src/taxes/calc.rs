use std::collections::HashMap;

use super::{
    TaxInputs, ZERO,
    rates::{capped_k401, marginal_rate, tax_between},
};
use crate::{
    money::Cents,
    schema::{
        FederalTaxComputation, FederalTaxRates, PayrollTaxComputation, StateTaxComputation, StateTaxRates,
        TaxComputation, TaxIncomeComputation, TaxItemGroup, TaxRates, TaxTotals,
    },
};

const SAFE_HARBOR_RATE: f64 = 0.9;
const CA: &str = "CA";

struct ForeignTaxCredit {
    limit: Cents,
    credit: Cents,
}

pub(super) fn compute(inputs: TaxInputs<'_>, rates: &TaxRates) -> TaxComputation {
    let context = Context {
        inputs,
        income: income(inputs, &rates.federal, &rates.state.state),
        withheld: Withheld::sum(inputs, &rates.federal),
    };
    let federal = context.federal(&rates.federal);
    let payroll = context.payroll(&rates.federal);
    let state = context.state(&rates.state);
    let total_taxes = federal.total_income_tax + payroll.total_liability + state.income_tax + state.sdi_withheld;
    TaxComputation {
        totals: TaxTotals {
            total_taxes,
            total_owed: federal.owed + payroll.owed + state.owed,
            effective_rate_of_gross_income: ratio(total_taxes, context.income.gross_income),
        },
        income: context.income,
        federal,
        payroll,
        state,
    }
}

/// The inputs and the income reconciliation every per-tax computation reads from.
pub(super) struct Context<'a> {
    pub(super) inputs: TaxInputs<'a>,
    pub(super) income: TaxIncomeComputation,
    pub(super) withheld: Withheld,
}

#[derive(Default)]
pub(super) struct Withheld {
    federal: Cents,
    social_security: Cents,
    medicare: Cents,
    pub(super) state: Cents,
    pub(super) sdi: Cents,
}

impl Withheld {
    fn sum(inputs: TaxInputs<'_>, federal: &FederalTaxRates) -> Self {
        inputs.pay_stubs.iter().fold(Self::default(), |sum, stub| Self {
            federal: sum.federal + stub.federal_withheld,
            social_security: sum.social_security
                + stub
                    .social_security_withheld
                    .min(federal.social_security_tax(stub.social_security_wages)),
            medicare: sum.medicare + stub.medicare_withheld,
            state: sum.state + stub.state_withheld,
            sdi: sum.sdi + stub.sdi_withheld,
        })
    }
}

pub(super) fn items_total(inputs: TaxInputs<'_>, group: TaxItemGroup) -> Cents {
    inputs
        .items
        .iter()
        .filter(|item| item.group == group)
        .map(|item| item.amount)
        .sum()
}

fn income(inputs: TaxInputs<'_>, federal: &FederalTaxRates, state: &str) -> TaxIncomeComputation {
    let stubs = inputs.pay_stubs;
    let medicare_wages = stubs.iter().map(|stub| stub.medicare_wages).sum::<Cents>();
    let k401_deferrals = stubs
        .iter()
        .map(|stub| capped_k401(Some(federal), stub.k401_deferrals))
        .sum::<Cents>();
    let other_pre_tax = stubs.iter().map(|stub| stub.other_pre_tax).sum::<Cents>();
    let hsa_contributions = stubs.iter().map(|stub| stub.hsa_contributions).sum::<Cents>();
    let w2_wages = medicare_wages - k401_deferrals - other_pre_tax;
    let other_wages = items_total(inputs, TaxItemGroup::OtherWages);
    let interest = items_total(inputs, TaxItemGroup::Interest);

    let dividends = inputs.dividends;
    let gross_dividends = dividends.iter().map(|dividend| dividend.gross).sum::<Cents>();
    let qualified_dividends = dividends.iter().map(|dividend| dividend.qualified).sum::<Cents>();
    let us_government_dividends = dividends.iter().map(|dividend| dividend.us_government).sum::<Cents>();
    let foreign_tax_paid = dividends
        .iter()
        .map(|dividend| dividend.foreign_tax_paid)
        .sum::<Cents>();
    let foreign_source_dividends = dividends
        .iter()
        .filter(|dividend| dividend.foreign_tax_paid > ZERO)
        .map(|dividend| dividend.gross)
        .sum::<Cents>();
    let non_qualified_dividends = gross_dividends - qualified_dividends;

    let short_term = items_total(inputs, TaxItemGroup::ShortTermCapitalGain);
    let long_term = items_total(inputs, TaxItemGroup::LongTermCapitalGain);
    let net_capital_gain = short_term + long_term;
    let (ordinary_short_term_gain, preferential_long_term_gain, capital_loss_deduction) = if net_capital_gain < ZERO {
        (ZERO, ZERO, net_capital_gain.max(-federal.capital_loss_deduction_cap))
    } else {
        (
            (short_term + long_term.min(ZERO)).max(ZERO),
            (long_term + short_term.min(ZERO)).max(ZERO),
            ZERO,
        )
    };

    let federal_agi = w2_wages
        + other_wages
        + interest
        + qualified_dividends
        + non_qualified_dividends
        + ordinary_short_term_gain
        + preferential_long_term_gain
        + capital_loss_deduction;
    let hsa_add_back = if state == CA { hsa_contributions } else { ZERO };
    TaxIncomeComputation {
        medicare_wages,
        k401_deferrals,
        other_pre_tax,
        hsa_contributions,
        other_wages,
        taxable_wages: w2_wages + other_wages,
        interest,
        gross_dividends,
        qualified_dividends,
        non_qualified_dividends,
        us_government_dividends,
        foreign_tax_paid,
        foreign_source_dividends,
        short_term_capital_gain: short_term,
        long_term_capital_gain: long_term,
        net_capital_gain,
        ordinary_short_term_gain,
        preferential_long_term_gain,
        capital_loss_deduction,
        federal_agi,
        state_agi: federal_agi - us_government_dividends + hsa_add_back,
        net_investment_income: federal_agi - w2_wages,
        preferential_income: qualified_dividends + preferential_long_term_gain,
        gross_income: medicare_wages + interest + gross_dividends + net_capital_gain.max(ZERO),
    }
}

impl Context<'_> {
    fn federal(&self, rates: &FederalTaxRates) -> FederalTaxComputation {
        let agi = self.income.federal_agi;
        let deduction = self.deduction(rates);
        let taxable_income = (agi - deduction.amount).max(ZERO);
        let preferential_taxable_income = self.income.preferential_income.min(taxable_income);
        let ordinary_taxable_income = taxable_income - preferential_taxable_income;
        let ordinary_income_tax = tax_between(ZERO, ordinary_taxable_income, &rates.income_brackets);
        let preferential_tax = tax_between(
            ordinary_taxable_income,
            ordinary_taxable_income + preferential_taxable_income,
            &rates.preferential_brackets,
        );
        let net_investment_income_tax = self
            .income
            .net_investment_income
            .min(agi - rates.net_investment_income_threshold)
            .max(ZERO)
            .scaled(rates.net_investment_income_rate);
        let regular_tax = ordinary_income_tax + preferential_tax;
        let ForeignTaxCredit {
            limit: foreign_tax_credit_limit,
            credit: foreign_tax_credit,
        } = self.foreign_tax_credit(rates, regular_tax, taxable_income);
        let total_income_tax = regular_tax - foreign_tax_credit + net_investment_income_tax;
        let estimated_payments = items_total(self.inputs, TaxItemGroup::FederalEstimatedPayment);
        let paid = self.withheld.federal + estimated_payments;
        let safe_harbor_liability = total_income_tax.scaled(SAFE_HARBOR_RATE);
        FederalTaxComputation {
            agi,
            standard_deduction: rates.standard_deduction,
            deduction_method: deduction.method,
            deduction: deduction.amount,
            itemized: deduction.itemized,
            taxable_income,
            ordinary_taxable_income,
            preferential_taxable_income,
            ordinary_income_tax,
            preferential_tax,
            foreign_tax_credit,
            foreign_tax_credit_limit,
            net_investment_income_tax,
            total_income_tax,
            marginal_rate: marginal_rate(ordinary_taxable_income, &rates.income_brackets),
            preferential_marginal_rate: if preferential_taxable_income == ZERO {
                0.0
            } else {
                marginal_rate(
                    ordinary_taxable_income + preferential_taxable_income,
                    &rates.preferential_brackets,
                )
            },
            effective_rate: ratio(total_income_tax, agi),
            withheld: self.withheld.federal,
            estimated_payments,
            owed: total_income_tax - paid,
            safe_harbor_liability,
            safe_harbor_shortfall: (safe_harbor_liability - paid).max(ZERO),
        }
    }

    /// Under the de minimis amount the whole payment is creditable; above it the Form 1116 limit
    /// is approximated as regular tax × foreign-source dividends ÷ taxable income.
    fn foreign_tax_credit(
        &self,
        rates: &FederalTaxRates,
        regular_tax: Cents,
        taxable_income: Cents,
    ) -> ForeignTaxCredit {
        let paid = self.income.foreign_tax_paid;
        let limit = if paid <= rates.foreign_tax_credit_de_minimis {
            paid
        } else {
            regular_tax.scaled(ratio(
                self.income.foreign_source_dividends.min(taxable_income),
                taxable_income,
            ))
        };
        ForeignTaxCredit {
            limit,
            credit: paid.min(limit).min(regular_tax).max(ZERO),
        }
    }

    fn payroll(&self, rates: &FederalTaxRates) -> PayrollTaxComputation {
        let owner_cap = rates.social_security_tax(rates.social_security_wage_base);
        let social_security_tax = self
            .social_security_tax_by_owner(rates)
            .into_values()
            .map(|tax| tax.min(owner_cap))
            .sum::<Cents>();
        let medicare_tax = self
            .inputs
            .pay_stubs
            .iter()
            .map(|stub| rates.medicare_tax(stub.medicare_wages))
            .sum::<Cents>();
        let additional_medicare_tax = (self.income.medicare_wages - rates.additional_medicare_threshold)
            .max(ZERO)
            .scaled(rates.additional_medicare_rate);
        let total_liability = social_security_tax + medicare_tax + additional_medicare_tax;
        let total_withheld = self.withheld.social_security + self.withheld.medicare;
        PayrollTaxComputation {
            medicare_wages: self.income.medicare_wages,
            medicare_tax,
            additional_medicare_tax,
            social_security_tax,
            total_liability,
            social_security_withheld: self.withheld.social_security,
            medicare_withheld: self.withheld.medicare,
            total_withheld,
            owed: total_liability - total_withheld,
        }
    }

    fn social_security_tax_by_owner(&self, rates: &FederalTaxRates) -> HashMap<i64, Cents> {
        self.inputs
            .pay_stubs
            .iter()
            .fold(HashMap::new(), |mut tax_by_owner, stub| {
                *tax_by_owner.entry(stub.owner.id).or_default() +=
                    rates.social_security_tax(stub.social_security_wages);
                tax_by_owner
            })
    }

    fn state(&self, rates: &StateTaxRates) -> StateTaxComputation {
        let taxable_income = (self.income.state_agi - rates.standard_deduction).max(ZERO);
        let bracket_tax = tax_between(ZERO, taxable_income, &rates.income_brackets);
        let exemption_credit = rates.exemption_credit(self.income.federal_agi).min(bracket_tax);
        let income_tax = bracket_tax - exemption_credit;
        let estimated_payments = items_total(self.inputs, TaxItemGroup::StateEstimatedPayment);
        StateTaxComputation {
            state: rates.state.clone(),
            agi: self.income.state_agi,
            standard_deduction: rates.standard_deduction,
            taxable_income,
            bracket_tax,
            exemption_credit,
            income_tax,
            marginal_rate: marginal_rate(taxable_income, &rates.income_brackets),
            withheld: self.withheld.state,
            estimated_payments,
            owed: income_tax - self.withheld.state - estimated_payments,
            sdi_withheld: self.withheld.sdi,
        }
    }
}

fn ratio(numerator: Cents, denominator: Cents) -> f64 {
    if denominator <= ZERO { 0.0 } else { numerator.0 as f64 / denominator.0 as f64 }
}
