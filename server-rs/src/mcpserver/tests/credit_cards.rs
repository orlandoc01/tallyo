use anyhow::Result;
use serde_json::json;

use super::{Client, Seeded, all_scopes, experimental_server, global_id, is_error, seed_account, text};
use crate::{accounts::store::CREDIT_CARD_DETAILS_REQUIRE_CREDIT, ids::GlobalIdType};

#[tokio::test]
async fn credit_card_tools_round_trip_over_http() -> Result<()> {
    let (pool, server) = experimental_server().await?;
    let Seeded { owner, account_id } = seed_account(&pool).await?;
    let account_id = global_id(GlobalIdType::Account, account_id);
    let client = Client::connect(server, Some(all_scopes())).await?;

    let rejected = client
        .call(
            "update_account",
            json!({"id": account_id, "creditCard": {"creditLimit": 100}}),
        )
        .await?;
    assert!(is_error(&rejected), "{rejected}");
    assert_eq!(text(&rejected), CREDIT_CARD_DETAILS_REQUIRE_CREDIT);

    let updated = client
        .call(
            "update_account",
            json!({
                "id": account_id,
                "type": "CREDIT",
                "openedAt": "2025-01-15",
                "creditCard": {"creditLimit": 10000, "annualFee": 95, "annualFeeDate": "2099-01-15"}
            }),
        )
        .await?;
    assert!(!is_error(&updated), "{updated}");
    let account = &updated["structuredContent"]["account"];
    assert_eq!(account["mask"], "0000");
    assert_eq!(account["institutionName"], "Institution");
    assert_eq!(account["openedAt"], "2025-01-15");
    assert_eq!(
        account["creditCard"],
        json!({"creditLimit": 10000, "annualFee": 95, "annualFeeDate": "2099-01-15", "isBusiness": false})
    );

    let listed = client.call("list_accounts", json!({})).await?;
    assert_eq!(
        listed["structuredContent"]["items"][0]["creditCard"]["creditLimit"],
        10000
    );

    let stats = client.call("credit_card_stats", json!({})).await?;
    assert!(!is_error(&stats), "{stats}");
    assert!(
        text(&stats).starts_with("Alex: 1 open cards across 1 institutions, $10000.00 total limit.\n"),
        "{}",
        text(&stats)
    );
    let item = &stats["structuredContent"]["items"][0];
    assert_eq!(item["owner"]["name"], "Alex");
    assert_eq!(item["openCards"], 1);
    assert_eq!(
        item["perInstitution"],
        json!([{"institutionName": "Institution", "count": 1}])
    );
    assert_eq!(item["totalCreditLimit"], 10000);
    assert_eq!(item["upcomingAnnualFees"], json!([]));

    let filtered = client
        .call(
            "credit_card_stats",
            json!({"ownerIds": [global_id(GlobalIdType::Owner, owner.id + 1)]}),
        )
        .await?;
    assert_eq!(filtered["structuredContent"]["items"], json!([]));
    assert!(text(&filtered).starts_with("No credit cards.\n"), "{}", text(&filtered));
    Ok(())
}
