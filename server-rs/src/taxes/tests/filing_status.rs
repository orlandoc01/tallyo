use super::{calc::compute_with, dividend, item, rates, stub};
use crate::{
    money::Cents,
    schema::{FilingStatus, TaxItemGroup},
};

#[test]
fn each_filing_status_applies_its_own_tables() {
    // 600,000 wages, 120,000 dividends (100,000 qualified), 5,000 interest and a 10,000 short-term loss.
    // Expected cents computed independently from README §1.4 as corrected in the implementation plan.
    for (
        filing_status,
        [
            loss,
            taxable,
            ordinary,
            preferential,
            investment,
            medicare,
            state_taxable,
            state_tax,
        ],
    ) in [
        (
            FilingStatus::MarriedFilingJointly,
            [
                -300_000, 68_980_000, 14_396_850, 1_880_500, 463_600, 315_000, 71_020_000, 5_868_372,
            ],
        ),
        (
            FilingStatus::MarriedFilingSeparately,
            [
                -150_000, 70_740_000, 18_582_025, 2_000_000, 469_300, 427_500, 71_760_000, 6_895_600,
            ],
        ),
        (
            FilingStatus::HeadOfHousehold,
            [
                -300_000, 69_785_000, 17_620_850, 2_000_000, 463_600, 360_000, 71_020_000, 6_811_980,
            ],
        ),
    ] {
        let computation = compute_with(
            &[stub(60_000_000, 0, [0; 5])],
            &[dividend(12_000_000, 10_000_000, 0, 0)],
            &[
                item(TaxItemGroup::Interest, 500_000),
                item(TaxItemGroup::ShortTermCapitalGain, -1_000_000),
            ],
            &rates(2026, filing_status, "CA").unwrap(),
        );
        assert_eq!(
            [
                computation.income.capital_loss_deduction,
                computation.federal.taxable_income,
                computation.federal.ordinary_income_tax,
                computation.federal.preferential_tax,
                computation.federal.net_investment_income_tax,
                computation.payroll.additional_medicare_tax,
                computation.state.taxable_income,
                computation.state.income_tax,
            ],
            [
                loss,
                taxable,
                ordinary,
                preferential,
                investment,
                medicare,
                state_taxable,
                state_tax
            ]
            .map(Cents),
            "{filing_status}"
        );
    }
}

#[test]
fn california_tables_by_filing_status() {
    let ca = |filing_status| rates(2026, filing_status, "CA").unwrap().state;
    let (single, joint, head) = (
        ca(FilingStatus::Single),
        ca(FilingStatus::MarriedFilingJointly),
        ca(FilingStatus::HeadOfHousehold),
    );
    assert_eq!(ca(FilingStatus::MarriedFilingSeparately), single);

    assert_eq!(joint.standard_deduction, Cents(1_180_000));
    let (doubled, surcharged) = joint.income_brackets.split_at(8);
    for (doubled, bracket) in doubled.iter().zip(&single.income_brackets) {
        assert_eq!(
            (doubled.from, doubled.rate),
            (bracket.from + bracket.from, bracket.rate)
        );
    }
    assert_eq!(
        surcharged
            .iter()
            .map(|bracket| (bracket.from, bracket.rate))
            .collect::<Vec<_>>(),
        [(Cents(100_000_000), 0.123), (Cents(153_642_600), 0.133)],
        "the surcharge threshold is not doubled"
    );
    assert_eq!(
        joint.note.as_deref(),
        Some(
            "Rows above $1,000,000 include the 1% Mental Health Services surcharge. The exemption credit phase-out threshold uses the 2025 FTB figure pending the 2026 release."
        )
    );
    assert_eq!(
        (
            joint.personal_exemption_credit,
            joint.exemption_phase_out_threshold,
            joint.exemption_phase_out_reduction
        ),
        (Cents(31_600), Cents(48_971_900), Cents(1_200))
    );
    for (wages, state_tax, marginal_rate) in [(125_000_000, 11_803_300, 0.123), (250_000_000, 28_130_074, 0.133)] {
        let computation = compute_with(
            &[stub(wages, 0, [0; 5])],
            &[],
            &[],
            &rates(2026, FilingStatus::MarriedFilingJointly, "CA").unwrap(),
        );
        assert_eq!(computation.state.income_tax, Cents(state_tax), "{wages}");
        assert_eq!(computation.state.marginal_rate, marginal_rate, "{wages}");
    }

    assert_eq!(head.standard_deduction, Cents(1_180_000));
    assert_eq!(head.exemption_phase_out_threshold, Cents(36_729_100));
    assert_eq!(head.income_brackets, single.income_brackets);
    let note = head.note.unwrap();
    assert!(
        note.contains("single-filer table") && note.contains("head-of-household"),
        "{note}"
    );
    assert!(!single.note.unwrap().contains("single-filer"));
}

#[test]
fn federal_ordinary_tables_accumulate_to_the_irs_base_amounts() {
    for (filing_status, cumulative) in [
        (
            FilingStatus::Single,
            [0, 124_000, 580_000, 1_796_600, 4_102_400, 5_844_800, 19_297_925],
        ),
        (
            FilingStatus::MarriedFilingJointly,
            [0, 248_000, 1_160_000, 3_593_200, 8_204_800, 11_689_600, 20_658_350],
        ),
        (
            FilingStatus::MarriedFilingSeparately,
            [0, 124_000, 580_000, 1_796_600, 4_102_400, 5_844_800, 10_329_175],
        ),
        (
            FilingStatus::HeadOfHousehold,
            [0, 177_000, 774_000, 1_615_500, 3_920_700, 5_663_100, 19_117_100],
        ),
    ] {
        let federal = rates(2026, filing_status, "CA").unwrap().federal;
        assert_eq!(
            federal
                .income_brackets
                .iter()
                .map(|bracket| bracket.cumulative_tax)
                .collect::<Vec<_>>(),
            cumulative.map(Cents),
            "{filing_status}"
        );
    }
}

#[test]
fn preferential_income_crosses_each_status_zero_rate_bound() {
    // Wages put ordinary taxable income 10,000 under the 0% bound; 20,000 of qualified dividends straddle it.
    for (filing_status, wages) in [
        (FilingStatus::MarriedFilingJointly, 12_110_000),
        (FilingStatus::MarriedFilingSeparately, 5_555_000),
        (FilingStatus::HeadOfHousehold, 8_035_000),
    ] {
        let computation = compute_with(
            &[stub(wages, 0, [0; 5])],
            &[dividend(2_000_000, 2_000_000, 0, 0)],
            &[],
            &rates(2026, filing_status, "CA").unwrap(),
        );
        assert_eq!(
            computation.federal.preferential_taxable_income,
            Cents(2_000_000),
            "{filing_status}"
        );
        assert_eq!(computation.federal.preferential_tax, Cents(150_000), "{filing_status}");
        assert_eq!(computation.federal.preferential_marginal_rate, 0.15, "{filing_status}");
    }
}

#[test]
fn head_of_household_top_bracket_starts_at_640_600() {
    let head = rates(2026, FilingStatus::HeadOfHousehold, "CA").unwrap();
    let at_the_bound = compute_with(&[stub(66_475_000, 0, [0; 5])], &[], &[], &head);
    assert_eq!(at_the_bound.federal.ordinary_income_tax, Cents(19_117_100));
    assert_eq!(at_the_bound.federal.marginal_rate, 0.35);
    let above = compute_with(&[stub(66_575_000, 0, [0; 5])], &[], &[], &head);
    assert_eq!(above.federal.ordinary_income_tax, Cents(19_154_100));
    assert_eq!(above.federal.marginal_rate, 0.37);
}
