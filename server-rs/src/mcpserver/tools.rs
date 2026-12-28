use anyhow::{Context, Result, ensure};
use async_graphql::ID;
use rmcp::model::{JsonObject, ToolAnnotations};
use schemars::{JsonSchema, generate::SchemaSettings};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use strum_macros::IntoStaticStr;

use super::{
    Server,
    projections::{
        LeanAccount, LeanAccountPayload, LeanCategory, LeanCategoryGroup, LeanList, LeanOwner, map_category,
        map_category_group, map_list, map_owner,
    },
    projections_analysis::{LeanAnalysisReport, map_analysis_report},
    projections_budget::{LeanBudgetPayload, LeanBudgetReport, map_budget, map_budget_report},
    projections_credit_cards::{LeanCreditCardStats, map_credit_card_stats},
    projections_networth::{LeanNetWorthReport, map_net_worth_report},
    projections_plaid::{LeanPlaidCredential, LeanPlaidItem, map_plaid_credential_list, map_plaid_item_list},
    projections_rules::{
        LeanRecurringCharge, LeanRule, LeanRulePayload, map_recurring_charge_list, map_rule, map_rule_list,
    },
    projections_spending::{
        LeanCashFlowReport, LeanSpendingByCategoryReport, map_cash_flow_report, map_spending_by_category_report,
    },
    projections_transactions::{
        LeanBulkUpdateTransactionsPayload, LeanTransactionConnection, LeanTransactionPayload, LeanTransactionsSummary,
        map_bulk_update_transactions_payload, map_transaction, map_transaction_connection, map_transactions,
        map_transactions_summary,
    },
    tools_snapshots::{
        CopySnapshotInput, DeleteSnapshotHoldingsInput, DeleteSnapshotInput, ListSnapshotsInput,
        UpdateSnapshotHoldingsInput,
    },
    tools_taxes::DeleteTaxEntryInput,
};
use crate::{
    admin::ExperimentalFeature,
    apierror::ApiError,
    auth::Identity,
    ids::GlobalId,
    money::Cents,
    schema::{
        Account, AnalysisInput, BudgetReportInput, BulkDeleteTransactionsInput, BulkUpdateTransactionsInput,
        CreateManualAccountInput, CreateRuleInput, CreateTaxDeductionInput, CreateTaxDividendInput, CreateTaxItemInput,
        CreateTaxPayStubInput, CreateTransactionInput, CreditCardStatsInput, NetWorthInput, PlaidItemsInput,
        RulesInput, SetBudgetInput, SetTaxDeductionMethodInput, SetTaxProfileInput, SpendingFilter,
        SplitTransactionInput, TaxEstimateInput, TaxProfilesInput, TaxRatesInput, Transaction, TransactionsFilter,
        TransactionsInput, UpdateAccountInput, UpdateTaxDeductionInput, UpdateTaxDividendInput, UpdateTaxItemInput,
        UpdateTaxPayStubInput, UpdateTransactionInput,
    },
    utils::future::BoxFuture,
};

pub(super) const CONFIRM_REQUIRED: &str = "confirm is required";

#[derive(Debug, PartialEq)]
pub(super) struct Output<T> {
    pub(super) value: T,
    pub(super) summary: String,
}

impl<T: Serialize> Output<T> {
    fn into_json(self) -> Result<ToolOutput> {
        Ok(ToolOutput {
            value: serde_json::to_value(self.value)?,
            summary: self.summary,
        })
    }
}

pub(super) struct ToolOutput {
    pub(super) value: Value,
    pub(super) summary: String,
}

#[derive(Clone, Copy, IntoStaticStr)]
enum Operation {
    Query,
    Mutation,
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Query,
    Mutation,
    Destructive,
}

impl Kind {
    fn operation(self) -> Operation {
        match self {
            Self::Query => Operation::Query,
            Self::Mutation | Self::Destructive => Operation::Mutation,
        }
    }

    pub(super) fn annotations(self) -> ToolAnnotations {
        match self {
            Self::Query => ToolAnnotations::new().read_only(true),
            Self::Mutation => ToolAnnotations::new().read_only(false),
            Self::Destructive => ToolAnnotations::new().read_only(false).destructive(true),
        }
    }
}

type Call = for<'a> fn(&'a Server, &'a Identity, Value) -> BoxFuture<'a, Result<ToolOutput>>;

pub(super) struct ToolSpec {
    pub(super) name: &'static str,
    pub(super) kind: Kind,
    pub(super) operation_name: &'static str,
    pub(super) description: &'static str,
    pub(super) feature: Option<ExperimentalFeature>,
    pub(super) card_details: Option<&'static str>,
    pub(super) input_schema: fn() -> JsonObject,
    pub(super) call: Call,
}

impl ToolSpec {
    pub(super) fn operation(&self) -> &'static str {
        self.kind.operation().into()
    }
}

pub(super) fn input_schema<T: JsonSchema>() -> JsonObject {
    let schema = SchemaSettings::draft2020_12()
        .with(|settings| {
            settings.inline_subschemas = true;
            settings.meta_schema = None;
        })
        .into_generator()
        .into_root_schema_for::<T>();
    match schema.to_value() {
        Value::Object(object) => object,
        _ => JsonObject::new(),
    }
}

fn bind<T: DeserializeOwned>(arguments: Value) -> Result<T> {
    serde_json::from_value(arguments).map_err(|error| ApiError::public(error).into())
}

macro_rules! tool {
    ($name:literal, $kind:ident, $operation:literal, $description:literal, |$($call:tt)*) => {
        tool!(@spec $name, $kind, $operation, $description, None, None, |$($call)*)
    };
    ($name:literal, $kind:ident, $operation:literal, feature: $feature:ident, $description:literal, |$($call:tt)*) => {
        tool!(@spec $name, $kind, $operation, $description, Some(ExperimentalFeature::$feature), None, |$($call)*)
    };
    ($name:literal, $kind:ident, $operation:literal, $description:literal, card_details: $suffix:literal, |$($call:tt)*) => {
        tool!(@spec $name, $kind, $operation, $description, None, Some($suffix), |$($call)*)
    };
    (@spec $name:literal, $kind:ident, $operation:literal, $description:literal, $feature:expr, $card_details:expr, |$server:ident, $identity:pat_param, $input:ident: $ty:ty| $call:expr) => {
        ToolSpec {
            name: $name,
            kind: Kind::$kind,
            operation_name: $operation,
            description: $description,
            feature: $feature,
            card_details: $card_details,
            input_schema: input_schema::<$ty>,
            call: |$server, $identity, arguments| {
                Box::pin(async move {
                    let $input = bind::<$ty>(arguments)?;
                    $call.await?.into_json()
                })
            },
        }
    };
}

pub(super) static TOOLS: [ToolSpec; 48] = [
    tool!(
        "list_transactions",
        Query,
        "transactions",
        "Paginated transaction list with filtering and sorting. A split transaction is listed as its parts, each with splitParentId; the original is not listed.",
        |server, _, input: TransactionsInput| server.list_transactions(input)
    ),
    tool!(
        "get_transaction",
        Query,
        "transaction",
        "Get a single transaction by ID. A split original comes back with its parts in splitParts; a part carries splitParentId.",
        |server, _, input: GetTransactionInput| server.get_transaction(input)
    ),
    tool!(
        "spending_by_category",
        Query,
        "spendingByCategory",
        "Get spending totals grouped by category for a date range. Excludes transfers, income, and hidden transactions by default.",
        |server, identity, input: SpendingFilter| server.spending_by_category(identity, input)
    ),
    tool!(
        "cash_flow",
        Query,
        "cashFlow",
        "Get income, expenses, savings, and category breakdowns per period. Excludes transfers but includes income.",
        |server, identity, input: SpendingFilter| server.cash_flow(identity, input)
    ),
    tool!(
        "transactions_summary",
        Query,
        "transactionsSummary",
        "Get aggregate statistics for transactions matching a filter.",
        |server, _, input: TransactionsFilter| server.transactions_summary(input)
    ),
    tool!(
        "list_categories",
        Query,
        "categories",
        "List all categories.",
        |server, _, _input: NoInput| server.list_categories()
    ),
    tool!(
        "list_category_groups",
        Query,
        "categoryGroups",
        "List categories grouped by group name.",
        |server, _, _input: NoInput| server.list_category_groups()
    ),
    tool!(
        "list_accounts",
        Query,
        "accounts",
        "List all linked and manual accounts with mask, institutionName, openedAt, and closedAt.",
        card_details: "CREDIT accounts also carry creditCard details (creditLimit, annualFee, annualFeeDate, isBusiness). Derive Chase 5/24 and last-90-day counts from this list: personal (isBusiness false) CREDIT accounts with openedAt in the window, closed cards included.",
        |server, _, _input: NoInput| server.list_accounts()
    ),
    tool!(
        "credit_card_stats",
        Query,
        "creditCardStats",
        feature: CreditCardsExtended,
        "Per-owner credit card stats over open CREDIT accounts: open card count, open cards per institution, total credit limit, and cards with an annual fee due within 60 days. 5/24 and last-90-day counts are not included; derive them from list_accounts.",
        |server, _, input: CreditCardStatsInput| server.credit_card_stats(input)
    ),
    tool!(
        "net_worth",
        Query,
        "netWorth",
        "Get current net worth, asset-class breakdowns, and holdings rollups.",
        |server, identity, input: NetWorthInput| server.net_worth(identity, input)
    ),
    tool!(
        "portfolio_analysis",
        Query,
        "analysis",
        "Get portfolio allocation analysis by composition, Morningstar category/group, or sectors.",
        |server, _, input: AnalysisInput| server.portfolio_analysis(input)
    ),
    tool!(
        "list_snapshots",
        Query,
        "accountSnapshots",
        "List one account's daily balance snapshots, newest first, each with its date, balance, flagged state, and per-asset holdings. A date is a household-timezone local day; a day can list two stored snapshots, and the editing tools act on the newest. Optional inclusive startDate/endDate; page with first (default 20, max 100) and after (pageInfo.endCursor). totalCount counts the snapshots in the date range.",
        |server, identity, input: ListSnapshotsInput| server.list_snapshots(identity, input)
    ),
    tool!(
        "list_recurring_charges",
        Query,
        "recurringCharges",
        "List detected recurring charges.",
        |server, _, _input: NoInput| server.list_recurring_charges()
    ),
    tool!(
        "list_rules",
        Query,
        "rules",
        "List auto-categorization rules, optionally filtered by merchant pattern, original-name pattern, account IDs, amount bounds, or a free-text search over merchant name/merchant pattern/original pattern. A split rule lists its template lines in `split`, in saved order with the REMAINDER line last, and has no category.",
        |server, _, input: RulesInput| server.list_rules(input)
    ),
    tool!(
        "list_plaid_items",
        Query,
        "plaidItems",
        "List Plaid items/institutions. Secrets are never returned.",
        |server, _, input: PlaidItemsInput| server.list_plaid_items(input)
    ),
    tool!(
        "list_plaid_credentials",
        Query,
        "plaidCredentials",
        "List Plaid credentials without secrets.",
        |server, _, _input: NoInput| server.list_plaid_credentials()
    ),
    tool!(
        "list_owners",
        Query,
        "owners",
        "List configured valid owner names.",
        |server, _, _input: NoInput| server.list_owners()
    ),
    tool!(
        "budget_report",
        Query,
        "budgetReport",
        "Get budget targets vs actual spending for a month, grouped by category group.",
        |server, identity, input: BudgetReportInput| server.budget_report(identity, input)
    ),
    tool!(
        "tax_estimate",
        Query,
        "taxEstimate",
        feature: Taxes,
        "Federal + state tax estimate for one owner and year from the stored pay stubs, dividends, and line items, with the profile, inputs (including the itemized-deduction lines), rate tables, and a full computation breakdown, including the federal deduction used (standard or itemized, per the profile's deductionMethod) and the Schedule A breakdown, which is computed for either method. A MARRIED_FILING_JOINTLY profile with a partner gives the joint estimate: both owners' inputs (each with its owner) and one computation, identical for either spouse. Null estimate when the owner has no tax profile for the year; rates and computation are omitted when no rate table exists for the profile's year, filing status, and state.",
        |server, _, input: TaxEstimateInput| server.tax_estimate(input)
    ),
    tool!(
        "list_tax_profiles",
        Query,
        "taxProfiles",
        feature: Taxes,
        "List tax profiles (owner, year, filing status, resident state, partner, deduction method), newest year first, optionally filtered by owner IDs.",
        |server, _, input: TaxProfilesInput| server.list_tax_profiles(input)
    ),
    tool!(
        "tax_rates",
        Query,
        "taxRates",
        feature: Taxes,
        "Rate constants and bracket tables for a year, filing status, and two-letter state. Errors when no table exists.",
        |server, _, input: TaxRatesInput| server.tax_rates(input)
    ),
    tool!(
        "bulk_update_transactions",
        Mutation,
        "bulkUpdateTransactions",
        "Batch-update transaction merchant name, notes, recurring flag, hidden flag, category, or tags. Split originals are skipped; update their parts.",
        |server, _, input: BulkUpdateTransactionsInput| server.bulk_update_transactions(input)
    ),
    tool!(
        "create_rule",
        Mutation,
        "createRule",
        "Create an auto-categorization rule, optionally applying it retroactively. Send `split` in place of changes.categoryId to make a split rule: each posted, unreviewed, unsplit transaction it matches at sync is divided into a part per template line that works out to a non-zero amount; with fewer than two such parts it is left unsplit and unreviewed. A pending match is split once it posts, and a transaction whose split the user removed is not split again. A template has two or more lines, each with a categoryId other than Uncategorized and an allocation: FIXED with a signed non-zero `amount`, PERCENT with a `percent` of the transaction amount from 0.01 to 99.99 (two decimals; all PERCENT lines total 99.99 or less), or REMAINDER, which takes what is left. Exactly one REMAINDER line is required and it must be last. A line may set its own merchantName, notes, tagIds (added to the rule's tags) and isHidden. A split rule rejects changes.categoryId and applyRetroactively=true.",
        |server, _, input: CreateRuleInput| server.create_rule(input)
    ),
    tool!(
        "delete_rule",
        Destructive,
        "deleteRule",
        "Delete a rule. Requires confirm=true.",
        |server, _, input: DeleteRuleInput| server.delete_rule(input)
    ),
    tool!(
        "update_transaction",
        Mutation,
        "updateTransaction",
        "Edit transaction merchant name, notes, recurring flag, hidden flag, category, or tags. A split original is rejected; edit its parts. A part's amount changes only through split_transaction.",
        |server, _, input: UpdateTransactionInput| server.update_transaction(input)
    ),
    tool!(
        "delete_transaction",
        Destructive,
        "deleteTransaction",
        "Permanently delete one transaction. Deleting a split original removes its parts; deleting one part is rejected. Requires confirm=true.",
        |server, _, input: DeleteTransactionInput| server.delete_transaction(input)
    ),
    tool!(
        "bulk_delete_transactions",
        Destructive,
        "bulkDeleteTransactions",
        "Permanently delete transactions by IDs or filter. Split parts are skipped. A split original selected by ID is removed with its parts and counted once; a filter never matches a split original, so splits are left in place. Requires confirm=true.",
        |server, _, input: BulkDeleteTransactionsArguments| server.bulk_delete_transactions(input)
    ),
    tool!(
        "create_transaction",
        Mutation,
        "createTransaction",
        "Create a manual transaction with a synthetic manual-* ID.",
        |server, _, input: CreateTransactionInput| server.create_transaction(input)
    ),
    tool!(
        "split_transaction",
        Mutation,
        "splitTransaction",
        "Split a posted transaction into parts, or replace the parts of an existing split. Send the original's id and the full list of at least two non-zero parts that sum to its amount, each with a category. A part sent with its id is kept and updated, one without an id is created, and one left out is removed.",
        |server, _, input: SplitTransactionInput| server.split_transaction(input)
    ),
    tool!(
        "unsplit_transaction",
        Destructive,
        "unsplitTransaction",
        "Permanently delete every part of a split by the original's id. The original returns with its earlier category, unreviewed. Requires confirm=true.",
        |server, _, input: DeleteTransactionInput| server.unsplit_transaction(input)
    ),
    tool!(
        "update_account",
        Mutation,
        "updateAccount",
        "Update account name, owner, type, subtype, notes, closed, hidden, openedAt, or closedAt. openedAt/closedAt omitted or null leave the stored date unchanged (they cannot be cleared).",
        card_details: "Also accepts creditCard details: only valid on CREDIT accounts, and it replaces the whole details object (omitted fields become null), so read the account first and resend every field.",
        |server, _, input: UpdateAccountInput| server.update_account(input)
    ),
    tool!(
        "create_manual_account",
        Mutation,
        "createManualAccount",
        "Create a manual account, optionally under an existing connection. Accepts openedAt and closedAt.",
        card_details: "Also accepts creditCard details (CREDIT accounts only).",
        |server, _, input: CreateManualAccountInput| server.create_manual_account(input)
    ),
    tool!(
        "set_budget",
        Mutation,
        "setBudget",
        "Set (insert or update) the budget target for a category in a month.",
        |server, _, input: SetBudgetInput| server.set_budget(input)
    ),
    tool!(
        "update_snapshot_holdings",
        Mutation,
        "changeAccountSnapshot",
        "Upsert holdings in the newest snapshot one account has for a local day (a date list_snapshots returns): a listed asset's line is replaced whole (quantity omitted or null stores a value-only line) or added, every other line is kept. The snapshot balance becomes the sum of its holdings, even if it had a balance and no holdings. For cash, quantity defaults to valueUSD. On manual and real-estate accounts the edit also applies to the following carry-forward days. A sync later the same day replaces today's snapshot; edits to past days stick.",
        |server, identity, input: UpdateSnapshotHoldingsInput| server.update_snapshot_holdings(identity, input)
    ),
    tool!(
        "delete_snapshot_holdings",
        Destructive,
        "changeAccountSnapshot",
        "Remove holdings from the newest snapshot one account has for a local day (a date list_snapshots returns). Every assetId must be in the snapshot. The snapshot balance becomes the sum of the remaining holdings. On manual and real-estate accounts the edit also applies to the following carry-forward days. Requires confirm=true.",
        |server, identity, input: DeleteSnapshotHoldingsInput| server.delete_snapshot_holdings(identity, input)
    ),
    tool!(
        "copy_snapshot",
        Destructive,
        "changeAccountSnapshot",
        "Replace the balance and holdings of one account's toDate snapshot with an exact copy of its fromDate snapshot. Both local days must already have a snapshot (dates list_snapshots returns; the newest stored for each day is used). On manual and real-estate accounts the edit also applies to the carry-forward days following toDate. Requires confirm=true.",
        |server, identity, input: CopySnapshotInput| server.copy_snapshot(identity, input)
    ),
    tool!(
        "delete_snapshot",
        Destructive,
        "changeAccountSnapshot",
        "Delete the newest snapshot one account has for a local day (a date list_snapshots returns), so the previous snapshot carries forward. An account's only snapshot cannot be deleted. Requires confirm=true.",
        |server, _, input: DeleteSnapshotInput| server.delete_snapshot(input)
    ),
    tool!(
        "set_tax_profile",
        Mutation,
        "setTaxProfile",
        feature: Taxes,
        "Create or replace an owner's tax profile for a year: filing status, two-letter resident state, and optionally the partner owner a married status files with. Required before adding pay stubs, dividends, items, or deductions. Filing status, state and partner are all replaced: omitting partnerOwnerId un-pairs. The deduction method is not an input: an existing profile keeps it, and set_tax_deduction_method changes it. Setting partnerOwnerId writes the partner's profile for the year as the mirror (same filing status and state; it also takes this profile's deduction method, unless this call created this profile and the partner already had one, in which case this profile takes the partner's), and any former partner of either owner reverts to SINGLE; affectedProfiles lists those other profiles.",
        |server, _, input: SetTaxProfileInput| server.set_tax_profile(input)
    ),
    tool!(
        "set_tax_deduction_method",
        Mutation,
        "setTaxDeductionMethod",
        feature: Taxes,
        "Choose which federal deduction an owner's tax year uses: STANDARD or ITEMIZED. ITEMIZED is used even when it is smaller than the standard deduction. A profile with a partner shares one method: the partner's profile for the year is changed too and returned in affectedProfiles. Errors when the owner has no tax profile for the year.",
        |server, _, input: SetTaxDeductionMethodInput| server.set_tax_deduction_method(input)
    ),
    tool!(
        "create_tax_pay_stub",
        Mutation,
        "createTaxPayStub",
        feature: Taxes,
        "Add an employer's year-to-date W-2 figures to an owner's tax year. Omitted Social Security/Medicare withholdings are derived from the federal rates (error when none exist for the year); omitted SDI from the state rates, or 0.",
        |server, _, input: CreateTaxPayStubInput| server.create_tax_pay_stub(input)
    ),
    tool!(
        "update_tax_pay_stub",
        Mutation,
        "updateTaxPayStub",
        feature: Taxes,
        "Change fields of a pay stub. Only supplied fields change; withholdings are not re-derived.",
        |server, _, input: UpdateTaxPayStubInput| server.update_tax_pay_stub(input)
    ),
    tool!(
        "create_tax_dividend",
        Mutation,
        "createTaxDividend",
        feature: Taxes,
        "Add a fund's 1099-DIV figures (gross, qualified, US-government portion, foreign tax paid) to an owner's tax year.",
        |server, _, input: CreateTaxDividendInput| server.create_tax_dividend(input)
    ),
    tool!(
        "update_tax_dividend",
        Mutation,
        "updateTaxDividend",
        feature: Taxes,
        "Change fields of a dividend row. Only supplied fields change; institution cannot be cleared.",
        |server, _, input: UpdateTaxDividendInput| server.update_tax_dividend(input)
    ),
    tool!(
        "create_tax_item",
        Mutation,
        "createTaxItem",
        feature: Taxes,
        "Add a manual line item (interest, other wages, short/long-term capital gain, federal/state estimated payment) to an owner's tax year. Gains are net; negative = loss.",
        |server, _, input: CreateTaxItemInput| server.create_tax_item(input)
    ),
    tool!(
        "update_tax_item",
        Mutation,
        "updateTaxItem",
        feature: Taxes,
        "Change the group, name, or amount of a line item. Only supplied fields change.",
        |server, _, input: UpdateTaxItemInput| server.update_tax_item(input)
    ),
    tool!(
        "create_tax_deduction",
        Mutation,
        "createTaxDeduction",
        feature: Taxes,
        "Add an itemized-deduction (Schedule A) line to an owner's tax year: STATE_LOCAL_TAX, MORTGAGE_INTEREST, CHARITABLE_GIFT, MEDICAL_EXPENSE, or OTHER. Amounts are amounts paid and never negative. State tax withheld, SDI and state estimated payments already count as state and local tax; STATE_LOCAL_TAX is for what they do not cover. Lines change the tax only while the method is ITEMIZED; the Schedule A breakdown reflects them under either method.",
        |server, _, input: CreateTaxDeductionInput| server.create_tax_deduction(input)
    ),
    tool!(
        "update_tax_deduction",
        Mutation,
        "updateTaxDeduction",
        feature: Taxes,
        "Change the group, name, or amount of an itemized-deduction line. Only supplied fields change.",
        |server, _, input: UpdateTaxDeductionInput| server.update_tax_deduction(input)
    ),
    tool!(
        "delete_tax_entry",
        Destructive,
        "deleteTaxProfile",
        feature: Taxes,
        "Delete a tax profile (with every pay stub, dividend, item, and deduction under it), or one pay stub, dividend, item, or deduction, by its ID. Deleting a paired profile un-pairs the partner's profile, which reverts to SINGLE and is returned in affectedProfiles. Requires confirm=true.",
        |server, _, input: DeleteTaxEntryInput| server.delete_tax_entry(input)
    ),
];

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct NoInput {}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct GetTransactionInput {
    #[schemars(with = "GlobalId")]
    pub(super) id: ID,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct DeleteTransactionInput {
    #[schemars(with = "GlobalId")]
    pub(super) id: ID,
    pub(super) confirm: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct DeleteRuleInput {
    #[schemars(with = "GlobalId")]
    pub(super) id: ID,
    pub(super) confirm: bool,
}

// Go's bulkDeleteTransactionsInput: a null id element is a malformed id, not a bind failure.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct BulkDeleteTransactionsArguments {
    #[schemars(with = "Option<Vec<Option<GlobalId>>>")]
    pub(super) transaction_ids: Option<Vec<Option<ID>>>,
    pub(super) filter: Option<TransactionsFilter>,
    pub(super) confirm: bool,
}

fn require_ids(ids: Option<Vec<Option<ID>>>, field: &str) -> Result<Option<Vec<ID>>> {
    ids.map(|ids| {
        ids.into_iter()
            .map(|id| id.ok_or_else(|| ApiError::bad_input(format!("{field} contains a malformed id")).into()))
            .collect()
    })
    .transpose()
}

pub(super) fn dollars(cents: Cents) -> String {
    format!("{:.2}", cents.dollars())
}

impl Server {
    pub(super) async fn list_transactions(
        &self,
        input: TransactionsInput,
    ) -> Result<Output<LeanTransactionConnection>> {
        let connection = self.resolver.transactions(Some(input)).await?;
        let split_parent_ids = self
            .resolver
            .split_parent_ids(&connection.edges.iter().map(|edge| edge.node.id).collect::<Vec<_>>())
            .await?;
        Ok(Output {
            summary: format!(
                "Fetched {} transactions ({} total).",
                connection.edges.len(),
                connection.total_count
            ),
            value: map_transaction_connection(connection, &split_parent_ids),
        })
    }

    async fn transaction_payload(&self, transaction: Transaction) -> Result<LeanTransactionPayload> {
        let split_parent_ids = self.resolver.split_parent_ids(&[transaction.id]).await?;
        let split_parts = self.resolver.split_parts(transaction.id).await?;
        let part_parent_ids = split_parts.iter().map(|part| (part.id, transaction.id)).collect();
        Ok(LeanTransactionPayload {
            transaction: Some(map_transaction(transaction, &split_parent_ids)),
            split_parts: map_transactions(split_parts, &part_parent_ids),
        })
    }

    pub(super) async fn split_transaction(
        &self,
        input: SplitTransactionInput,
    ) -> Result<Output<LeanTransactionPayload>> {
        let payload = self.resolver.split_transaction(input).await?;
        let value = self.transaction_payload(payload.transaction).await?;
        Ok(Output {
            summary: format!("Split transaction into {} parts.", value.split_parts.len()),
            value,
        })
    }

    pub(super) async fn unsplit_transaction(
        &self,
        input: DeleteTransactionInput,
    ) -> Result<Output<LeanTransactionPayload>> {
        ensure!(input.confirm, ApiError::bad_input(CONFIRM_REQUIRED));
        let payload = self.resolver.unsplit_transaction(&input.id).await?;
        Ok(Output {
            value: self.transaction_payload(payload.transaction).await?,
            summary: "Removed the split.".to_owned(),
        })
    }

    pub(super) async fn get_transaction(&self, input: GetTransactionInput) -> Result<Output<LeanTransactionPayload>> {
        let Some(transaction) = self.resolver.transaction(&input.id).await? else {
            return Ok(Output {
                value: LeanTransactionPayload::default(),
                summary: "Transaction not found.".to_owned(),
            });
        };
        Ok(Output {
            value: self.transaction_payload(transaction).await?,
            summary: "Fetched transaction.".to_owned(),
        })
    }

    pub(super) async fn spending_by_category(
        &self,
        identity: &Identity,
        filter: SpendingFilter,
    ) -> Result<Output<LeanSpendingByCategoryReport>> {
        let report = self.resolver.spending_by_category(identity, filter).await?;
        Ok(Output {
            summary: format!(
                "Total spending: ${} across {} transactions.",
                dollars(report.total_amount),
                report.transaction_count
            ),
            value: map_spending_by_category_report(report),
        })
    }

    pub(super) async fn cash_flow(
        &self,
        identity: &Identity,
        filter: SpendingFilter,
    ) -> Result<Output<LeanCashFlowReport>> {
        let report = self.resolver.cash_flow(identity, filter).await?;
        Ok(Output {
            summary: format!("Fetched {} cash-flow periods.", report.periods.len()),
            value: map_cash_flow_report(report),
        })
    }

    pub(super) async fn transactions_summary(
        &self,
        filter: TransactionsFilter,
    ) -> Result<Output<LeanTransactionsSummary>> {
        let summary = self.resolver.transactions_summary(Some(filter)).await?;
        Ok(Output {
            summary: format!(
                "Matched {} transactions totaling ${}.",
                summary.total_count,
                dollars(summary.total_amount)
            ),
            value: map_transactions_summary(summary),
        })
    }

    pub(super) async fn list_categories(&self) -> Result<Output<LeanList<LeanCategory>>> {
        let list = self.resolver.categories().await?;
        Ok(Output {
            summary: format!("Fetched {} categories.", list.items.len()),
            value: map_list(list.items, map_category),
        })
    }

    pub(super) async fn list_category_groups(&self) -> Result<Output<LeanList<LeanCategoryGroup>>> {
        let list = self.resolver.category_groups().await?;
        Ok(Output {
            summary: format!("Fetched {} category groups.", list.items.len()),
            value: map_list(list.items, map_category_group),
        })
    }

    pub(super) async fn list_accounts(&self) -> Result<Output<LeanList<LeanAccount>>> {
        let list = self.resolver.accounts().await?;
        let accounts = self.resolver.hydrate_accounts(list.items).await?;
        Ok(Output {
            summary: format!("Fetched {} accounts.", accounts.len()),
            value: map_list(accounts, self.account_mapper()),
        })
    }

    pub(super) async fn credit_card_stats(
        &self,
        input: CreditCardStatsInput,
    ) -> Result<Output<LeanList<LeanCreditCardStats>>> {
        let list = self.resolver.credit_card_stats(Some(input)).await?;
        let summary = if list.items.is_empty() {
            "No credit cards.".to_owned()
        } else {
            list.items
                .iter()
                .map(|stats| {
                    format!(
                        "{}: {} open cards across {} institutions, ${} total limit.",
                        stats.owner.name,
                        stats.open_cards,
                        stats
                            .per_institution
                            .iter()
                            .filter(|count| count.institution_name.is_some())
                            .count(),
                        dollars(stats.total_credit_limit)
                    )
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let (items, upcoming): (Vec<_>, Vec<_>) = list
            .items
            .into_iter()
            .map(|mut stats| {
                let upcoming = std::mem::take(&mut stats.upcoming_annual_fees);
                (stats, upcoming)
            })
            .unzip();
        let counts: Vec<usize> = upcoming.iter().map(Vec::len).collect();
        let mut hydrated = self
            .resolver
            .hydrate_accounts(upcoming.into_iter().flatten().collect())
            .await?
            .into_iter();
        let items = items
            .into_iter()
            .zip(counts)
            .map(|(stats, count)| map_credit_card_stats(stats, hydrated.by_ref().take(count).collect()))
            .collect();
        Ok(Output {
            summary,
            value: LeanList { items },
        })
    }

    async fn account_payload(&self, account: Account) -> Result<LeanAccountPayload> {
        let account = self
            .resolver
            .hydrate_accounts(vec![account])
            .await?
            .pop()
            .context("hydrated account missing")?;
        Ok(LeanAccountPayload {
            account: self.account_mapper()(account),
        })
    }

    pub(super) async fn net_worth(
        &self,
        identity: &Identity,
        input: NetWorthInput,
    ) -> Result<Output<LeanNetWorthReport>> {
        let report = self.resolver.net_worth(input).await?;
        Ok(Output {
            summary: format!("Current net worth: ${}.", dollars(report.current_net_worth_usd)),
            value: map_net_worth_report(identity, report),
        })
    }

    pub(super) async fn portfolio_analysis(&self, input: AnalysisInput) -> Result<Output<LeanAnalysisReport>> {
        let report = self.resolver.analysis(input).await?;
        Ok(Output {
            summary: format!(
                "Analyzed ${} across {} portfolio slices.",
                dollars(report.total_value_usd),
                report.slices.len()
            ),
            value: map_analysis_report(report),
        })
    }

    pub(super) async fn list_recurring_charges(&self) -> Result<Output<LeanList<LeanRecurringCharge>>> {
        let list = self.resolver.recurring_charges().await?;
        Ok(Output {
            summary: format!("Fetched {} recurring groups.", list.items.len()),
            value: map_recurring_charge_list(list.items),
        })
    }

    pub(super) async fn list_rules(&self, input: RulesInput) -> Result<Output<LeanList<LeanRule>>> {
        let list = self.resolver.rules(Some(input)).await?;
        let rules = self.resolver.hydrate_rules(list.items).await?;
        Ok(Output {
            summary: format!("Fetched {} rules.", rules.len()),
            value: map_rule_list(rules),
        })
    }

    pub(super) async fn list_plaid_items(&self, input: PlaidItemsInput) -> Result<Output<LeanList<LeanPlaidItem>>> {
        let list = self.resolver.plaid_items(Some(input)).await?;
        let items = self.resolver.hydrate_plaid_items(list.items).await?;
        Ok(Output {
            summary: format!("Fetched {} Plaid items.", items.len()),
            value: map_plaid_item_list(items),
        })
    }

    pub(super) async fn list_plaid_credentials(&self) -> Result<Output<LeanList<LeanPlaidCredential>>> {
        let list = self.resolver.plaid_credentials().await?;
        Ok(Output {
            summary: format!("Fetched {} Plaid credentials.", list.items.len()),
            value: map_plaid_credential_list(list.items),
        })
    }

    pub(super) async fn list_owners(&self) -> Result<Output<LeanList<LeanOwner>>> {
        let list = self.resolver.owners().await?;
        Ok(Output {
            summary: format!("Fetched {} owners.", list.items.len()),
            value: map_list(list.items, map_owner),
        })
    }

    pub(super) async fn budget_report(
        &self,
        identity: &Identity,
        input: BudgetReportInput,
    ) -> Result<Output<LeanBudgetReport>> {
        let report = self.resolver.budget_report(identity, input).await?;
        Ok(Output {
            summary: format!(
                "Budget for {}: ${} income planned, ${} expenses planned, ${} actual remaining ({} sections).",
                report.month,
                dollars(report.income_budgeted),
                dollars(report.expenses_budgeted),
                dollars(report.remaining_actual),
                report.sections.len()
            ),
            value: map_budget_report(report),
        })
    }

    pub(super) async fn bulk_update_transactions(
        &self,
        input: BulkUpdateTransactionsInput,
    ) -> Result<Output<LeanBulkUpdateTransactionsPayload>> {
        let payload = self.resolver.bulk_update_transactions(input).await?;
        let split_parent_ids = self
            .resolver
            .split_parent_ids(
                &payload
                    .transactions
                    .iter()
                    .map(|transaction| transaction.id)
                    .collect::<Vec<_>>(),
            )
            .await?;
        Ok(Output {
            summary: format!("Updated {} transactions.", payload.updated_count),
            value: map_bulk_update_transactions_payload(payload, &split_parent_ids),
        })
    }

    pub(super) async fn create_rule(&self, input: CreateRuleInput) -> Result<Output<LeanRulePayload>> {
        let payload = self.resolver.create_rule(input).await?;
        let rule = self
            .resolver
            .hydrate_rules(vec![payload.rule])
            .await?
            .pop()
            .context("hydrated rule missing")?;
        Ok(Output {
            summary: format!(
                "Created rule and updated {} transactions retroactively.",
                payload.retroactively_updated
            ),
            value: LeanRulePayload {
                rule: map_rule(rule),
                retroactively_updated: payload.retroactively_updated,
            },
        })
    }

    pub(super) async fn delete_rule(&self, input: DeleteRuleInput) -> Result<Output<Success>> {
        ensure!(input.confirm, ApiError::bad_input(CONFIRM_REQUIRED));
        let payload = self.resolver.delete_rule(&input.id).await?;
        Ok(Output {
            summary: format!("Deleted rule: {}.", payload.success),
            value: Success {
                success: payload.success,
            },
        })
    }

    pub(super) async fn update_transaction(
        &self,
        input: UpdateTransactionInput,
    ) -> Result<Output<LeanTransactionPayload>> {
        let payload = self.resolver.update_transaction(input).await?;
        Ok(Output {
            value: self.transaction_payload(payload.transaction).await?,
            summary: "Updated transaction.".to_owned(),
        })
    }

    pub(super) async fn delete_transaction(&self, input: DeleteTransactionInput) -> Result<Output<Success>> {
        ensure!(input.confirm, ApiError::bad_input(CONFIRM_REQUIRED));
        let payload = self.resolver.delete_transaction(&input.id).await?;
        Ok(Output {
            summary: format!("Deleted transaction: {}.", payload.success),
            value: Success {
                success: payload.success,
            },
        })
    }

    pub(super) async fn bulk_delete_transactions(
        &self,
        input: BulkDeleteTransactionsArguments,
    ) -> Result<Output<DeletedCount>> {
        ensure!(input.confirm, ApiError::bad_input(CONFIRM_REQUIRED));
        let transaction_ids = require_ids(input.transaction_ids, "transactionIds")?;
        let payload = self
            .resolver
            .bulk_delete_transactions(BulkDeleteTransactionsInput {
                transaction_ids,
                filter: input.filter,
            })
            .await?;
        Ok(Output {
            summary: format!("Deleted {} transactions.", payload.deleted_count),
            value: DeletedCount {
                deleted_count: payload.deleted_count,
            },
        })
    }

    pub(super) async fn create_transaction(
        &self,
        input: CreateTransactionInput,
    ) -> Result<Output<LeanTransactionPayload>> {
        let payload = self.resolver.create_transaction(input).await?;
        Ok(Output {
            value: self.transaction_payload(payload.transaction).await?,
            summary: "Created transaction.".to_owned(),
        })
    }

    pub(super) async fn update_account(&self, input: UpdateAccountInput) -> Result<Output<LeanAccountPayload>> {
        let payload = self.resolver.update_account(input).await?;
        Ok(Output {
            value: self.account_payload(payload.account).await?,
            summary: "Updated account.".to_owned(),
        })
    }

    pub(super) async fn create_manual_account(
        &self,
        input: CreateManualAccountInput,
    ) -> Result<Output<LeanAccountPayload>> {
        let payload = self.resolver.create_manual_account(input).await?;
        Ok(Output {
            value: self.account_payload(payload.account).await?,
            summary: "Created manual account.".to_owned(),
        })
    }

    pub(super) async fn set_budget(&self, input: SetBudgetInput) -> Result<Output<LeanBudgetPayload>> {
        let summary = format!(
            "Set budget for category {} in {} to ${}.",
            input.category_id.as_str(),
            input.month,
            dollars(input.amount)
        );
        let payload = self.resolver.set_budget(input).await?;
        Ok(Output {
            value: LeanBudgetPayload {
                budget: map_budget(payload.budget),
            },
            summary,
        })
    }
}

#[derive(Debug, PartialEq, Serialize)]
pub(super) struct Success {
    pub(super) success: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DeletedCount {
    pub(super) deleted_count: i32,
}
