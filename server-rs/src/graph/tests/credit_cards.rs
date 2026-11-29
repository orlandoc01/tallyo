use anyhow::Result;
use serde_json::json;

use super::{all_scopes, global_id, seed};
use crate::{accounts::store as accounts_store, auth::Scope, ids::GlobalIdType};

#[tokio::test]
async fn credit_card_stats_and_mutations_round_trip_card_fields() -> Result<()> {
    let fixture = seed().await?;
    let account_id = global_id(GlobalIdType::Account, fixture.plaid_account_id);
    let (data, errors) = fixture
        .execute_with(
            r"mutation($input: UpdateAccountInput!) { updateAccount(input: $input) { account { type openedAt details { ... on CreditCardDetails { creditLimit isBusiness } } } } }",
            all_scopes(),
            json!({"input": {"id": account_id, "type": "CREDIT", "openedAt": "2024-02-03", "creditCard": {"creditLimit": 2500}}}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        data["updateAccount"]["account"],
        json!({"type": "CREDIT", "openedAt": "2024-02-03", "details": {"creditLimit": 2500, "isBusiness": false}})
    );

    let (_, errors) = fixture
        .execute_with(
            r"mutation($input: UpdateAccountInput!) { updateAccount(input: $input) { account { id } } }",
            all_scopes(),
            json!({"input": {"id": global_id(GlobalIdType::Account, fixture.plaid_account_id), "type": "DEPOSITORY", "creditCard": {}}}),
        )
        .await?;
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, accounts_store::CREDIT_CARD_DETAILS_REQUIRE_CREDIT);

    let (data, errors) = fixture
        .execute_with(
            r"mutation($input: UpdateAccountInput!) { updateAccount(input: $input) { account { type details { ... on CreditCardDetails { creditLimit } } } } }",
            all_scopes(),
            json!({"input": {"id": account_id, "type": "DEPOSITORY"}}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        data["updateAccount"]["account"],
        json!({"type": "DEPOSITORY", "details": null})
    );
    let (_, errors) = fixture
        .execute_with(
            r"mutation($input: UpdateAccountInput!) { updateAccount(input: $input) { account { id } } }",
            all_scopes(),
            json!({"input": {"id": account_id, "type": "CREDIT", "creditCard": {"creditLimit": 2500}}}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");

    let (data, errors) = fixture
        .execute(
            r"{ creditCardStats(input: {}) { items { owner { name } openCards perInstitution { institutionName count } totalCreditLimit upcomingAnnualFees { name } } } }",
            vec![Scope::ReadAccounts],
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        data["creditCardStats"]["items"],
        json!([{
            "owner": {"name": "Alex"},
            "openCards": 1,
            "perInstitution": [{"institutionName": "Institution", "count": 1}],
            "totalCreditLimit": 2500,
            "upcomingAnnualFees": []
        }])
    );

    let (data, errors) = fixture
        .execute_with(
            r"query($input: CreditCardStatsInput) { creditCardStats(input: $input) { items { openCards } } }",
            vec![Scope::ReadAccounts],
            json!({"input": {"ownerIds": [global_id(GlobalIdType::Owner, fixture.owner.id + 1)]}}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(data["creditCardStats"]["items"], json!([]));
    Ok(())
}
