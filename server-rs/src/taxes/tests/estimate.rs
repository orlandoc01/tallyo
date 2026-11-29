use anyhow::Result;

use super::{ca_profile, estimate, fixture, message, pay_stub_input, profile, profile_input};
use crate::{
    accounts::Owner,
    money::Cents,
    schema::{
        CreateTaxDividendInput, CreateTaxItemInput, CreateTaxPayStubInput, FilingStatus, TaxItemGroup, TaxRatesInput,
    },
    taxes::{
        INVALID_STATE, create_tax_dividend, create_tax_item, create_tax_pay_stub, delete_tax_dividend, delete_tax_item,
        delete_tax_pay_stub, delete_tax_profile, set_tax_profile, tax_rates,
    },
    testutil::store::create_owner,
};

fn dividend_input() -> CreateTaxDividendInput {
    CreateTaxDividendInput {
        owner_id: String::new().into(),
        year: 2026,
        fund: "Index Fund".to_owned(),
        institution: None,
        gross: Cents(1_000),
        qualified: Cents(500),
        us_government: None,
        foreign_tax_paid: None,
    }
}

fn item_input() -> CreateTaxItemInput {
    CreateTaxItemInput {
        owner_id: String::new().into(),
        year: 2026,
        group: TaxItemGroup::Interest,
        name: "Savings".to_owned(),
        amount: Cents(2_917),
    }
}

#[tokio::test]
async fn deleting_a_profile_cascades_to_its_entries() -> Result<()> {
    let (pool, owner) = fixture().await?;
    let profile = ca_profile(&pool, &owner).await?;
    create_tax_pay_stub(&pool, owner.id, pay_stub_input(2026)).await?;
    create_tax_dividend(&pool, owner.id, dividend_input()).await?;
    create_tax_item(&pool, owner.id, item_input()).await?;
    let before = estimate(&pool, &owner, 2026).await?.unwrap();
    assert!(before.has_source_data);
    assert_eq!(
        (before.pay_stubs.len(), before.dividends.len(), before.items.len()),
        (1, 1, 1)
    );

    assert!(delete_tax_profile(&pool, profile.id).await?.success);
    assert!(!delete_tax_profile(&pool, profile.id).await?.success);
    for table in ["tax_pay_stubs", "tax_dividends", "tax_items"] {
        let count = sqlx::query_scalar::<_, i64>(&format!("SELECT COUNT(*) FROM {table}"))
            .fetch_one(&pool)
            .await?;
        assert_eq!(count, 0, "{table}");
    }
    assert!(estimate(&pool, &owner, 2026).await?.is_none());
    Ok(())
}

#[tokio::test]
async fn has_source_data_with_a_single_source_kind() -> Result<()> {
    let (pool, owner) = fixture().await?;
    ca_profile(&pool, &owner).await?;
    assert!(!estimate(&pool, &owner, 2026).await?.unwrap().has_source_data);

    let stub = create_tax_pay_stub(&pool, owner.id, pay_stub_input(2026)).await?;
    assert!(estimate(&pool, &owner, 2026).await?.unwrap().has_source_data);
    assert!(delete_tax_pay_stub(&pool, stub.id).await?);
    assert!(!estimate(&pool, &owner, 2026).await?.unwrap().has_source_data);

    let dividend = create_tax_dividend(&pool, owner.id, dividend_input()).await?;
    assert!(estimate(&pool, &owner, 2026).await?.unwrap().has_source_data);
    assert!(delete_tax_dividend(&pool, dividend.id).await?);
    assert!(!estimate(&pool, &owner, 2026).await?.unwrap().has_source_data);

    let item = create_tax_item(&pool, owner.id, item_input()).await?;
    assert!(estimate(&pool, &owner, 2026).await?.unwrap().has_source_data);
    assert!(delete_tax_item(&pool, item.id).await?);
    assert!(!estimate(&pool, &owner, 2026).await?.unwrap().has_source_data);
    Ok(())
}

#[tokio::test]
async fn estimate_applies_the_deferral_cap_consistently() -> Result<()> {
    let (pool, owner) = fixture().await?;
    ca_profile(&pool, &owner).await?;
    create_tax_pay_stub(
        &pool,
        owner.id,
        CreateTaxPayStubInput {
            k401_deferrals: Some(Cents(3_000_000)),
            ..pay_stub_input(2026)
        },
    )
    .await?;
    let estimate = estimate(&pool, &owner, 2026).await?.unwrap();
    let income = estimate.computation.unwrap().income;
    assert_eq!(estimate.pay_stubs[0].k401_deferrals, Cents(3_000_000));
    assert_eq!(income.k401_deferrals, Cents(2_450_000));
    assert_eq!(estimate.pay_stubs[0].taxable_wages, Cents(7_654_321 - 2_450_000));
    assert_eq!(income.taxable_wages, estimate.pay_stubs[0].taxable_wages);
    assert_eq!(income.federal_agi, income.taxable_wages);
    Ok(())
}

#[tokio::test]
async fn estimate_caps_social_security_across_one_owners_pay_stubs() -> Result<()> {
    let (pool, owner) = fixture().await?;
    ca_profile(&pool, &owner).await?;
    for employer in ["Acme Corp", "Acme Corporation", "Ledger Exports"] {
        let input = CreateTaxPayStubInput {
            employer: employer.to_owned(),
            ..pay_stub_input(2026)
        };
        create_tax_pay_stub(&pool, owner.id, input).await?;
    }
    let payroll = estimate(&pool, &owner, 2026)
        .await?
        .unwrap()
        .computation
        .unwrap()
        .payroll;
    assert_eq!(payroll.social_security_tax, Cents(1_143_900));
    assert_eq!(payroll.social_security_withheld, Cents(3 * 474_568));
    Ok(())
}

#[tokio::test]
async fn estimates_are_unsupported_without_a_rate_table() -> Result<()> {
    let (pool, owner) = fixture().await?;
    assert!(estimate(&pool, &owner, 2026).await?.is_none());
    for (filing_status, state) in [(FilingStatus::MarriedFilingJointly, "NY"), (FilingStatus::Single, "NY")] {
        profile(&pool, &owner, filing_status, state).await?;
        let estimate = estimate(&pool, &owner, 2026).await?.unwrap();
        assert!(!estimate.supported);
        assert!(!estimate.has_source_data);
        assert!(estimate.rates.is_none() && estimate.computation.is_none());
    }
    ca_profile(&pool, &owner).await?;
    let supported = estimate(&pool, &owner, 2026).await?.unwrap();
    assert!(supported.supported);
    assert_eq!(supported.rates.map(|rates| rates.state.state), Some("CA".to_owned()));
    Ok(())
}

fn owner_names<'a>(owners: impl IntoIterator<Item = &'a Owner>) -> Vec<&'a str> {
    owners.into_iter().map(|owner| owner.name.as_str()).collect()
}

#[tokio::test]
async fn joint_estimate_merges_both_owners_sources_for_either_spouse() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    let pair = |filing_status, partner: Option<i64>| {
        set_tax_profile(&pool, alex.id, partner, profile_input(2026, filing_status, "CA"))
    };
    pair(FilingStatus::MarriedFilingJointly, Some(sam.id)).await?;
    let stub_input = |employer: &str| CreateTaxPayStubInput {
        employer: employer.to_owned(),
        k401_deferrals: Some(Cents(3_000_000)),
        ..pay_stub_input(2026)
    };
    create_tax_pay_stub(&pool, sam.id, stub_input("Acme Corp")).await?;
    create_tax_pay_stub(&pool, alex.id, stub_input("Acme Corporation")).await?;
    create_tax_item(&pool, sam.id, item_input()).await?;
    create_tax_pay_stub(&pool, alex.id, stub_input("Ledger Exports")).await?;
    create_tax_dividend(&pool, sam.id, dividend_input()).await?;
    create_tax_item(&pool, alex.id, item_input()).await?;

    let for_alex = estimate(&pool, &alex, 2026).await?.unwrap();
    let for_sam = estimate(&pool, &sam, 2026).await?.unwrap();
    assert_eq!(
        (
            for_alex.profile.owner.name.as_str(),
            for_sam.profile.owner.name.as_str()
        ),
        ("Alex", "Sam")
    );
    assert_eq!(
        for_alex
            .pay_stubs
            .iter()
            .map(|stub| (stub.owner.name.as_str(), stub.employer.as_str()))
            .collect::<Vec<_>>(),
        [
            ("Alex", "Acme Corporation"),
            ("Alex", "Ledger Exports"),
            ("Sam", "Acme Corp")
        ]
    );
    assert_eq!(
        owner_names(for_sam.pay_stubs.iter().map(|stub| &stub.owner)),
        ["Sam", "Alex", "Alex"]
    );
    assert_eq!(
        owner_names(for_alex.dividends.iter().map(|dividend| &dividend.owner)),
        ["Sam"]
    );
    assert_eq!(
        owner_names(for_alex.items.iter().map(|item| &item.owner)),
        ["Alex", "Sam"]
    );
    assert_eq!(
        owner_names(for_sam.items.iter().map(|item| &item.owner)),
        ["Sam", "Alex"]
    );

    assert!(for_alex.supported && for_alex.computation.is_some());
    assert_eq!(for_alex.computation, for_sam.computation);
    assert_eq!(for_alex.rates, for_sam.rates);
    let computation = for_alex.computation.unwrap();
    assert_eq!(computation.income.medicare_wages, Cents(3 * 7_654_321));
    assert_eq!(
        computation.income.k401_deferrals,
        Cents(3 * 2_450_000),
        "capped per stub"
    );
    assert_eq!(computation.income.interest, Cents(2 * 2_917));
    assert_eq!(computation.income.gross_dividends, Cents(1_000));
    assert_eq!(computation.federal.standard_deduction, Cents(3_220_000));
    assert_eq!(computation.federal.withheld, Cents(3 * 1_234_567));
    assert_eq!(
        computation.payroll.social_security_tax,
        Cents(3 * 474_568),
        "household wages exceed the wage base, neither owner's do"
    );

    pair(FilingStatus::MarriedFilingSeparately, Some(sam.id)).await?;
    let separate = estimate(&pool, &alex, 2026).await?.unwrap();
    assert_eq!(
        owner_names(separate.pay_stubs.iter().map(|stub| &stub.owner)),
        ["Alex", "Alex"]
    );
    assert!(separate.dividends.is_empty());
    assert_eq!(separate.computation.unwrap().income.interest, Cents(2_917));
    let separate = estimate(&pool, &sam, 2026).await?.unwrap();
    assert_eq!(separate.profile.filing_status, FilingStatus::MarriedFilingSeparately);
    assert_eq!(owner_names(separate.pay_stubs.iter().map(|stub| &stub.owner)), ["Sam"]);

    pair(FilingStatus::MarriedFilingJointly, None).await?;
    let alone = estimate(&pool, &alex, 2026).await?.unwrap();
    assert_eq!(
        owner_names(alone.pay_stubs.iter().map(|stub| &stub.owner)),
        ["Alex", "Alex"]
    );
    assert_eq!(owner_names(alone.items.iter().map(|item| &item.owner)), ["Alex"]);
    Ok(())
}

#[tokio::test]
async fn joint_estimate_needs_the_partner_profile_to_point_back() -> Result<()> {
    let (pool, alex) = fixture().await?;
    let sam = create_owner(&pool, "Sam").await?;
    set_tax_profile(
        &pool,
        alex.id,
        Some(sam.id),
        profile_input(2026, FilingStatus::MarriedFilingJointly, "CA"),
    )
    .await?;
    create_tax_item(&pool, sam.id, item_input()).await?;
    let joint = estimate(&pool, &alex, 2026).await?.unwrap();
    assert!(joint.has_source_data, "only the partner has sources");
    assert_eq!(owner_names(joint.items.iter().map(|item| &item.owner)), ["Sam"]);

    sqlx::query("UPDATE tax_profiles SET partner_owner_id = NULL WHERE owner_id = ?")
        .bind(sam.id)
        .execute(&pool)
        .await?;
    let one_sided = estimate(&pool, &alex, 2026).await?.unwrap();
    assert_eq!(
        one_sided.profile.partner.map(|partner| partner.name),
        Some("Sam".to_owned())
    );
    assert!(!one_sided.has_source_data && one_sided.items.is_empty());
    Ok(())
}

#[test]
fn tax_rates_normalize_and_reject_states() {
    let input = |state: &str| TaxRatesInput {
        year: 2026,
        filing_status: FilingStatus::Single,
        state: state.to_owned(),
    };
    assert_eq!(tax_rates(input("ca")).unwrap().state.state, "CA");
    assert_eq!(
        message(tax_rates(input("NY")).unwrap_err()),
        "no rate table for 2026 SINGLE NY"
    );
    assert_eq!(message(tax_rates(input("C")).unwrap_err()), INVALID_STATE);
    assert_eq!(message(tax_rates(input("c4")).unwrap_err()), INVALID_STATE);
}
