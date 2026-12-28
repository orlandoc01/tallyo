use anyhow::Result;
use serde_json::json;

use super::{
    code, global_id, seed,
    taxes::{mutate, mutation_error},
    taxes_itemized::{CREATE_DEDUCTION, SET_PROFILE, estimate},
};
use crate::{
    auth::Scope,
    ids::GlobalIdType,
    taxes::{AMOUNT_TOO_LARGE, NEGATIVE_AMOUNT, NO_PROFILE},
};

const UPDATE_DEDUCTION: &str = r"mutation($input: UpdateTaxDeductionInput!) { updateTaxDeduction(input: $input) { deduction { id group name amount } } }";
const DELETE_DEDUCTION: &str =
    r"mutation($input: DeleteTaxDeductionInput!) { deleteTaxDeduction(input: $input) { success } }";

#[tokio::test]
async fn deduction_mutations_are_guarded_validated_and_resolve_as_nodes() -> Result<()> {
    let fixture = seed().await?;
    let owner_id = global_id(GlobalIdType::Owner, fixture.owner.id);
    let create =
        json!({"ownerId": owner_id, "year": 2026, "group": "MORTGAGE_INTEREST", "name": "Bank", "amount": 1234.56});
    let missing_id = global_id(GlobalIdType::TaxDeduction, 999_999);
    for (query, input) in [
        (CREATE_DEDUCTION, create.clone()),
        (UPDATE_DEDUCTION, json!({"id": missing_id, "amount": 1})),
        (DELETE_DEDUCTION, json!({"id": missing_id})),
    ] {
        let (_, errors) = fixture
            .execute_with(query, vec![Scope::ReadTaxes], json!({"input": input}))
            .await?;
        assert_eq!(errors.len(), 1, "{query}: {errors:?}");
        assert_eq!(code(&errors[0]), "FORBIDDEN", "{query}");
    }

    assert_eq!(
        mutation_error(&fixture, CREATE_DEDUCTION, create.clone()).await?,
        NO_PROFILE
    );
    mutate(
        &fixture,
        SET_PROFILE,
        json!({"ownerId": owner_id, "year": 2026, "filingStatus": "SINGLE", "residentState": "CA"}),
    )
    .await?;
    let created = mutate(&fixture, CREATE_DEDUCTION, create.clone()).await?["createTaxDeduction"]["deduction"].clone();
    let id = created["id"].clone();
    assert_eq!(
        created,
        json!({"id": id, "owner": {"name": "Alex"}, "group": "MORTGAGE_INTEREST", "name": "Bank", "amount": 1234.56})
    );

    let item_id = global_id(GlobalIdType::TaxItem, 1);
    for (query, input, expected) in [
        (
            CREATE_DEDUCTION,
            json!({"ownerId": owner_id, "year": 2026, "group": "OTHER", "name": "Bank", "amount": -0.01}),
            NEGATIVE_AMOUNT.to_owned(),
        ),
        (
            CREATE_DEDUCTION,
            json!({"ownerId": owner_id, "year": 2026, "group": "OTHER", "name": "Bank", "amount": 1_000_000_000.01}),
            AMOUNT_TOO_LARGE.to_owned(),
        ),
        (
            UPDATE_DEDUCTION,
            json!({"id": id, "amount": -5}),
            NEGATIVE_AMOUNT.to_owned(),
        ),
        (
            UPDATE_DEDUCTION,
            json!({"id": missing_id, "amount": 5}),
            "tax deduction 999999 not found".to_owned(),
        ),
    ] {
        assert_eq!(mutation_error(&fixture, query, input).await?, expected);
    }
    for (query, input) in [
        (UPDATE_DEDUCTION, json!({"id": item_id, "amount": 5})),
        (DELETE_DEDUCTION, json!({"id": item_id})),
    ] {
        let message = mutation_error(&fixture, query, input).await?;
        assert!(message.starts_with("wrong global id type"), "{message}");
    }

    let updated = mutate(
        &fixture,
        UPDATE_DEDUCTION,
        json!({"id": id, "group": "CHARITABLE_GIFT", "amount": 200}),
    )
    .await?;
    assert_eq!(
        updated["updateTaxDeduction"]["deduction"],
        json!({"id": id, "group": "CHARITABLE_GIFT", "name": "Bank", "amount": 200})
    );

    let node =
        r"query($id: ID!) { node(id: $id) { __typename id ... on TaxDeduction { owner { name } group name amount } } }";
    let (data, errors) = fixture
        .execute_with(node, vec![Scope::ReadTaxes], json!({"id": id}))
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        data["node"],
        json!({"__typename": "TaxDeduction", "id": id, "owner": {"name": "Alex"}, "group": "CHARITABLE_GIFT", "name": "Bank", "amount": 200})
    );
    let (_, errors) = fixture
        .execute_with(node, vec![Scope::ReadAccounts], json!({"id": id}))
        .await?;
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(code(&errors[0]), "FORBIDDEN");

    let estimated = estimate(&fixture, &owner_id).await?;
    assert_eq!(estimated["deductions"].as_array().map(Vec::len), Some(1));
    assert_eq!(estimated["hasSourceData"], json!(false));

    assert_eq!(
        mutate(&fixture, DELETE_DEDUCTION, json!({"id": missing_id})).await?["deleteTaxDeduction"]["success"],
        json!(false)
    );
    for expected in [true, false] {
        assert_eq!(
            mutate(&fixture, DELETE_DEDUCTION, json!({"id": id})).await?["deleteTaxDeduction"]["success"],
            json!(expected)
        );
    }
    assert_eq!(estimate(&fixture, &owner_id).await?["deductions"], json!([]));
    Ok(())
}
