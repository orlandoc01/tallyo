use anyhow::Result;
use serde_json::json;

use super::{Client, all_scopes, experimental_server, global_id, is_error, text};
use crate::{ids::GlobalIdType, testutil::store::create_owner};

#[tokio::test]
async fn tax_pairing_tools_report_partners_and_affected_profiles() -> Result<()> {
    let (pool, server) = experimental_server().await?;
    let alex = global_id(GlobalIdType::Owner, create_owner(&pool, "Alex").await?.id);
    let sam = global_id(GlobalIdType::Owner, create_owner(&pool, "Sam").await?.id);
    let client = Client::connect(server, Some(all_scopes())).await?;

    let paired = client
        .call(
            "set_tax_profile",
            json!({"ownerId": alex, "year": 2026, "filingStatus": "MARRIED_FILING_JOINTLY", "residentState": "CA", "partnerOwnerId": sam}),
        )
        .await?;
    assert!(!is_error(&paired), "{paired}");
    assert_eq!(
        text(&paired).lines().next(),
        Some(
            "Set tax profile for Alex 2026: MARRIED_FILING_JOINTLY CA with Sam. Sam 2026 now files MARRIED_FILING_JOINTLY with Alex."
        )
    );
    let paired = &paired["structuredContent"];
    assert_eq!(paired["profile"]["partner"], json!({"id": sam, "name": "Sam"}));
    let mirror = &paired["affectedProfiles"][0];
    assert_eq!(
        (
            &mirror["owner"]["name"],
            &mirror["filingStatus"],
            &mirror["partner"]["name"]
        ),
        (&json!("Sam"), &json!("MARRIED_FILING_JOINTLY"), &json!("Alex"))
    );

    let item = client
        .call(
            "create_tax_item",
            json!({"ownerId": sam, "year": 2026, "group": "INTEREST", "name": "Savings", "amount": 10}),
        )
        .await?;
    assert_eq!(item["structuredContent"]["item"]["owner"]["name"], json!("Sam"));
    let estimate = client
        .call("tax_estimate", json!({"ownerId": alex, "year": 2026}))
        .await?;
    let estimate = &estimate["structuredContent"]["estimate"];
    assert_eq!(estimate["profile"]["partner"]["name"], json!("Sam"));
    assert_eq!(estimate["items"][0]["owner"], json!({"id": sam, "name": "Sam"}));
    assert_eq!(estimate["rates"]["federal"]["standardDeduction"], json!(32200));

    let profiles = client.call("list_tax_profiles", json!({})).await?;
    let profiles = &profiles["structuredContent"]["items"];
    assert_eq!(profiles[1]["partner"]["name"], json!("Alex"));

    let deleted = client
        .call("delete_tax_entry", json!({"id": profiles[0]["id"], "confirm": true}))
        .await?;
    assert!(!is_error(&deleted), "{deleted}");
    assert_eq!(
        text(&deleted).lines().next(),
        Some("Deleted TaxProfile: true. Un-paired Sam 2026, now SINGLE.")
    );
    let deleted = &deleted["structuredContent"];
    assert_eq!(deleted["success"], json!(true));
    let unpaired = &deleted["affectedProfiles"][0];
    assert_eq!(
        (
            &unpaired["owner"]["name"],
            &unpaired["filingStatus"],
            unpaired.get("partner")
        ),
        (&json!("Sam"), &json!("SINGLE"), None)
    );
    Ok(())
}
