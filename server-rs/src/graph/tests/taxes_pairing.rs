use anyhow::Result;
use serde_json::{Value, json};

use super::{
    all_scopes, global_id, seed,
    taxes::{mutate, mutation_error},
};
use crate::{auth::Scope, ids::GlobalIdType, taxes::PARTNER_REQUIRES_MARRIED, testutil::store::create_owner};

const PAIR: &str = r"mutation($input: SetTaxProfileInput!) { setTaxProfile(input: $input) {
    profile { owner { name } filingStatus partner { id name } }
    affectedProfiles { owner { name } filingStatus residentState partner { name } }
} }";

#[tokio::test]
async fn tax_partner_pairing_round_trip() -> Result<()> {
    let fixture = seed().await?;
    let sam = create_owner(&fixture.pool, "Sam").await?;
    let (alex_id, sam_id) = (
        global_id(GlobalIdType::Owner, fixture.owner.id),
        global_id(GlobalIdType::Owner, sam.id),
    );
    let pair_input = |filing_status: &str| json!({"ownerId": alex_id, "year": 2026, "filingStatus": filing_status, "residentState": "CA", "partnerOwnerId": sam_id});

    assert_eq!(
        mutation_error(&fixture, PAIR, pair_input("HEAD_OF_HOUSEHOLD")).await?,
        PARTNER_REQUIRES_MARRIED
    );
    let message = mutation_error(
        &fixture,
        PAIR,
        json!({"ownerId": alex_id, "year": 2026, "filingStatus": "MARRIED_FILING_JOINTLY", "residentState": "CA", "partnerOwnerId": global_id(GlobalIdType::TaxProfile, sam.id)}),
    )
    .await?;
    assert!(message.starts_with("wrong global id type"), "{message}");

    let data = mutate(&fixture, PAIR, pair_input("MARRIED_FILING_JOINTLY")).await?;
    assert_eq!(
        data["setTaxProfile"],
        json!({
            "profile": {"owner": {"name": "Alex"}, "filingStatus": "MARRIED_FILING_JOINTLY", "partner": {"id": sam_id, "name": "Sam"}},
            "affectedProfiles": [{"owner": {"name": "Sam"}, "filingStatus": "MARRIED_FILING_JOINTLY", "residentState": "CA", "partner": {"name": "Alex"}}],
        })
    );

    for (owner_id, name) in [(&alex_id, "Bank"), (&sam_id, "Savings")] {
        mutate(
            &fixture,
            r"mutation($input: CreateTaxItemInput!) { createTaxItem(input: $input) { item { id } } }",
            json!({"ownerId": owner_id, "year": 2026, "group": "INTEREST", "name": name, "amount": 10}),
        )
        .await?;
    }
    let joint = r"query($input: TaxEstimateInput!) { taxEstimate(input: $input) {
        profile { owner { name } partner { name } } items { name owner { name } }
        rates { filingStatus federal { standardDeduction } } computation { income { interest } }
    } }";
    let (data, errors) = fixture
        .execute_with(
            joint,
            vec![Scope::ReadTaxes],
            json!({"input": {"ownerId": sam_id, "year": 2026}}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        data["taxEstimate"],
        json!({
            "profile": {"owner": {"name": "Sam"}, "partner": {"name": "Alex"}},
            "items": [{"name": "Savings", "owner": {"name": "Sam"}}, {"name": "Bank", "owner": {"name": "Alex"}}],
            "rates": {"filingStatus": "MARRIED_FILING_JOINTLY", "federal": {"standardDeduction": 32200}},
            "computation": {"income": {"interest": 20}},
        })
    );

    let profiles = r"{ taxProfiles { items { id owner { name } filingStatus residentState partner { name } } } }";
    let (data, errors) = fixture.execute(profiles, all_scopes()).await?;
    assert!(errors.is_empty(), "{errors:?}");
    let sam_profile_id = data["taxProfiles"]["items"][1]["id"].clone();
    let data = mutate(
        &fixture,
        r"mutation($input: DeleteTaxProfileInput!) { deleteTaxProfile(input: $input) { success affectedProfiles { owner { name } filingStatus residentState partner { name } } } }",
        json!({"id": sam_profile_id}),
    )
    .await?;
    assert_eq!(
        data["deleteTaxProfile"],
        json!({"success": true, "affectedProfiles": [{"owner": {"name": "Alex"}, "filingStatus": "SINGLE", "residentState": "CA", "partner": null}]})
    );

    mutate(&fixture, PAIR, pair_input("MARRIED_FILING_SEPARATELY")).await?;
    let (data, errors) = fixture
        .execute_with(
            r"mutation($id: ID!) { deleteOwner(id: $id) }",
            all_scopes(),
            json!({"id": sam_id}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(data["deleteOwner"], json!(true));
    let (data, errors) = fixture.execute(profiles, all_scopes()).await?;
    assert!(errors.is_empty(), "{errors:?}");
    let remaining = data["taxProfiles"]["items"].as_array().unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(
        (
            &remaining[0]["owner"]["name"],
            &remaining[0]["filingStatus"],
            &remaining[0]["partner"]
        ),
        (&json!("Alex"), &json!("SINGLE"), &Value::Null)
    );
    Ok(())
}
