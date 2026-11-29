use anyhow::Result;
use serde_json::json;

use super::{record_batches, request, seed};
use crate::{
    accounts::store as accounts_store, auth::Scope, ids::Date, money::Cents, schema::CreditCardDetailsInput,
    testutil::store::manual_card,
};

const ACCOUNTS_WITH_DETAILS: &str = r"{ accounts { items { name type details { __typename ... on CreditCardDetails { creditLimit annualFeeDate isBusiness } } } } }";

fn card(limit: i64) -> CreditCardDetailsInput {
    CreditCardDetailsInput {
        credit_limit: Some(Cents(limit)),
        annual_fee: None,
        annual_fee_date: Some(Date::new("2030-01-01").unwrap()),
        is_business: Some(true),
    }
}

#[tokio::test]
async fn details_resolve_only_for_credit_accounts_and_batch_once() -> Result<()> {
    let fixture = seed().await?;
    for name in ["Card one", "Card two", "Card three"] {
        accounts_store::create_manual_account(&fixture.pool, manual_card(&fixture.owner, name, Some(card(100_000))))
            .await?;
    }

    let (response, batches) = record_batches(
        fixture
            .schema()
            .execute(request(ACCOUNTS_WITH_DETAILS, vec![Scope::ReadAccounts])),
    )
    .await;
    assert!(response.errors.is_empty(), "{:?}", response.errors);
    let items = response.data.into_json()?["accounts"]["items"].take();
    let details_by_name = items
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["name"].as_str().unwrap().to_owned(), item["details"].clone()))
        .collect::<std::collections::HashMap<_, _>>();
    assert_eq!(details_by_name["Checking"], json!(null));
    assert_eq!(details_by_name["Cash"], json!(null));
    assert_eq!(
        details_by_name["Card two"],
        json!({"__typename": "CreditCardDetails", "creditLimit": 1000, "annualFeeDate": "2030-01-01", "isBusiness": true})
    );
    assert_eq!(
        batches.iter().filter(|batch| **batch == "CreditCardDetailsKey").count(),
        1
    );
    Ok(())
}
