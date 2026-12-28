use super::rates;
use crate::{money::Cents, schema::FilingStatus};

/// FTB Tax News "2026 Indexing" (2025): single-filer CA standard deduction, exemption credit, and
/// bracket thresholds through the unindexed $1,000,000 Mental Health Services surcharge threshold.
/// Adding a new year means adding a row here, pinned to that year's FTB-published figures rather
/// than copied forward from the prior year.
struct YearFixture {
    year: i32,
    single_standard_deduction: i64,
    single_personal_exemption_credit: i64,
    single_brackets: &'static [(i64, f64)],
}

const YEARS: &[YearFixture] = &[YearFixture {
    year: 2026,
    single_standard_deduction: 5_900,
    single_personal_exemption_credit: 158,
    single_brackets: &[
        (0, 0.01),
        (11_456, 0.02),
        (27_157, 0.04),
        (42_861, 0.06),
        (59_498, 0.08),
        (75_197, 0.093),
        (384_109, 0.103),
        (460_927, 0.113),
        (768_213, 0.123),
        (1_000_000, 0.133),
    ],
}];

fn dollars(amount: i64) -> Cents {
    Cents(amount * 100)
}

#[test]
fn california_single_table_pins_ftb_published_figures() {
    for fixture in YEARS {
        let single = rates(fixture.year, FilingStatus::Single, "CA").unwrap().state;
        assert_eq!(
            single.standard_deduction,
            dollars(fixture.single_standard_deduction),
            "{} standard deduction",
            fixture.year
        );
        assert_eq!(
            single.personal_exemption_credit,
            dollars(fixture.single_personal_exemption_credit),
            "{} exemption credit",
            fixture.year
        );
        let actual: Vec<(Cents, f64)> = single
            .income_brackets
            .iter()
            .map(|bracket| (bracket.from, bracket.rate))
            .collect();
        let expected: Vec<(Cents, f64)> = fixture
            .single_brackets
            .iter()
            .map(|&(from, rate)| (dollars(from), rate))
            .collect();
        assert_eq!(actual, expected, "{} brackets", fixture.year);
    }
}

#[test]
fn california_married_filing_jointly_doubles_the_single_filer_figures() {
    for fixture in YEARS {
        let single = rates(fixture.year, FilingStatus::Single, "CA").unwrap().state;
        let joint = rates(fixture.year, FilingStatus::MarriedFilingJointly, "CA")
            .unwrap()
            .state;
        assert_eq!(
            joint.standard_deduction,
            single.standard_deduction + single.standard_deduction,
            "{} standard deduction",
            fixture.year
        );
        assert_eq!(
            joint.personal_exemption_credit,
            single.personal_exemption_credit + single.personal_exemption_credit,
            "{} exemption credit",
            fixture.year
        );
        for (doubled, bracket) in joint.income_brackets.iter().zip(&single.income_brackets).take(8) {
            assert_eq!(
                (doubled.from, doubled.rate),
                (bracket.from + bracket.from, bracket.rate),
                "{} doubled bracket",
                fixture.year
            );
        }
    }
}

#[test]
fn california_head_of_household_standard_deduction_matches_married_filing_jointly() {
    for fixture in YEARS {
        let joint = rates(fixture.year, FilingStatus::MarriedFilingJointly, "CA")
            .unwrap()
            .state;
        let head = rates(fixture.year, FilingStatus::HeadOfHousehold, "CA").unwrap().state;
        assert_eq!(head.standard_deduction, joint.standard_deduction, "{}", fixture.year);
    }
}

/// 26 U.S.C. 164(b)(6)-(7), 170(b)(1)(I) and 213(a) for tax year 2026; married filing separately halves the
/// state-and-local-tax figures, the phase-down rate included.
#[test]
fn itemized_deduction_constants_by_filing_status() {
    for (filing_status, cap, threshold, floor, phase_down_rate) in [
        (FilingStatus::Single, 40_400, 505_000, 10_000, 0.30),
        (FilingStatus::MarriedFilingJointly, 40_400, 505_000, 10_000, 0.30),
        (FilingStatus::MarriedFilingSeparately, 20_200, 252_500, 5_000, 0.15),
        (FilingStatus::HeadOfHousehold, 40_400, 505_000, 10_000, 0.30),
    ] {
        let federal = rates(2026, filing_status, "CA").unwrap().federal;
        assert_eq!(
            (
                federal.salt_deduction_cap,
                federal.salt_phase_down_threshold,
                federal.salt_deduction_floor
            ),
            (dollars(cap), dollars(threshold), dollars(floor)),
            "{filing_status}"
        );
        assert_eq!(
            (
                federal.salt_phase_down_rate,
                federal.charitable_floor_rate,
                federal.medical_floor_rate
            ),
            (phase_down_rate, 0.005, 0.075),
            "{filing_status}"
        );
    }
}
