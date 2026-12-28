use anyhow::Result;
use serde_json::{Value, json};

use super::{
    Fixture, all_scopes, code, global_id, seed,
    taxes::{mutate, mutation_error},
};
use crate::{auth::Scope, ids::GlobalIdType, taxes::NO_PROFILE, testutil::store::create_owner};

pub(super) const SET_PROFILE: &str = r"mutation($input: SetTaxProfileInput!) { setTaxProfile(input: $input) { profile { id deductionMethod } affectedProfiles { id deductionMethod } } }";
const SET_METHOD: &str = r"mutation($input: SetTaxDeductionMethodInput!) { setTaxDeductionMethod(input: $input) { profile { id owner { name } deductionMethod } affectedProfiles { id owner { name } deductionMethod } } }";
const CREATE_STUB: &str =
    r"mutation($input: CreateTaxPayStubInput!) { createTaxPayStub(input: $input) { payStub { id } } }";
const CREATE_ITEM: &str = r"mutation($input: CreateTaxItemInput!) { createTaxItem(input: $input) { item { id } } }";
pub(super) const CREATE_DEDUCTION: &str = r"mutation($input: CreateTaxDeductionInput!) { createTaxDeduction(input: $input) { deduction { id owner { name } group name amount } } }";
const ESTIMATE: &str = r"query($input: TaxEstimateInput!) { taxEstimate(input: $input) {
    profile { deductionMethod }
    items { group name amount }
    deductions { owner { name } group name amount }
    hasSourceData
    rates { federal { saltDeductionCap saltPhaseDownThreshold saltPhaseDownRate saltDeductionFloor charitableFloorRate medicalFloorRate } }
    computation { federal {
        agi standardDeduction deductionMethod deduction taxableIncome
        itemized { stateWithheld stateDisabilityInsurance stateEstimatedPayments categories { group entered limitAdjustment allowed } saltCap total }
    } state { taxableIncome } }
} }";

pub(super) async fn estimate(fixture: &Fixture, owner_id: &async_graphql::ID) -> Result<Value> {
    let (data, errors) = fixture
        .execute_with(
            ESTIMATE,
            vec![Scope::ReadTaxes],
            json!({"input": {"ownerId": owner_id, "year": 2026}}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    Ok(data["taxEstimate"].clone())
}

#[tokio::test]
async fn set_tax_deduction_method_is_guarded_and_mirrors_to_the_partner() -> Result<()> {
    let fixture = seed().await?;
    let sam = create_owner(&fixture.pool, "Sam").await?;
    let (alex_id, sam_id) = (
        global_id(GlobalIdType::Owner, fixture.owner.id),
        global_id(GlobalIdType::Owner, sam.id),
    );
    let input = json!({"ownerId": alex_id, "year": 2026, "method": "ITEMIZED"});

    let (_, errors) = fixture
        .execute_with(SET_METHOD, vec![Scope::ReadTaxes], json!({"input": input}))
        .await?;
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(code(&errors[0]), "FORBIDDEN");

    let (_, errors) = fixture
        .execute_with(SET_METHOD, all_scopes(), json!({"input": input}))
        .await?;
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, NO_PROFILE);
    assert_eq!(code(&errors[0]), "BAD_USER_INPUT");
    let wrong_type =
        json!({"ownerId": global_id(GlobalIdType::TaxProfile, fixture.owner.id), "year": 2026, "method": "ITEMIZED"});
    let message = mutation_error(&fixture, SET_METHOD, wrong_type).await?;
    assert!(message.starts_with("wrong global id type"), "{message}");

    let data = mutate(
        &fixture,
        SET_PROFILE,
        json!({"ownerId": alex_id, "year": 2026, "filingStatus": "SINGLE", "residentState": "CA"}),
    )
    .await?;
    let alex_profile_id = data["setTaxProfile"]["profile"]["id"].clone();
    assert_eq!(data["setTaxProfile"]["profile"]["deductionMethod"], json!("STANDARD"));
    let data = mutate(&fixture, SET_METHOD, input).await?;
    assert_eq!(
        data["setTaxDeductionMethod"],
        json!({
            "profile": {"id": alex_profile_id, "owner": {"name": "Alex"}, "deductionMethod": "ITEMIZED"},
            "affectedProfiles": [],
        })
    );

    let data = mutate(
        &fixture,
        SET_PROFILE,
        json!({"ownerId": alex_id, "year": 2026, "filingStatus": "MARRIED_FILING_SEPARATELY", "residentState": "CA", "partnerOwnerId": sam_id}),
    )
    .await?;
    let sam_profile_id = data["setTaxProfile"]["affectedProfiles"][0]["id"].clone();
    assert_eq!(
        data["setTaxProfile"],
        json!({
            "profile": {"id": alex_profile_id, "deductionMethod": "ITEMIZED"},
            "affectedProfiles": [{"id": sam_profile_id, "deductionMethod": "ITEMIZED"}],
        }),
        "setTaxProfile keeps the method and the new mirror takes it"
    );
    let data = mutate(
        &fixture,
        SET_METHOD,
        json!({"ownerId": sam_id, "year": 2026, "method": "STANDARD"}),
    )
    .await?;
    assert_eq!(
        data["setTaxDeductionMethod"],
        json!({
            "profile": {"id": sam_profile_id, "owner": {"name": "Sam"}, "deductionMethod": "STANDARD"},
            "affectedProfiles": [{"id": alex_profile_id, "owner": {"name": "Alex"}, "deductionMethod": "STANDARD"}],
        })
    );
    assert_eq!(
        estimate(&fixture, &alex_id).await?["profile"]["deductionMethod"],
        json!("STANDARD")
    );
    Ok(())
}

#[tokio::test]
async fn tax_estimate_reports_the_itemized_breakdown_and_the_chosen_deduction() -> Result<()> {
    let fixture = seed().await?;
    let owner_id = global_id(GlobalIdType::Owner, fixture.owner.id);
    mutate(
        &fixture,
        SET_PROFILE,
        json!({"ownerId": owner_id, "year": 2026, "filingStatus": "SINGLE", "residentState": "CA"}),
    )
    .await?;
    mutate(
        &fixture,
        CREATE_STUB,
        json!({"ownerId": owner_id, "year": 2026, "employer": "Acme Corp", "medicareWages": 80_000, "federalWithheld": 0, "stateWithheld": 3_000, "sdiWithheld": 800}),
    )
    .await?;
    mutate(
        &fixture,
        CREATE_ITEM,
        json!({"ownerId": owner_id, "year": 2026, "group": "STATE_ESTIMATED_PAYMENT", "name": "Savings", "amount": 300}),
    )
    .await?;
    let lines = [
        ("STATE_LOCAL_TAX", "Acme Corp", 37_500),
        ("MORTGAGE_INTEREST", "Bank", 8_000),
        ("CHARITABLE_GIFT", "Savings", 1_000),
        ("MEDICAL_EXPENSE", "Ledger Exports", 6_500),
    ];
    for (group, name, amount) in lines {
        mutate(
            &fixture,
            CREATE_DEDUCTION,
            json!({"ownerId": owner_id, "year": 2026, "group": group, "name": name, "amount": amount}),
        )
        .await?;
    }
    // State and local tax 3,000 + 800 + 300 + 37,500 = 41,600 against the 40,400 cap; charity floor 0.5% of 80,000 =
    // 400; medical floor 7.5% of 80,000 = 6,000. Total 40,400 + 8,000 + 600 + 500 + 0 = 49,500.
    let itemized = json!({
        "stateWithheld": 3_000,
        "stateDisabilityInsurance": 800,
        "stateEstimatedPayments": 300,
        "categories": [
            {"group": "STATE_LOCAL_TAX", "entered": 41_600, "limitAdjustment": -1_200, "allowed": 40_400},
            {"group": "MORTGAGE_INTEREST", "entered": 8_000, "limitAdjustment": 0, "allowed": 8_000},
            {"group": "CHARITABLE_GIFT", "entered": 1_000, "limitAdjustment": -400, "allowed": 600},
            {"group": "MEDICAL_EXPENSE", "entered": 6_500, "limitAdjustment": -6_000, "allowed": 500},
            {"group": "OTHER", "entered": 0, "limitAdjustment": 0, "allowed": 0},
        ],
        "saltCap": 40_400,
        "total": 49_500,
    });

    let standard = estimate(&fixture, &owner_id).await?;
    assert_eq!(
        standard["deductions"],
        Value::from(
            lines
                .map(|(group, name, amount)| json!({"owner": {"name": "Alex"}, "group": group, "name": name, "amount": amount}))
                .to_vec()
        )
    );
    assert_eq!(
        standard["rates"]["federal"],
        json!({
            "saltDeductionCap": 40_400, "saltPhaseDownThreshold": 505_000, "saltPhaseDownRate": 0.3,
            "saltDeductionFloor": 10_000, "charitableFloorRate": 0.005, "medicalFloorRate": 0.075,
        })
    );
    assert_eq!(
        standard["computation"]["federal"],
        json!({
            "agi": 80_000, "standardDeduction": 16_100, "deductionMethod": "STANDARD", "deduction": 16_100,
            "taxableIncome": 80_000 - 16_100, "itemized": itemized,
        })
    );

    mutate(
        &fixture,
        SET_METHOD,
        json!({"ownerId": owner_id, "year": 2026, "method": "ITEMIZED"}),
    )
    .await?;
    let chosen = estimate(&fixture, &owner_id).await?;
    assert_eq!(chosen["profile"]["deductionMethod"], json!("ITEMIZED"));
    assert_eq!(
        chosen["computation"]["federal"],
        json!({
            "agi": 80_000, "standardDeduction": 16_100, "deductionMethod": "ITEMIZED", "deduction": 49_500,
            "taxableIncome": 80_000 - 49_500, "itemized": itemized,
        })
    );
    assert_eq!(chosen["computation"]["state"], standard["computation"]["state"]);
    Ok(())
}
