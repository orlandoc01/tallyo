use super::{ZERO, ca_2026, calc::compute_with, stub};
use crate::{accounts::Owner, money::Cents, schema::TaxPayStub};

const SOCIAL_SECURITY_MAX: i64 = 1_143_900;

fn owned_stub(owner_id: i64, wages: i64, social_security_withheld: i64) -> TaxPayStub {
    TaxPayStub {
        owner: Owner {
            id: owner_id,
            ..Owner::default()
        },
        ..stub(
            wages,
            0,
            [
                0,
                social_security_withheld,
                ca_2026().federal.medicare_tax(Cents(wages)).0,
                0,
                0,
            ],
        )
    }
}

#[test]
fn one_owners_stubs_are_capped_on_their_sum() {
    let computation = compute_with(
        &[owned_stub(1, 10_000_000, 620_000), owned_stub(1, 10_000_000, 620_000)],
        &[],
        &[],
        &ca_2026(),
    );
    let payroll = &computation.payroll;
    let excess_withheld = Cents(2 * 620_000 - SOCIAL_SECURITY_MAX);
    assert_eq!(payroll.social_security_tax, Cents(SOCIAL_SECURITY_MAX));
    assert_eq!(payroll.social_security_withheld, Cents(2 * 620_000));
    assert_eq!(payroll.additional_medicare_tax, ZERO);
    assert_eq!(payroll.owed, -excess_withheld);
    assert_eq!(
        computation.totals.total_owed,
        computation.federal.owed + computation.state.owed - excess_withheld
    );
}

#[test]
fn owners_are_not_capped_together() {
    let rates = ca_2026();
    let each_under = compute_with(
        &[owned_stub(1, 10_000_000, 620_000), owned_stub(2, 12_000_000, 744_000)],
        &[],
        &[],
        &rates,
    );
    assert_eq!(each_under.payroll.social_security_tax, Cents(620_000 + 744_000));
    assert_eq!(each_under.payroll.social_security_withheld, Cents(620_000 + 744_000));

    let one_over = compute_with(
        &[
            owned_stub(1, 10_000_000, 620_000),
            owned_stub(2, 10_000_000, 620_000),
            owned_stub(1, 12_000_000, 744_000),
        ],
        &[],
        &[],
        &rates,
    );
    assert_eq!(
        one_over.payroll.social_security_tax,
        Cents(SOCIAL_SECURITY_MAX + 620_000)
    );
    assert_eq!(one_over.payroll.social_security_withheld, Cents(2 * 620_000 + 744_000));
}

#[test]
fn excess_withholding_offsets_additional_medicare() {
    let computation = compute_with(
        &[
            owned_stub(1, 20_000_000, 1_240_000),
            owned_stub(1, 20_000_000, 1_240_000),
        ],
        &[],
        &[],
        &ca_2026(),
    );
    let payroll = &computation.payroll;
    assert_eq!(payroll.additional_medicare_tax, Cents(180_000));
    assert_eq!(payroll.total_withheld, Cents(2 * SOCIAL_SECURITY_MAX + 580_000));
    assert_eq!(payroll.owed, Cents(180_000 - SOCIAL_SECURITY_MAX));
}

#[test]
fn per_stub_rounding_leaves_nothing_owed() {
    let computation = compute_with(
        &[owned_stub(1, 5_000_008, 310_000), owned_stub(1, 5_000_008, 310_000)],
        &[],
        &[],
        &ca_2026(),
    );
    assert_eq!(computation.payroll.social_security_tax, Cents(2 * 310_000));
    assert_eq!(computation.payroll.owed, ZERO);
}

#[test]
fn withholding_is_clipped_per_stub_not_on_the_owners_sum() {
    let computation = compute_with(
        &[owned_stub(1, 10_000_000, 700_000), owned_stub(1, 10_000_000, 500_000)],
        &[],
        &[],
        &ca_2026(),
    );
    assert_eq!(computation.payroll.social_security_withheld, Cents(620_000 + 500_000));
}

#[test]
fn withholding_counts_as_entered_up_to_the_stubs_maximum() {
    let counted = |stub: TaxPayStub| compute_with(&[stub], &[], &[], &ca_2026()).payroll;

    let over_the_base = counted(owned_stub(1, 20_000_000, 1_240_000));
    assert_eq!(over_the_base.social_security_withheld, Cents(SOCIAL_SECURITY_MAX));
    assert_eq!(over_the_base.owed, ZERO);

    let over_withheld = counted(owned_stub(1, 10_000_000, 700_000));
    assert_eq!(over_withheld.social_security_withheld, Cents(620_000));
    assert_eq!(over_withheld.owed, ZERO);

    let under_withheld = counted(owned_stub(1, 10_000_000, 500_000));
    assert_eq!(under_withheld.social_security_withheld, Cents(500_000));
    assert_eq!(under_withheld.owed, Cents(120_000));

    let lower_social_security_wages = counted(TaxPayStub {
        social_security_wages: Cents(5_000_000),
        ..owned_stub(1, 10_000_000, 620_000)
    });
    assert_eq!(lower_social_security_wages.social_security_tax, Cents(310_000));
    assert_eq!(lower_social_security_wages.social_security_withheld, Cents(310_000));
}
