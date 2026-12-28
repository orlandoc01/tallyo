use super::{ca_2026, deduction, dividend, item, stub};
use crate::{
    money::Cents,
    schema::{DeductionMethod, TaxDeductionGroup, TaxItemGroup},
    taxes::{TaxInputs, calc::compute},
};

#[test]
fn preferential_stacking_and_the_foreign_tax_credit_limit_use_the_itemized_taxable_income() {
    let pay_stubs = [stub(7_000_000, 0, [0; 5])];
    let dividends = [dividend(500_000, 500_000, 0, 60_000)];
    let items = [item(TaxItemGroup::LongTermCapitalGain, 1_500_000)];
    let deductions = [deduction(TaxDeductionGroup::MortgageInterest, 3_000_000)];
    let compute_as = |method| {
        compute(
            TaxInputs {
                pay_stubs: &pay_stubs,
                dividends: &dividends,
                items: &items,
                deductions: &deductions,
                deduction_method: method,
            },
            &ca_2026(),
        )
        .federal
    };

    let federal = compute_as(DeductionMethod::Itemized);
    assert_eq!(federal.agi, Cents(9_000_000));
    assert_eq!(federal.taxable_income, Cents(6_000_000));
    assert_eq!(federal.preferential_taxable_income, Cents(2_000_000));
    assert_eq!(federal.ordinary_taxable_income, Cents(4_000_000));
    // 10% of 12,400 plus 12% of 27,600.
    assert_eq!(federal.ordinary_income_tax, Cents(455_200));
    // Stacked from 40,000 to 60,000: 9,450 under the 49,450 threshold at 0%, 10,550 at 15%.
    assert_eq!(federal.preferential_tax, Cents(158_250));
    // 6,134.50 regular tax times 5,000 of foreign-source dividends over 60,000 taxable (0.083333).
    assert_eq!(federal.foreign_tax_credit_limit, Cents(51_121));
    assert_eq!(federal.foreign_tax_credit, Cents(51_121));
    assert_eq!(federal.total_income_tax, Cents(455_200 + 158_250 - 51_121));

    let standard = compute_as(DeductionMethod::Standard);
    assert_eq!(standard.taxable_income, Cents(9_000_000 - 1_610_000));
    // 9,570.00 regular tax times 5,000 over 73,900 (0.067659).
    assert_eq!(standard.foreign_tax_credit_limit, Cents(64_750));
}
