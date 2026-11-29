use anyhow::Result;
use serde_json::json;

use super::{Client, all_scopes, experimental_server, global_id, identity, is_error, text};
use crate::{
    auth::Scope,
    ids::GlobalIdType,
    mcpserver::{projections_taxes::LeanStateTaxRates, tools::CONFIRM_REQUIRED},
    money::Cents,
    schema::StateTaxRates,
    taxes::NO_PROFILE,
    testutil::store::create_owner,
};

#[tokio::test]
async fn tax_tools_round_trip_over_http() -> Result<()> {
    let (pool, server) = experimental_server().await?;
    let owner = create_owner(&pool, "Alex").await?;
    let owner_id = global_id(GlobalIdType::Owner, owner.id);
    let client = Client::connect(server.clone(), Some(all_scopes())).await?;

    let empty = client
        .call("tax_estimate", json!({"ownerId": owner_id, "year": 2026}))
        .await?;
    assert!(!is_error(&empty), "{empty}");
    assert_eq!(empty["structuredContent"]["estimate"], json!(null));
    assert!(
        text(&empty).starts_with("No tax profile for owner "),
        "{}",
        text(&empty)
    );

    let rejected = client
        .call(
            "create_tax_item",
            json!({"ownerId": owner_id, "year": 2026, "group": "INTEREST", "name": "Bank", "amount": 1}),
        )
        .await?;
    assert!(is_error(&rejected));
    assert_eq!(text(&rejected), NO_PROFILE);

    let profile = client
        .call(
            "set_tax_profile",
            json!({"ownerId": owner_id, "year": 2026, "filingStatus": "SINGLE", "residentState": "ca"}),
        )
        .await?;
    assert!(!is_error(&profile), "{profile}");
    assert!(
        text(&profile).starts_with("Set tax profile for Alex 2026: SINGLE CA."),
        "{}",
        text(&profile)
    );
    let profile_id = profile["structuredContent"]["profile"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let stub = client
        .call(
            "create_tax_pay_stub",
            json!({"ownerId": owner_id, "year": 2026, "employer": "Acme Corp", "medicareWages": 100000, "federalWithheld": 0, "stateWithheld": 9000}),
        )
        .await?;
    assert!(!is_error(&stub), "{stub}");
    let stub = &stub["structuredContent"]["payStub"];
    assert_eq!(stub["socialSecurityWithheld"], json!(6200));
    assert_eq!(stub["sdiWithheld"], json!(1300));
    assert_eq!(stub["hsaContributions"], json!(0));
    assert_eq!(stub["taxableWages"], json!(100000));
    let stub_id = stub["id"].as_str().unwrap().to_owned();
    let owed = client
        .call("tax_estimate", json!({"ownerId": owner_id, "year": 2026}))
        .await?;
    assert_eq!(
        text(&owed).lines().next(),
        Some(
            "Alex 2026: total taxes $27030.86, owed $9080.86 (federal owed $13170.00, payroll owed $0.00, CA refund $4089.14)."
        )
    );
    let updated = client
        .call(
            "update_tax_pay_stub",
            json!({"id": stub_id, "employer": "Acme Corporation", "federalWithheld": 20000}),
        )
        .await?;
    assert_eq!(
        updated["structuredContent"]["payStub"]["employer"],
        json!("Acme Corporation")
    );

    let dividend = client
        .call(
            "create_tax_dividend",
            json!({"ownerId": owner_id, "year": 2026, "fund": "Index Fund", "gross": 1000, "qualified": 940}),
        )
        .await?;
    assert!(!is_error(&dividend), "{dividend}");
    let dividend_id = dividend["structuredContent"]["dividend"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(dividend["structuredContent"]["dividend"].get("institution").is_none());
    let updated = client
        .call(
            "update_tax_dividend",
            json!({"id": dividend_id, "institution": "Broker One"}),
        )
        .await?;
    assert_eq!(
        updated["structuredContent"]["dividend"]["institution"],
        json!("Broker One")
    );

    let item = client
        .call(
            "create_tax_item",
            json!({"ownerId": owner_id, "year": 2026, "group": "SHORT_TERM_CAPITAL_GAIN", "name": "Ledger Exports", "amount": -5000}),
        )
        .await?;
    assert!(!is_error(&item), "{item}");
    let item_id = item["structuredContent"]["item"]["id"].as_str().unwrap().to_owned();
    let updated = client
        .call("update_tax_item", json!({"id": item_id, "amount": -4000}))
        .await?;
    assert_eq!(updated["structuredContent"]["item"]["amount"], json!(-4000));

    let estimate = client
        .call("tax_estimate", json!({"ownerId": owner_id, "year": 2026}))
        .await?;
    assert!(!is_error(&estimate), "{estimate}");
    assert_eq!(
        text(&estimate).lines().next(),
        Some(
            "Alex 2026: total taxes $26339.06, refund $11610.94 (federal refund $7335.80, payroll owed $0.00, CA refund $4275.14)."
        )
    );
    let estimate = &estimate["structuredContent"]["estimate"];
    assert_eq!(estimate["supported"], json!(true));
    assert_eq!(estimate["payStubs"][0]["employer"], json!("Acme Corporation"));
    assert_eq!(estimate["computation"]["income"]["federalAgi"], json!(98000));
    assert_eq!(estimate["computation"]["state"]["exemptionCredit"], json!(158));
    assert_eq!(estimate["computation"]["federal"]["foreignTaxCreditLimit"], json!(0));
    assert_eq!(estimate["rates"]["state"]["state"], json!("CA"));

    let profiles = client.call("list_tax_profiles", json!({})).await?;
    assert_eq!(text(&profiles).lines().next(), Some("Fetched 1 tax profiles."));
    assert_eq!(profiles["structuredContent"]["items"][0]["residentState"], json!("CA"));

    let rates = client
        .call(
            "tax_rates",
            json!({"year": 2026, "filingStatus": "SINGLE", "state": "ca"}),
        )
        .await?;
    assert_eq!(text(&rates).lines().next(), Some("2026 SINGLE CA rate tables."));
    assert_eq!(rates["structuredContent"]["federal"]["standardDeduction"], json!(16100));
    let top = rates["structuredContent"]["federal"]["incomeBrackets"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert!(top.get("to").is_none(), "{top}");
    assert_eq!(top["from"], json!(640600));
    assert!(rates["structuredContent"]["state"]["note"].is_string());
    assert_eq!(rates["structuredContent"]["state"]["sdiRate"], json!(0.013));
    assert_eq!(
        rates["structuredContent"]["state"]["exemptionPhaseOutStep"],
        json!(2500)
    );
    assert_eq!(
        rates["structuredContent"]["federal"]["foreignTaxCreditDeMinimis"],
        json!(300)
    );
    let unknown = client
        .call(
            "tax_rates",
            json!({"year": 2026, "filingStatus": "SINGLE", "state": "NY"}),
        )
        .await?;
    assert!(is_error(&unknown));
    assert_eq!(text(&unknown), "no rate table for 2026 SINGLE NY");

    let unconfirmed = client
        .call("delete_tax_entry", json!({"id": item_id, "confirm": false}))
        .await?;
    assert!(is_error(&unconfirmed));
    assert_eq!(text(&unconfirmed), CONFIRM_REQUIRED);
    let not_tax = client
        .call("delete_tax_entry", json!({"id": owner_id, "confirm": true}))
        .await?;
    assert!(is_error(&not_tax));
    assert!(
        text(&not_tax).starts_with("id must be a TaxProfile"),
        "{}",
        text(&not_tax)
    );
    for (id, typ) in [
        (item_id, "TaxItem"),
        (dividend_id, "TaxDividend"),
        (stub_id, "TaxPayStub"),
        (profile_id, "TaxProfile"),
    ] {
        let deleted = client
            .call("delete_tax_entry", json!({"id": id, "confirm": true}))
            .await?;
        assert!(!is_error(&deleted), "{deleted}");
        assert_eq!(deleted["structuredContent"], json!({"success": true}));
        assert_eq!(
            text(&deleted).lines().next(),
            Some(format!("Deleted {typ}: true.").as_str())
        );
    }

    let unsupported = client
        .call(
            "set_tax_profile",
            json!({"ownerId": owner_id, "year": 2026, "filingStatus": "SINGLE", "residentState": "NY"}),
        )
        .await?;
    assert!(!is_error(&unsupported), "{unsupported}");
    let estimate = client
        .call("tax_estimate", json!({"ownerId": owner_id, "year": 2026}))
        .await?;
    assert_eq!(
        text(&estimate).lines().next(),
        Some("Alex 2026: no rate table for SINGLE NY; estimate unsupported.")
    );
    let estimate = &estimate["structuredContent"]["estimate"];
    assert_eq!(estimate["supported"], json!(false));
    assert!(
        estimate.get("rates").is_none() && estimate.get("computation").is_none(),
        "{estimate}"
    );

    let reader = Client::connect(server.clone(), Some(identity(&[Scope::ReadTaxes]))).await?;
    let denied = reader
        .call("delete_tax_entry", json!({"id": owner_id, "confirm": true}))
        .await?;
    assert!(is_error(&denied));
    assert_eq!(text(&denied), "forbidden: write:taxes access required");
    let unprivileged = Client::connect(server, Some(identity(&[Scope::ReadAccounts]))).await?;
    let denied = unprivileged
        .call("tax_estimate", json!({"ownerId": owner_id, "year": 2026}))
        .await?;
    assert!(is_error(&denied));
    assert_eq!(text(&denied), "forbidden: read:taxes access required");
    Ok(())
}

#[test]
fn state_rates_without_a_note_omit_the_key() {
    let lean = LeanStateTaxRates::from(StateTaxRates {
        state: "TX".to_owned(),
        standard_deduction: Cents(0),
        sdi_rate: 0.0,
        personal_exemption_credit: Cents(0),
        exemption_phase_out_threshold: Cents(0),
        exemption_phase_out_step: Cents(0),
        exemption_phase_out_reduction: Cents(0),
        income_brackets: Vec::new(),
        note: None,
    });
    let json = serde_json::to_value(lean).unwrap();
    assert!(json.get("note").is_none(), "{json}");
    assert_eq!(json["incomeBrackets"], json!([]));
}
