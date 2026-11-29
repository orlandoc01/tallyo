use anyhow::Result;

use super::{backdate, backdated, ca_profile, estimate, fixture, message};

use crate::{
    money::Cents,
    schema::{CreateTaxItemInput, TaxItemGroup, UpdateTaxItemInput},
    taxes::{AMOUNT_TOO_LARGE, create_tax_item, update_tax_item},
};

#[tokio::test]
async fn items_overlay_on_update_and_keep_signed_amounts() -> Result<()> {
    let (pool, owner) = fixture().await?;
    ca_profile(&pool, &owner).await?;
    let item = create_tax_item(
        &pool,
        owner.id,
        CreateTaxItemInput {
            owner_id: String::new().into(),
            year: 2026,
            group: TaxItemGroup::ShortTermCapitalGain,
            name: "Ledger Exports".to_owned(),
            amount: Cents(-642_000),
        },
    )
    .await?;
    backdate(&pool, "tax_items", item.id).await?;
    let update = |group| UpdateTaxItemInput {
        id: String::new().into(),
        group,
        name: None,
        amount: None,
    };
    let updated = update_tax_item(&pool, item.id, update(Some(TaxItemGroup::LongTermCapitalGain))).await?;
    assert_eq!(updated.group, TaxItemGroup::LongTermCapitalGain);
    assert_eq!(
        (updated.name.as_str(), updated.amount),
        ("Ledger Exports", Cents(-642_000))
    );
    assert!(updated.updated_at > backdated());
    assert_eq!(
        message(update_tax_item(&pool, item.id + 1, update(None)).await.unwrap_err()),
        format!("tax item {} not found", item.id + 1)
    );
    let too_large = CreateTaxItemInput {
        amount: Cents(-100_000_000_001),
        owner_id: String::new().into(),
        year: 2026,
        group: TaxItemGroup::ShortTermCapitalGain,
        name: "Huge".to_owned(),
    };
    assert_eq!(
        message(create_tax_item(&pool, owner.id, too_large).await.unwrap_err()),
        AMOUNT_TOO_LARGE
    );
    let estimate = estimate(&pool, &owner, 2026).await?.unwrap();
    assert_eq!(
        estimate.computation.unwrap().income.long_term_capital_gain,
        Cents(-642_000)
    );
    Ok(())
}
