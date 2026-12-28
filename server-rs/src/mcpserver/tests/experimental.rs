use anyhow::Result;
use serde_json::{Value, json};

use super::{
    Client, Seeded, all_scopes, experimental_server, global_id, identity, is_error, seed_account, server,
    set_experimental, text,
};
use crate::{
    admin::ExperimentalConfig,
    auth::Scope,
    ids::GlobalIdType,
    mcpserver::{experimental::CREDIT_CARD_REQUIRES_FEATURE, tools::TOOLS},
};

const UPDATE_ACCOUNT_BASE: &str = "Update account name, owner, type, subtype, notes, closed, hidden, openedAt, or closedAt. openedAt/closedAt omitted or null leave the stored date unchanged (they cannot be cleared).";
const CREATE_MANUAL_ACCOUNT_BASE: &str =
    "Create a manual account, optionally under an existing connection. Accepts openedAt and closedAt.";
const LIST_ACCOUNTS_BASE: &str =
    "List all linked and manual accounts with mask, institutionName, openedAt, and closedAt.";
const UPDATE_ACCOUNT_FULL: &str = "Update account name, owner, type, subtype, notes, closed, hidden, openedAt, or closedAt. openedAt/closedAt omitted or null leave the stored date unchanged (they cannot be cleared). Also accepts creditCard details: only valid on CREDIT accounts, and it replaces the whole details object (omitted fields become null), so read the account first and resend every field.";
const CREATE_MANUAL_ACCOUNT_FULL: &str = "Create a manual account, optionally under an existing connection. Accepts openedAt and closedAt. Also accepts creditCard details (CREDIT accounts only).";
const LIST_ACCOUNTS_FULL: &str = "List all linked and manual accounts with mask, institutionName, openedAt, and closedAt. CREDIT accounts also carry creditCard details (creditLimit, annualFee, annualFeeDate, isBusiness). Derive Chase 5/24 and last-90-day counts from this list: personal (isBusiness false) CREDIT accounts with openedAt in the window, closed cards included.";

const ACCOUNT_TOOL_DESCRIPTIONS: [(&str, &str, &str); 3] = [
    ("list_accounts", LIST_ACCOUNTS_BASE, LIST_ACCOUNTS_FULL),
    ("update_account", UPDATE_ACCOUNT_BASE, UPDATE_ACCOUNT_FULL),
    (
        "create_manual_account",
        CREATE_MANUAL_ACCOUNT_BASE,
        CREATE_MANUAL_ACCOUNT_FULL,
    ),
];

const UNGATED_TOOLS: [&str; 33] = [
    "list_transactions",
    "get_transaction",
    "spending_by_category",
    "cash_flow",
    "transactions_summary",
    "list_categories",
    "list_category_groups",
    "list_accounts",
    "net_worth",
    "portfolio_analysis",
    "list_snapshots",
    "list_recurring_charges",
    "list_rules",
    "list_plaid_items",
    "list_plaid_credentials",
    "list_owners",
    "budget_report",
    "bulk_update_transactions",
    "create_rule",
    "delete_rule",
    "update_transaction",
    "delete_transaction",
    "bulk_delete_transactions",
    "create_transaction",
    "split_transaction",
    "unsplit_transaction",
    "update_account",
    "create_manual_account",
    "set_budget",
    "update_snapshot_holdings",
    "delete_snapshot_holdings",
    "copy_snapshot",
    "delete_snapshot",
];
const TAX_TOOLS: [&str; 14] = [
    "tax_estimate",
    "list_tax_profiles",
    "tax_rates",
    "set_tax_profile",
    "set_tax_deduction_method",
    "create_tax_pay_stub",
    "update_tax_pay_stub",
    "create_tax_dividend",
    "update_tax_dividend",
    "create_tax_item",
    "update_tax_item",
    "create_tax_deduction",
    "update_tax_deduction",
    "delete_tax_entry",
];
const CARD_TOOLS: [&str; 1] = ["credit_card_stats"];

async fn listed_names(client: &Client) -> Result<Vec<String>> {
    let listed = client.request("tools/list", json!({})).await?;
    let mut names = listed["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    names.sort();
    Ok(names)
}

fn sorted(ungated: &[&str], gated: &[&str]) -> Vec<String> {
    let mut names = ungated
        .iter()
        .chain(gated)
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[tokio::test]
async fn each_flag_gates_only_its_own_tools() -> Result<()> {
    let (pool, server) = server().await?;
    let account_id = global_id(GlobalIdType::Account, seed_account(&pool).await?.account_id);
    let client = Client::connect(server.clone(), Some(all_scopes())).await?;
    let with_card = json!({"id": account_id, "type": "CREDIT", "creditCard": {"creditLimit": 10000}});

    set_experimental(
        &pool,
        &server,
        ExperimentalConfig {
            taxes: true,
            ..Default::default()
        },
    )
    .await?;
    assert_eq!(listed_names(&client).await?, sorted(&UNGATED_TOOLS, &TAX_TOOLS));
    assert_account_tool_definitions(&client, false).await?;
    let rejected = client.call("update_account", with_card.clone()).await?;
    assert_eq!(text(&rejected), CREDIT_CARD_REQUIRES_FEATURE);

    set_experimental(
        &pool,
        &server,
        ExperimentalConfig {
            credit_cards_extended: true,
            ..Default::default()
        },
    )
    .await?;
    assert_eq!(listed_names(&client).await?, sorted(&UNGATED_TOOLS, &CARD_TOOLS));
    assert_account_tool_definitions(&client, true).await?;
    let accepted = client.call("update_account", with_card).await?;
    assert!(!is_error(&accepted), "{accepted}");
    assert_eq!(
        accepted["structuredContent"]["account"]["creditCard"]["creditLimit"],
        10000
    );
    Ok(())
}

async fn assert_account_tool_definitions(client: &Client, card_details: bool) -> Result<()> {
    for (name, base, full) in ACCOUNT_TOOL_DESCRIPTIONS {
        let tool = listed_tool(client, name).await?;
        assert_eq!(tool["description"], if card_details { full } else { base }, "{name}");
        if name == "list_accounts" {
            continue;
        }
        let properties = tool["inputSchema"]["properties"].as_object().unwrap();
        assert!(properties.contains_key("openedAt"), "{name}");
        assert_eq!(properties.contains_key("creditCard"), card_details, "{name}");
    }
    Ok(())
}

async fn listed_tool(client: &Client, name: &str) -> Result<Value> {
    let mut listed = client.request("tools/list", json!({})).await?;
    let tools = listed["tools"].as_array_mut().unwrap();
    Ok(tools.iter_mut().find(|tool| tool["name"] == name).unwrap().take())
}

#[tokio::test]
async fn disabled_tools_look_unknown_to_every_caller() -> Result<()> {
    let (_, server) = server().await?;
    let gated = TOOLS
        .iter()
        .filter(|spec| spec.feature.is_some())
        .map(|spec| spec.name)
        .collect::<Vec<_>>();
    assert_eq!(gated.len(), 15);

    for caller in [Some(all_scopes()), Some(identity(&[Scope::ReadOwners])), None] {
        let client = Client::connect(server.clone(), caller).await?;
        for name in &gated {
            let error = client.call(name, json!({})).await.unwrap_err().to_string();
            assert!(error.contains(&format!("unknown tool: {name}")), "{name}: {error}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn card_details_are_hidden_and_rejected_while_disabled() -> Result<()> {
    let (pool, server) = experimental_server().await?;
    let Seeded { owner, account_id } = seed_account(&pool).await?;
    let owner_id = global_id(GlobalIdType::Owner, owner.id);
    let account_id = global_id(GlobalIdType::Account, account_id);
    let client = Client::connect(server.clone(), Some(all_scopes())).await?;
    let stored = client
        .call(
            "update_account",
            json!({"id": account_id, "type": "CREDIT", "creditCard": {"creditLimit": 10000}}),
        )
        .await?;
    assert_eq!(
        stored["structuredContent"]["account"]["creditCard"]["creditLimit"],
        10000
    );

    set_experimental(&pool, &server, ExperimentalConfig::default()).await?;

    let listed = client.call("list_accounts", json!({})).await?;
    let account = &listed["structuredContent"]["items"][0];
    assert_eq!(account["type"], "CREDIT");
    assert!(account.get("creditCard").is_none(), "{account}");

    let updated = client
        .call(
            "update_account",
            json!({"id": account_id, "name": "Card", "creditCard": null}),
        )
        .await?;
    assert!(!is_error(&updated), "{updated}");
    let account = &updated["structuredContent"]["account"];
    assert_eq!(account["name"], "Card");
    assert!(account.get("creditCard").is_none(), "{account}");

    let created = client
        .call(
            "create_manual_account",
            json!({"name": "Cash", "ownerId": owner_id, "type": "DEPOSITORY", "creditCard": null}),
        )
        .await?;
    assert!(!is_error(&created), "{created}");

    for credit_card in [
        json!({"creditLimit": 20000}),
        json!({}),
        json!({"limit": 5}),
        json!([777, null, null, false]),
        json!("card"),
        json!(5),
    ] {
        for (tool, arguments) in [
            (
                "update_account",
                json!({"id": account_id, "name": "Renamed", "creditCard": credit_card}),
            ),
            (
                "create_manual_account",
                json!({"name": "Store Card", "ownerId": owner_id, "type": "CREDIT", "creditCard": credit_card}),
            ),
        ] {
            let rejected = client.call(tool, arguments).await?;
            assert!(is_error(&rejected), "{tool} {credit_card}: {rejected}");
            assert_eq!(text(&rejected), CREDIT_CARD_REQUIRES_FEATURE, "{tool} {credit_card}");
        }
    }
    let accounts = server.resolver.accounts().await?.items;
    assert_eq!(accounts.len(), 2);
    assert!(accounts.iter().all(|account| account.name != "Renamed"));

    set_experimental(
        &pool,
        &server,
        ExperimentalConfig {
            credit_cards_extended: true,
            ..Default::default()
        },
    )
    .await?;
    let listed = client.call("list_accounts", json!({})).await?;
    assert_eq!(
        listed["structuredContent"]["items"][0]["creditCard"]["creditLimit"],
        10000
    );
    Ok(())
}

#[tokio::test]
async fn account_tool_definitions_follow_the_card_details_flag() -> Result<()> {
    let (_, disabled) = server().await?;
    assert_account_tool_definitions(&Client::connect(disabled, Some(all_scopes())).await?, false).await?;
    let (_, enabled) = experimental_server().await?;
    assert_account_tool_definitions(&Client::connect(enabled, Some(all_scopes())).await?, true).await
}
