use anyhow::Result;

use super::{
    ZERO, backdate, backdated, ca_profile, fixture, message, pay_stub_input, profile, profile_input, set_profile,
};
use crate::{
    money::Cents,
    schema::{CreateTaxPayStubInput, FilingStatus, UpdateTaxPayStubInput},
    taxes::{NEGATIVE_AMOUNT, NO_PROFILE, PRE_TAX_EXCEEDS_WAGES, create_tax_pay_stub, update_tax_pay_stub},
};

fn update() -> UpdateTaxPayStubInput {
    UpdateTaxPayStubInput {
        id: String::new().into(),
        employer: None,
        medicare_wages: None,
        k401_deferrals: None,
        other_pre_tax: None,
        hsa_contributions: None,
        social_security_wages: None,
        federal_withheld: None,
        social_security_withheld: None,
        medicare_withheld: None,
        state_withheld: None,
        sdi_withheld: None,
    }
}

#[tokio::test]
async fn defaults_come_from_the_rate_tables() -> Result<()> {
    let (pool, owner) = fixture().await?;
    assert_eq!(
        message(
            create_tax_pay_stub(&pool, owner.id, pay_stub_input(2026))
                .await
                .unwrap_err()
        ),
        NO_PROFILE
    );
    ca_profile(&pool, &owner).await?;
    let stub = create_tax_pay_stub(&pool, owner.id, pay_stub_input(2026)).await?;
    assert_eq!(stub.social_security_wages, Cents(7_654_321));
    assert_eq!(stub.social_security_withheld, Cents(474_568));
    assert_eq!(stub.medicare_withheld, Cents(110_988));
    assert_eq!(stub.sdi_withheld, Cents(99_506), "1.3% SDI");
    assert_eq!(stub.hsa_contributions, ZERO);
    assert_eq!(stub.taxable_wages, Cents(7_654_321));

    profile(&pool, &owner, FilingStatus::Single, "NY").await?;
    let no_state_table = create_tax_pay_stub(&pool, owner.id, pay_stub_input(2026)).await?;
    assert_eq!(no_state_table.sdi_withheld, ZERO);
    assert_eq!(no_state_table.medicare_withheld, Cents(110_988));

    set_profile(&pool, owner.id, profile_input(2025, FilingStatus::Single, "CA")).await?;
    let error = message(
        create_tax_pay_stub(&pool, owner.id, pay_stub_input(2025))
            .await
            .unwrap_err(),
    );
    assert!(error.contains("no federal rate table for 2025 SINGLE"), "{error}");
    let explicit = create_tax_pay_stub(
        &pool,
        owner.id,
        CreateTaxPayStubInput {
            social_security_withheld: Some(Cents(1)),
            medicare_withheld: Some(Cents(2)),
            k401_deferrals: Some(Cents(5_000_000)),
            ..pay_stub_input(2025)
        },
    )
    .await?;
    assert_eq!(
        (
            explicit.social_security_withheld,
            explicit.medicare_withheld,
            explicit.sdi_withheld
        ),
        (Cents(1), Cents(2), ZERO)
    );
    assert_eq!(
        explicit.taxable_wages,
        Cents(2_654_321),
        "uncapped without a federal table"
    );
    Ok(())
}

#[tokio::test]
async fn hsa_contributions_persist_overlay_and_reject_negatives() -> Result<()> {
    let (pool, owner) = fixture().await?;
    ca_profile(&pool, &owner).await?;
    let stub = create_tax_pay_stub(
        &pool,
        owner.id,
        CreateTaxPayStubInput {
            hsa_contributions: Some(Cents(400_000)),
            ..pay_stub_input(2026)
        },
    )
    .await?;
    assert_eq!(stub.hsa_contributions, Cents(400_000));
    assert_eq!(stub.taxable_wages, Cents(7_654_321), "not deducted from Box 1");
    let untouched = update_tax_pay_stub(
        &pool,
        stub.id,
        UpdateTaxPayStubInput {
            employer: Some("Acme Corporation".to_owned()),
            ..update()
        },
    )
    .await?;
    assert_eq!(untouched.hsa_contributions, Cents(400_000));
    let updated = update_tax_pay_stub(
        &pool,
        stub.id,
        UpdateTaxPayStubInput {
            hsa_contributions: Some(Cents(1)),
            ..update()
        },
    )
    .await?;
    assert_eq!(updated.hsa_contributions, Cents(1));
    let negative = update_tax_pay_stub(
        &pool,
        stub.id,
        UpdateTaxPayStubInput {
            hsa_contributions: Some(Cents(-1)),
            ..update()
        },
    )
    .await;
    assert_eq!(message(negative.unwrap_err()), NEGATIVE_AMOUNT);
    let negative = CreateTaxPayStubInput {
        hsa_contributions: Some(Cents(-1)),
        ..pay_stub_input(2026)
    };
    assert_eq!(
        message(create_tax_pay_stub(&pool, owner.id, negative).await.unwrap_err()),
        NEGATIVE_AMOUNT
    );
    Ok(())
}

#[tokio::test]
async fn validation_applies_to_creates_and_merged_updates() -> Result<()> {
    let (pool, owner) = fixture().await?;
    ca_profile(&pool, &owner).await?;
    let negative = CreateTaxPayStubInput {
        federal_withheld: Cents(-1),
        ..pay_stub_input(2026)
    };
    assert_eq!(
        message(create_tax_pay_stub(&pool, owner.id, negative).await.unwrap_err()),
        NEGATIVE_AMOUNT
    );
    let over_deducted = CreateTaxPayStubInput {
        k401_deferrals: Some(Cents(9_000_000)),
        other_pre_tax: Some(Cents(1_000_000)),
        ..pay_stub_input(2026)
    };
    assert_eq!(
        message(create_tax_pay_stub(&pool, owner.id, over_deducted).await.unwrap_err()),
        PRE_TAX_EXCEEDS_WAGES
    );

    let stub = create_tax_pay_stub(&pool, owner.id, pay_stub_input(2026)).await?;
    backdate(&pool, "tax_pay_stubs", stub.id).await?;
    let updated = update_tax_pay_stub(
        &pool,
        stub.id,
        UpdateTaxPayStubInput {
            employer: Some("Acme Corporation".to_owned()),
            k401_deferrals: Some(Cents(3_000_000)),
            ..update()
        },
    )
    .await?;
    assert_eq!(updated.employer, "Acme Corporation");
    assert_eq!(updated.k401_deferrals, Cents(3_000_000));
    assert_eq!(updated.taxable_wages, Cents(7_654_321 - 2_450_000));
    assert_eq!(
        updated.social_security_withheld, stub.social_security_withheld,
        "not re-derived"
    );
    assert!(updated.updated_at > backdated());

    let shrunk = update_tax_pay_stub(
        &pool,
        stub.id,
        UpdateTaxPayStubInput {
            medicare_wages: Some(Cents(1_000_000)),
            ..update()
        },
    )
    .await;
    assert_eq!(message(shrunk.unwrap_err()), PRE_TAX_EXCEEDS_WAGES);
    let negative = update_tax_pay_stub(
        &pool,
        stub.id,
        UpdateTaxPayStubInput {
            sdi_withheld: Some(Cents(-1)),
            ..update()
        },
    )
    .await;
    assert_eq!(message(negative.unwrap_err()), NEGATIVE_AMOUNT);
    assert_eq!(
        message(update_tax_pay_stub(&pool, stub.id + 1, update()).await.unwrap_err()),
        format!("pay stub {} not found", stub.id + 1)
    );
    Ok(())
}
