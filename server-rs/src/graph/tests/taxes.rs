use anyhow::Result;
use serde_json::{Value, json};

use super::{Fixture, all_scopes, code, global_id, seed};
use crate::{
    auth::Scope,
    ids::{GlobalId, GlobalIdType},
    taxes::{INVALID_STATE, NO_PROFILE, PARTNER_IS_OWNER},
    testutil::store::create_owner,
};

pub(super) async fn mutate(fixture: &Fixture, query: &str, input: Value) -> Result<Value> {
    let (data, errors) = fixture
        .execute_with(query, all_scopes(), json!({"input": input}))
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    Ok(data)
}

pub(super) async fn mutation_error(fixture: &Fixture, query: &str, input: Value) -> Result<String> {
    let (_, errors) = fixture
        .execute_with(query, all_scopes(), json!({"input": input}))
        .await?;
    assert_eq!(errors.len(), 1, "{errors:?}");
    Ok(errors[0].message.clone())
}

const SET_PROFILE: &str = r"mutation($input: SetTaxProfileInput!) { setTaxProfile(input: $input) { profile { id owner { name } year filingStatus residentState partner { id } } affectedProfiles { id } } }";
const ESTIMATE: &str = r"query($input: TaxEstimateInput!) { taxEstimate(input: $input) {
    profile { residentState } supported hasSourceData
    payStubs { id owner { name } employer taxableWages socialSecurityWithheld }
    dividends { id owner { name } fund nonQualified }
    items { id owner { name } group amount }
    rates { year filingStatus federal { standardDeduction foreignTaxCreditDeMinimis incomeBrackets { from to rate cumulativeTax } } state { state sdiRate personalExemptionCredit note } }
    computation { income { federalAgi hsaContributions } federal { totalIncomeTax foreignTaxCredit marginalRate owed } payroll { owed } state { state bracketTax exemptionCredit incomeTax } totals { totalTaxes totalOwed } }
} }";

#[tokio::test]
async fn tax_mutations_and_estimate_round_trip() -> Result<()> {
    let fixture = seed().await?;
    let owner_id = global_id(GlobalIdType::Owner, fixture.owner.id);
    let estimate_input = json!({"ownerId": owner_id, "year": 2026});

    let (data, errors) = fixture
        .execute_with(ESTIMATE, all_scopes(), json!({"input": estimate_input}))
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(data["taxEstimate"], Value::Null);

    assert_eq!(
        mutation_error(
            &fixture,
            SET_PROFILE,
            json!({"ownerId": owner_id, "year": 2026, "filingStatus": "SINGLE", "residentState": "Cal"}),
        )
        .await?,
        INVALID_STATE
    );
    assert_eq!(
        mutation_error(
            &fixture,
            SET_PROFILE,
            json!({"ownerId": owner_id, "year": 2026, "filingStatus": "MARRIED_FILING_JOINTLY", "residentState": "CA", "partnerOwnerId": owner_id}),
        )
        .await?,
        PARTNER_IS_OWNER
    );
    let data = mutate(
        &fixture,
        SET_PROFILE,
        json!({"ownerId": owner_id, "year": 2026, "filingStatus": "SINGLE", "residentState": "ca"}),
    )
    .await?;
    assert_eq!(data["setTaxProfile"]["affectedProfiles"], json!([]));
    let profile = &data["setTaxProfile"]["profile"];
    assert_eq!(profile["partner"], Value::Null);
    assert_eq!(
        (
            &profile["owner"]["name"],
            &profile["year"],
            &profile["filingStatus"],
            &profile["residentState"]
        ),
        (&json!("Alex"), &json!(2026), &json!("SINGLE"), &json!("CA"))
    );
    let profile_id = GlobalId::decode(profile["id"].as_str().unwrap())?;
    assert_eq!(profile_id.typ, GlobalIdType::TaxProfile);

    let data = mutate(
        &fixture,
        r"mutation($input: CreateTaxPayStubInput!) { createTaxPayStub(input: $input) { payStub { id owner { name } employer medicareWages taxableWages socialSecurityWithheld medicareWithheld sdiWithheld hsaContributions } } }",
        json!({"ownerId": owner_id, "year": 2026, "employer": "Acme Corp", "medicareWages": 100000, "federalWithheld": 20000, "stateWithheld": 9000, "k401Deferrals": 30000}),
    )
    .await?;
    let stub = &data["createTaxPayStub"]["payStub"];
    assert_eq!(stub["owner"]["name"], json!(fixture.owner.name));
    assert_eq!(stub["taxableWages"], json!(75500));
    assert_eq!(stub["socialSecurityWithheld"], json!(6200));
    assert_eq!(stub["medicareWithheld"], json!(1450));
    assert_eq!(stub["sdiWithheld"], json!(1300));
    assert_eq!(stub["hsaContributions"], json!(0));
    let stub_id = stub["id"].as_str().unwrap().to_owned();

    let data = mutate(
        &fixture,
        r"mutation($input: UpdateTaxPayStubInput!) { updateTaxPayStub(input: $input) { payStub { employer medicareWages socialSecurityWithheld } } }",
        json!({"id": stub_id, "employer": "Acme Corporation", "medicareWages": 120000, "federalWithheld": null}),
    )
    .await?;
    assert_eq!(
        data["updateTaxPayStub"]["payStub"],
        json!({"employer": "Acme Corporation", "medicareWages": 120000, "socialSecurityWithheld": 6200})
    );

    let data = mutate(
        &fixture,
        r"mutation($input: CreateTaxDividendInput!) { createTaxDividend(input: $input) { dividend { id owner { name } fund institution gross qualified nonQualified usGovernment foreignTaxPaid } } }",
        json!({"ownerId": owner_id, "year": 2026, "fund": "Index Fund", "gross": 1000, "qualified": 940}),
    )
    .await?;
    let dividend = &data["createTaxDividend"]["dividend"];
    assert_eq!(dividend["owner"]["name"], json!(fixture.owner.name));
    assert_eq!(dividend["nonQualified"], json!(60));
    assert_eq!(dividend["institution"], Value::Null);
    let dividend_id = dividend["id"].as_str().unwrap().to_owned();
    let data = mutate(
        &fixture,
        r"mutation($input: UpdateTaxDividendInput!) { updateTaxDividend(input: $input) { dividend { institution qualified } } }",
        json!({"id": dividend_id, "institution": "Broker One", "qualified": 900}),
    )
    .await?;
    assert_eq!(
        data["updateTaxDividend"]["dividend"],
        json!({"institution": "Broker One", "qualified": 900})
    );

    let data = mutate(
        &fixture,
        r"mutation($input: CreateTaxItemInput!) { createTaxItem(input: $input) { item { id owner { name } group name amount } } }",
        json!({"ownerId": owner_id, "year": 2026, "group": "SHORT_TERM_CAPITAL_GAIN", "name": "Ledger Exports", "amount": -5000}),
    )
    .await?;
    let item = &data["createTaxItem"]["item"];
    assert_eq!(item["owner"]["name"], json!(fixture.owner.name));
    assert_eq!(item["amount"], json!(-5000));
    let item_id = item["id"].as_str().unwrap().to_owned();
    let data = mutate(
        &fixture,
        r"mutation($input: UpdateTaxItemInput!) { updateTaxItem(input: $input) { item { group name amount } } }",
        json!({"id": item_id, "amount": -4000}),
    )
    .await?;
    assert_eq!(
        data["updateTaxItem"]["item"],
        json!({"group": "SHORT_TERM_CAPITAL_GAIN", "name": "Ledger Exports", "amount": -4000})
    );

    let (data, errors) = fixture
        .execute_with(ESTIMATE, vec![Scope::ReadTaxes], json!({"input": estimate_input}))
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    let estimate = &data["taxEstimate"];
    assert_eq!(estimate["supported"], json!(true));
    assert_eq!(estimate["hasSourceData"], json!(true));
    for sources in ["payStubs", "dividends", "items"] {
        assert_eq!(
            estimate[sources][0]["owner"]["name"],
            json!(fixture.owner.name),
            "{sources}"
        );
    }
    assert_eq!(estimate["payStubs"][0]["taxableWages"], json!(95500));
    assert_eq!(estimate["dividends"][0]["nonQualified"], json!(100));
    assert_eq!(estimate["items"][0]["amount"], json!(-4000));
    assert_eq!(estimate["rates"]["state"]["state"], json!("CA"));
    assert_eq!(
        estimate["rates"]["federal"]["incomeBrackets"][1],
        json!({"from": 12400, "to": 50400, "rate": 0.12, "cumulativeTax": 1240})
    );
    assert_eq!(estimate["rates"]["federal"]["incomeBrackets"][6]["to"], Value::Null);
    let computation = &estimate["computation"];
    // 95,500 wages + 1,000 dividends − 3,000 capped loss = 93,500 AGI; 77,400 taxable, 900 preferential.
    assert_eq!(computation["income"]["federalAgi"], json!(93500));
    assert_eq!(computation["federal"]["marginalRate"], json!(0.22));
    assert_eq!(computation["state"]["state"], json!("CA"));
    assert_eq!(computation["federal"]["foreignTaxCredit"], json!(0));
    assert_eq!(computation["state"]["bracketTax"], json!(4464.36));
    assert_eq!(computation["state"]["exemptionCredit"], json!(158));
    assert_eq!(estimate["rates"]["state"]["personalExemptionCredit"], json!(158));
    assert_eq!(estimate["rates"]["federal"]["foreignTaxCreditDeMinimis"], json!(300));
    // 11,677 federal + 7,940 payroll (SS wages stay at the 100,000 stored on creation) + 4,306.36 CA after the exemption credit + 1,300 SDI.
    assert_eq!(computation["totals"]["totalTaxes"], json!(25223.36));

    let (data, errors) = fixture
        .execute_with(
            r"query($id: ID!) { node(id: $id) { __typename ... on TaxPayStub { employer taxableWages } } }",
            vec![Scope::ReadTaxes],
            json!({"id": stub_id}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        data["node"],
        json!({"__typename": "TaxPayStub", "employer": "Acme Corporation", "taxableWages": 95500})
    );
    for (id, typename) in [
        (profile_id.encoded_string(), "TaxProfile"),
        (dividend_id.clone(), "TaxDividend"),
        (item_id.clone(), "TaxItem"),
    ] {
        let (data, errors) = fixture
            .execute_with(
                r"query($id: ID!) { node(id: $id) { __typename id } }",
                vec![Scope::ReadTaxes],
                json!({"id": id}),
            )
            .await?;
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(data["node"], json!({"__typename": typename, "id": id}));
    }

    let (_, errors) = fixture
        .execute_with(ESTIMATE, vec![Scope::ReadAccounts], json!({"input": estimate_input}))
        .await?;
    assert_eq!(errors.len(), 1);
    assert_eq!(code(&errors[0]), "FORBIDDEN");
    let (_, errors) = fixture
        .execute_with(
            r"query($id: ID!) { node(id: $id) { id } }",
            vec![Scope::ReadAccounts],
            json!({"id": stub_id}),
        )
        .await?;
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(code(&errors[0]), "FORBIDDEN");

    let (data, errors) = fixture
        .execute_with(
            r"query($input: TaxRatesInput!) { taxRates(input: $input) { year state { state } } }",
            vec![Scope::ReadTaxes],
            json!({"input": {"year": 2026, "filingStatus": "SINGLE", "state": "ca"}}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(data["taxRates"], json!({"year": 2026, "state": {"state": "CA"}}));

    // An empty ownerIds list filters everything out, as creditCardStats does.
    for (owner_ids, expected) in [
        (json!([owner_id]), json!([{"year": 2026, "residentState": "CA"}])),
        (json!([]), json!([])),
    ] {
        let (data, errors) = fixture
            .execute_with(
                r"query($input: TaxProfilesInput) { taxProfiles(input: $input) { items { year residentState } } }",
                vec![Scope::ReadTaxes],
                json!({"input": {"ownerIds": owner_ids}}),
            )
            .await?;
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(data["taxProfiles"]["items"], expected, "{owner_ids}");
    }
    let wrong_type = format!("wrong global id type \"{}\"", GlobalIdType::TaxPayStub);
    let (_, errors) = fixture
        .execute_with(
            r"query($input: TaxProfilesInput) { taxProfiles(input: $input) { items { year } } }",
            vec![Scope::ReadTaxes],
            json!({"input": {"ownerIds": [stub_id]}}),
        )
        .await?;
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.starts_with(&wrong_type), "{}", errors[0].message);
    let (_, errors) = fixture
        .execute_with(
            ESTIMATE,
            vec![Scope::ReadTaxes],
            json!({"input": {"ownerId": stub_id, "year": 2026}}),
        )
        .await?;
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.starts_with(&wrong_type), "{}", errors[0].message);
    let update_item = r"mutation($input: UpdateTaxItemInput!) { updateTaxItem(input: $input) { item { id } } }";
    let message = mutation_error(&fixture, update_item, json!({"id": stub_id, "amount": 1})).await?;
    assert!(message.starts_with(&wrong_type), "{message}");
    let message = mutation_error(
        &fixture,
        r"mutation($input: DeleteTaxDividendInput!) { deleteTaxDividend(input: $input) { success } }",
        json!({"id": stub_id}),
    )
    .await?;
    assert!(message.starts_with(&wrong_type), "{message}");
    let missing_item = global_id(GlobalIdType::TaxItem, 999_999);
    assert_eq!(
        mutation_error(&fixture, update_item, json!({"id": missing_item, "amount": 1})).await?,
        "tax item 999999 not found"
    );
    let data = mutate(
        &fixture,
        r"mutation($input: DeleteTaxItemInput!) { deleteTaxItem(input: $input) { success } }",
        json!({"id": missing_item}),
    )
    .await?;
    assert_eq!(data["deleteTaxItem"]["success"], json!(false));
    let missing = [
        GlobalIdType::TaxProfile,
        GlobalIdType::TaxPayStub,
        GlobalIdType::TaxDividend,
        GlobalIdType::TaxItem,
        GlobalIdType::TaxDeduction,
    ]
    .map(|typ| global_id(typ, 999_999));
    let (data, errors) = fixture
        .execute_with(
            r"query($ids: [ID!]!) { nodes(ids: $ids) { id } }",
            vec![Scope::ReadTaxes],
            json!({"ids": missing}),
        )
        .await?;
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(data["nodes"], json!([null, null, null, null, null]));
    let (_, errors) = fixture
        .execute_with(
            update_item,
            vec![Scope::ReadTaxes],
            json!({"input": {"id": item_id, "amount": 1}}),
        )
        .await?;
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(code(&errors[0]), "FORBIDDEN");

    let deleted = json!({"success": true});
    for (query, id, expected) in [
        (
            r"mutation($input: DeleteTaxItemInput!) { deleteTaxItem(input: $input) { success } }",
            item_id,
            &deleted,
        ),
        (
            r"mutation($input: DeleteTaxDividendInput!) { deleteTaxDividend(input: $input) { success } }",
            dividend_id,
            &deleted,
        ),
        (
            r"mutation($input: DeleteTaxPayStubInput!) { deleteTaxPayStub(input: $input) { success } }",
            stub_id,
            &deleted,
        ),
        (
            r"mutation($input: DeleteTaxProfileInput!) { deleteTaxProfile(input: $input) { success affectedProfiles { id } } }",
            profile_id.encoded_string(),
            &json!({"success": true, "affectedProfiles": []}),
        ),
    ] {
        let data = mutate(&fixture, query, json!({"id": id})).await?;
        assert_eq!(data.as_object().unwrap().values().next().unwrap(), expected);
    }
    assert_eq!(
        mutation_error(
            &fixture,
            r"mutation($input: CreateTaxItemInput!) { createTaxItem(input: $input) { item { id } } }",
            json!({"ownerId": owner_id, "year": 2026, "group": "INTEREST", "name": "Bank", "amount": 1}),
        )
        .await?,
        NO_PROFILE
    );
    Ok(())
}

#[tokio::test]
async fn tax_sources_report_the_owner_of_their_profile() -> Result<()> {
    let fixture = seed().await?;
    let sam = create_owner(&fixture.pool, "Sam").await?;
    let owner_id = global_id(GlobalIdType::Owner, sam.id);
    let data = mutate(
        &fixture,
        SET_PROFILE,
        json!({"ownerId": owner_id, "year": 2026, "filingStatus": "SINGLE", "residentState": "CA"}),
    )
    .await?;
    let profile_id = GlobalId::decode(data["setTaxProfile"]["profile"]["id"].as_str().unwrap())?;
    assert_ne!(profile_id.i64(), sam.id);
    let owner = json!({"id": owner_id, "name": "Sam"});

    for (name, field, input) in [
        (
            "PayStub",
            "payStub",
            json!({"ownerId": owner_id, "year": 2026, "employer": "Acme Corp", "medicareWages": 1000, "federalWithheld": 100, "stateWithheld": 50}),
        ),
        (
            "Dividend",
            "dividend",
            json!({"ownerId": owner_id, "year": 2026, "fund": "Index Fund", "gross": 100, "qualified": 60}),
        ),
        (
            "Item",
            "item",
            json!({"ownerId": owner_id, "year": 2026, "group": "INTEREST", "name": "Bank", "amount": 10}),
        ),
    ] {
        let selection = format!("{field} {{ id owner {{ id name }} }}");
        let data = mutate(
            &fixture,
            &format!("mutation($input: CreateTax{name}Input!) {{ createTax{name}(input: $input) {{ {selection} }} }}"),
            input,
        )
        .await?;
        let created = &data[format!("createTax{name}")][field];
        assert_eq!(created["owner"], owner, "create {name}");
        let data = mutate(
            &fixture,
            &format!("mutation($input: UpdateTax{name}Input!) {{ updateTax{name}(input: $input) {{ {selection} }} }}"),
            json!({"id": created["id"]}),
        )
        .await?;
        assert_eq!(data[format!("updateTax{name}")][field]["owner"], owner, "update {name}");
    }
    Ok(())
}
