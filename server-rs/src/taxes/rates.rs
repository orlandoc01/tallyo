use std::sync::LazyLock;

use anyhow::Result;

use crate::{
    apierror::ApiError,
    money::Cents,
    schema::{FederalTaxRates, FilingStatus, StateTaxRates, TaxBracket, TaxRates},
};

pub(crate) const INVALID_STATE: &str = "state must be a two-letter USPS code";

type BracketTable = &'static [(i64, f64)];

const FEDERAL_2026_SINGLE: BracketTable = &[
    (0, 0.10),
    (12_400, 0.12),
    (50_400, 0.22),
    (105_700, 0.24),
    (201_775, 0.32),
    (256_225, 0.35),
    (640_600, 0.37),
];
const FEDERAL_2026_MARRIED_JOINTLY: BracketTable = &[
    (0, 0.10),
    (24_800, 0.12),
    (100_800, 0.22),
    (211_400, 0.24),
    (403_550, 0.32),
    (512_450, 0.35),
    (768_700, 0.37),
];
const FEDERAL_2026_MARRIED_SEPARATELY: BracketTable = &[
    (0, 0.10),
    (12_400, 0.12),
    (50_400, 0.22),
    (105_700, 0.24),
    (201_775, 0.32),
    (256_225, 0.35),
    (384_350, 0.37),
];
const FEDERAL_2026_HEAD_OF_HOUSEHOLD: BracketTable = &[
    (0, 0.10),
    (17_700, 0.12),
    (67_450, 0.22),
    (105_700, 0.24),
    (201_750, 0.32),
    (256_200, 0.35),
    (640_600, 0.37),
];
// The 13.3% top row folds the 1% Mental Health Services surcharge on income over $1,000,000 into the 12.3% bracket.
// FTB Tax News "2026 Indexing": standard deduction $5,900, exemption credit $158, brackets through the $1,000,000
// surcharge threshold indexed for 2026; the surcharge threshold itself is statutorily fixed, not indexed.
const CA_2026_SINGLE: BracketTable = &[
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
];
// California statute fixes MFJ brackets at exactly double the single-filer brackets below the unindexed
// $1,000,000 surcharge threshold; the 12.3% and 13.3% rows fold the surcharge into the 11.3% and 12.3% brackets.
const CA_2026_MARRIED_JOINTLY: BracketTable = &[
    (0, 0.01),
    (22_912, 0.02),
    (54_314, 0.04),
    (85_722, 0.06),
    (118_996, 0.08),
    (150_394, 0.093),
    (768_218, 0.103),
    (921_854, 0.113),
    (1_000_000, 0.123),
    (1_536_426, 0.133),
];
const CA_NOTE: &str = "Top row includes the 1% Mental Health Services surcharge on taxable income over $1,000,000.";
const CA_MARRIED_JOINTLY_NOTE: &str = "Rows above $1,000,000 include the 1% Mental Health Services surcharge.";
const CA_HEAD_OF_HOUSEHOLD_NOTE: &str = "Top row includes the 1% Mental Health Services surcharge on taxable income over $1,000,000. Brackets are the single-filer table, pending the FTB head-of-household table.";
const CA_EXEMPTION_NOTE: &str =
    "The exemption credit phase-out threshold uses the 2025 FTB figure pending the 2026 release.";
const CA_EXEMPTION_PHASE_OUT_STEP: i64 = 2_500;

struct FederalTable {
    standard_deduction: i64,
    // The additional Medicare and net investment income taxes share one threshold per filing status.
    surtax_threshold: i64,
    capital_loss_deduction_cap: i64,
    foreign_tax_credit_de_minimis: i64,
    // 26 U.S.C. 164(b)(6)-(7) (Pub. L. 119-21) and the Schedule A line 5e worksheet: for 2026 a $40,400 limit, less
    // 30% of modified AGI over $505,000, not below $10,000. Married filing separately halves the threshold and then
    // the result, so its figures are half and its rate is 0.15. This model uses AGI for modified AGI.
    salt_deduction_cap: i64,
    salt_phase_down_threshold: i64,
    salt_phase_down_rate: f64,
    salt_deduction_floor: i64,
    income: BracketTable,
    preferential: BracketTable,
}

struct StateTable {
    standard_deduction: i64,
    personal_exemption_credit: i64,
    exemption_phase_out_threshold: i64,
    exemption_phase_out_reduction: i64,
    income: BracketTable,
    note: &'static str,
}

const FEDERAL_2026_TABLE_SINGLE: FederalTable = FederalTable {
    standard_deduction: 16_100,
    surtax_threshold: 200_000,
    capital_loss_deduction_cap: 3_000,
    foreign_tax_credit_de_minimis: 300,
    salt_deduction_cap: 40_400,
    salt_phase_down_threshold: 505_000,
    salt_phase_down_rate: 0.30,
    salt_deduction_floor: 10_000,
    income: FEDERAL_2026_SINGLE,
    preferential: &[(0, 0.0), (49_450, 0.15), (545_500, 0.20)],
};
const FEDERAL_2026_TABLE_MARRIED_JOINTLY: FederalTable = FederalTable {
    standard_deduction: 32_200,
    surtax_threshold: 250_000,
    capital_loss_deduction_cap: 3_000,
    foreign_tax_credit_de_minimis: 600,
    salt_deduction_cap: 40_400,
    salt_phase_down_threshold: 505_000,
    salt_phase_down_rate: 0.30,
    salt_deduction_floor: 10_000,
    income: FEDERAL_2026_MARRIED_JOINTLY,
    preferential: &[(0, 0.0), (98_900, 0.15), (613_700, 0.20)],
};
const FEDERAL_2026_TABLE_MARRIED_SEPARATELY: FederalTable = FederalTable {
    standard_deduction: 16_100,
    surtax_threshold: 125_000,
    capital_loss_deduction_cap: 1_500,
    foreign_tax_credit_de_minimis: 300,
    salt_deduction_cap: 20_200,
    salt_phase_down_threshold: 252_500,
    salt_phase_down_rate: 0.15,
    salt_deduction_floor: 5_000,
    income: FEDERAL_2026_MARRIED_SEPARATELY,
    preferential: &[(0, 0.0), (49_450, 0.15), (306_850, 0.20)],
};
const FEDERAL_2026_TABLE_HEAD_OF_HOUSEHOLD: FederalTable = FederalTable {
    standard_deduction: 24_150,
    surtax_threshold: 200_000,
    capital_loss_deduction_cap: 3_000,
    foreign_tax_credit_de_minimis: 300,
    salt_deduction_cap: 40_400,
    salt_phase_down_threshold: 505_000,
    salt_phase_down_rate: 0.30,
    salt_deduction_floor: 10_000,
    income: FEDERAL_2026_HEAD_OF_HOUSEHOLD,
    preferential: &[(0, 0.0), (66_200, 0.15), (579_600, 0.20)],
};

const CA_2026_TABLE_SINGLE: StateTable = StateTable {
    standard_deduction: 5_900,
    personal_exemption_credit: 158,
    exemption_phase_out_threshold: 244_857,
    exemption_phase_out_reduction: 6,
    income: CA_2026_SINGLE,
    note: CA_NOTE,
};
// MFJ standard deduction and exemption credit are statutorily double the single-filer figures.
const CA_2026_TABLE_MARRIED_JOINTLY: StateTable = StateTable {
    standard_deduction: 11_800,
    personal_exemption_credit: 316,
    exemption_phase_out_threshold: 489_719,
    exemption_phase_out_reduction: 12,
    income: CA_2026_MARRIED_JOINTLY,
    note: CA_MARRIED_JOINTLY_NOTE,
};
// HOH standard deduction equals the MFJ figure; brackets and exemption credit are the single-filer
// table pending the FTB head-of-household table.
const CA_2026_TABLE_HEAD_OF_HOUSEHOLD: StateTable = StateTable {
    standard_deduction: 11_800,
    personal_exemption_credit: 158,
    exemption_phase_out_threshold: 367_291,
    exemption_phase_out_reduction: 6,
    income: CA_2026_SINGLE,
    note: CA_HEAD_OF_HOUSEHOLD_NOTE,
};

// 26 U.S.C. 170(b)(1)(I), for tax years beginning after 2025, on the contribution base; this model uses AGI.
const CHARITABLE_FLOOR_RATE: f64 = 0.005;
// 26 U.S.C. 213(a).
const MEDICAL_FLOOR_RATE: f64 = 0.075;

impl From<&FederalTable> for FederalTaxRates {
    fn from(table: &FederalTable) -> Self {
        Self {
            standard_deduction: dollars(table.standard_deduction),
            social_security_wage_base: dollars(184_500),
            social_security_rate: 0.062,
            medicare_rate: 0.0145,
            additional_medicare_threshold: dollars(table.surtax_threshold),
            additional_medicare_rate: 0.009,
            net_investment_income_threshold: dollars(table.surtax_threshold),
            net_investment_income_rate: 0.038,
            capital_loss_deduction_cap: dollars(table.capital_loss_deduction_cap),
            k401_deferral_limit: dollars(24_500),
            foreign_tax_credit_de_minimis: dollars(table.foreign_tax_credit_de_minimis),
            income_brackets: brackets(table.income),
            preferential_brackets: brackets(table.preferential),
            salt_deduction_cap: dollars(table.salt_deduction_cap),
            salt_phase_down_threshold: dollars(table.salt_phase_down_threshold),
            salt_phase_down_rate: table.salt_phase_down_rate,
            salt_deduction_floor: dollars(table.salt_deduction_floor),
            charitable_floor_rate: CHARITABLE_FLOOR_RATE,
            medical_floor_rate: MEDICAL_FLOOR_RATE,
        }
    }
}

impl From<&StateTable> for StateTaxRates {
    fn from(table: &StateTable) -> Self {
        Self {
            state: "CA".to_owned(),
            standard_deduction: dollars(table.standard_deduction),
            sdi_rate: 0.013,
            personal_exemption_credit: dollars(table.personal_exemption_credit),
            exemption_phase_out_threshold: dollars(table.exemption_phase_out_threshold),
            exemption_phase_out_step: dollars(CA_EXEMPTION_PHASE_OUT_STEP),
            exemption_phase_out_reduction: dollars(table.exemption_phase_out_reduction),
            income_brackets: brackets(table.income),
            note: Some(format!("{} {CA_EXEMPTION_NOTE}", table.note)),
        }
    }
}

static FEDERAL_2026_SINGLE_RATES: LazyLock<FederalTaxRates> = LazyLock::new(|| (&FEDERAL_2026_TABLE_SINGLE).into());
static FEDERAL_2026_MARRIED_JOINTLY_RATES: LazyLock<FederalTaxRates> =
    LazyLock::new(|| (&FEDERAL_2026_TABLE_MARRIED_JOINTLY).into());
static FEDERAL_2026_MARRIED_SEPARATELY_RATES: LazyLock<FederalTaxRates> =
    LazyLock::new(|| (&FEDERAL_2026_TABLE_MARRIED_SEPARATELY).into());
static FEDERAL_2026_HEAD_OF_HOUSEHOLD_RATES: LazyLock<FederalTaxRates> =
    LazyLock::new(|| (&FEDERAL_2026_TABLE_HEAD_OF_HOUSEHOLD).into());
static CA_2026_SINGLE_RATES: LazyLock<StateTaxRates> = LazyLock::new(|| (&CA_2026_TABLE_SINGLE).into());
static CA_2026_MARRIED_JOINTLY_RATES: LazyLock<StateTaxRates> =
    LazyLock::new(|| (&CA_2026_TABLE_MARRIED_JOINTLY).into());
static CA_2026_HEAD_OF_HOUSEHOLD_RATES: LazyLock<StateTaxRates> =
    LazyLock::new(|| (&CA_2026_TABLE_HEAD_OF_HOUSEHOLD).into());

pub(super) fn federal_rates(year: i32, filing_status: FilingStatus) -> Option<&'static FederalTaxRates> {
    match (year, filing_status) {
        (2026, FilingStatus::Single) => Some(&FEDERAL_2026_SINGLE_RATES),
        (2026, FilingStatus::MarriedFilingJointly) => Some(&FEDERAL_2026_MARRIED_JOINTLY_RATES),
        (2026, FilingStatus::MarriedFilingSeparately) => Some(&FEDERAL_2026_MARRIED_SEPARATELY_RATES),
        (2026, FilingStatus::HeadOfHousehold) => Some(&FEDERAL_2026_HEAD_OF_HOUSEHOLD_RATES),
        _ => None,
    }
}

pub(super) fn state_rates(year: i32, filing_status: FilingStatus, state: &str) -> Option<&'static StateTaxRates> {
    match (year, filing_status, state) {
        (2026, FilingStatus::Single | FilingStatus::MarriedFilingSeparately, "CA") => Some(&CA_2026_SINGLE_RATES),
        (2026, FilingStatus::MarriedFilingJointly, "CA") => Some(&CA_2026_MARRIED_JOINTLY_RATES),
        (2026, FilingStatus::HeadOfHousehold, "CA") => Some(&CA_2026_HEAD_OF_HOUSEHOLD_RATES),
        _ => None,
    }
}

pub(super) fn rates(year: i32, filing_status: FilingStatus, state: &str) -> Option<TaxRates> {
    Some(TaxRates {
        year,
        filing_status,
        federal: federal_rates(year, filing_status)?.clone(),
        state: state_rates(year, filing_status, state)?.clone(),
    })
}

pub(super) fn normalize_state(value: &str) -> Result<String> {
    let state = value.to_ascii_uppercase();
    anyhow::ensure!(
        state.len() == 2 && state.bytes().all(|byte| byte.is_ascii_uppercase()),
        ApiError::bad_input(INVALID_STATE)
    );
    Ok(state)
}

impl FederalTaxRates {
    pub(super) fn social_security_tax(&self, wages: Cents) -> Cents {
        wages
            .min(self.social_security_wage_base)
            .scaled(self.social_security_rate)
    }

    pub(super) fn medicare_tax(&self, wages: Cents) -> Cents {
        wages.scaled(self.medicare_rate)
    }
}

impl StateTaxRates {
    /// The personal exemption credit after its phase-out: every started step of federal AGI over the threshold costs one reduction.
    pub(super) fn exemption_credit(&self, federal_agi: Cents) -> Cents {
        let over = (federal_agi - self.exemption_phase_out_threshold).max(Cents(0));
        let steps = match self.exemption_phase_out_step {
            Cents(step) if step > 0 => (over.0 + step - 1) / step,
            _ => 0,
        };
        (self.personal_exemption_credit - Cents(steps * self.exemption_phase_out_reduction.0)).max(Cents(0))
    }
}

/// Uncapped when no federal table exists for the year.
pub(super) fn capped_k401(federal: Option<&FederalTaxRates>, k401_deferrals: Cents) -> Cents {
    federal.map_or(k401_deferrals, |federal| {
        k401_deferrals.min(federal.k401_deferral_limit)
    })
}

/// Tax on the slice of income between `low` and `high`, each bracket's term rounded to the cent.
pub(super) fn tax_between(low: Cents, high: Cents, brackets: &[TaxBracket]) -> Cents {
    brackets
        .iter()
        .map(|bracket| {
            let top = bracket.to.map_or(high, |to| to.min(high));
            (top - bracket.from.max(low)).max(Cents(0)).scaled(bracket.rate)
        })
        .sum()
}

pub(super) fn marginal_rate(amount: Cents, brackets: &[TaxBracket]) -> f64 {
    brackets
        .iter()
        .rfind(|bracket| bracket.from < amount)
        .map_or(0.0, |bracket| bracket.rate)
}

fn dollars(amount: i64) -> Cents {
    Cents(amount * 100)
}

fn brackets(table: BracketTable) -> Vec<TaxBracket> {
    table
        .iter()
        .enumerate()
        .scan(Cents(0), |cumulative, (index, &(from, rate))| {
            let (from, to) = (dollars(from), table.get(index + 1).map(|&(next, _)| dollars(next)));
            let bracket = TaxBracket {
                from,
                to,
                rate,
                cumulative_tax: *cumulative,
            };
            if let Some(to) = to {
                *cumulative += (to - from).scaled(rate);
            }
            Some(bracket)
        })
        .collect()
}
