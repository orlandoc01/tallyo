use anyhow::Result;

use super::{ZERO, backdate, backdated, ca_profile, fixture, message};
use crate::{
    money::Cents,
    schema::{CreateTaxDividendInput, UpdateTaxDividendInput},
    taxes::{
        AMOUNT_TOO_LARGE, NEGATIVE_AMOUNT, NO_PROFILE, QUALIFIED_EXCEEDS_GROSS, US_GOVERNMENT_EXCEEDS_GROSS,
        create_tax_dividend, update_tax_dividend,
    },
};

fn input(gross: i64, qualified: i64) -> CreateTaxDividendInput {
    CreateTaxDividendInput {
        owner_id: String::new().into(),
        year: 2026,
        fund: "Index Fund".to_owned(),
        institution: Some("Broker One".to_owned()),
        gross: Cents(gross),
        qualified: Cents(qualified),
        us_government: None,
        foreign_tax_paid: None,
    }
}

fn update() -> UpdateTaxDividendInput {
    UpdateTaxDividendInput {
        id: String::new().into(),
        fund: None,
        institution: None,
        gross: None,
        qualified: None,
        us_government: None,
        foreign_tax_paid: None,
    }
}

#[tokio::test]
async fn validation_applies_to_creates_and_merged_updates() -> Result<()> {
    let (pool, owner) = fixture().await?;
    assert_eq!(
        message(
            create_tax_dividend(&pool, owner.id, input(1_000, 1_001))
                .await
                .unwrap_err()
        ),
        NO_PROFILE,
        "the profile is checked before the amounts"
    );
    ca_profile(&pool, &owner).await?;
    let rejected = [
        (input(1_000, 1_001), QUALIFIED_EXCEEDS_GROSS),
        (input(100_000_000_001, 0), AMOUNT_TOO_LARGE),
        (
            CreateTaxDividendInput {
                us_government: Some(Cents(1_001)),
                ..input(1_000, 0)
            },
            US_GOVERNMENT_EXCEEDS_GROSS,
        ),
        (
            CreateTaxDividendInput {
                foreign_tax_paid: Some(Cents(-1)),
                ..input(1_000, 0)
            },
            NEGATIVE_AMOUNT,
        ),
        (input(-1_000, -1_000), NEGATIVE_AMOUNT),
    ];
    for (input, expected) in rejected {
        assert_eq!(
            message(create_tax_dividend(&pool, owner.id, input).await.unwrap_err()),
            expected
        );
    }

    let dividend = create_tax_dividend(&pool, owner.id, input(1_000, 900)).await?;
    assert_eq!(dividend.non_qualified, Cents(100));
    assert_eq!((dividend.us_government, dividend.foreign_tax_paid), (ZERO, ZERO));
    backdate(&pool, "tax_dividends", dividend.id).await?;

    let updated = update_tax_dividend(
        &pool,
        dividend.id,
        UpdateTaxDividendInput {
            fund: Some("Global Fund".to_owned()),
            foreign_tax_paid: Some(Cents(7)),
            ..update()
        },
    )
    .await?;
    assert_eq!(updated.fund, "Global Fund");
    assert_eq!(
        updated.institution.as_deref(),
        Some("Broker One"),
        "null leaves the stored value"
    );
    assert_eq!(updated.foreign_tax_paid, Cents(7));
    assert!(updated.updated_at > backdated());

    let rejected = [
        (
            UpdateTaxDividendInput {
                gross: Some(Cents(800)),
                ..update()
            },
            QUALIFIED_EXCEEDS_GROSS,
        ),
        (
            UpdateTaxDividendInput {
                us_government: Some(Cents(1_001)),
                ..update()
            },
            US_GOVERNMENT_EXCEEDS_GROSS,
        ),
        (
            UpdateTaxDividendInput {
                qualified: Some(Cents(-1)),
                ..update()
            },
            NEGATIVE_AMOUNT,
        ),
        (
            UpdateTaxDividendInput {
                gross: Some(Cents(100_000_000_001)),
                ..update()
            },
            AMOUNT_TOO_LARGE,
        ),
    ];
    for (input, expected) in rejected {
        assert_eq!(
            message(update_tax_dividend(&pool, dividend.id, input).await.unwrap_err()),
            expected
        );
    }
    assert_eq!(
        message(update_tax_dividend(&pool, dividend.id + 1, update()).await.unwrap_err()),
        format!("dividend {} not found", dividend.id + 1)
    );
    Ok(())
}
