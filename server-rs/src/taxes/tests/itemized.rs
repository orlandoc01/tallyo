use super::{ZERO, ca_2026, deduction, item, rates, stub};
use crate::{
    money::Cents,
    schema::{
        DeductionMethod, FilingStatus, ItemizedDeductionCategory, ItemizedDeductionComputation, TaxComputation,
        TaxDeduction, TaxDeductionGroup, TaxItem, TaxItemGroup, TaxPayStub, TaxRates,
    },
    taxes::{TaxInputs, calc::compute},
};

use DeductionMethod::{Itemized, Standard};
use TaxDeductionGroup::{CharitableGift, MedicalExpense, MortgageInterest, Other, StateLocalTax};

// Wages of $120,481.00 put both floors on a half cent: 0.5% is 60,240.5 cents and 7.5% is 903,607.5 cents.
const WAGES: i64 = 12_048_100;
const CHARITY_FLOOR: i64 = 60_241;
const MEDICAL_FLOOR: i64 = 903_608;
const STATE_WITHHELD: i64 = 700_000;
const SDI_WITHHELD: i64 = 156_625;
const DERIVED: i64 = STATE_WITHHELD + SDI_WITHHELD;
const SINGLE_STANDARD_DEDUCTION: i64 = 1_610_000;
const SINGLE_SALT_CAP: i64 = 4_040_000;

fn pay_stub() -> TaxPayStub {
    stub(WAGES, 0, [0, 0, 0, STATE_WITHHELD, SDI_WITHHELD])
}

fn compute_as(
    method: DeductionMethod,
    pay_stubs: &[TaxPayStub],
    items: &[TaxItem],
    deductions: &[TaxDeduction],
    rates: &TaxRates,
) -> TaxComputation {
    compute(
        TaxInputs {
            pay_stubs,
            dividends: &[],
            items,
            deductions,
            deduction_method: method,
        },
        rates,
    )
}

fn itemized(deductions: &[TaxDeduction]) -> ItemizedDeductionComputation {
    compute_as(Standard, &[pay_stub()], &[], deductions, &ca_2026())
        .federal
        .itemized
}

fn category(group: TaxDeductionGroup, entered: i64, limit_adjustment: i64) -> ItemizedDeductionCategory {
    ItemizedDeductionCategory {
        group,
        entered: Cents(entered),
        limit_adjustment: Cents(limit_adjustment),
        allowed: Cents(entered + limit_adjustment),
    }
}

fn derived(itemized: &ItemizedDeductionComputation) -> [Cents; 3] {
    [
        itemized.state_withheld,
        itemized.state_disability_insurance,
        itemized.state_estimated_payments,
    ]
}

fn salt_cap(filing_status: FilingStatus, agi: i64) -> Cents {
    let rates = rates(2026, filing_status, "CA").unwrap();
    compute_as(Standard, &[stub(agi, 0, [0; 5])], &[], &[], &rates)
        .federal
        .itemized
        .salt_cap
}

#[test]
fn salt_under_the_cap_and_charity_partly_under_its_floor() {
    let itemized = itemized(&[
        deduction(StateLocalTax, 1_100_000),
        deduction(MortgageInterest, 1_200_000),
        deduction(CharitableGift, 100_000),
    ]);
    assert_eq!(
        itemized.categories,
        [
            category(StateLocalTax, DERIVED + 1_100_000, 0),
            category(MortgageInterest, 1_200_000, 0),
            category(CharitableGift, 100_000, -CHARITY_FLOOR),
            category(MedicalExpense, 0, 0),
            category(Other, 0, 0),
        ]
    );
    assert_eq!(itemized.salt_cap, Cents(SINGLE_SALT_CAP));
    // 1,956,625 + 1,200,000 + (100,000 - 60,241)
    assert_eq!(itemized.total, Cents(3_196_384));
}

#[test]
fn salt_over_the_cap_and_medical_above_its_floor() {
    let itemized = itemized(&[
        deduction(StateLocalTax, 3_000_000),
        deduction(StateLocalTax, 500_000),
        deduction(MortgageInterest, 1_200_000),
        deduction(CharitableGift, 100_000),
        deduction(MedicalExpense, 1_500_000),
        deduction(Other, 25_000),
    ]);
    assert_eq!(
        itemized.categories,
        [
            // 856,625 + 3,500,000 = 4,356,625, which is 316,625 over the cap.
            category(StateLocalTax, 4_356_625, -316_625),
            category(MortgageInterest, 1_200_000, 0),
            category(CharitableGift, 100_000, -CHARITY_FLOOR),
            category(MedicalExpense, 1_500_000, -MEDICAL_FLOOR),
            category(Other, 25_000, 0),
        ]
    );
    // 4,040,000 + 1,200,000 + 39,759 + 596,392 + 25,000
    assert_eq!(itemized.total, Cents(5_901_151));
}

#[test]
fn floors_swallow_amounts_under_them_and_ignore_a_negative_agi() {
    let swallowed = itemized(&[deduction(CharitableGift, 43_210), deduction(MedicalExpense, 900_000)]);
    assert_eq!(
        swallowed.categories[2..4],
        [
            category(CharitableGift, 43_210, -43_210),
            category(MedicalExpense, 900_000, -900_000)
        ]
    );
    assert_eq!(swallowed.total, Cents(DERIVED));

    let deductions = [deduction(CharitableGift, 10_000), deduction(MedicalExpense, 20_000)];
    let loss = [item(TaxItemGroup::LongTermCapitalGain, -100_000)];
    let computation = compute_as(Itemized, &[], &loss, &deductions, &ca_2026());
    assert_eq!(computation.income.federal_agi, Cents(-100_000));
    assert_eq!(computation.federal.itemized.total, Cents(30_000));
    assert_eq!(computation.federal.taxable_income, ZERO);
}

#[test]
fn derived_amounts_alone_stay_under_the_standard_deduction() {
    let derived_only = itemized(&[]);
    assert_eq!(
        derived(&derived_only),
        [Cents(STATE_WITHHELD), Cents(SDI_WITHHELD), ZERO]
    );
    assert_eq!(
        derived_only.categories,
        [
            category(StateLocalTax, DERIVED, 0),
            category(MortgageInterest, 0, 0),
            category(CharitableGift, 0, 0),
            category(MedicalExpense, 0, 0),
            category(Other, 0, 0),
        ]
    );
    assert_eq!(derived_only.total, Cents(DERIVED));
    assert!(derived_only.total < Cents(SINGLE_STANDARD_DEDUCTION));

    let payments = [item(TaxItemGroup::StateEstimatedPayment, 50_000)];
    let with_payments = compute_as(Standard, &[pay_stub()], &payments, &[], &ca_2026())
        .federal
        .itemized;
    assert_eq!(
        derived(&with_payments),
        [Cents(STATE_WITHHELD), Cents(SDI_WITHHELD), Cents(50_000)]
    );
    assert_eq!(
        with_payments.categories[0],
        category(StateLocalTax, DERIVED + 50_000, 0)
    );
}

#[test]
fn a_negative_state_estimated_payment_counts_as_zero_state_and_local_tax() {
    let payments = [
        item(TaxItemGroup::StateEstimatedPayment, 10_000),
        item(TaxItemGroup::StateEstimatedPayment, -50_000),
    ];
    let deductions = [deduction(StateLocalTax, 30_000)];
    let computation = compute_as(Itemized, &[pay_stub()], &payments, &deductions, &ca_2026());
    let itemized = &computation.federal.itemized;
    assert_eq!(derived(itemized), [Cents(STATE_WITHHELD), Cents(SDI_WITHHELD), ZERO]);
    assert_eq!(itemized.categories[0], category(StateLocalTax, DERIVED + 30_000, 0));
    assert_eq!(computation.federal.deduction, Cents(DERIVED + 30_000));
    assert_eq!(computation.state.estimated_payments, Cents(-40_000));

    let only_negative = compute_as(Itemized, &[], &payments, &[], &ca_2026());
    assert_eq!(only_negative.federal.deduction, ZERO);
    assert_eq!(only_negative.federal.itemized.total, ZERO);
}

#[test]
fn itemized_is_honoured_when_smaller_and_standard_still_reports_the_itemized_total() {
    let smaller = compute_as(Itemized, &[pay_stub()], &[], &[], &ca_2026()).federal;
    assert_eq!(smaller.deduction_method, Itemized);
    assert_eq!(smaller.standard_deduction, Cents(SINGLE_STANDARD_DEDUCTION));
    assert_eq!(smaller.deduction, Cents(DERIVED));
    assert_eq!(smaller.taxable_income, Cents(WAGES - DERIVED));
    // Taxable 111,914.75: 1,240 + 4,560 + 12,166 on the first three brackets, then 24% of 6,214.75 = 1,491.54.
    assert_eq!(smaller.total_income_tax, Cents(1_945_754));

    let deductions = [
        deduction(StateLocalTax, 1_100_000),
        deduction(MortgageInterest, 1_200_000),
    ];
    let standard = compute_as(Standard, &[pay_stub()], &[], &deductions, &ca_2026()).federal;
    assert_eq!(standard.deduction_method, Standard);
    assert_eq!(standard.deduction, Cents(SINGLE_STANDARD_DEDUCTION));
    assert_eq!(standard.taxable_income, Cents(WAGES - SINGLE_STANDARD_DEDUCTION));
    assert_eq!(standard.itemized.total, Cents(DERIVED + 2_300_000));

    let larger = compute_as(Itemized, &[pay_stub()], &[], &deductions, &ca_2026()).federal;
    assert_eq!(larger.deduction, Cents(DERIVED + 2_300_000));
    assert_eq!(larger.taxable_income, Cents(WAGES - DERIVED - 2_300_000));
    assert_eq!(larger.itemized, standard.itemized);
}

#[test]
fn salt_cap_phases_down_to_the_floor() {
    let single = |agi| salt_cap(FilingStatus::Single, agi);
    assert_eq!(single(50_500_000), Cents(4_040_000), "at the threshold");
    // 30% of the 40,000.01 over the threshold is 12,000.003, rounded to 12,000.00.
    assert_eq!(single(54_500_001), Cents(2_840_000));
    // 30% of 101,333.33 is 30,399.999, rounded to 30,400.00: exactly down to the floor.
    assert_eq!(single(60_633_333), Cents(1_000_000));
    assert_eq!(single(65_000_000), Cents(1_000_000), "never below the floor");

    let separately = |agi| salt_cap(FilingStatus::MarriedFilingSeparately, agi);
    assert_eq!(separately(9_000_000), Cents(2_020_000));
    assert_eq!(separately(25_250_000), Cents(2_020_000), "at the threshold");
    // 15% of the 10,000 over the threshold is 1,500; at 30% the cap would be 17,200.
    assert_eq!(separately(26_250_000), Cents(1_870_000));
    // 15% of 70,000 is 10,500; at 30% the cap would already sit on the floor.
    assert_eq!(separately(32_250_000), Cents(970_000));
    // 15% of 127,500 is 19,125, more than the cap has above the floor.
    assert_eq!(separately(38_000_000), Cents(500_000));

    for filing_status in [FilingStatus::MarriedFilingJointly, FilingStatus::HeadOfHousehold] {
        assert_eq!(salt_cap(filing_status, 54_500_000), Cents(2_840_000), "{filing_status}");
    }
}

#[test]
fn the_method_changes_nothing_outside_the_federal_computation() {
    let payments = [item(TaxItemGroup::StateEstimatedPayment, 50_000)];
    let deductions = [
        deduction(StateLocalTax, 3_500_000),
        deduction(MedicalExpense, 1_500_000),
    ];
    let standard = compute_as(Standard, &[pay_stub()], &payments, &deductions, &ca_2026());
    let itemized = compute_as(Itemized, &[pay_stub()], &payments, &deductions, &ca_2026());
    assert_eq!(standard.state, itemized.state);
    assert_eq!(standard.payroll, itemized.payroll);
    assert_eq!(standard.income, itemized.income);
    assert_eq!(standard.federal.itemized, itemized.federal.itemized);
    assert!(itemized.federal.taxable_income < standard.federal.taxable_income);
}

#[test]
fn state_and_local_tax_is_cut_only_past_the_cap() {
    let to_the_cap = SINGLE_SALT_CAP - DERIVED;
    assert_eq!(
        itemized(&[deduction(StateLocalTax, to_the_cap)]).categories[0],
        category(StateLocalTax, SINGLE_SALT_CAP, 0)
    );
    assert_eq!(
        itemized(&[deduction(StateLocalTax, to_the_cap), deduction(StateLocalTax, 1)]).categories[0],
        category(StateLocalTax, SINGLE_SALT_CAP + 1, -1)
    );
}
