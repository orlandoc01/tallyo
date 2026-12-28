use anyhow::Result;
use serde_json::json;

use super::{Client, all_scopes, experimental_server, global_id, identity, is_error, text};
use crate::{
    auth::Scope,
    ids::GlobalIdType,
    taxes::{NEGATIVE_AMOUNT, NO_PROFILE},
    testutil::store::create_owner,
};

#[tokio::test]
async fn deduction_method_tool_and_itemized_projections() -> Result<()> {
    let (pool, server) = experimental_server().await?;
    let alex = global_id(GlobalIdType::Owner, create_owner(&pool, "Alex").await?.id);
    let sam = global_id(GlobalIdType::Owner, create_owner(&pool, "Sam").await?.id);
    let client = Client::connect(server.clone(), Some(all_scopes())).await?;
    let set_method = json!({"ownerId": alex, "year": 2026, "method": "ITEMIZED"});

    let missing = client.call("set_tax_deduction_method", set_method.clone()).await?;
    assert!(is_error(&missing));
    assert_eq!(text(&missing), NO_PROFILE);
    let reader = Client::connect(server, Some(identity(&[Scope::ReadTaxes]))).await?;
    let denied = reader.call("set_tax_deduction_method", set_method.clone()).await?;
    assert!(is_error(&denied));
    assert_eq!(text(&denied), "forbidden: write:taxes access required");

    let profile = client
        .call(
            "set_tax_profile",
            json!({"ownerId": alex, "year": 2026, "filingStatus": "SINGLE", "residentState": "CA"}),
        )
        .await?;
    assert_eq!(
        profile["structuredContent"]["profile"]["deductionMethod"],
        json!("STANDARD")
    );
    let alone = client.call("set_tax_deduction_method", set_method).await?;
    assert!(!is_error(&alone), "{alone}");
    assert_eq!(
        text(&alone).lines().next(),
        Some("Set deduction method for Alex 2026: ITEMIZED.")
    );
    assert_eq!(
        alone["structuredContent"]["profile"]["deductionMethod"],
        json!("ITEMIZED")
    );
    assert_eq!(alone["structuredContent"]["affectedProfiles"], json!([]));

    let paired = client
        .call(
            "set_tax_profile",
            json!({"ownerId": alex, "year": 2026, "filingStatus": "MARRIED_FILING_JOINTLY", "residentState": "CA", "partnerOwnerId": sam}),
        )
        .await?;
    assert_eq!(
        paired["structuredContent"]["affectedProfiles"][0]["deductionMethod"],
        json!("ITEMIZED")
    );
    let both = client
        .call(
            "set_tax_deduction_method",
            json!({"ownerId": sam, "year": 2026, "method": "STANDARD"}),
        )
        .await?;
    assert_eq!(
        text(&both).lines().next(),
        Some("Set deduction method for Sam 2026: STANDARD. Alex 2026 follows.")
    );
    let partner = &both["structuredContent"]["affectedProfiles"][0];
    assert_eq!(
        (&partner["owner"]["name"], &partner["deductionMethod"]),
        (&json!("Alex"), &json!("STANDARD"))
    );
    let profiles = client.call("list_tax_profiles", json!({})).await?;
    assert_eq!(
        profiles["structuredContent"]["items"][0]["deductionMethod"],
        json!("STANDARD")
    );

    for (owner, group, name, amount) in [
        (&alex, "INTEREST", "Bank", 80_000),
        (&sam, "STATE_ESTIMATED_PAYMENT", "Savings", 3_000),
    ] {
        let item = client
            .call(
                "create_tax_item",
                json!({"ownerId": owner, "year": 2026, "group": group, "name": name, "amount": amount}),
            )
            .await?;
        assert!(!is_error(&item), "{item}");
    }
    let rejected = client
        .call(
            "create_tax_deduction",
            json!({"ownerId": alex, "year": 2026, "group": "MEDICAL_EXPENSE", "name": "Bank", "amount": -1}),
        )
        .await?;
    assert!(is_error(&rejected));
    assert_eq!(text(&rejected), NEGATIVE_AMOUNT);
    let mortgage = client
        .call(
            "create_tax_deduction",
            json!({"ownerId": alex, "year": 2026, "group": "OTHER", "name": "Bank", "amount": 29_000}),
        )
        .await?;
    assert!(!is_error(&mortgage), "{mortgage}");
    assert_eq!(text(&mortgage).lines().next(), Some("Created OTHER deduction Bank."));
    let mortgage_id = mortgage["structuredContent"]["deduction"]["id"].clone();
    let updated = client
        .call(
            "update_tax_deduction",
            json!({"id": mortgage_id, "group": "MORTGAGE_INTEREST", "amount": 30_000}),
        )
        .await?;
    assert_eq!(
        text(&updated).lines().next(),
        Some("Updated MORTGAGE_INTEREST deduction Bank.")
    );
    assert_eq!(
        updated["structuredContent"]["deduction"],
        json!({"id": mortgage_id, "owner": {"id": alex, "name": "Alex"}, "group": "MORTGAGE_INTEREST", "name": "Bank", "amount": 30_000})
    );
    let denied = reader
        .call("update_tax_deduction", json!({"id": mortgage_id, "amount": 1}))
        .await?;
    assert_eq!(text(&denied), "forbidden: write:taxes access required");
    let mut gift_ids = Vec::new();
    for (name, amount) in [("Savings", 2_400), ("Acme Corp", 700)] {
        let gift = client
            .call(
                "create_tax_deduction",
                json!({"ownerId": sam, "year": 2026, "group": "CHARITABLE_GIFT", "name": name, "amount": amount}),
            )
            .await?;
        assert!(!is_error(&gift), "{gift}");
        gift_ids.push(gift["structuredContent"]["deduction"]["id"].clone());
    }
    let deleted = client
        .call("delete_tax_entry", json!({"id": gift_ids[1], "confirm": true}))
        .await?;
    assert!(!is_error(&deleted), "{deleted}");
    assert_eq!(deleted["structuredContent"]["success"], json!(true));
    client
        .call(
            "set_tax_deduction_method",
            json!({"ownerId": alex, "year": 2026, "method": "ITEMIZED"}),
        )
        .await?;

    let estimate = reader
        .call("tax_estimate", json!({"ownerId": sam, "year": 2026}))
        .await?;
    assert!(!is_error(&estimate), "{estimate}");
    let estimate = &estimate["structuredContent"]["estimate"];
    assert_eq!(estimate["profile"]["deductionMethod"], json!("ITEMIZED"));
    let savings_id = estimate["deductions"][0]["id"].clone();
    assert_eq!(
        estimate["deductions"],
        json!([
            {"id": savings_id, "owner": {"id": sam, "name": "Sam"}, "group": "CHARITABLE_GIFT", "name": "Savings", "amount": 2_400},
            {"id": mortgage_id, "owner": {"id": alex, "name": "Alex"}, "group": "MORTGAGE_INTEREST", "name": "Bank", "amount": 30_000},
        ])
    );
    let federal = &estimate["computation"]["federal"];
    // Charity floor 0.5% of 80,000 = 400. Total 3,000 + 30,000 + 2,000 = 35,000 against a 32,200 standard deduction.
    assert_eq!(
        (
            &federal["standardDeduction"],
            &federal["deductionMethod"],
            &federal["deduction"],
            &federal["taxableIncome"]
        ),
        (&json!(32_200), &json!("ITEMIZED"), &json!(35_000), &json!(45_000))
    );
    assert_eq!(
        federal["itemized"],
        json!({
            "stateWithheld": 0,
            "stateDisabilityInsurance": 0,
            "stateEstimatedPayments": 3_000,
            "categories": [
                {"group": "STATE_LOCAL_TAX", "entered": 3_000, "limitAdjustment": 0, "allowed": 3_000},
                {"group": "MORTGAGE_INTEREST", "entered": 30_000, "limitAdjustment": 0, "allowed": 30_000},
                {"group": "CHARITABLE_GIFT", "entered": 2_400, "limitAdjustment": -400, "allowed": 2_000},
                {"group": "MEDICAL_EXPENSE", "entered": 0, "limitAdjustment": 0, "allowed": 0},
                {"group": "OTHER", "entered": 0, "limitAdjustment": 0, "allowed": 0},
            ],
            "saltCap": 40_400,
            "total": 35_000,
        })
    );

    let rates = client
        .call(
            "tax_rates",
            json!({"year": 2026, "filingStatus": "MARRIED_FILING_SEPARATELY", "state": "CA"}),
        )
        .await?;
    let federal = &rates["structuredContent"]["federal"];
    assert_eq!(
        (
            &federal["saltDeductionCap"],
            &federal["saltPhaseDownThreshold"],
            &federal["saltPhaseDownRate"],
            &federal["saltDeductionFloor"],
            &federal["charitableFloorRate"],
            &federal["medicalFloorRate"]
        ),
        (
            &json!(20_200),
            &json!(252_500),
            &json!(0.15),
            &json!(5_000),
            &json!(0.005),
            &json!(0.075)
        )
    );
    Ok(())
}
