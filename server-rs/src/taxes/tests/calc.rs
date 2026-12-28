use super::{ZERO, ca_2026, dividend, item, rates, stub};
use crate::{
    money::Cents,
    schema::{
        DeductionMethod, FilingStatus, StateTaxRates, TaxComputation, TaxDividend, TaxItem, TaxItemGroup, TaxPayStub,
        TaxRates,
    },
    taxes::{TaxInputs, calc::compute},
};

pub(super) fn compute_with(
    pay_stubs: &[TaxPayStub],
    dividends: &[TaxDividend],
    items: &[TaxItem],
    rates: &TaxRates,
) -> TaxComputation {
    compute(
        TaxInputs {
            pay_stubs,
            dividends,
            items,
            deductions: &[],
            deduction_method: DeductionMethod::Standard,
        },
        rates,
    )
}

#[test]
fn full_profile_reproduces_the_readme_formulas() {
    // Synthetic two-employer profile; expected figures computed independently from README §6 in cents.
    let pay_stubs = [
        TaxPayStub {
            other_pre_tax: Cents(120_000),
            ..stub(7_654_321, 750_000, [1_234_567, 474_568, 110_988, 382_716, 91_852])
        },
        stub(4_137_500, 2_400_000, [543_210, 256_525, 59_994, 165_498, 49_650]),
    ];
    let dividends = [
        dividend(234_567, 0, 234_567, 0),
        dividend(567_890, 510_000, 0, 0),
        dividend(321_045, 185_025, 0, 21_033),
        dividend(98_765, 0, 98_765, 0),
    ];
    let items = [
        item(TaxItemGroup::Interest, 2_917),
        item(TaxItemGroup::ShortTermCapitalGain, -642_000),
        item(TaxItemGroup::LongTermCapitalGain, 123_456),
    ];
    let computation = compute_with(&pay_stubs, &dividends, &items, &ca_2026());
    let (income, federal, payroll, state, totals) = (
        &computation.income,
        &computation.federal,
        &computation.payroll,
        &computation.state,
        &computation.totals,
    );

    assert_eq!(income.medicare_wages, Cents(11_791_821));
    assert_eq!(income.k401_deferrals, Cents(3_150_000));
    assert_eq!(income.other_pre_tax, Cents(120_000));
    assert_eq!(income.taxable_wages, Cents(8_521_821));
    assert_eq!(income.qualified_dividends, Cents(695_025));
    assert_eq!(income.non_qualified_dividends, Cents(527_242));
    assert_eq!(income.us_government_dividends, Cents(333_332));
    assert_eq!(income.foreign_tax_paid, Cents(21_033));
    assert_eq!(income.foreign_source_dividends, Cents(321_045));
    assert_eq!(income.hsa_contributions, ZERO);
    assert_eq!(income.net_capital_gain, Cents(-518_544));
    assert_eq!(income.capital_loss_deduction, Cents(-300_000));
    assert_eq!(income.federal_agi, Cents(9_447_005));
    assert_eq!(income.state_agi, Cents(9_113_673));
    assert_eq!(income.net_investment_income, Cents(925_184));
    assert_eq!(income.preferential_income, Cents(695_025));
    assert_eq!(income.gross_income, Cents(13_017_005));

    assert_eq!(federal.taxable_income, Cents(7_837_005));
    assert_eq!(federal.ordinary_taxable_income, Cents(7_141_980));
    assert_eq!(federal.preferential_taxable_income, Cents(695_025));
    assert_eq!(federal.ordinary_income_tax, Cents(1_042_436));
    assert_eq!(federal.preferential_tax, Cents(104_254));
    assert_eq!(federal.foreign_tax_credit, Cents(21_033), "under the $300 de minimis");
    assert_eq!(federal.foreign_tax_credit_limit, Cents(21_033));
    assert_eq!(federal.net_investment_income_tax, ZERO);
    assert_eq!(federal.total_income_tax, Cents(1_125_657));
    assert_eq!(federal.marginal_rate, 0.22);
    assert_eq!(federal.preferential_marginal_rate, 0.15);
    assert!((federal.effective_rate - 0.119_155).abs() < 0.000_001);
    assert_eq!(federal.withheld, Cents(1_777_777));
    assert_eq!(federal.owed, Cents(-652_120));
    assert_eq!(federal.safe_harbor_liability, Cents(1_013_091));
    assert_eq!(federal.safe_harbor_shortfall, ZERO);

    assert_eq!(payroll.social_security_tax, Cents(731_093));
    assert_eq!(payroll.medicare_tax, Cents(170_982));
    assert_eq!(payroll.additional_medicare_tax, ZERO);
    assert_eq!(payroll.total_liability, Cents(902_075));
    assert_eq!(payroll.total_withheld, Cents(902_075));
    assert_eq!(payroll.owed, ZERO);

    assert_eq!(state.state, "CA");
    assert_eq!(state.taxable_income, Cents(8_523_673));
    assert_eq!(state.bracket_tax, Cents(424_457));
    assert_eq!(state.exemption_credit, Cents(15_800));
    assert_eq!(state.income_tax, Cents(408_657));
    assert_eq!(state.marginal_rate, 0.093);
    assert_eq!(state.withheld, Cents(548_214));
    assert_eq!(state.owed, Cents(-139_557));
    assert_eq!(state.sdi_withheld, Cents(141_502));

    assert_eq!(totals.total_taxes, Cents(2_577_891));
    assert_eq!(totals.total_owed, Cents(-791_677));
    assert!((totals.effective_rate_of_gross_income - 0.198_040).abs() < 0.000_001);
}

#[test]
fn zero_income_computes_to_zero() {
    let computation = compute_with(&[], &[], &[], &ca_2026());
    assert_eq!(computation.federal.total_income_tax, ZERO);
    assert_eq!(computation.federal.marginal_rate, 0.0);
    assert_eq!(computation.federal.preferential_marginal_rate, 0.0);
    assert_eq!(computation.federal.effective_rate, 0.0);
    assert_eq!(computation.state.marginal_rate, 0.0);
    assert_eq!(computation.totals.total_taxes, ZERO);
    assert_eq!(computation.totals.effective_rate_of_gross_income, 0.0);
}

#[test]
fn bracket_boundaries_and_cumulative_tax() {
    let rates = ca_2026();
    // Taxable income exactly on the 10%/12% boundary stays in the 10% bracket.
    let computation = compute_with(&[stub(2_850_000, 0, [0; 5])], &[], &[], &rates);
    assert_eq!(computation.federal.ordinary_taxable_income, Cents(1_240_000));
    assert_eq!(computation.federal.ordinary_income_tax, Cents(124_000));
    assert_eq!(computation.federal.marginal_rate, 0.10);
    let computation = compute_with(&[stub(2_850_001, 0, [0; 5])], &[], &[], &rates);
    assert_eq!(computation.federal.marginal_rate, 0.12);

    let brackets = &rates.federal.income_brackets;
    assert_eq!(brackets[0].cumulative_tax, ZERO);
    assert_eq!(brackets[1].cumulative_tax, Cents(124_000));
    assert_eq!(brackets[2].cumulative_tax, Cents(124_000 + 456_000));
    assert_eq!(brackets[6].to, None);
    assert_eq!(
        rates.state.note.as_deref().map(|note| note.contains("Mental Health")),
        Some(true)
    );
}

#[test]
fn preferential_income_straddles_the_fifteen_to_twenty_boundary() {
    let computation = compute_with(
        &[stub(51_610_000, 0, [0; 5])],
        &[dividend(10_000_000, 10_000_000, 0, 0)],
        &[],
        &ca_2026(),
    );
    assert_eq!(computation.federal.ordinary_taxable_income, Cents(50_000_000));
    assert_eq!(computation.federal.preferential_taxable_income, Cents(10_000_000));
    assert_eq!(computation.federal.preferential_tax, Cents(682_500 + 1_090_000));
    assert_eq!(computation.federal.preferential_marginal_rate, 0.20);
    assert_eq!(computation.federal.net_investment_income_tax, Cents(380_000));
}

#[test]
fn net_investment_income_tax_is_limited_by_agi_over_the_threshold() {
    // AGI 210k with 50k of investment income: only the 10k above the 200k threshold is taxed.
    let computation = compute_with(
        &[stub(16_000_000, 0, [0; 5])],
        &[dividend(5_000_000, 0, 0, 0)],
        &[],
        &ca_2026(),
    );
    assert_eq!(computation.income.federal_agi, Cents(21_000_000));
    assert_eq!(computation.income.net_investment_income, Cents(5_000_000));
    assert_eq!(computation.federal.net_investment_income_tax, Cents(38_000));
}

#[test]
fn k401_deferrals_are_capped_at_the_limit() {
    let computation = compute_with(&[stub(10_000_000, 3_000_000, [0; 5])], &[], &[], &ca_2026());
    assert_eq!(computation.income.k401_deferrals, Cents(2_450_000));
    assert_eq!(computation.income.taxable_wages, Cents(7_550_000));
    assert_eq!(computation.income.federal_agi, Cents(7_550_000));
}

#[test]
fn preferential_marginal_rate_is_zero_without_preferential_income() {
    // Ordinary income alone sits above the 0% preferential bracket, but nothing is taxed at those rates.
    let computation = compute_with(&[stub(10_000_000, 0, [0; 5])], &[], &[], &ca_2026());
    assert!(computation.federal.ordinary_taxable_income > Cents(4_945_000));
    assert_eq!(computation.federal.preferential_taxable_income, ZERO);
    assert_eq!(computation.federal.preferential_marginal_rate, 0.0);
}

#[test]
fn net_loss_beyond_the_cap_and_offsetting_gains() {
    let rates = ca_2026();
    let loss = compute_with(
        &[],
        &[],
        &[
            item(TaxItemGroup::ShortTermCapitalGain, -1_000_000),
            item(TaxItemGroup::LongTermCapitalGain, -500_000),
        ],
        &rates,
    );
    assert_eq!(loss.income.capital_loss_deduction, Cents(-300_000));
    assert_eq!(loss.income.federal_agi, Cents(-300_000));
    assert_eq!(loss.federal.taxable_income, ZERO);
    assert_eq!(loss.federal.effective_rate, 0.0);
    assert_eq!(loss.totals.effective_rate_of_gross_income, 0.0);

    let offset = compute_with(
        &[],
        &[],
        &[
            item(TaxItemGroup::ShortTermCapitalGain, -200_000),
            item(TaxItemGroup::LongTermCapitalGain, 500_000),
        ],
        &rates,
    );
    assert_eq!(offset.income.ordinary_short_term_gain, ZERO);
    assert_eq!(offset.income.preferential_long_term_gain, Cents(300_000));
    assert_eq!(offset.income.gross_income, Cents(300_000));
}

#[test]
fn other_wages_count_toward_agi_and_net_investment_income() {
    let computation = compute_with(
        &[stub(10_000_000, 0, [0; 5])],
        &[dividend(100_000, 0, 0, 0)],
        &[
            item(TaxItemGroup::OtherWages, 500_000),
            item(TaxItemGroup::FederalEstimatedPayment, 100_000),
            item(TaxItemGroup::StateEstimatedPayment, 50_000),
        ],
        &ca_2026(),
    );
    assert_eq!(computation.income.taxable_wages, Cents(10_500_000));
    assert_eq!(computation.income.federal_agi, Cents(10_600_000));
    assert_eq!(
        computation.income.net_investment_income,
        Cents(600_000),
        "AGI less W-2 wages only"
    );
    assert_eq!(computation.income.gross_income, Cents(10_100_000));
    assert_eq!(computation.federal.estimated_payments, Cents(100_000));
    assert_eq!(computation.state.estimated_payments, Cents(50_000));
    assert_eq!(
        computation.federal.safe_harbor_shortfall,
        computation.federal.safe_harbor_liability - Cents(100_000)
    );
}

fn without_state_tax(state: &str) -> TaxRates {
    TaxRates {
        state: StateTaxRates {
            state: state.to_owned(),
            standard_deduction: ZERO,
            sdi_rate: 0.0,
            personal_exemption_credit: ZERO,
            exemption_phase_out_threshold: ZERO,
            exemption_phase_out_step: ZERO,
            exemption_phase_out_reduction: ZERO,
            income_brackets: Vec::new(),
            note: None,
        },
        ..ca_2026()
    }
}

#[test]
fn a_state_without_brackets_owes_no_income_tax() {
    let computation = compute_with(&[stub(10_000_000, 0, [0; 5])], &[], &[], &without_state_tax("TX"));
    assert_eq!(computation.state.taxable_income, Cents(10_000_000));
    assert_eq!(computation.state.bracket_tax, ZERO);
    assert_eq!(computation.state.exemption_credit, ZERO);
    assert_eq!(computation.state.income_tax, ZERO);
    assert_eq!(computation.state.marginal_rate, 0.0);
}

fn with_foreign_tax(foreign_tax_paid: i64, rates: &TaxRates) -> TaxComputation {
    compute_with(
        &[stub(10_000_000, 0, [0; 5])],
        &[dividend(100_000, 0, 0, foreign_tax_paid)],
        &[],
        rates,
    )
}

#[test]
fn foreign_tax_under_the_de_minimis_is_credited_in_full() {
    let rates = ca_2026();
    let credited = with_foreign_tax(30_000, &rates);
    let uncredited = with_foreign_tax(0, &rates);
    assert_eq!(credited.income.foreign_source_dividends, Cents(100_000));
    assert_eq!(uncredited.income.foreign_source_dividends, ZERO);
    assert_eq!(credited.federal.foreign_tax_credit_limit, Cents(30_000));
    assert_eq!(credited.federal.foreign_tax_credit, Cents(30_000));
    assert_eq!(uncredited.federal.foreign_tax_credit, ZERO);
    assert_eq!(
        credited.federal.ordinary_income_tax,
        uncredited.federal.ordinary_income_tax
    );
    assert_eq!(
        credited.federal.net_investment_income_tax,
        uncredited.federal.net_investment_income_tax
    );
    assert_eq!(
        credited.federal.total_income_tax,
        uncredited.federal.total_income_tax - Cents(30_000)
    );
    assert_eq!(credited.federal.owed, uncredited.federal.owed - Cents(30_000));
}

#[test]
fn foreign_tax_over_the_de_minimis_is_capped_at_the_form_1116_limit() {
    // $1,000 of foreign-source dividends against $84,900 taxable income caps the credit at that share of the $13,390 regular tax.
    let computation = with_foreign_tax(50_000, &ca_2026());
    let federal = &computation.federal;
    assert_eq!(federal.taxable_income, Cents(8_490_000));
    assert_eq!(federal.ordinary_income_tax, Cents(1_339_000));
    assert_eq!(federal.foreign_tax_credit_limit, Cents(15_772));
    assert_eq!(federal.foreign_tax_credit, Cents(15_772));
    assert_eq!(federal.net_investment_income_tax, ZERO);
    assert_eq!(
        federal.total_income_tax,
        federal.ordinary_income_tax + federal.preferential_tax - federal.foreign_tax_credit
            + federal.net_investment_income_tax
    );
    assert_eq!(federal.total_income_tax, Cents(1_323_228));
}

#[test]
fn foreign_tax_credit_never_offsets_niit() {
    // AGI 410k with 210k of dividends, $1,000 of them foreign-source: the $500 foreign tax is limited,
    // and NIIT stays at 3.8% of the 210k over the threshold.
    let computation = compute_with(
        &[stub(20_000_000, 0, [0; 5])],
        &[dividend(20_900_000, 0, 0, 0), dividend(100_000, 0, 0, 50_000)],
        &[],
        &ca_2026(),
    );
    let federal = &computation.federal;
    assert_eq!(federal.net_investment_income_tax, Cents(798_000));
    assert!(federal.foreign_tax_credit > ZERO && federal.foreign_tax_credit < Cents(50_000));
    assert_eq!(
        federal.total_income_tax,
        federal.ordinary_income_tax + federal.preferential_tax - federal.foreign_tax_credit + Cents(798_000)
    );
}

#[test]
fn married_filing_jointly_doubles_the_de_minimis() {
    let joint = rates(2026, FilingStatus::MarriedFilingJointly, "CA").unwrap();
    assert_eq!(joint.federal.foreign_tax_credit_de_minimis, Cents(60_000));
    assert_eq!(ca_2026().federal.foreign_tax_credit_de_minimis, Cents(30_000));
    let computation = with_foreign_tax(50_000, &joint);
    assert_eq!(computation.federal.foreign_tax_credit, Cents(50_000));
    assert!(with_foreign_tax(60_001, &joint).federal.foreign_tax_credit < Cents(60_001));
}

#[test]
fn california_exemption_credit_phases_out_in_steps_of_federal_agi() {
    let rates = ca_2026();
    assert_eq!(rates.state.personal_exemption_credit, Cents(15_800));
    assert_eq!(rates.state.exemption_phase_out_threshold, Cents(24_485_700));
    assert_eq!(rates.state.exemption_phase_out_step, Cents(250_000));
    assert_eq!(rates.state.exemption_phase_out_reduction, Cents(600));
    let below = compute_with(&[stub(10_000_000, 0, [0; 5])], &[], &[], &rates);
    assert_eq!(below.state.exemption_credit, Cents(15_800));
    assert_eq!(below.state.income_tax, below.state.bracket_tax - Cents(15_800));
    for (over, credit) in [(0, 15_800), (1, 15_200), (250_000, 15_200), (250_001, 14_600)] {
        let computation = compute_with(&[stub(24_485_700 + over, 0, [0; 5])], &[], &[], &rates);
        assert_eq!(computation.income.federal_agi, Cents(24_485_700 + over));
        assert_eq!(computation.state.exemption_credit, Cents(credit), "{over} over");
        assert_eq!(
            computation.state.income_tax,
            computation.state.bracket_tax - Cents(credit),
            "{over} over"
        );
    }
    let huge = compute_with(&[stub(100_000_000, 0, [0; 5])], &[], &[], &rates);
    assert_eq!(huge.state.exemption_credit, ZERO);
    assert_eq!(huge.state.income_tax, huge.state.bracket_tax);
}

#[test]
fn california_exemption_credit_is_capped_at_the_bracket_tax() {
    // $6,000 of wages leaves $100 taxable at 1%: the $158 credit cannot exceed the $1.00 of tax.
    let computation = compute_with(&[stub(600_000, 0, [0; 5])], &[], &[], &ca_2026());
    assert_eq!(computation.state.bracket_tax, Cents(100));
    assert_eq!(computation.state.exemption_credit, Cents(100));
    assert_eq!(computation.state.income_tax, ZERO);
    assert_eq!(computation.state.owed, ZERO);
}

#[test]
fn hsa_contributions_are_added_back_to_california_agi_only() {
    let stubs = [TaxPayStub {
        hsa_contributions: Cents(300_000),
        ..stub(10_000_000, 0, [0; 5])
    }];
    let california = compute_with(&stubs, &[dividend(50_000, 0, 20_000, 0)], &[], &ca_2026());
    assert_eq!(california.income.hsa_contributions, Cents(300_000));
    assert_eq!(california.income.federal_agi, Cents(10_050_000));
    assert_eq!(california.income.state_agi, Cents(10_050_000 - 20_000 + 300_000));
    assert_eq!(california.state.agi, Cents(10_330_000));

    let new_york = compute_with(&stubs, &[dividend(50_000, 0, 20_000, 0)], &[], &without_state_tax("NY"));
    assert_eq!(new_york.income.hsa_contributions, Cents(300_000));
    assert_eq!(new_york.income.federal_agi, Cents(10_050_000));
    assert_eq!(new_york.income.state_agi, Cents(10_030_000));
}
